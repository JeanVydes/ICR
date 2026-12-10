//! Detecting changes whose targets overlap.
//!
//! Exact address equality is not enough: `/bindings/0` and `/bindings/0/contract`
//! are a parent and its child. Two changes that overlap cannot both be applied,
//! because the order of application would decide the result.
//!
//! Comparison uses the resolved segment vectors of each address, so two
//! encodings of the same pointer are the same target, and a trailing empty
//! object key is not confused with `/`.

use crate::integration::{Mutation, ProposedChange};

/// Two changes whose targets overlap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overlap {
    /// The first change's address.
    pub first: String,
    /// The second change's address.
    pub second: String,
    /// How they overlap.
    pub kind: OverlapKind,
}

/// How two targets overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlapKind {
    /// The same semantic target, possibly encoded differently.
    Identical,
    /// One target is inside the other.
    Nested,
    /// One removes an array element at or before the position the other
    /// addresses, so applying them in either order means different things.
    IndexShifting,
}

impl OverlapKind {
    /// A short description for diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Identical => "identical",
            Self::Nested => "nested",
            Self::IndexShifting => "index-shifting",
        }
    }
}

/// Every overlapping pair of changes, in proposal order.
#[must_use]
pub fn overlaps(changes: &[ProposedChange]) -> Vec<Overlap> {
    let mut found = Vec::new();
    for (index, first) in changes.iter().enumerate() {
        for second in changes.iter().skip(index.saturating_add(1)) {
            if let Some(kind) = relate(first, second) {
                found.push(Overlap {
                    first: first.target.address(),
                    second: second.target.address(),
                    kind,
                });
            }
        }
    }
    found
}

/// How two changes relate, if they overlap.
#[must_use]
pub fn relate(first: &ProposedChange, second: &ProposedChange) -> Option<OverlapKind> {
    if first.target.entity != second.target.entity {
        return None;
    }
    let left = first.target.pointer.segments();
    let right = second.target.pointer.segments();
    if left == right {
        return Some(OverlapKind::Identical);
    }
    if is_prefix(&left, &right) || is_prefix(&right, &left) {
        return Some(OverlapKind::Nested);
    }
    if shifts_positions(&first.mutation) && removes_before(&left, &right)
        || shifts_positions(&second.mutation) && removes_before(&right, &left)
    {
        return Some(OverlapKind::IndexShifting);
    }
    None
}

/// Whether a mutation can shift the positions of sibling array elements.
#[must_use]
pub const fn shifts_positions(mutation: &Mutation) -> bool {
    matches!(mutation, Mutation::Remove)
}

/// Whether `remover` addresses an array element at or before `other`'s.
fn removes_before(remover: &[String], other: &[String]) -> bool {
    let (Some((removed_index, removed_parent)), Some((target_index, target_parent))) =
        (remover.split_last(), other.split_last())
    else {
        return false;
    };
    if removed_parent != target_parent {
        return false;
    }
    match (
        removed_index.parse::<usize>(),
        target_index.parse::<usize>(),
    ) {
        (Ok(earlier), Ok(later)) => earlier < later,
        _ => false,
    }
}

/// Whether `prefix` is a proper prefix of `path`.
///
/// The empty path is the whole record, so it contains every pointer, including
/// a pointer to the empty-named member `""` (`/`).
fn is_prefix(prefix: &[String], path: &[String]) -> bool {
    if prefix.is_empty() {
        return !path.is_empty();
    }
    path.len() > prefix.len() && path.starts_with(prefix)
}
