use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

use icr::identity::RevisionId;

use super::verify_registry_revision;

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TestRepo(PathBuf);

impl TestRepo {
    fn new() -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "icr-registry-provenance-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("registry")).expect("creates test repo");
        run(&root, &["init", "-q"]);
        run(&root, &["config", "user.name", "ICR test"]);
        run(&root, &["config", "user.email", "icr@example.invalid"]);
        fs::write(root.join("registry/manifest.json"), b"{}\n").expect("writes manifest");
        run(&root, &["add", "registry/manifest.json"]);
        run(&root, &["commit", "-qm", "fixture"]);
        Self(root)
    }

    fn revision(&self) -> RevisionId {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.0)
            .args(["rev-parse", "HEAD"])
            .output()
            .expect("reads revision");
        String::from_utf8(output.stdout)
            .expect("UTF-8 revision")
            .trim()
            .parse()
            .expect("valid revision")
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(root: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .status()
            .expect("runs Git")
            .success()
    );
}

#[test]
fn rejects_a_modified_tracked_registry_file_for_the_declared_base() {
    let repo = TestRepo::new();
    fs::write(
        repo.0.join("registry/manifest.json"),
        b"{\"edited\":true}\n",
    )
    .expect("edits manifest");
    let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
        .expect_err("must reject content not present at the base revision");
    assert!(
        error
            .to_string()
            .contains("does not match the declared Git revision")
    );
}

#[test]
fn rejects_an_untracked_file_inside_the_registry_dataset() {
    let repo = TestRepo::new();
    fs::write(repo.0.join("registry/extra.json"), b"{}\n").expect("adds extra file");
    let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
        .expect_err("must reject an untracked dataset file");
    assert!(
        error
            .to_string()
            .contains("Registry files on disk do not match")
    );
}

#[test]
fn rejects_assume_unchanged_content_that_git_diff_skips() {
    let repo = TestRepo::new();
    run(
        &repo.0,
        &[
            "update-index",
            "--assume-unchanged",
            "registry/manifest.json",
        ],
    );
    fs::write(
        repo.0.join("registry/manifest.json"),
        b"{\"hidden\":\"assume-unchanged\"}\n",
    )
    .expect("edits assume-unchanged file");
    let diff = Command::new("git")
        .arg("-C")
        .arg(&repo.0)
        .args(["diff", "--quiet", "HEAD", "--", "registry"])
        .status()
        .expect("runs reproducer diff");
    assert!(diff.success(), "fixture must reproduce the git diff bypass");
    let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
        .expect_err("blob comparison must reject assume-unchanged content");
    assert!(error.to_string().contains("content on disk does not match"));
}

#[test]
fn rejects_skip_worktree_content_that_diff_may_skip() {
    let repo = TestRepo::new();
    run(
        &repo.0,
        &["update-index", "--skip-worktree", "registry/manifest.json"],
    );
    fs::write(
        repo.0.join("registry/manifest.json"),
        b"{\"hidden\":\"skip-worktree\"}\n",
    )
    .expect("edits skip-worktree file");
    let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
        .expect_err("blob comparison must reject skip-worktree content");
    assert!(error.to_string().contains("content on disk does not match"));
}

#[cfg(unix)]
#[test]
fn rejects_symbolic_links_inside_the_registry_dataset() {
    let repo = TestRepo::new();
    std::os::unix::fs::symlink("manifest.json", repo.0.join("registry/alias.json"))
        .expect("creates symlink");
    let error = verify_registry_revision(&repo.0.join("registry"), &repo.revision())
        .expect_err("must reject Registry symlinks");
    assert!(error.to_string().contains("cannot contain symbolic links"));
}

#[test]
fn rejects_a_revision_that_is_not_head() {
    let repo = TestRepo::new();
    let wrong_revision: RevisionId = "0000000000000000000000000000000000000000"
        .parse()
        .expect("valid-shaped revision");
    let error = verify_registry_revision(&repo.0.join("registry"), &wrong_revision)
        .expect_err("must require the declared revision to be checked out");
    assert!(
        error
            .to_string()
            .contains("does not match the repository HEAD")
    );
}
