//! The bounded research runner: what it may do, and what it may not.
//!
//! The runner's authority is the host's, not the model's. These cases pin the
//! bounds: an unauthorized probe is refused, the budget stops work before it
//! exceeds it, cancellation takes effect, and one run submits one proposal.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "integration test helpers may fail fast on invalid fixtures"
)]

mod common;

use std::collections::BTreeMap;

use common::{dataset_dir, valid_dataset};
use icr::{
    Registry,
    probe::{Expectation, ProbeClass, ProbeSpec, RecordedResponse},
    research::{ResearchBudget, ResearchError, ResearchPolicy, ResearchRun},
};

/// The fixture Registry.
fn registry() -> Registry {
    let dir = dataset_dir("research");
    valid_dataset(&dir);
    Registry::load(&dir).expect("loads")
}

/// An authorized probe.
fn probe() -> ProbeSpec {
    ProbeSpec {
        id: "generation/stream".parse().expect("valid"),
        version: "1".to_owned(),
        class: ProbeClass::RawProtocol,
        operation: norte_types::InferenceOperation::Generation,
        surface: "example-cloud/chat".to_owned(),
        request: serde_json::json!({}),
        expectations: BTreeMap::from([("status".to_owned(), Expectation::Status { code: 200 })]),
        max_requests: 1,
        max_response_bytes: 1024,
        timeout_ms: 1000,
    }
}

/// A recorded successful response.
fn response() -> RecordedResponse {
    RecordedResponse {
        status: 200,
        body: serde_json::json!({}),
        framing: None,
    }
}

/// A policy with `budget` and the probe authorized.
fn policy(budget: ResearchBudget) -> ResearchPolicy {
    ResearchPolicy {
        authorized_probes: vec![probe()],
        budget,
    }
}

#[test]
fn an_unauthorized_probe_is_refused() {
    let registry = registry();
    let mut run = ResearchRun::new(
        &registry,
        ResearchPolicy {
            authorized_probes: Vec::new(),
            budget: ResearchBudget {
                max_steps: 3,
                max_requests: 3,
                max_probes: 3,
            },
        },
    );
    assert_eq!(
        run.run_probe(&probe(), &response()),
        Err(ResearchError::ProbeNotAuthorized(
            "generation/stream".to_owned()
        ))
    );
    // Nothing was charged for a refused probe.
    assert_eq!(run.spent().probes, 0);
    assert_eq!(run.spent().steps, 0);
}

#[test]
fn the_budget_stops_work_before_it_exceeds_it() {
    let registry = registry();
    let mut run = ResearchRun::new(
        &registry,
        policy(ResearchBudget {
            max_steps: 2,
            max_requests: 2,
            max_probes: 2,
        }),
    );
    run.run_probe(&probe(), &response()).expect("first");
    run.run_probe(&probe(), &response()).expect("second");
    assert_eq!(
        run.run_probe(&probe(), &response()),
        Err(ResearchError::BudgetExhausted)
    );
    assert_eq!(run.spent().probes, 2);
}

#[test]
fn cancellation_takes_effect_immediately() {
    let registry = registry();
    let mut run = ResearchRun::new(
        &registry,
        policy(ResearchBudget {
            max_steps: 5,
            max_requests: 5,
            max_probes: 5,
        }),
    );
    run.cancel();
    assert_eq!(run.charge_step(), Err(ResearchError::Cancelled));
    assert_eq!(
        run.run_probe(&probe(), &response()),
        Err(ResearchError::Cancelled)
    );
}

#[test]
fn one_run_submits_one_proposal() {
    let registry = registry();
    let mut run = ResearchRun::new(
        &registry,
        policy(ResearchBudget {
            max_steps: 5,
            max_requests: 5,
            max_probes: 5,
        }),
    );
    let proposal = icr::integration::Proposal {
        schema_version: icr::integration::PROPOSAL_SCHEMA_VERSION.to_owned(),
        id: "example/research-1".parse().expect("valid"),
        base: "a".repeat(40).parse().expect("valid"),
        origin: icr::integration::ProposalOrigin::Research {
            agent: "research".to_owned(),
            run: "run-1".to_owned(),
        },
        created_at: "2026-06-01T00:00:00Z".parse().expect("valid"),
        changes: Vec::new(),
    };
    run.submit(proposal.clone()).expect("submits");
    assert_eq!(run.submit(proposal), Err(ResearchError::AlreadySubmitted));
}

#[test]
fn the_runner_reads_but_never_owns_the_registry() {
    let registry = registry();
    let run = ResearchRun::new(
        &registry,
        policy(ResearchBudget {
            max_steps: 1,
            max_requests: 1,
            max_probes: 1,
        }),
    );
    // It borrows: the same Registry is unchanged and still readable.
    assert_eq!(run.registry().providers().len(), registry.providers().len());
}
