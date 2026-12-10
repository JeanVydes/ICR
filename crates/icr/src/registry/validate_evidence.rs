//! Checking evidence references against the evidence a dataset contains.

use crate::{evidence::EvidenceIndex, knowledge::Knowledge, registry::RegistryError};

/// Checks that every source revision names an existing source, and every
/// recorded assertion is a non-empty name.
pub(super) fn check_evidence_index(evidence: &EvidenceIndex) -> Result<(), RegistryError> {
    for revision in evidence.revisions.values() {
        if !evidence.sources.contains_key(&revision.source) {
            return Err(RegistryError::MissingSource {
                revision: revision.id.clone(),
                source_id: revision.source.to_string(),
            });
        }
    }
    for observation in evidence.observations.values() {
        for assertion in &observation.assertions {
            if assertion.id.trim().is_empty() {
                return Err(RegistryError::EmptyAssertion {
                    observation: observation.id.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Checks the evidence of every established or disputed alternative.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] for the first reference that
/// does not exist.
pub fn check_knowledge_evidence<T>(
    knowledge: &Knowledge<T>,
    index: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    match knowledge {
        Knowledge::Unknown => Ok(()),
        Knowledge::Established(claim) => check_evidence(claim.evidence(), index, context),
        Knowledge::Disputed(dispute) => dispute
            .entries()
            .iter()
            .try_for_each(|alternative| check_evidence(alternative.evidence(), index, context)),
    }
}

/// Checks one evidence reference against the evidence the dataset contains.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] when the referenced source
/// revision or observation, or the named assertion inside an observation, does
/// not exist.
pub fn check_evidence_ref(
    reference: &crate::evidence::EvidenceRef,
    evidence: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    match reference {
        crate::evidence::EvidenceRef::Source { revision, .. } => {
            if evidence.revisions.contains_key(revision) {
                Ok(())
            } else {
                Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("source revision {revision}"),
                })
            }
        }
        crate::evidence::EvidenceRef::Observation {
            observation,
            assertion,
        } => {
            let Some(record) = evidence.observations.get(observation) else {
                return Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("observation {observation}"),
                });
            };
            if record
                .assertions
                .iter()
                .any(|recorded| &recorded.id == assertion)
            {
                Ok(())
            } else {
                Err(RegistryError::MissingEvidence {
                    from: context.to_owned(),
                    to: format!("assertion {assertion} of observation {observation}"),
                })
            }
        }
    }
}

/// Checks every evidence reference of a claim's evidence.
///
/// # Errors
///
/// Returns [`RegistryError::MissingEvidence`] for the first reference that
/// does not exist.
pub fn check_evidence(
    evidence: &crate::evidence::EvidenceRefs,
    index: &EvidenceIndex,
    context: &str,
) -> Result<(), RegistryError> {
    evidence
        .iter()
        .try_for_each(|reference| check_evidence_ref(reference, index, context))
}
