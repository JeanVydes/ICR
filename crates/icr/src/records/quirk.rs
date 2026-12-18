//! Distinguishing invalidity from uncertainty in quirk knowledge.
//!
//! A quirk assertion carries an applicability scope, so two assertions of one
//! quirk category are only incompatible when their scopes can apply at the same
//! time. The Registry therefore:
//!
//! - rejects a *structurally* inconsistent declaration, where two assertions of
//!   one category with different payloads have exactly the same scope (neither
//!   is more specific than the other, so no evidence could ever select one);
//! - keeps *epistemic* uncertainty, where the conflicting assertions have
//!   overlapping but different scopes, as disputed knowledge: a validated
//!   Registry records contradictions instead of erasing them;
//! - refuses to combine quirks for an *executable projection* when the
//!   requested conditions still leave two incompatible payloads applicable.
//!
//! This is why the resolver's `Ambiguous` outcome is reachable: validation
//! accepts overlapping conflicts, and resolution reports them rather than
//! silently choosing a quirk.

use std::collections::{BTreeMap, BTreeSet};

use norte_types::Quirk;

use crate::{
    knowledge::Applicability,
    records::{QuirkAssertion, QuirkConflict, QuirkKnowledge},
};

/// Semantic category of a protocol deviation, independent of its payload.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize,
)]
#[non_exhaustive]
#[serde(rename_all = "snake_case")]
pub enum QuirkCategory {
    /// Stream usage reporting.
    NoStreamUsage,
    /// Prompt cache key support.
    NoPromptCacheKey,
    /// Prompt cache breakpoint support.
    NoPromptCacheBreakpoints,
    /// Developer-role support.
    NoDeveloperRole,
    /// Assistant content requirement.
    AssistantContentRequired,
    /// Tool result name requirement.
    ToolResultNameRequired,
    /// Maximum-token request field.
    MaxTokensField,
    /// Thinking-control encoding.
    ThinkingControl,
    /// Reasoning-effort mapping.
    ReasoningEffortMap,
    /// Reasoning representation.
    ReasoningFormat,
    /// Reasoning replay behavior.
    ReasoningReplay,
    /// Tool-call index behavior.
    ToolCallIndexOptional,
    /// Tool-call argument encoding.
    ToolCallArgumentsFormat,
    /// Tool-call continuity field.
    ToolCallContinuityField,
    /// Stream framing.
    StreamFraming,
    /// Stream termination.
    StreamTermination,
    /// Stream usage mode.
    StreamUsageMode,
    /// Usage field aliases.
    UsageFieldAliases,
    /// Media reference behavior.
    MediaByReference,
    /// System prompt message placement.
    SystemPromptInMessages,
    /// Seed support.
    NoSeed,
    /// Stop-sequence support.
    NoStopSequences,
    /// Moderation category verdicts.
    ModerationCategoryVerdictsOnly,
    /// Ranking result envelope.
    RankingResultsEnvelope,
    /// Ranking metered metadata.
    RankingMeteredMetadata,
    /// Host-defined behavior.
    Host,
}

/// How two quirk assertions of one category relate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuirkRelation {
    /// Different categories, or the same payload: nothing to decide.
    Compatible,
    /// Same category, different payloads, identical scopes: structurally
    /// inconsistent, and rejected by validation.
    IdenticalScope {
        /// One payload.
        first: Box<Quirk>,
        /// The other.
        second: Box<Quirk>,
    },
    /// Same category, different payloads, scopes that can apply together but
    /// differ: legitimate uncertainty, preserved as a dispute.
    Overlapping {
        /// One payload.
        first: Box<Quirk>,
        /// The other.
        second: Box<Quirk>,
    },
}

/// The relation between two assertions.
#[must_use]
pub fn relate(left: &QuirkAssertion, right: &QuirkAssertion) -> QuirkRelation {
    if left.surface != right.surface || left.operation != right.operation {
        return QuirkRelation::Compatible;
    }
    let first = left.deviation.value();
    let second = right.deviation.value();
    if category_index(first) != category_index(second) || first == second {
        return QuirkRelation::Compatible;
    }
    if left.scope == right.scope {
        return QuirkRelation::IdenticalScope {
            first: Box::new(first.clone()),
            second: Box::new(second.clone()),
        };
    }
    if scopes_can_overlap(&left.scope, &right.scope) {
        QuirkRelation::Overlapping {
            first: Box::new(first.clone()),
            second: Box::new(second.clone()),
        }
    } else {
        QuirkRelation::Compatible
    }
}

