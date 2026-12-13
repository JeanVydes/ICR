//! Comparing applicability conditions and validity intervals.

use crate::{
    canonical::CanonicalError,
    knowledge::{Applicability, ValidityInterval},
};

use super::{
    ChangeAddress, SemanticChange,
    sink::{ChangeSink, render},
};

/// Compares two applicability scopes.
///
/// The conditions and the validity interval are separate semantic fields, so a
/// changed interval is reported as a validity change even when the conditions
/// changed too.
pub(super) fn compare(
    address: &ChangeAddress,
    before: &Applicability,
    after: &Applicability,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let conditions_changed = before.region != after.region
        || before.access_tier != after.access_tier
        || before.deployment != after.deployment
        || as_set(&before.execution) != as_set(&after.execution);
    if conditions_changed {
        sink.push(SemanticChange::ApplicabilityChanged {
            target: address.clone(),
            before: render(&Conditions::of(before))?,
            after: render(&Conditions::of(after))?,
        });
    }
    compare_validity(address, &before.validity, &after.validity, sink)
}

/// Compares two validity intervals.
pub(super) fn compare_validity(
    address: &ChangeAddress,
    before: &ValidityInterval,
    after: &ValidityInterval,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    if before != after {
        sink.push(SemanticChange::ValidityChanged {
            target: address.with_segments(&["validity"]),
            before: render(before)?,
            after: render(after)?,
        });
    }
    Ok(())
}

/// The unordered form of an execution-mode list.
fn as_set(
    modes: &[norte_types::ExecutionMode],
) -> std::collections::BTreeSet<&norte_types::ExecutionMode> {
    modes.iter().collect()
}

/// The condition fields of an applicability, without its validity.
#[derive(serde::Serialize)]
struct Conditions<'a> {
    region: &'a Option<crate::knowledge::ConditionId>,
    access_tier: &'a Option<crate::knowledge::ConditionId>,
    deployment: &'a Option<crate::knowledge::ConditionId>,
    execution: std::collections::BTreeSet<&'a norte_types::ExecutionMode>,
}

impl<'a> Conditions<'a> {
    /// The conditions of `scope`.
    fn of(scope: &'a Applicability) -> Self {
        Self {
            region: &scope.region,
            access_tier: &scope.access_tier,
            deployment: &scope.deployment,
            execution: as_set(&scope.execution),
        }
    }
}
