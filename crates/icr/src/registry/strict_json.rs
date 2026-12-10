//! Parsing JSON with duplicate keys rejected.
//!
//! `serde_json`'s derived object deserialization silently keeps the last of
//! two equal keys. At the Registry's boundary that would let a record declare
//! two different values for one property and have the outcome depend on file
//! order, so every dataset record is checked for duplicate keys before it is
//! parsed into its typed form.

use std::collections::BTreeSet;

use serde::{Deserialize, de};

use crate::registry::RegistryError;

/// Reads `bytes` as JSON with no duplicate object keys, then as `T`.
///
/// # Errors
///
/// Returns [`RegistryError::DuplicateKey`] naming the first repeated object
/// key, or [`RegistryError::Malformed`] when the bytes are not JSON of type `T`.
pub fn parse_unique<T: for<'de> Deserialize<'de>>(
    bytes: &[u8],
    path: &std::path::Path,
) -> Result<T, RegistryError> {
    check_unique_keys(bytes).map_err(|key| RegistryError::DuplicateKey {
        path: path.to_owned(),
        key,
    })?;
    serde_json::from_slice(bytes).map_err(|source| RegistryError::Malformed {
        path: path.to_owned(),
        source,
    })
}

/// Checks that no object in `bytes` repeats a key.
///
/// A syntax error is not a duplicate key; the typed parse that follows reports
/// it with its position.
fn check_unique_keys(bytes: &[u8]) -> Result<(), String> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    match UniqueValue::deserialize(&mut deserializer) {
        Ok(_) => Ok(()),
        Err(error) => match duplicate_key(&error) {
            Some(key) => Err(key),
            None => Ok(()),
        },
    }
}

/// The repeated key named by a duplicate-key error, if it is one.
fn duplicate_key(error: &serde_json::Error) -> Option<String> {
    let message = error.to_string();
    // The visitor reports `duplicate key `<key>``; anything else is a syntax
    // error, which the typed parse reports with its position.
    message
        .strip_prefix("duplicate key `")
        .and_then(|rest| rest.split('`').next())
        .map(ToOwned::to_owned)
}

/// A value checked for duplicate keys as it is read.
struct UniqueValue;

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueVisitor)
    }
}

/// Reads one value, rejecting a repeated key in any object it contains.
struct UniqueVisitor;

impl<'de> de::Visitor<'de> for UniqueVisitor {
    type Value = UniqueValue;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<UniqueValue, A::Error> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                return Err(de::Error::custom(format!("duplicate key `{key}`")));
            }
            map.next_value::<UniqueValue>()?;
        }
        Ok(UniqueValue)
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<UniqueValue, A::Error> {
        while seq.next_element::<UniqueValue>()?.is_some() {}
        Ok(UniqueValue)
    }

    fn visit_bool<E: de::Error>(self, _value: bool) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_i64<E: de::Error>(self, _value: i64) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_u64<E: de::Error>(self, _value: u64) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_f64<E: de::Error>(self, _value: f64) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_str<E: de::Error>(self, _value: &str) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_string<E: de::Error>(self, _value: String) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_none<E: de::Error>(self) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
    fn visit_unit<E: de::Error>(self) -> Result<UniqueValue, E> {
        Ok(UniqueValue)
    }
}
