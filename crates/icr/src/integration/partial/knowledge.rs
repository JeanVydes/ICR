//! Semantic updates for claims in previously researched records.

use crate::{
    canonical::canonical_digest,
    evidence::EvidenceRefs,
    integration::{EntityRef, ExpectedState, Mutation, ProposalPayload, ProposedChange},
};
use serde_json::Value;

use super::{conflict, target};

#[cfg(test)]
#[path = "knowledge_tests.rs"]
mod tests;

pub(super) fn merge_knowledge(
    existing: &Value,
    incoming: &Value,
    entity: &EntityRef,
    path: &[String],
    changes: &mut Vec<ProposedChange>,
) -> Result<(), String> {
    if incoming.get("state").and_then(Value::as_str) == Some("unknown") {
        return Ok(());
    }
    let value = incoming
        .get("value")
        .cloned()
        .ok_or_else(|| "incoming claim has no value".to_owned())?;
    let evidence: EvidenceRefs = serde_json::from_value(
        incoming
            .get("evidence")
            .cloned()
            .ok_or_else(|| "incoming claim has no evidence".to_owned())?,
    )
    .map_err(|error| format!("invalid knowledge evidence: {error}"))?;
    let operation = match existing.get("state").and_then(Value::as_str) {
        Some("unknown") => Mutation::Establish {
            payload: ProposalPayload::new(value).map_err(|error| error.to_string())?,
            evidence,
        },
        Some("established") => {
            let previous = existing
                .get("value")
                .ok_or_else(|| "established record has no value".to_owned())?;
            let payload = ProposalPayload::new(value).map_err(|error| error.to_string())?;
            if previous == payload.as_value() {
                Mutation::Establish { payload, evidence }
            } else {
                Mutation::Dispute { payload, evidence }
            }
        }
        Some("disputed") => {
            let canonical = crate::integration::knowledge_document::canonical_text(&value);
            let matches_alternative = existing
                .get("alternatives")
                .and_then(Value::as_array)
                .is_some_and(|items| {
                    items.iter().any(|item| {
                        item.get("value")
                            .map(crate::integration::knowledge_document::canonical_text)
                            .as_deref()
                            == Some(canonical.as_str())
                    })
                });
            if matches_alternative {
                Mutation::AttachEvidence {
                    evidence,
                    alternative: Some(canonical),
                }
            } else {
                Mutation::Dispute {
                    payload: ProposalPayload::new(value).map_err(|error| error.to_string())?,
                    evidence,
                }
            }
        }
        _ => return conflict(entity, path),
    };
    changes.push(ProposedChange {
        target: target(entity.clone(), path),
        expected: ExpectedState::Present {
            digest: canonical_digest(existing).map_err(|error| error.to_string())?,
        },
        mutation: operation,
    });
    Ok(())
}
