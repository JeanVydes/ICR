//! Comparing wire descriptions: operations, transports and execution modes.

use std::collections::BTreeMap;

use crate::{
    canonical::CanonicalError,
    records::{OperationDescription, WireContract},
};

use super::{
    ChangeAddress, SemanticChange,
    evidence::compare_field,
    knowledge::{Style, compare as compare_knowledge},
    sink::{ChangeSink, render},
};

/// Compares two wire contracts operation by operation.
pub(super) fn compare_wire(
    address: &ChangeAddress,
    before: &WireContract,
    after: &WireContract,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    compare_field(address, "family", &before.family, &after.family, sink)?;
    let first = index_operations(&before.operations);
    let second = index_operations(&after.operations);
    for (operation, description) in &second {
        let target = address.with_segments(&["operations", operation]);
        match first.get(operation) {
            Some(previous) => compare_operation(&target, previous, description, sink)?,
            None => sink.push(SemanticChange::WireSupportChanged {
                target,
                before: None,
                after: Some(render(description)?),
            }),
        }
    }
    for (operation, description) in &first {
        if !second.contains_key(operation) {
            sink.push(SemanticChange::WireSupportChanged {
                target: address.with_segments(&["operations", operation]),
                before: Some(render(description)?),
                after: None,
            });
        }
    }
    Ok(())
}

/// Compares one described wire operation.
fn compare_operation(
    address: &ChangeAddress,
    before: &OperationDescription,
    after: &OperationDescription,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    compare_knowledge(
        &address.with_segments(&["transport"]),
        &before.transport,
        &after.transport,
        Style::Knowledge,
        sink,
    )?;
    super::generation::compare_map(
        address,
        "facts",
        &before.facts,
        &after.facts,
        |key| Ok(key.clone()),
        sink,
    )?;
    compare_execution(address, &before.execution, &after.execution, sink)?;
    compare_field(
        address,
        "request_schema",
        &before.request_schema,
        &after.request_schema,
        sink,
    )?;
    compare_field(
        address,
        "response_schema",
        &before.response_schema,
        &after.response_schema,
        sink,
    )
}

/// Compares execution modes as a set of knowledge, never by position.
fn compare_execution(
    address: &ChangeAddress,
    before: &[crate::knowledge::Knowledge<norte::ExecutionMode>],
    after: &[crate::knowledge::Knowledge<norte::ExecutionMode>],
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let first = index_modes(before);
    let second = index_modes(after);
    for (key, mode) in &second {
        let target = address.with_segments(&["execution", key]);
        match first.get(key) {
            Some(previous) => compare_knowledge(&target, previous, mode, Style::Knowledge, sink)?,
            None => sink.push(SemanticChange::WireSupportChanged {
                target,
                before: None,
                after: Some(render(mode)?),
            }),
        }
    }
    for (key, mode) in &first {
        if !second.contains_key(key) {
            sink.push(SemanticChange::WireSupportChanged {
                target: address.with_segments(&["execution", key]),
                before: Some(render(mode)?),
                after: None,
            });
        }
    }
    Ok(())
}

/// The identity of an execution-mode knowledge entry: its mode when known.
fn mode_key(mode: &crate::knowledge::Knowledge<norte::ExecutionMode>) -> String {
    fn label(mode: &norte::ExecutionMode) -> String {
        match mode {
            norte::ExecutionMode::Unary => "unary".to_owned(),
            norte::ExecutionMode::Stream => "stream".to_owned(),
            norte::ExecutionMode::Duplex => "duplex".to_owned(),
            norte::ExecutionMode::Job(actions) => format!(
                "job-{}",
                actions
                    .iter()
                    .map(|action| format!("{action:?}").to_lowercase())
                    .collect::<Vec<_>>()
                    .join("-")
            ),
            _ => "other".to_owned(),
        }
    }
    match mode {
        crate::knowledge::Knowledge::Unknown => "unknown".to_owned(),
        crate::knowledge::Knowledge::Established(claim) => label(claim.value()),
        crate::knowledge::Knowledge::Disputed(dispute) => format!(
            "disputed:{}",
            dispute
                .entries()
                .iter()
                .map(|claim| label(claim.value()))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

/// Described wire operations keyed by operation.
fn index_operations(
    operations: &[OperationDescription],
) -> BTreeMap<String, &OperationDescription> {
    operations
        .iter()
        .map(|operation| (operation.operation.as_str().to_owned(), operation))
        .collect()
}

/// Execution-mode knowledge keyed by mode identity.
fn index_modes(
    modes: &[crate::knowledge::Knowledge<norte::ExecutionMode>],
) -> BTreeMap<String, &crate::knowledge::Knowledge<norte::ExecutionMode>> {
    modes.iter().map(|mode| (mode_key(mode), mode)).collect()
}
