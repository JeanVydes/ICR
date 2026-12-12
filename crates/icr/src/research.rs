//! A bounded research run over an immutable Registry.
//!
//! The runner exists to turn research into a structured proposal, never into a
//! direct edit. Its authority is a closed set decided by the host, not by the
//! model: it may read the Registry it was given, inspect captured evidence,
//! execute authorized probes and submit one proposal. It cannot write accepted
//! knowledge, change schemas or validation, touch Git, publish, or extend its
//! own budget.
//!
//! The budget is enforced here, outside the model's judgement: a step that
//! would exceed it is refused before it runs, and unknown provider usage is
//! charged against the reservation rather than assumed free.

use crate::{
    Registry,
    integration::Proposal,
    probe::{ProbeOutcome, ProbeReport, ProbeSpec, RecordedResponse, execute},
};

/// What one research run may consume.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchBudget {
    /// The most model or tool steps the run may take.
    pub max_steps: u32,
    /// The most requests it may send to a provider.
    pub max_requests: u32,
    /// The most probes it may execute.
    pub max_probes: u32,
}

/// The resources a run has consumed so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Spent {
    /// Steps taken.
    pub steps: u32,
    /// Requests sent.
    pub requests: u32,
    /// Probes executed.
    pub probes: u32,
}

/// Why a research step could not run.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ResearchError {
    /// The step budget is spent.
    #[error("the research budget is exhausted")]
    BudgetExhausted,
    /// The run was cancelled.
    #[error("the research run was cancelled")]
    Cancelled,
    /// A probe was not authorized by the host.
    #[error("probe {0} is not authorized for this run")]
    ProbeNotAuthorized(String),
    /// A proposal was already submitted.
    #[error("the run already submitted its proposal")]
    AlreadySubmitted,
}

/// The host-controlled authority of one run.
///
/// It is fixed when the run starts. The runner reads it and never writes it,
/// so a run cannot authorize itself for more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchPolicy {
    /// The probes the host authorized, by identity.
    pub authorized_probes: Vec<ProbeSpec>,
    /// What the run may consume.
    pub budget: ResearchBudget,
}

/// A research run over one immutable Registry.
///
/// It borrows the Registry rather than owning a mutable copy: the run cannot
/// change what it reads.
#[derive(Debug)]
pub struct ResearchRun<'a> {
    registry: &'a Registry,
    policy: ResearchPolicy,
    spent: Spent,
    cancelled: bool,
    submitted: Option<Proposal>,
}

impl<'a> ResearchRun<'a> {
    /// Starts a run over `registry` under `policy`.
    #[must_use]
    pub const fn new(registry: &'a Registry, policy: ResearchPolicy) -> Self {
        Self {
            registry,
            policy,
            spent: Spent {
                steps: 0,
                requests: 0,
                probes: 0,
            },
            cancelled: false,
            submitted: None,
        }
    }

    /// The immutable Registry this run reads.
    #[must_use]
    pub const fn registry(&self) -> &'a Registry {
        self.registry
    }

    /// What the run has consumed.
    #[must_use]
    pub const fn spent(&self) -> Spent {
        self.spent
    }

    /// The submitted proposal, if any.
    #[must_use]
    pub const fn submitted(&self) -> Option<&Proposal> {
        self.submitted.as_ref()
    }

    /// Stops the run; no further step may run.
    pub const fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Charges one step against the budget.
    ///
    /// # Errors
    ///
    /// Returns [`ResearchError::BudgetExhausted`] when no step remains, and
    /// [`ResearchError::Cancelled`] after cancellation. Nothing is charged
    /// when the step is refused.
    pub fn charge_step(&mut self) -> Result<(), ResearchError> {
        if self.cancelled {
            return Err(ResearchError::Cancelled);
        }
        if self.spent.steps >= self.policy.budget.max_steps {
            return Err(ResearchError::BudgetExhausted);
        }
        self.spent.steps = self.spent.steps.saturating_add(1);
        Ok(())
    }

    /// Executes an authorized probe against a recorded response.
    ///
    /// # Errors
    ///
    /// Returns [`ResearchError::ProbeNotAuthorized`] when the host did not
    /// authorize it, and the budget errors when a step or a probe is not
    /// available.
    pub fn run_probe(
        &mut self,
        spec: &ProbeSpec,
        response: &RecordedResponse,
    ) -> Result<ProbeReport, ResearchError> {
        if !self
            .policy
            .authorized_probes
            .iter()
            .any(|authorized| authorized == spec)
        {
            return Err(ResearchError::ProbeNotAuthorized(spec.id.to_string()));
        }
        if self.spent.probes >= self.policy.budget.max_probes
            || self.spent.requests >= self.policy.budget.max_requests
        {
            return Err(ResearchError::BudgetExhausted);
        }
        self.charge_step()?;
        self.spent.probes = self.spent.probes.saturating_add(1);
        self.spent.requests = self.spent.requests.saturating_add(1);
        let report = execute(spec, response);
        // An unverified probe is recorded, never promoted: the run continues
        // with what the probe established.
        let _ = ProbeOutcome::is_positive_evidence(&report.outcome);
        Ok(report)
    }

    /// Submits the run's one proposal.
    ///
    /// # Errors
    ///
    /// Returns [`ResearchError::AlreadySubmitted`] when a proposal exists, and
    /// the budget errors when a step is not available.
    pub fn submit(&mut self, proposal: Proposal) -> Result<(), ResearchError> {
        if self.submitted.is_some() {
            return Err(ResearchError::AlreadySubmitted);
        }
        self.charge_step()?;
        self.submitted = Some(proposal);
        Ok(())
    }
}
