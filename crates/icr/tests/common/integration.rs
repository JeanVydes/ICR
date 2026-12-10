//! Helpers that integrate fixture proposals.

#![allow(
    clippy::expect_used,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

/// The revision the fixture proposals declare as their base.
pub fn fixture_revision() -> icr::identity::RevisionId {
    "a".repeat(40).parse().expect("valid")
}

/// Integrates a proposal against the current fixture revision, with no prior
/// admissions.
#[allow(dead_code, reason = "shared helper used by some test binaries only")]
pub fn integrate_now(
    base: &icr::Registry,
    proposal: &icr::integration::Proposal,
) -> Result<icr::integration::IntegratedProposal, icr::integration::IntegrationError> {
    let mut semantics = icr::integration::Semantics::new();
    semantics.record_revision(fixture_revision());
    icr::integration::integrate(base, proposal, &fixture_revision(), &semantics)
}

/// Integrates a proposal that was already admitted under its identity.
#[allow(dead_code, reason = "shared helper used by some test binaries only")]
pub fn integrate_replay(
    base: &icr::Registry,
    proposal: &icr::integration::Proposal,
) -> Result<icr::integration::IntegratedProposal, icr::integration::IntegrationError> {
    let mut semantics = icr::integration::Semantics::new();
    semantics.record_revision(fixture_revision());
    semantics.admit(proposal)?;
    icr::integration::integrate(base, proposal, &fixture_revision(), &semantics)
}
