//! The outcomes of a resolution.
//!
//! A descriptive contract may legitimately contain disputed knowledge: that is
//! uncertainty the Registry records, not a failure. An *executable* projection
//! is different: it cannot proceed while two incompatible values of one
//! property remain applicable, and it says which property, which alternatives,
//! under which scopes, with which evidence, and why.

use norte::InferenceOperation;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    Registry,
    identity::{ContractId, OfferingId, SurfaceId},
    knowledge::{Applicability, Knowledge, earliest_validity_bound},
    records::{GenerationContract, QuirkAssertion},
    resolution::PropertyProvenance,
};

/// The effective contract of one binding.
///
/// It is descriptive: disputed properties appear as `Knowledge::Disputed` and
/// do not prevent the contract from being reported.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResolvedContract {
    /// The offering.
    pub offering: OfferingId,
    /// The surface.
    pub surface: SurfaceId,
    /// The contract that describes it.
    pub contract: ContractId,
    /// The provider's model identifier on that surface.
    pub model_id: norte::ModelId,
    /// The wire family.
    pub wire: norte::WireFamily,
    /// The operation.
    pub operation: InferenceOperation,
    /// Only the selected operation, never a sibling's transport or modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_description: Option<crate::records::OperationDescription>,
    /// The base URL, when known.
    pub base_url: Knowledge<url::Url>,
    /// The route of the operation, when known.
    pub route: Knowledge<String>,
    /// Effective generation knowledge, for a generation operation only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<GenerationContract>,
    /// Every compatible asserted quirk, with its provenance.
    pub quirks: Vec<QuirkAssertion>,
    /// Property-level provenance, in canonical order.
    pub provenance: Vec<PropertyProvenance>,
    /// What could not be resolved and why.
    pub unresolved: Vec<String>,
}

impl ResolvedContract {
    /// First instant at which a participating validity bound could change
    /// this resolution. The participating scopes are the requested
    /// conditions, the applicability of every contract record for this
    /// surface, and every quirk assertion for this surface in those records:
    /// assertions not yet effective can enter the resolution when their
    /// scope opens, and effective ones can leave it when theirs closes.
    /// `None` is unbounded.
    #[must_use]
    pub fn stable_until(
        &self,
        registry: &Registry,
        conditions: &Applicability,
        now: &jiff::Timestamp,
    ) -> Option<jiff::Timestamp> {
        let surface_records = registry
            .contracts()
            .values()
            .filter(|record| record.surface == self.surface);
        earliest_validity_bound(
            std::iter::once(conditions)
                .chain(surface_records.flat_map(|record| {
                    std::iter::once(&record.applicability).chain(
                        record
                            .quirks
                            .assertions
                            .iter()
                            .filter(|assertion| assertion.surface == self.surface)
                            .map(|assertion| &assertion.scope),
                    )
                }))
                .chain(self.quirks.iter().map(|assertion| &assertion.scope)),
            now,
        )
    }

    /// The properties still holding incompatible alternatives.
    #[must_use]
    pub fn disputed_properties(&self) -> Vec<&PropertyProvenance> {
        self.provenance
            .iter()
            .filter(|property| matches!(property.knowledge, Knowledge::Disputed(_)))
            .collect()
    }
}

/// Why resolution could not produce one answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "ambiguity", rename_all = "snake_case")]
pub enum Ambiguity {
    /// The offering binds the surface more than once; no binding was chosen.
    Binding(BindingAmbiguity),
    /// One property has incompatible values that all apply; an executable
    /// projection cannot be built.
    Property(PropertyAmbiguity),
}

/// More than one applicable binding remains possible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BindingAmbiguity {
    /// The offering.
    pub offering: OfferingId,
    /// The surface.
    pub surface: SurfaceId,
    /// The candidate contracts, in identity order.
    pub candidates: Vec<ContractId>,
}

/// One incompatible value of an ambiguous property.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuirkAlternative {
    /// The asserted quirk, as canonical JSON.
    pub value: serde_json::Value,
    /// The scope it was asserted under.
    pub scope: crate::knowledge::Applicability,
    /// The evidence supporting it.
    pub evidence: crate::evidence::EvidenceRefs,
}

/// A property whose applicable values are incompatible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PropertyAmbiguity {
    /// The contract the property belongs to.
    pub contract: ContractId,
    /// The affected property or semantic category, such as `quirks/stream_framing`.
    pub property: String,
    /// The incompatible values, each with its scope and evidence.
    pub alternatives: Vec<QuirkAlternative>,
    /// Why an executable projection cannot proceed.
    pub reason: String,
}

/// The result of a resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ResolutionOutcome {
    /// A descriptive contract with its known and unknown properties.
    Resolved(Box<ResolvedContract>),
    /// No single answer could be produced, with the reason.
    Ambiguous(Ambiguity),
    /// No binding matches the requested scope.
    NotApplicable(NotApplicableReason),
}

/// Why no binding matches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum NotApplicableReason {
    /// The offering does not exist.
    UnknownOffering {
        /// The requested offering.
        offering: OfferingId,
    },
    /// The offering has no binding for the surface.
    NoBinding {
        /// The requested surface.
        surface: SurfaceId,
    },
    /// The bound contract does not exist.
    UnknownContract {
        /// The missing contract.
        contract: ContractId,
    },
    /// The contract does not expose the operation.
    UnsupportedOperation {
        /// The requested operation.
        operation: InferenceOperation,
    },
    /// The contract's applicability excludes the requested conditions or time.
    OutsideApplicability {
        /// The requested surface.
        surface: SurfaceId,
    },
}
