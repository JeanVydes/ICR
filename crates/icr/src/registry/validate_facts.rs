//! Typed operation facts are independently addressed claims, not an override language.
use std::collections::BTreeSet;

use crate::{
    knowledge::Knowledge,
    records::{
        Contract, DecisionKind, Feature, GenerationContract, OperationDescription,
        OperationFact as Fact, ThinkingPolicy,
    },
    registry::{ModelIndex, RegistryError},
};
use norte::{InferenceOperation as Op, Modality};

fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn distinct<T: Ord>(values: &[T]) -> bool {
    !values.is_empty() && values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

fn feature_scope(feature: Feature, op: Op) -> bool {
    match feature {
        Feature::EmbeddingTaskType | Feature::AggregateSingleContent => op == Op::Embeddings,
        Feature::TextOnlyInstructions | Feature::ZeroOutputUsage | Feature::RefusalAnswer => {
            op == Op::Decision
        }
        Feature::ReasoningDisabled
        | Feature::PersistentRequiresOmittedEffort
        | Feature::SharedContext
        | Feature::ForcedToolChoice
        | Feature::StructuredOutputStreaming
        | Feature::ToolChoiceAuto
        | Feature::ToolChoiceNone
        | Feature::OutputIncludesReasoning
        | Feature::OrderedParallelResults => op == Op::Generation,
        _ => matches!(op, Op::Generation | Op::Decision),
    }
}

fn valid(fact: &Fact, op: Op) -> bool {
    match fact {
        Fact::Feature { feature, .. } => feature_scope(*feature, op),
        Fact::BatchOutputTokens { beta, .. } => {
            op == Op::Batch
                && !beta.is_empty()
                && beta.len() <= 128
                && beta
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        }
        Fact::EmbeddingDimensions { min, max } => op == Op::Embeddings && min <= max,
        Fact::EmbeddingInputs {
            modalities,
            pdf_only,
        } => {
            op == Op::Embeddings
                && distinct(modalities)
                && (!pdf_only || modalities.contains(&Modality::Document))
        }
        Fact::DecisionQuestions { min, max, .. } => op == Op::Decision && min <= max,
        Fact::DecisionOptions {
            min,
            max,
            applies_to,
            ..
        } => {
            op == Op::Decision
                && min <= max
                && min.get() >= 2
                && distinct(applies_to)
                && applies_to
                    .iter()
                    .all(|k| matches!(k, DecisionKind::Choice | DecisionKind::Score))
        }
        Fact::DecisionKinds { kinds } => op == Op::Decision && distinct(kinds),
        Fact::DecisionImages { .. } => op == Op::Decision,
        Fact::InputTokens { .. } | Fact::ContextTokens { .. } => {
            matches!(op, Op::Generation | Op::Decision | Op::Embeddings)
        }
        Fact::CacheWrites { explicit, .. } => {
            *explicit && matches!(op, Op::Generation | Op::Decision)
        }
        Fact::ReasoningEfforts { levels } => op == Op::Generation && distinct(levels),
        Fact::Incompatible { left, right } => op == Op::Generation && left != right,
        Fact::ThinkingPolicy { policy, through } => {
            op == Op::Generation && (*policy == ThinkingPolicy::AlwaysOn) == through.is_none()
        }
        Fact::CacheKeyOrder { keys } => op == Op::Generation && distinct(keys),
        Fact::FileLimits {
            per_file_gb,
            project_gb,
            ..
        } => op == Op::Generation && per_file_gb <= project_gb,
        Fact::PreviewFileLimits {
            per_file_mib,
            image_mib,
            ..
        } => op == Op::Generation && image_mib <= per_file_mib,
        _ => op == Op::Generation,
    }
}

// One selector per knowledge slot. Contradictions belong inside a dispute,
// not in two independently established slots whose order might imply priority.
#[derive(PartialEq, Eq, Hash)]
enum Selector<'a> {
    Singleton(std::mem::Discriminant<Fact>),
    Feature(Feature),
    Source(&'a crate::identity::ModelKey),
    Pair(crate::records::Parameter, crate::records::Parameter),
    Strategy(crate::records::Strategy),
    Beta(&'a str),
}

fn selector(fact: &Fact) -> Selector<'_> {
    match fact {
        Fact::Feature { feature, .. } => Selector::Feature(*feature),
        Fact::PriorThinking { source, .. } => Selector::Source(source),
        Fact::Continuation { strategy } => Selector::Strategy(*strategy),
        Fact::BatchOutputTokens { beta, .. } => Selector::Beta(beta),
        Fact::Incompatible { left, right } => Selector::Pair(*left.min(right), *left.max(right)),
        _ => Selector::Singleton(std::mem::discriminant(fact)),
    }
}

fn alternatives(fact: &Knowledge<Fact>) -> impl Iterator<Item = &Fact> {
    let claims = match fact {
        Knowledge::Unknown => &[][..],
        Knowledge::Established(claim) => std::slice::from_ref(claim),
        Knowledge::Disputed(dispute) => dispute.entries(),
    };
    claims.iter().map(crate::knowledge::Claim::value)
}

pub(super) fn check(
    description: &OperationDescription,
    generation: Option<&GenerationContract>,
    context: &str,
) -> Result<(), RegistryError> {
    let mut slots = std::collections::HashSet::new();
    let mut default = None;
    let mut efforts = None;
    for (key, knowledge) in &description.facts {
        let invalid = || {
            RegistryError::InvalidOperationFact(format!(
                "{context}/{}/{key}",
                description.operation.as_str()
            ))
        };
        if !valid_id(key) {
            return Err(invalid());
        }
        let mut claims = alternatives(knowledge);
        let Some(first) = claims.next() else { continue };
        let scope = selector(first);
        if !valid(first, description.operation)
            || claims.any(|other| selector(other) != scope || !valid(other, description.operation))
            || !slots.insert(scope)
        {
            return Err(invalid());
        }
        if let Some(claim) = knowledge.as_established() {
            match claim.value() {
                Fact::DefaultEffort { level } => default = Some(level),
                Fact::ReasoningEfforts { levels } => efforts = Some(levels),
                _ => {}
            }
        }
    }
    if let (Some(level), Some(levels)) = (default, efforts) {
        if !levels.contains(level) {
            return Err(RegistryError::InvalidOperationFact(format!(
                "{context}: default outside named levels"
            )));
        }
    }
    consistent(description, generation, context)
}

// Compare only accepted claims that describe the same bound operation.
// A dispute is not a set of simultaneously true constraints.
fn consistent(
    description: &OperationDescription,
    generation: Option<&GenerationContract>,
    context: &str,
) -> Result<(), RegistryError> {
    let generation = generation.filter(|_| description.operation == Op::Generation);
    let window = generation
        .and_then(|g| g.limits.context_window.as_established())
        .map(|claim| claim.value().get());
    let output = generation
        .and_then(|g| g.limits.max_output_tokens.as_established())
        .map(|claim| claim.value().get());
    let calling = generation
        .and_then(|g| g.tools.calling.as_established())
        .map(|claim| *claim.value());
    let claims = description
        .facts
        .iter()
        .filter_map(|(id, knowledge)| knowledge.as_established().map(|claim| (id, claim.value())));
    let operation_window = claims.clone().find_map(|(_, fact)| match fact {
        Fact::ContextTokens { max } => Some(max.get()),
        _ => None,
    });
    let disabled_rejected = claims.clone().any(|(_, fact)| {
        matches!(
            fact,
            Fact::Feature {
                feature: Feature::ReasoningDisabled,
                supported: false
            }
        )
    });
    for (id, fact) in claims {
        let conflict = match fact {
            Fact::InputTokens { max }
                if operation_window
                    .or(window)
                    .is_some_and(|limit| max.get() > limit) =>
            {
                "maximum input exceeds context"
            }
            Fact::ContextTokens { max } if window.is_some_and(|limit| max.get() != limit) => {
                "conflicting context windows"
            }
            Fact::MinOutputTokens { min } if output.is_some_and(|limit| min.get() > limit) => {
                "minimum output exceeds maximum output"
            }
            Fact::FunctionRequirement { .. } if calling == Some(false) => {
                "function condition contradicts unavailable tool calling"
            }
            Fact::FunctionRequirement {
                reasoning: crate::records::RequiredReasoning::Disabled {},
            } if disabled_rejected => "required reasoning selection is unsupported",
            _ => continue,
        };
        return Err(RegistryError::InvalidOperationFact(format!(
            "{context}/{}/{id}: {conflict}",
            description.operation.as_str()
        )));
    }
    Ok(())
}

pub(super) fn check_sources(contract: &Contract, models: &ModelIndex) -> Result<(), RegistryError> {
    for fact in contract
        .wire
        .operations
        .iter()
        .flat_map(|op| op.facts.values())
        .flat_map(alternatives)
    {
        if let Fact::PriorThinking { source, .. } = fact {
            if !models.contains_key(source) {
                return Err(RegistryError::MissingReference {
                    from: format!("contract {}", contract.id),
                    to: format!("prior thinking model {source}"),
                });
            }
        }
    }
    Ok(())
}
