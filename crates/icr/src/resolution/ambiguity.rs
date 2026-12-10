//! Reporting why no single answer could be produced.
//!
//! An ambiguity names what is affected, the applicable alternatives, their
//! scopes and evidence, and why an executable projection cannot proceed. It is
//! not a validation failure: the Registry keeps disputed knowledge, and the
//! projection is what refuses to choose.

use crate::{
    identity::ContractId,
    records::QuirkAssertion,
    resolution::{PropertyAmbiguity, QuirkAlternative},
};

/// The ambiguity of one quirk property, with every applicable alternative.
pub fn property_ambiguity(
    contract: &ContractId,
    quirks: &[QuirkAssertion],
    conflict: &crate::records::QuirkConflict,
) -> PropertyAmbiguity {
    let mut alternatives: Vec<QuirkAlternative> = quirks
        .iter()
        .map(|assertion| QuirkAlternative {
            value: serde_json::to_value(assertion.deviation.value())
                .unwrap_or(serde_json::Value::Null),
            scope: assertion.scope.clone(),
            evidence: assertion.deviation.evidence().clone(),
        })
        .collect();
    alternatives.sort_by(|left, right| left.value.to_string().cmp(&right.value.to_string()));
    alternatives.dedup();
    PropertyAmbiguity {
        contract: contract.clone(),
        property: property_name(quirks),
        alternatives,
        reason: format!("an executable projection cannot combine incompatible quirks: {conflict}"),
    }
}

/// The quirk category shared by the conflicting assertions, as a property name.
pub fn property_name(quirks: &[QuirkAssertion]) -> String {
    let categories: Vec<String> = quirks
        .iter()
        .map(|assertion| {
            let value = serde_json::to_value(assertion.deviation.value())
                .unwrap_or(serde_json::Value::Null);
            match &value {
                serde_json::Value::Object(fields) => fields
                    .keys()
                    .next()
                    .cloned()
                    .unwrap_or_else(|| "quirk".to_owned()),
                serde_json::Value::String(name) => name.clone(),
                _ => "quirk".to_owned(),
            }
        })
        .collect();
    let mut counts: std::collections::BTreeMap<&String, usize> = std::collections::BTreeMap::new();
    for category in &categories {
        let count = counts.entry(category).or_insert(0_usize);
        *count = count.saturating_add(1);
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map_or_else(|| "quirks".to_owned(), |(name, _)| format!("quirks/{name}"))
}
