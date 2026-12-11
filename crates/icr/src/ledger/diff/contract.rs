//! Comparing descriptive contracts: operations, wire descriptions and quirks.

use std::collections::BTreeMap;

use crate::{
    canonical::CanonicalError,
    integration::EntityRef,
    records::{Contract, QuirkAssertion},
};

use super::{
    ChangeAddress, SemanticChange,
    evidence::compare_field,
    generation::compare_generation,
    knowledge::{Style, compare as compare_knowledge},
    scope,
    sink::{ChangeSink, render},
    wire::compare_wire,
};

/// Compares the contracts by identity.
pub(super) fn compare_contracts(
    before: &BTreeMap<crate::identity::ContractId, Contract>,
    after: &BTreeMap<crate::identity::ContractId, Contract>,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    for (id, contract) in after {
        let address = ChangeAddress::entity(EntityRef::Contract(id.clone()));
        match before.get(id) {
            Some(previous) => compare_contract(&address, previous, contract, sink)?,
            None => sink.push(SemanticChange::EntityAdded { target: address }),
        }
    }
    for id in before.keys() {
        if !after.contains_key(id) {
            sink.push(SemanticChange::EntityRemoved {
                target: ChangeAddress::entity(EntityRef::Contract(id.clone())),
            });
        }
    }
    Ok(())
}

/// Compares one contract's semantic fields.
fn compare_contract(
    address: &ChangeAddress,
    before: &Contract,
    after: &Contract,
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    compare_field(address, "surface", &before.surface, &after.surface, sink)?;
    compare_operations(address, &before.operations, &after.operations, sink);
    scope::compare(
        &address.with_segments(&["applicability"]),
        &before.applicability,
        &after.applicability,
        sink,
    )?;
    compare_generation(address, before, after, sink)?;
    compare_wire(
        &address.with_segments(&["wire"]),
        &before.wire,
        &after.wire,
        sink,
    )?;
    compare_quirks(
        &address.with_segments(&["quirks"]),
        &before.quirks.assertions,
        &after.quirks.assertions,
        sink,
    )?;
    compare_field(
        address,
        "extensions",
        &before.extensions,
        &after.extensions,
        sink,
    )
}

/// Compares the supported operation list as a set.
fn compare_operations(
    address: &ChangeAddress,
    before: &[norte_types::InferenceOperation],
    after: &[norte_types::InferenceOperation],
    sink: &mut ChangeSink,
) {
    let first: std::collections::BTreeSet<&norte_types::InferenceOperation> =
        before.iter().collect();
    let second: std::collections::BTreeSet<&norte_types::InferenceOperation> =
        after.iter().collect();
    for operation in second.difference(&first) {
        sink.push(SemanticChange::OperationSupportChanged {
            target: address.with_segments(&["operations"]),
            operation: operation.as_str().to_owned(),
            supported: true,
        });
    }
    for operation in first.difference(&second) {
        sink.push(SemanticChange::OperationSupportChanged {
            target: address.with_segments(&["operations"]),
            operation: operation.as_str().to_owned(),
            supported: false,
        });
    }
}

/// Compares quirk assertions by their domain identity.
///
/// Identity is the surface, the operation, the applicability scope and the
/// quirk category: two assertions sharing all four are the same assertion, and
/// any other pair is distinct even when it concerns the same operation. The
/// deviation's payload and evidence are compared as attributes, not as
/// identity, so an evidence-only change stays an evidence change.
fn compare_quirks(
    address: &ChangeAddress,
    before: &[QuirkAssertion],
    after: &[QuirkAssertion],
    sink: &mut ChangeSink,
) -> Result<(), CanonicalError> {
    let first = index_quirks(before)?;
    let second = index_quirks(after)?;
    for (key, assertion) in &second {
        let target = key.address(address);
        match first.get(key) {
            Some(previous) => {
                scope::compare(&target, &previous.scope, &assertion.scope, sink)?;
                compare_knowledge(
                    &target.with_segments(&["deviation"]),
                    &crate::knowledge::Knowledge::Established(previous.deviation.clone()),
                    &crate::knowledge::Knowledge::Established(assertion.deviation.clone()),
                    Style::Knowledge,
                    sink,
                )?;
            }
            None => sink.push(SemanticChange::ValueChanged {
                target,
                before: None,
                after: Some(render(assertion)?),
            }),
        }
    }
    for (key, assertion) in &first {
        if !second.contains_key(key) {
            sink.push(SemanticChange::ValueChanged {
                target: key.address(address),
                before: Some(render(assertion)?),
                after: None,
            });
        }
    }
    Ok(())
}

/// The domain identity of one quirk assertion within a contract.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct QuirkKey {
    surface: String,
    operation: String,
    scope: String,
    category: String,
}

impl QuirkKey {
    /// The identity of `assertion`, or an error when its quirk has no category.
    fn of(assertion: &QuirkAssertion) -> Result<Self, CanonicalError> {
        Ok(Self {
            surface: assertion.surface.to_string(),
            operation: assertion.operation.map_or_else(
                || "all".to_owned(),
                |operation| operation.as_str().to_owned(),
            ),
            scope: render(&assertion.scope)?,
            category: crate::records::quirk_category(assertion.deviation.value())
                .map_or_else(|| "other".to_owned(), |index| index.to_string()),
        })
    }

    /// The address of the assertion this identity names.
    fn address(&self, contract: &ChangeAddress) -> ChangeAddress {
        contract.with_segments(&[
            "assertions",
            &self.surface,
            &self.operation,
            &self.scope,
            &self.category,
        ])
    }
}

/// Quirk assertions keyed by their domain identity.
///
/// A duplicate identity is a contradiction the dataset's validation rejects;
/// it is reported here rather than silently letting one assertion win.
fn index_quirks(
    assertions: &[QuirkAssertion],
) -> Result<BTreeMap<QuirkKey, &QuirkAssertion>, CanonicalError> {
    let mut index: BTreeMap<QuirkKey, &QuirkAssertion> = BTreeMap::new();
    for assertion in assertions {
        index.insert(QuirkKey::of(assertion)?, assertion);
    }
    Ok(index)
}