/// Whether two scopes can apply at once: every restricted field agrees and
/// their validity intervals intersect.
fn scopes_can_overlap(left: &Applicability, right: &Applicability) -> bool {
    // Two conditions conflict only when both restrict the field differently:
    // an unrestricted field can apply alongside any restriction.
    let field_compatible = |a: &Option<crate::knowledge::ConditionId>,
                            b: &Option<crate::knowledge::ConditionId>| {
        match (a, b) {
            (Some(a), Some(b)) => a == b,
            (Some(_) | None, None) | (None, Some(_)) => true,
        }
    };
    if !field_compatible(&left.region, &right.region)
        || !field_compatible(&left.access_tier, &right.access_tier)
        || !field_compatible(&left.deployment, &right.deployment)
    {
        return false;
    }
    if !left.execution.is_empty()
        && !right.execution.is_empty()
        && !left
            .execution
            .iter()
            .any(|mode| right.execution.contains(mode))
    {
        return false;
    }
    // Two half-open intervals intersect when each starts before the other ends.
    let starts_before =
        |a: &Applicability, b: &Applicability| match (a.validity.start(), b.validity.end()) {
            (Some(start), Some(end)) => start < end,
            _ => true,
        };
    starts_before(left, right) && starts_before(right, left)
}

/// The structural inconsistency of a quirk declaration, if it has one.
#[must_use]
pub fn structural_inconsistency(assertions: &[QuirkAssertion]) -> Option<QuirkConflict> {
    for (index, left) in assertions.iter().enumerate() {
        for right in assertions.iter().skip(index.saturating_add(1)) {
            if let QuirkRelation::IdenticalScope { first, second } = relate(left, right) {
                return Some(QuirkConflict::Incompatible { first, second });
            }
        }
    }
    None
}

/// Whether an assertion of scope `assertion` applies to a request of scope
/// `request`.
///
/// A field the request restricts admits only assertions whose value is
/// identical or unrestricted; a field the request leaves open admits any
/// assertion value, since the request may be answered for each of them. The
/// validity intervals must intersect.
#[must_use]
pub fn applies_to(assertion: &Applicability, request: &Applicability) -> bool {
    let field_admits =
        |claimed: &Option<crate::knowledge::ConditionId>,
         requested: &Option<crate::knowledge::ConditionId>| match requested {
            Some(requested) => claimed.as_ref().is_none_or(|claimed| claimed == requested),
            None => true,
        };
    let execution_admits = request.execution.is_empty()
        || assertion.execution.is_empty()
        || assertion
            .execution
            .iter()
            .any(|mode| request.execution.contains(mode));
    let intersects = |a: &Applicability, b: &Applicability| {
        let starts_before =
            |a: &Applicability, b: &Applicability| match (a.validity.start(), b.validity.end()) {
                (Some(start), Some(end)) => start < end,
                _ => true,
            };
        starts_before(a, b) && starts_before(b, a)
    };
    field_admits(&assertion.region, &request.region)
        && field_admits(&assertion.access_tier, &request.access_tier)
        && field_admits(&assertion.deployment, &request.deployment)
        && execution_admits
        && intersects(assertion, request)
}

/// The effective quirks for `conditions` and `as_of`, when no incompatible
/// payloads remain applicable.
///
/// # Errors
///
/// Returns [`QuirkConflict::Incompatible`] when two applicable assertions of one
/// category disagree.
pub fn effective_for(
    assertions: &[QuirkAssertion],
    conditions: &Applicability,
    as_of: &jiff::Timestamp,
) -> Result<norte_types::Quirks, QuirkConflict> {
    effective_for_excluding(assertions, conditions, as_of, &BTreeSet::new())
}

