//! Typed addresses of semantic changes.
//!
//! An address names one Registry entity and a property path inside it. Unlike a
//! JSON Pointer into the serialized document, every segment is escaped -
//! including the identity segments of the entity - so an identity that itself
//! contains `/` cannot be mistaken for a deeper path.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::integration::{EntityRef, PropertyPointer};

/// The address of one semantic change: an entity and a property path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeAddress {
    /// The entity the change concerns.
    pub entity: EntityRef,
    /// The property path inside it; empty addresses the entity itself.
    pub pointer: PropertyPointer,
}

impl ChangeAddress {
    /// The address of a whole entity.
    #[must_use]
    pub fn entity(entity: EntityRef) -> Self {
        Self {
            entity,
            pointer: PropertyPointer::from_segments(&[]),
        }
    }

    /// The address of a property of an entity.
    #[must_use]
    pub fn property(entity: EntityRef, segments: &[&str]) -> Self {
        Self {
            entity,
            pointer: PropertyPointer::from_segments(segments),
        }
    }

    /// This address extended by `segments`.
    #[must_use]
    pub fn with_segments(&self, segments: &[&str]) -> Self {
        let mut all = self.pointer.segments();
        all.extend(segments.iter().map(|segment| (*segment).to_owned()));
        let borrowed: Vec<&str> = all.iter().map(String::as_str).collect();
        Self {
            entity: self.entity.clone(),
            pointer: PropertyPointer::from_segments(&borrowed),
        }
    }

    /// The entity this address belongs to.
    #[must_use]
    pub const fn entity_ref(&self) -> &EntityRef {
        &self.entity
    }

    /// The address as one `/`-separated string: the entity's dataset path
    /// followed by its property pointer.
    ///
    /// The pointer segments are RFC 6901-escaped; the entity path follows
    /// [`EntityRef::address`], which writes identities as they are.
    #[must_use]
    pub fn address(&self) -> String {
        format!("{}{}", self.entity.address(), self.pointer.as_str())
    }
}
