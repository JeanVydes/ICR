use super::*;
use sha2::Digest as _;

fn command(directory: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(directory)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn copy_tree(source: &Path, target: &Path) {
    std::fs::create_dir_all(target).expect("create target directory");
    for entry in std::fs::read_dir(source).expect("list source") {
        let entry = entry.expect("read entry");
        let source_path = entry.path();
        let target_path = target.join(entry.file_name());
        if source_path.is_dir() {
            copy_tree(&source_path, &target_path);
        } else {
            std::fs::copy(source_path, target_path).expect("copy file");
        }
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "the integration test follows candidate serialization through remote commit binding"
)]
fn materialized_candidate_is_pushed_to_deterministic_commit_and_bound_in_store() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source_registry = root.join("registry");
    let scratch = std::env::temp_dir().join(format!(
        "icr-github-publish-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let local = scratch.join("local");
    let remote = scratch.join("remote.git");
    std::fs::create_dir_all(&local).expect("create repository");
    command(&local, &["init", "--initial-branch=main"]);
    command(&local, &["config", "user.name", "Test User"]);
    command(&local, &["config", "user.email", "test@example.invalid"]);
    copy_tree(&source_registry, &local.join("registry"));
    command(&local, &["add", "registry"]);
    command(&local, &["commit", "-m", "base registry"]);
    let base = command(&local, &["rev-parse", "HEAD"]);
    command(
        &scratch,
        &["init", "--bare", remote.to_str().expect("remote path")],
    );
    command(
        &local,
        &[
            "remote",
            "add",
            "origin",
            remote.to_str().expect("remote path"),
        ],
    );
    command(&local, &["push", "origin", "main"]);

    let candidate_registry = Registry::load(&local.join("registry")).expect("load Registry");
    let value = serde_json::to_value(&candidate_registry).expect("serialize candidate");
    let digest = icr::canonical::canonical_digest(&value).expect("candidate digest");
    let candidate = CandidateId::new(base.parse().expect("base revision"), digest);
    let operation_dir = local.join(".icr");
    std::fs::create_dir_all(operation_dir.join("candidates")).expect("candidate directory");
    std::fs::write(
        operation_dir
            .join("candidates")
            .join(format!("{}.json", candidate.digest)),
        serde_json::to_vec_pretty(&candidate_registry).expect("candidate bytes"),
    )
    .expect("write candidate");
    let store = icr::maintenance::SqliteTaskStore::open(operation_dir.join("operations.sqlite"))
        .expect("operation store");
    store
        .admit_proposal(
            "test/candidate",
            &"1".repeat(64),
            &candidate.base,
            &candidate.digest.to_hex(),
        )
        .expect("admit proposal");

    let schema =
        icr::ledger::RegistrySchemaVersion::new(icr::ledger::RegistrySchemaVersion::CURRENT)
            .expect("schema");
    let evidence = b"synthetic evidence sidecar".to_vec();
    let evidence_digest = format!("{:x}", sha2::Sha256::digest(&evidence));
    let candidate_publication = operation_dir
        .join("candidates")
        .join(candidate.digest.to_string())
        .join("publication");
    let snapshot = icr::publication::generate_with_artifacts(
        &candidate_registry,
        schema,
        Some(candidate.base.clone()),
        vec![(
            format!("evidence/sha256/{evidence_digest}.request.bin"),
            evidence,
        )],
    )
    .expect("candidate snapshot");
    icr::publication::publish(&snapshot, &candidate_publication)
        .expect("publish candidate snapshot");

    let branch = push_candidate(
        &local,
        "example/registry",
        Path::new("registry"),
        "origin",
        "main",
        &candidate,
    )
    .expect("push candidate");
    assert_eq!(branch, format!("icr/candidate-{}", candidate.digest));
    command(
        &local,
        &[
            "fetch",
            "origin",
            &format!("refs/heads/{branch}:refs/remotes/origin/{branch}"),
        ],
    );
    let head = command(
        &local,
        &["ls-remote", "origin", &format!("refs/heads/{branch}")],
    );
    let pushed_head = head.split_whitespace().next().expect("pushed SHA");
    assert!(
        store
            .candidate_ref_matches(
                "example/registry",
                pushed_head,
                &candidate.base.to_string(),
                &candidate.base,
                &candidate.digest.to_hex(),
            )
            .expect("bound candidate ref")
    );
    let materialized = command(
        &local,
        &[
            "show",
            &format!(
                "origin/{branch}:registry/evidence-artifacts/evidence/sha256/{evidence_digest}.request.bin"
            ),
        ],
    );
    assert_eq!(materialized, "synthetic evidence sidecar");
    let evidence_bundle = scratch.join("evidence.json");
    std::fs::write(
        &evidence_bundle,
        serde_json::to_vec(&serde_json::json!({
            "evidence_index": candidate_registry.evidence(),
            "raw_observations": [],
            "norte_sdk_probes": []
        }))
        .expect("evidence bundle"),
    )
    .expect("write evidence bundle");
    let output = scratch.join("approved-snapshot");
    assert!(
        publish_reviewed_snapshot(
            &local,
            "example/registry",
            Path::new("registry"),
            "origin",
            "main",
            7,
            &candidate,
            &evidence_bundle,
            &output,
        )
        .is_err()
    );
    store
        .record_github_review(
            "review-delivery-1",
            &[9_u8; 32],
            "example/registry",
            7,
            44,
            pushed_head,
            &candidate.base.to_string(),
            &candidate.base,
            &candidate.digest.to_hex(),
            "trusted-reviewer",
            "approved",
            "2026-12-11T12:00:00Z"
                .parse::<jiff::Timestamp>()
                .expect("time")
                .as_millisecond(),
        )
        .expect("record approved review");
    assert_eq!(
        publish_reviewed_snapshot(
            &local,
            "example/registry",
            Path::new("registry"),
            "origin",
            "main",
            7,
            &candidate,
            &evidence_bundle,
            &output,
        )
        .expect("publish approved candidate"),
        vec!["trusted-reviewer".to_owned()]
    );
    icr::publication::verify(&output).expect("verify approved snapshot");
    store
        .record_github_review(
            "review-delivery-2",
            &[8_u8; 32],
            "example/registry",
            7,
            44,
            pushed_head,
            &candidate.base.to_string(),
            &candidate.base,
            &candidate.digest.to_hex(),
            "trusted-reviewer",
            "changes_requested",
            "2026-12-11T12:01:00Z"
                .parse::<jiff::Timestamp>()
                .expect("time")
                .as_millisecond(),
        )
        .expect("record review revocation");
    assert!(
        publish_reviewed_snapshot(
            &local,
            "example/registry",
            Path::new("registry"),
            "origin",
            "main",
            7,
            &candidate,
            &evidence_bundle,
            &scratch.join("revoked-snapshot"),
        )
        .is_err()
    );
    assert_eq!(
        Registry::load(&local.join("registry")).expect("base unchanged"),
        candidate_registry
    );
    std::fs::remove_dir_all(scratch).expect("remove scratch repository");
}