/// Resolves applicable quirks while excluding categories explicitly replaced
/// by a higher-precedence configuration source.
///
/// # Errors
/// Returns [`QuirkConflict::Incompatible`] when two remaining applicable
/// assertions of one category disagree.
pub fn effective_for_excluding(
    assertions: &[QuirkAssertion],
    conditions: &Applicability,
    as_of: &jiff::Timestamp,
    excluded: &BTreeSet<QuirkCategory>,
) -> Result<norte_types::Quirks, QuirkConflict> {
    let applicable: Vec<&QuirkAssertion> = assertions
        .iter()
        .filter(|assertion| {
            quirk_category(assertion.deviation.value())
                .is_none_or(|category| !excluded.contains(&category))
        })
        .filter(|assertion| applies_to(&assertion.scope, conditions))
        .filter(|assertion| assertion.scope.is_valid_at(as_of) && conditions.is_valid_at(as_of))
        .collect();
    let mut effective = norte_types::Quirks::new();
    let mut seen: BTreeMap<Option<QuirkCategory>, &Quirk> = BTreeMap::new();
    for assertion in applicable {
        let quirk = assertion.deviation.value();
        let category = category_index(quirk);
        match seen.get(&category) {
            Some(existing) if *existing != quirk => {
                return Err(QuirkConflict::Incompatible {
                    first: Box::new((*existing).clone()),
                    second: Box::new(quirk.clone()),
                });
            }
            Some(_) => {}
            None => {
                seen.insert(category, quirk);
                effective.insert(quirk.clone());
            }
        }
    }
    Ok(effective)
}

impl QuirkKnowledge {
    /// The structural inconsistency of this declaration, if it has one.
    #[must_use]
    pub fn structural_inconsistency(&self) -> Option<QuirkConflict> {
        structural_inconsistency(&self.assertions)
    }
}

/// The index of `quirk`'s variant, used to group by category.
///
/// Two quirks of the same variant share it; `Quirk` is `#[non_exhaustive]`, so
/// the list is matched by variant rather than by an exhaustive enum.
pub(crate) fn category_index(quirk: &Quirk) -> Option<QuirkCategory> {
    category_of(quirk)
}

/// The category index of `quirk`, for grouping assertions by what they assert.
///
/// Two quirks of the same variant share a category. It is not an identity by
/// itself: an assertion is identified by its target, scope and category.
#[must_use]
pub fn quirk_category(quirk: &Quirk) -> Option<QuirkCategory> {
    category_of(quirk)
}

/// The variant index of `quirk`.
fn category_of(quirk: &Quirk) -> Option<QuirkCategory> {
    Some(match quirk {
        Quirk::NoStreamUsage => QuirkCategory::NoStreamUsage,
        Quirk::NoPromptCacheKey => QuirkCategory::NoPromptCacheKey,
        Quirk::NoPromptCacheBreakpoints => QuirkCategory::NoPromptCacheBreakpoints,
        Quirk::NoDeveloperRole => QuirkCategory::NoDeveloperRole,
        Quirk::AssistantContentRequired => QuirkCategory::AssistantContentRequired,
        Quirk::ToolResultNameRequired => QuirkCategory::ToolResultNameRequired,
        Quirk::MaxTokensField(_) => QuirkCategory::MaxTokensField,
        Quirk::ThinkingControl(_) => QuirkCategory::ThinkingControl,
        Quirk::ReasoningEffortMap(_) => QuirkCategory::ReasoningEffortMap,
        Quirk::ReasoningFormat(_) => QuirkCategory::ReasoningFormat,
        Quirk::ReasoningReplay(_) => QuirkCategory::ReasoningReplay,
        Quirk::ToolCallIndexOptional => QuirkCategory::ToolCallIndexOptional,
        Quirk::ToolCallArgumentsFormat(_) => QuirkCategory::ToolCallArgumentsFormat,
        Quirk::ToolCallContinuityField { .. } => QuirkCategory::ToolCallContinuityField,
        Quirk::StreamFraming(_) => QuirkCategory::StreamFraming,
        Quirk::StreamTermination(_) => QuirkCategory::StreamTermination,
        Quirk::StreamUsageMode(_) => QuirkCategory::StreamUsageMode,
        Quirk::UsageFieldAliases { .. } => QuirkCategory::UsageFieldAliases,
        Quirk::MediaByReference => QuirkCategory::MediaByReference,
        Quirk::SystemPromptInMessages => QuirkCategory::SystemPromptInMessages,
        Quirk::NoSeed => QuirkCategory::NoSeed,
        Quirk::NoStopSequences => QuirkCategory::NoStopSequences,
        Quirk::ModerationCategoryVerdictsOnly => QuirkCategory::ModerationCategoryVerdictsOnly,
        Quirk::RankingResultsEnvelope => QuirkCategory::RankingResultsEnvelope,
        Quirk::RankingMeteredMetadata => QuirkCategory::RankingMeteredMetadata,
        Quirk::Host { .. } => QuirkCategory::Host,
    })
}
