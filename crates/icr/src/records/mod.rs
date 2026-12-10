//! Canonical Registry records, each owned by exactly one module.

mod model;
mod offering;
mod provider;
mod surface;

pub use model::ModelRecord;
pub use offering::{Offering, OfferingBinding};
pub use provider::{Documentation, Provider};
pub use surface::{ApiSurface, RouteKnowledge};
