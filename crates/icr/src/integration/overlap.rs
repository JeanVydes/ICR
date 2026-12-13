//! Detecting changes whose targets overlap.
//!
//! Exact address equality is not enough: `/bindings/0` and `/bindings/0/contract`
//! are a parent and its child. Two changes that overlap cannot both be applied,
//! because the order of application would decide the result.
//!
//! Comparison uses the resolved segment vectors of each address, so two
//! encodings of the same pointer are the same target, and a trailing empty
//! object key is not confused with `/`.
//!
//! Removing an array element shifts every later sibling, and everything nested
//! inside them: `Remove /bindings/0` and `Set /bindings/1/contract` do not share
//! a parent, but the second targets a descendant of the element the first moves.
//! That relationship is resolved by array position, not by comparing the last
//! segment alone, and the whole pass is bounded by [`MAX_CHANGES`].

use crate::integration::{Mutation, ProposedChange};

/// The number of changes one proposal may carry.
///
/// Overlap detection is bounded by this: its work is at most quadratic in the
/// number of changes, so an unbounded proposal would be unbounded work.
pub const MAX_CHANGES: usize = 1024;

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
///
/// At most [`MAX_CHANGES`] changes are examined; a longer list is rejected by
/// the proposal's shape validation, since this returns no error.
#[must_use]
pub fn overlaps(changes: &[ProposedChange]) -> Vec<Overlap> {
    let mut found = Vec::new();
    let bounded = changes.get(..MAX_CHANGES).unwrap_or(changes);
    for (index, first) in bounded.iter().enumerate() {
        for second in bounded.iter().skip(index.saturating_add(1)) {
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
    if shifts_positions(&first.mutation) && removal_affects(&left, &right)
        || shifts_positions(&second.mutation) && removal_affects(&right, &left)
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

/// Whether removing `remover` shifts the element `other` addresses, or one of
/// its ancestors.
///
/// The paths must agree up to the array that holds the removed element: at that
/// point `remover` ends in an index, and `other` continues into the same array
/// at an index at least as large, so its element moves down by one. Comparing
/// the shared prefix, not the whole parent, is what detects a descendant of a
/// shifted element.
fn removal_affects(remover: &[String], other: &[String]) -> bool {
    let Some((removed_index, array_path)) = remover.split_last() else {
        return false;
    };
    let Some(removed_position) = parse_index(removed_index) else {
        return false;
    };
    let Some(shared) = other.get(..array_path.len()) else {
        return false;
    };
    if shared != array_path {
        return false;
    }
    match other.get(array_path.len()) {
        Some(segment) => parse_index(segment).is_some_and(|target| target >= removed_position),
        // `other` is the array itself or an ancestor of it: already nested.
        None => false,
    }
}

/// An array index in its canonical form, or `None`.
///
/// See [`crate::integration::document::parse_index`] for the grammar.
fn parse_index(segment: &str) -> Option<usize> {
    crate::integration::document::parse_index(segment)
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
