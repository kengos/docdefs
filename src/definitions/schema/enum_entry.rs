//! One entry of an `enum`: a bare value, or a value with its label, and how
//! either is read.

use serde::de::value::MapAccessDeserializer;
use serde::de::{self, DeserializeSeed, IntoDeserializer, MapAccess};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, map};
use std::marker::PhantomData;

/// One declared `enum` member: the bare value, or the value paired with
/// the words it displays as.
///
/// The two forms mix freely in one list — an unlabeled member renders its
/// value verbatim. Deserialization is hand-written rather than `untagged`
/// on purpose: an untagged fallback to [`Value`] would swallow
/// a MAP whose keys are typos (`{ value: x, lable: y }`) as a plain object
/// member, and a silent accept is exactly what the wire's typo safety
/// exists to prevent. Any mapping is therefore read as the labeled form,
/// strictly. (Object enum members were never usable: membership is only
/// checked for scalar-typed fields.)
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum EnumEntry {
    /// A value with no declared label.
    Bare(Value),
    /// A value and the label it displays as.
    Labeled(LabeledEnumValue),
}

impl EnumEntry {
    /// The declared value — what params are matched against.
    pub fn value(&self) -> &Value {
        match self {
            EnumEntry::Bare(value) => value,
            EnumEntry::Labeled(labeled) => &labeled.value,
        }
    }

    /// The declared display label, if this entry carries one.
    pub fn label(&self) -> Option<&str> {
        match self {
            EnumEntry::Bare(_) => None,
            EnumEntry::Labeled(labeled) => Some(&labeled.label),
        }
    }
}

impl<'de> Deserialize<'de> for EnumEntry {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        match Value::deserialize(deserializer)? {
            Value::Object(members) => {
                let members = MapAccessDeserializer::new(Members::new(members));
                LabeledEnumValue::deserialize(members).map(EnumEntry::Labeled)
            }
            value => Ok(EnumEntry::Bare(value)),
        }
    }
}

/// The members of an object that is already read, handed over with the error of
/// the read it came from. So a key that is not known or is missing fails as it
/// does in a mapping read from the document (`E::unknown_field`,
/// `E::missing_field`), where [`serde_json::from_value`] would leave only the
/// text of its error. A value of the wrong type is a message of its own.
struct Members<E> {
    rest: map::IntoIter,
    /// The value of the key handed over last.
    value: Value,
    error: PhantomData<E>,
}

impl<E> Members<E> {
    fn new(members: Map<String, Value>) -> Self {
        Members {
            rest: members.into_iter(),
            value: Value::Null,
            error: PhantomData,
        }
    }
}

impl<'de, E: de::Error> MapAccess<'de> for Members<E> {
    type Error = E;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, E> {
        let Some((key, value)) = self.rest.next() else {
            return Ok(None);
        };
        self.value = value;
        seed.deserialize(key.into_deserializer()).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, E> {
        seed.deserialize(self.value.take()).map_err(E::custom)
    }
}

/// The labeled `enum` member form: `{ value: shipped, label: 出荷済み }`.
#[cfg_attr(
    doc,
    doc = "\nBuild one with [`LabeledEnumValue::new`]: a minor version may add a field."
)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LabeledEnumValue {
    /// The params value this entry declares (scalars only).
    pub value: Value,
    /// The words the value displays as. An empty label renders empty.
    pub label: String,
}

impl LabeledEnumValue {
    /// A value and the label it displays as. `parse_definitions` refuses one
    /// whose value is a list or a mapping; this does not.
    pub fn new(value: Value, label: impl Into<String>) -> Self {
        LabeledEnumValue {
            value,
            label: label.into(),
        }
    }
}
