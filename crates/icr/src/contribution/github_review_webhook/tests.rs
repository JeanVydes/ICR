#![allow(
    clippy::assert_is_empty,
    reason = "the assertion documents the expected empty approval set directly"
)]

use super::*;

fn signature(body: &[u8], secret: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("secret");
    mac.update(body);
    let bytes = mac.finalize().into_bytes();
    let mut hex = String::with_capacity(64);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(hex, "{byte:02x}").expect("write hex");
    }
    format!("sha256={hex}")
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "the test exercises the full authenticated review admission boundary"
)]
fn review_delivery_requires_allowlisted_reviewer_and_published_candidate_commit() {
    let path =
        std::env::temp_dir().join(format!("icr-review-webhook-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let store = SqliteTaskStore::open(&path).expect("open store");
    let base: crate::identity::RevisionId = "a".repeat(40).parse().expect("base");
    let digest = "2".repeat(64);
    store
        .admit_proposal("sample/proposal", &"1".repeat(64), &base, &digest)
        .expect("admit candidate");
    let branch = format!("icr/candidate-{digest}");
    store
        .admit_candidate_ref(
            "example/registry",
            &branch,
            &"b".repeat(40),
            &"a".repeat(40),
            &base,
            &digest,
        )
        .expect("bind published commit");
    let payload = serde_json::json!({
        "action": "submitted",
        "number": 7,
        "repository": {"full_name": "example/registry"},
        "pull_request": {
            "head": {"sha": "b".repeat(40)},
            "base": {"sha": "a".repeat(40)},
            "body": format!("ICR candidate identity: {base}@{digest}"),
            "user": {"login": "contributor"}
        },
        "review": {
            "id": 1001,
            "commit_id": "b".repeat(40),
            "state": "approved",
            "submitted_at": "2026-12-11T12:00:00Z",
            "user": {"login": "trusted-reviewer"}
        }
    });
    let body = serde_json::to_vec(&payload).expect("payload");
    let secret = b"webhook-secret";
    let (event, admission) = ingest_pull_request_review(
        &store,
        &body,
        "pull_request_review",
        &signature(&body, secret),
        "delivery-review-1",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("authenticated review");
    assert_eq!(event.candidate.base, base);
    assert_eq!(event.state, "approved");
    assert_eq!(admission, DeliveryAdmission::Admitted);
    assert_eq!(
        store
            .approved_github_reviewers(
                "example/registry",
                7,
                &"b".repeat(40),
                &"a".repeat(40),
                &base,
                &digest,
            )
            .expect("approved reviewers"),
        vec!["trusted-reviewer".to_owned()]
    );
    let revoked = serde_json::json!({
        "action": "edited",
        "number": 7,
        "repository": {"full_name": "example/registry"},
        "pull_request": {
            "head": {"sha": "b".repeat(40)},
            "base": {"sha": "a".repeat(40)},
            "body": format!("ICR candidate identity: {base}@{digest}"),
            "user": {"login": "contributor"}
        },
        "review": {
            "id": 1001,
            "commit_id": "b".repeat(40),
            "state": "changes_requested",
            "submitted_at": "2026-12-11T12:01:00Z",
            "user": {"login": "trusted-reviewer"}
        }
    });
    let revoked_body = serde_json::to_vec(&revoked).expect("revoked payload");
    ingest_pull_request_review(
        &store,
        &revoked_body,
        "pull_request_review",
        &signature(&revoked_body, secret),
        "delivery-review-2",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("review revocation");
    assert!(
        store
            .approved_github_reviewers(
                "example/registry",
                7,
                &"b".repeat(40),
                &"a".repeat(40),
                &base,
                &digest,
            )
            .expect("revoked reviewers")
            .is_empty()
    );
    let mut same_time_approval = revoked.clone();
    same_time_approval["review"]["state"] = serde_json::Value::String("approved".to_owned());
    let same_time_body = serde_json::to_vec(&same_time_approval).expect("same-time approval");
    ingest_pull_request_review(
        &store,
        &same_time_body,
        "pull_request_review",
        &signature(&same_time_body, secret),
        "delivery-review-same-time-approval",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("same-time update");
    assert!(
        store
            .approved_github_reviewers(
                "example/registry",
                7,
                &"b".repeat(40),
                &"a".repeat(40),
                &base,
                &digest,
            )
            .expect("same-time approval remains revoked")
            .is_empty()
    );
    let mut equal_time_distinct_approval = same_time_approval.clone();
    equal_time_distinct_approval["action"] = serde_json::Value::String("submitted".to_owned());
    equal_time_distinct_approval["review"]["id"] = serde_json::json!(1003);
    let equal_time_distinct_body =
        serde_json::to_vec(&equal_time_distinct_approval).expect("equal-time distinct approval");
    ingest_pull_request_review(
        &store,
        &equal_time_distinct_body,
        "pull_request_review",
        &signature(&equal_time_distinct_body, secret),
        "delivery-review-equal-time-distinct-approval",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("equal-time distinct review");
    assert!(
        store
            .approved_github_reviewers(
                "example/registry",
                7,
                &"b".repeat(40),
                &"a".repeat(40),
                &base,
                &digest,
            )
            .expect("equal-time distinct approval remains ambiguous")
            .is_empty()
    );

    let mut dismissed = revoked.clone();
    dismissed["action"] = serde_json::Value::String("dismissed".to_owned());
    dismissed["review"]["id"] = serde_json::json!(1002);
    dismissed["review"]["state"] = serde_json::Value::String("dismissed".to_owned());
    dismissed["review"]["submitted_at"] =
        serde_json::Value::String("2026-12-11T12:02:00Z".to_owned());
    let dismissed_body = serde_json::to_vec(&dismissed).expect("dismissed payload");
    ingest_pull_request_review(
        &store,
        &dismissed_body,
        "pull_request_review",
        &signature(&dismissed_body, secret),
        "delivery-review-dismissed",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("dismissal");
    let mut same_time_dismissed_approval = dismissed;
    same_time_dismissed_approval["action"] = serde_json::Value::String("edited".to_owned());
    same_time_dismissed_approval["review"]["state"] =
        serde_json::Value::String("approved".to_owned());
    let same_time_dismissed_body =
        serde_json::to_vec(&same_time_dismissed_approval).expect("same-time dismissed approval");
    ingest_pull_request_review(
        &store,
        &same_time_dismissed_body,
        "pull_request_review",
        &signature(&same_time_dismissed_body, secret),
        "delivery-review-same-time-dismissed-approval",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("same-time dismissed review update");
    assert!(
        store
            .approved_github_reviewers(
                "example/registry",
                7,
                &"b".repeat(40),
                &"a".repeat(40),
                &base,
                &digest,
            )
            .expect("dismissed approval remains revoked")
            .is_empty()
    );
    assert!(
        store
            .approved_github_reviewers(
                "example/registry",
                7,
                &"b".repeat(40),
                &"a".repeat(40),
                &base,
                &"3".repeat(64),
            )
            .expect("wrong candidate")
            .is_empty()
    );
    let (_, repeated) = ingest_pull_request_review(
        &store,
        &body,
        "pull_request_review",
        &signature(&body, secret),
        "delivery-review-1",
        secret,
        &["example/registry".to_owned()],
        &["trusted-reviewer".to_owned()],
    )
    .expect("duplicate delivery");
    assert_eq!(repeated, DeliveryAdmission::Duplicate);
    let _ = std::fs::remove_file(path);
}
