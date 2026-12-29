//! One entry of an `enum`: a bare value, or a value with its label, and how
//! either is read.

use serde::{Deserialize, Serialize};

/// One declared `enum` member: the bare value, or the value paired with
/// the words it displays as.
///
/// The two forms mix freely in one list — an unlabeled member renders its
/// value verbatim. Deserialization is hand-written rather than `untagged`
/// on purpose: an untagged fallback to [`serde_json::Value`] would swallow
/// a MAP whose keys are typos (`{ value: x, lable: y }`) as a plain object
/// member, and a silent accept is exactly what the wire's typo safety
/// exists to prevent. Any mapping is therefore read as the labeled form,
/// strictly. (Object enum members were never usable: membership is only
/// checked for scalar-typed fields.)
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum EnumEntry {
    /// A value with no declared label.
    Bare(serde_json::Value),
    /// A value and the label it displays as.
    Labeled(LabeledEnumValue),
}

impl EnumEntry {
    /// The declared value — what params are matched against.
    pub fn value(&self) -> &serde_json::Value {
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
        let value = serde_json::Value::deserialize(deserializer)?;
        if value.is_object() {
            let labeled =
                serde_json::from_value(value).map_err(<D::Error as serde::de::Error>::custom)?;
            return Ok(EnumEntry::Labeled(labeled));
        }
        Ok(EnumEntry::Bare(value))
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
    pub value: serde_json::Value,
    /// The words the value displays as. An empty label renders empty.
    pub label: String,
}

impl LabeledEnumValue {
    /// A value and the label it displays as. `parse_definitions` refuses one
    /// whose value is a list or a mapping; this does not.
    pub fn new(value: serde_json::Value, label: impl Into<String>) -> Self {
        LabeledEnumValue {
            value,
            label: label.into(),
        }
    }
}
