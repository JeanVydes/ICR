//! Evidence: sources, captured revisions and the references claims cite.

mod reference;
mod source;

pub use reference::{EvidenceError, EvidenceRef, EvidenceRefs, SourceLocator};
pub use source::{
    AssertionOutcome, AssertionRecord, EvidenceIndex, ObservationRecord, PublisherIdentity, Source,
    SourceLocation, SourceRevision, VerificationScope,
};
