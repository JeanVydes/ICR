//! Comparing a contract's generation knowledge, field by field.

use std::collections::BTreeMap;

use crate::{canonical::CanonicalError, records::Contract};

use super::{
    ChangeAddress, SemanticChange,
    knowledge::{Style, compare as compare_knowledge},
    sink::{ChangeSink, render},
};

/// Compares one knowledge property, naming it by its path.
macro_rules! compare_fields {
    ($target:expr, $sink:expr, $( ($segments:expr, $before:expr, $after:expr) ),+ $(,)?) => {{
        $(
            compare_knowledge(
                &$target.with_segments($segments),
                $before,
                $after,
                Style::Knowledge,
                $sink,
            )?;
        )+
    }};
}

/// Compares generation knowledge, field by field.
pub(super) fn compare_generation(
    address: &ChangeAddress,
    before: &Contract,
    after: &Contract,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let target = address.with_segments(&["generation"]);
    let (Some(first), Some(second)) = (&before.generation, &after.generation) else {
        if before.generation == after.generation {
            return Ok(());
        }
        sink.push(SemanticChange::ValueChanged {
            target,
            before: before.generation.as_ref().map(render).transpose()?,
            after: after.generation.as_ref().map(render).transpose()?,
        });
        return Ok(());
    };
    compare_map(
        &target,
        "input",
        &first.input,
        &second.input,
        |m| Ok(format!("{m:?}")),
        sink,
    )?;
    compare_map(
        &target,
        "output",
        &first.output,
        &second.output,
        |m| Ok(format!("{m:?}")),
        sink,
    )?;
    compare_map(
        &target,
        "structured_outputs",
        &first.structured_outputs,
        &second.structured_outputs,
        |mode| output_key(*mode),
        sink,
    )?;
    compare_fields!(
        target,
        sink,
        (
            &["tools", "calling"],
            &first.tools.calling,
            &second.tools.calling
        ),
        (
            &["tools", "parallel_calls"],
            &first.tools.parallel_calls,
            &second.tools.parallel_calls
        ),
        (
            &["tools", "arguments"],
            &first.tools.arguments,
            &second.tools.arguments
        ),
        (
            &["reasoning", "format"],
            &first.reasoning.format,
            &second.reasoning.format
        ),
        (
            &["reasoning", "replay"],
            &first.reasoning.replay,
            &second.reasoning.replay
        ),
        (
            &["reasoning", "control"],
            &first.reasoning.control,
            &second.reasoning.control
        ),
        (
            &["streaming", "framing"],
            &first.streaming.framing,
            &second.streaming.framing
        ),
        (
            &["streaming", "termination"],
            &first.streaming.termination,
            &second.streaming.termination
        ),
        (
            &["streaming", "usage"],
            &first.streaming.usage,
            &second.streaming.usage
        ),
        (
            &["limits", "context_window"],
            &first.limits.context_window,
            &second.limits.context_window
        ),
        (
            &["limits", "max_output_tokens"],
            &first.limits.max_output_tokens,
            &second.limits.max_output_tokens
        ),
    );
    Ok(())
}

/// Keys identify capabilities independently of their order.
pub(super) fn compare_map<K: Ord, T: serde::Serialize + PartialEq>(
    target: &ChangeAddress,
    field: &str,
    before: &BTreeMap<K, crate::knowledge::Knowledge<T>>,
    after: &BTreeMap<K, crate::knowledge::Knowledge<T>>,
    key: impl Fn(&K) -> Result<String, CanonicalError>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (entry, knowledge) in after {
        let address = target.with_segments(&[field, &key(entry)?]);
        match before.get(entry) {
            Some(previous) => {
                compare_knowledge(&address, previous, knowledge, Style::Knowledge, sink)?;
            }
            None => sink.push(SemanticChange::ValueChanged {
                target: address,
                before: None,
                after: Some(render(knowledge)?),
            }),
        }
    }
    for (entry, knowledge) in before {
        if !after.contains_key(entry) {
            sink.push(SemanticChange::ValueChanged {
                target: target.with_segments(&[field, &key(entry)?]),
                before: Some(render(knowledge)?),
                after: None,
            });
        }
    }
    Ok(())
}

fn output_key(mode: norte::StructuredOutputMode) -> Result<String, CanonicalError> {
    let key = serde_json::to_value(mode).map_err(|error| CanonicalError::Serialize {
        message: error.to_string(),
    })?;
    match key {
        serde_json::Value::String(name) => Ok(name),
        _ => Err(CanonicalError::Serialize {
            message: "structured output keys must be strings".to_owned(),
        }),
    }
}
