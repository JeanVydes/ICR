//! Property-level provenance: what supports each reported property.
//!
//! Evidence belongs to the assertion it supports. A property with no evidence
//! of its own is either unknown or structurally declared; it is never given the
//! evidence of another property.

use serde::Serialize;

use crate::{
    knowledge::Knowledge,
    resolution::{CanonicalValue, PropertyProvenance},
};

/// One property and its knowledge.
pub fn property<T>(name: &str, knowledge: Knowledge<T>) -> PropertyProvenance
where
    T: Serialize + Clone,
{
    let knowledge = match knowledge {
        Knowledge::Unknown => Knowledge::Unknown,
        Knowledge::Established(claim) => Knowledge::Established(crate::knowledge::Claim::new(
            to_canonical(claim.value()),
            claim.evidence().clone(),
        )),
        Knowledge::Disputed(dispute) => {
            let alternatives = dispute.entries().iter().map(|alternative| {
                crate::knowledge::Claim::new(
                    to_canonical(alternative.value()),
                    alternative.evidence().clone(),
                )
            });
            Knowledge::disputed(alternatives).unwrap_or(Knowledge::Unknown)
        }
    };
    PropertyProvenance {
        property: name.to_owned(),
        knowledge,
        declared: None,
    }
}

/// A value as canonical JSON.
///
/// A value that cannot be serialized becomes `null` in the provenance listing;
/// it is a presentation detail and never replaces the typed value elsewhere.
pub fn to_canonical<T: Serialize>(value: &T) -> CanonicalValue {
    // A value that cannot be serialized is represented as JSON null in this
    // presentation listing only; the typed value itself is never replaced.
    CanonicalValue::new(
        serde_json::to_value(value)
            .unwrap_or_else(|_| serde_json::Value::String("<unserializable>".to_owned())),
    )
}

/// A structurally declared value: no evidence supports it, because none is
/// needed to state what a record declares.
pub fn declared(name: &str, value: serde_json::Value) -> PropertyProvenance {
    PropertyProvenance {
        property: name.to_owned(),
        knowledge: Knowledge::Unknown,
        declared: Some(value),
    }
}
