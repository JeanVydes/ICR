//! The semantic change vocabulary.

use serde::{Deserialize, Serialize};

use super::ChangeAddress;

/// One semantic change between two revisions.
///
/// Every variant names a typed address, so a change is never identified by a
/// fragment of serialized text. Knowledge variants are emitted at a knowledge
/// property; evidence variants at the evidence of one claim or alternative.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum SemanticChange {
    /// An entity appeared: a provider, model, offering, surface, contract,
    /// source, source revision or observation.
    EntityAdded {
        /// Its address.
        target: ChangeAddress,
    },
    /// An entity disappeared.
    EntityRemoved {
        /// Its address.
        target: ChangeAddress,
    },
    /// A typed field changed, appeared or disappeared.
    ValueChanged {
        /// Its address.
        target: ChangeAddress,
        /// The previous value, canonicalized; absent when the field was absent.
        before: Option<String>,
        /// The new value, canonicalized; absent when the field is now absent.
        after: Option<String>,
    },
    /// Knowledge went from unknown to established.
    UnknownToEstablished {
        /// Its address.
        target: ChangeAddress,
        /// The established value, canonicalized.
        value: String,
    },
    /// Knowledge went from established to unknown.
    EstablishedToUnknown {
        /// Its address.
        target: ChangeAddress,
        /// The value that is no longer established, canonicalized.
        value: String,
    },
    /// An established claim became a dispute.
    EstablishedToDisputed {
        /// Its address.
        target: ChangeAddress,
        /// The disputed values, canonicalized.
        alternatives: Vec<String>,
    },
    /// A dispute was resolved into one established value.
    DisputeResolved {
        /// Its address.
        target: ChangeAddress,
        /// The resolved value, canonicalized.
        value: String,
    },
    /// A new alternative entered a dispute.
    DisputeAlternativeAdded {
        /// The dispute's address.
        target: ChangeAddress,
        /// The alternative value, canonicalized.
        alternative: String,
    },
    /// An alternative left a dispute.
    DisputeAlternativeRemoved {
        /// The dispute's address.
        target: ChangeAddress,
        /// The alternative value, canonicalized.
        alternative: String,
    },
    /// An established claim's value changed.
    ClaimValueChanged {
        /// Its address.
        target: ChangeAddress,
        /// The previous value, canonicalized.
        before: String,
        /// The new value, canonicalized.
        after: String,
    },
    /// An evidence reference was added to a claim or alternative.
    EvidenceAdded {
        /// The claim's or alternative's evidence address.
        target: ChangeAddress,
        /// The reference, canonicalized.
        evidence: String,
    },
    /// An evidence reference was removed from a claim or alternative.
    EvidenceRemoved {
        /// The claim's or alternative's evidence address.
        target: ChangeAddress,
        /// The reference, canonicalized.
        evidence: String,
    },
    /// The applicability conditions changed.
    ApplicabilityChanged {
        /// Its address.
        target: ChangeAddress,
        /// The previous conditions, canonicalized.
        before: String,
        /// The new conditions, canonicalized.
        after: String,
    },
    /// The validity interval changed.
    ValidityChanged {
        /// Its address.
        target: ChangeAddress,
        /// The previous interval, canonicalized.
        before: String,
        /// The new interval, canonicalized.
        after: String,
    },
    /// The commercial lifecycle changed.
    LifecycleChanged {
        /// Its address.
        target: ChangeAddress,
        /// The previous lifecycle, canonicalized.
        before: String,
        /// The new lifecycle, canonicalized.
        after: String,
    },
    /// An operation became supported or unsupported by a contract or wire.
    OperationSupportChanged {
        /// The address of the operation collection.
        target: ChangeAddress,
        /// The operation.
        operation: String,
        /// Whether it is supported afterwards.
        supported: bool,
    },
    /// The transport, execution modes or schemas of a wire operation changed.
    WireSupportChanged {
        /// Its address.
        target: ChangeAddress,
        /// The previous entry, canonicalized; absent when it was absent.
        before: Option<String>,
        /// The new entry, canonicalized; absent when it is absent.
        after: Option<String>,
    },
    /// An observation assertion appeared, disappeared or changed outcome.
    ObservationAssertionChanged {
        /// The assertion's address.
        target: ChangeAddress,
        /// The assertion identifier.
        assertion: String,
        /// The previous outcome, canonicalized; absent when it was absent.
        before: Option<String>,
        /// The new outcome, canonicalized; absent when it is absent.
        after: Option<String>,
    },
}

impl SemanticChange {
    /// The address this change concerns.
    #[must_use]
    pub const fn target(&self) -> &ChangeAddress {
        match self {
            Self::EntityAdded { target }
            | Self::EntityRemoved { target }
            | Self::ValueChanged { target, .. }
            | Self::UnknownToEstablished { target, .. }
            | Self::EstablishedToUnknown { target, .. }
            | Self::EstablishedToDisputed { target, .. }
            | Self::DisputeResolved { target, .. }
            | Self::DisputeAlternativeAdded { target, .. }
            | Self::DisputeAlternativeRemoved { target, .. }
            | Self::ClaimValueChanged { target, .. }
            | Self::EvidenceAdded { target, .. }
            | Self::EvidenceRemoved { target, .. }
            | Self::ApplicabilityChanged { target, .. }
            | Self::ValidityChanged { target, .. }
            | Self::LifecycleChanged { target, .. }
            | Self::OperationSupportChanged { target, .. }
            | Self::WireSupportChanged { target, .. }
            | Self::ObservationAssertionChanged { target, .. } => target,
        }
    }
}
