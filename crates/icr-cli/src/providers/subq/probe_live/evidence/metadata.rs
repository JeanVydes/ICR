use sha2::{Digest as _, Sha256};

use super::super::LiveProbeReport;

pub(super) fn metadata_assertions(report: &LiveProbeReport) -> Vec<icr::evidence::AssertionRecord> {
    use icr::evidence::{AssertionOutcome, AssertionRecord};

    let content_type = report
        .response
        .get("content_type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("missing");
    vec![
        AssertionRecord {
            id: format!("http_status_{}", report.status),
            outcome: AssertionOutcome::Passed,
        },
        AssertionRecord {
            id: format!("classification_{}", assertion_slug(&report.classification)),
            outcome: AssertionOutcome::Passed,
        },
        AssertionRecord {
            id: format!("response_content_type_{}", assertion_slug(content_type)),
            outcome: AssertionOutcome::Passed,
        },
        AssertionRecord {
            id: format!("report_metadata_sha256_{}", report_metadata_digest(report)),
            outcome: AssertionOutcome::Passed,
        },
    ]
}

fn report_metadata_digest(report: &LiveProbeReport) -> String {
    let metadata = serde_json::json!({
        "probe_id":report.probe_id,
        "expected_assertions":report.expected_assertions,
        "endpoint":report.endpoint,
        "model_id":report.model_id,
        "wire":report.wire,
        "status":report.status,
        "classification":report.classification,
        "response_sha256":report.response_sha256,
        "request_sha256":report.request_sha256,
        "request":report.request,
        "response":report.response,
        "scope":report.scope,
        "observed_at":report.observed_at,
        "checks":report.checks,
        "request_id":report.request_id,
        "resource_cleanup":report.resource_cleanup
    });
    let encoded = serde_json::to_vec(&metadata).unwrap_or_default();
    format!("{:x}", Sha256::digest(encoded))
}

fn assertion_slug(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}
