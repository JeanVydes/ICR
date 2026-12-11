//! Inference Contract Registry knowledge core.
//!
//! This crate is the knowledge and integration core: it owns the Registry's
//! typed records, evidence relationships, validation, resolution and
//! publication semantics. It performs no network access, paid inference,
//! scheduling or credential handling.
//!
//! Shared inference vocabulary is reused from Norte rather than redefined:
//! provider names, model ids, wire families and protocol endpoints come from
//! `norte-core` and `norte-types`.

#![forbid(unsafe_code)]

pub mod canonical;
pub mod contribution;
pub mod evidence;
pub mod identity;
pub mod integration;
pub mod knowledge;
pub mod ledger;
pub mod maintenance;
pub mod probe;
pub mod publication;
pub mod records;
pub mod registry;
pub mod research;
pub mod resolution;
pub mod review;
pub mod schema;

pub use registry::{Registry, RegistryError, ValidationSummary};
pub use resolution::{ResolutionOutcome, ResolutionRequest, ResolvedContract, resolve};
