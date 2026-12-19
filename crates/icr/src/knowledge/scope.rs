//! Validity intervals and applicability conditions.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::knowledge::Knowledge;

/// A half-open interval `[start, end)` of instants.
///
/// A missing bound is unbounded on that side. `end` must be after `start` when
/// both are present, so an empty interval cannot be constructed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ValidityInterval {
    /// The first instant the assertion applies, inclusive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<jiff::Timestamp>,
    /// The instant it stops applying, exclusive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<jiff::Timestamp>,
}

impl ValidityInterval {
    /// The unbounded interval.
    #[must_use]
    pub const fn always() -> Self {
        Self {
            start: None,
            end: None,
        }
    }

    /// An interval from optional bounds.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicabilityError::EmptyInterval`] when both bounds exist and
    /// `end` is not after `start`.
    pub fn new(
        start: Option<jiff::Timestamp>,
        end: Option<jiff::Timestamp>,
    ) -> Result<Self, ApplicabilityError> {
        // Written without a let-chain: the declared MSRV (Rust 1.85) does not
        // support them.
        if matches!((&start, &end), (Some(start), Some(end)) if end <= start) {
            return Err(ApplicabilityError::EmptyInterval);
        }
        Ok(Self { start, end })
    }

    /// The first instant, if bounded.
    #[must_use]
    pub const fn start(&self) -> Option<&jiff::Timestamp> {
        self.start.as_ref()
    }

    /// The exclusive end, if bounded.
    #[must_use]
    pub const fn end(&self) -> Option<&jiff::Timestamp> {
        self.end.as_ref()
    }

    /// Whether an instant falls inside the interval.
    #[must_use]
    pub fn contains(&self, instant: &jiff::Timestamp) -> bool {
        self.start.as_ref().is_none_or(|start| start <= instant)
            && self.end.as_ref().is_none_or(|end| instant < end)
    }

    /// Whether the interval holds no instant, which a validated one never does.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!((&self.start, &self.end), (Some(start), Some(end)) if end <= start)
    }
}

impl<'de> Deserialize<'de> for ValidityInterval {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct IntervalDocument {
            start: Option<jiff::Timestamp>,
            end: Option<jiff::Timestamp>,
        }

        let document = IntervalDocument::deserialize(deserializer)?;
        Self::new(document.start, document.end).map_err(serde::de::Error::custom)
    }
}

/// An open, validated identifier used as an applicability condition value,
/// such as a region or access tier.
///
/// It shares the Registry identifier grammar, so it is safe to use in record
/// keys and paths.
pub type ConditionId = crate::identity::ModelKey;

/// The conditions under which an assertion applies.
///
/// `None` means the condition is not restricted by that field. It does not
/// mean the underlying value was verified universally.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Applicability {
    /// The region the assertion was established in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<ConditionId>,
    /// The access tier it applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_tier: Option<ConditionId>,
    /// The deployment it applies to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<ConditionId>,
    /// The execution modes it applies to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub execution: Vec<norte::ExecutionMode>,
    /// When it applies.
    #[serde(default)]
    pub validity: ValidityInterval,
}

impl Default for Applicability {
    fn default() -> Self {
        Self::unrestricted()
    }
}

impl Applicability {
    /// Conditions that restrict nothing.
    #[must_use]
    pub fn unrestricted() -> Self {
        Self {
            region: None,
            access_tier: None,
            deployment: None,
            execution: Vec::new(),
            validity: ValidityInterval::always(),
        }
    }

    /// The interval during which this scope applies.
    #[must_use]
    pub const fn validity(&self) -> &ValidityInterval {
        &self.validity
    }

    /// Whether an instant falls inside the validity interval.
    #[must_use]
    pub fn is_valid_at(&self, instant: &jiff::Timestamp) -> bool {
        self.validity.contains(instant)
    }
    /// Whether this scope is contained by `wider`: every restriction here is
    /// also a restriction there, so an assertion cannot claim more than its
    /// evidence.
    #[must_use]
    pub fn is_within(&self, wider: &Self) -> bool {
        let field_within = |narrow: &Option<ConditionId>, wide: &Option<ConditionId>| match wide {
            None => true,
            Some(_) => narrow == wide,
        };
        field_within(&self.region, &wider.region)
            && field_within(&self.access_tier, &wider.access_tier)
            && field_within(&self.deployment, &wider.deployment)
            && (wider.execution.is_empty()
                || (!self.execution.is_empty()
                    && self
                        .execution
                        .iter()
                        .all(|mode| wider.execution.contains(mode))))
            && wider
                .validity
                .start()
                .is_none_or(|start| self.validity.start().is_some_and(|own| own >= start))
            && wider
                .validity
                .end()
                .is_none_or(|end| self.validity.end().is_some_and(|own| own <= end))
    }
}

/// The earliest validity bound of `scopes` that lies strictly after `now`.
///
/// A resolution outcome is stable until that instant: no scope participating
/// in it opens or closes before then, so re-resolving earlier cannot change
/// the answer.
#[must_use]
pub fn earliest_validity_bound<'a>(
    scopes: impl IntoIterator<Item = &'a Applicability>,
    now: &jiff::Timestamp,
) -> Option<jiff::Timestamp> {
    let mut next: Option<jiff::Timestamp> = None;
    for scope in scopes {
        let validity = scope.validity();
        for bound in [validity.start(), validity.end()].into_iter().flatten() {
            if bound > now && next.is_none_or(|seen| *bound < seen) {
                next = Some(*bound);
            }
        }
    }
    next
}

/// An applicability condition that cannot be represented.
#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum ApplicabilityError {
    /// Both bounds exist and the interval is empty.
    #[error("a validity interval needs its end to be after its start")]
    EmptyInterval,
}

/// Knowledge that is conditioned on an applicability scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScopedKnowledge<T> {
    /// The conditions the knowledge applies under.
    pub scope: Applicability,
    /// What is known under them.
    pub knowledge: Knowledge<T>,
}

impl<'de, T: Deserialize<'de> + Ord> Deserialize<'de> for ScopedKnowledge<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Document<T> {
            scope: Applicability,
            #[serde(bound(deserialize = "T: Deserialize<'de> + Ord"))]
            knowledge: Knowledge<T>,
        }

        let document = Document::deserialize(deserializer)?;
        Ok(Self {
            scope: document.scope,
            knowledge: document.knowledge,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scoped(validity: &str) -> Applicability {
        serde_json::from_str(&format!(r#"{{"validity":{validity}}}"#)).expect("scope")
    }

    #[test]
    fn earliest_future_bound_wins() -> Result<(), Box<dyn std::error::Error>> {
        let now: jiff::Timestamp = "2026-12-17T09:00:00Z".parse()?;
        let unbounded = scoped("{}");
        assert_eq!(earliest_validity_bound([&unbounded], &now), None);
        let past = scoped(r#"{"start":"2020-01-01T00:00:00Z","end":"2021-01-01T00:00:00Z"}"#);
        let later = scoped(r#"{"start":"2020-01-01T00:00:00Z","end":"2030-01-01T00:00:00Z"}"#);
        let sooner = scoped(r#"{"start":"2027-01-01T00:00:00Z"}"#);
        assert_eq!(
            earliest_validity_bound([&unbounded, &past, &later, &sooner], &now),
            Some("2027-01-01T00:00:00Z".parse()?)
        );
        Ok(())
    }
}
