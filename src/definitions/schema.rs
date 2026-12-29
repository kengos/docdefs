//! The OpenAPI-style schema node: types, constraints and the Shojiku
//! authoring keys.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// For the links in the doc comments below.
#[cfg(doc)]
use super::limits::{MAX_DISPLAY_FORMATS, MAX_ENUM_VALUES, SchemaLimits};

mod enum_entry;
mod field_type;
mod nesting;

pub use enum_entry::{EnumEntry, LabeledEnumValue};
pub use field_type::FieldType;

/// One schema node: a params value's declared shape plus the authoring
/// metadata the Designer/AI read (title, example, display formats).
/// Unknown keys are parse errors; unset keys never serialize.
// `cfg_attr(doc, …)`: for the readers of the Rust docs only, as in
// `definitions.rs`.
#[cfg_attr(
    doc,
    doc = "\nA schema nested deeper than 64 levels ([`SchemaLimits::MOST_DEPTH`]) is \
           refused whatever it is read with. Read directly, that is an error of the reader \
           with no limit named, and `docdefs::yaml` may cut its text after the path; \
           [`parse_definitions`](crate::parse_definitions) refuses one over the limit it \
           is given, 16 levels by default, as an \
           [`Error::OverLimit`](crate::Error::OverLimit) that says where. One of 64 levels \
           reads on [`DEEP_DOCUMENT_STACK`](crate::yaml::DEEP_DOCUMENT_STACK) in a debug \
           build.\n\n\
           Build one with [`Schema::new`]: a minor version may add a field."
)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Schema {
    #[serde(rename = "type")]
    pub schema_type: SchemaType,
    /// The data-semantic hint (OpenAPI `format`): an OPEN vocabulary.
    /// Known values refine the field type (`date-time`, `date`, `image`
    /// on strings; `currency`, `percentage`, `quantity` on numbers);
    /// unknown values are generation hints (e.g. `person-name`) and
    /// leave the base type untouched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Designer/AI sample value (OpenAPI `example`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<serde_json::Value>,
    /// Declared value set (JSON Schema `enum`): at most
    /// [`MAX_ENUM_VALUES`] values unless the reader is given another
    /// limit. Each entry is a bare value or a [`LabeledEnumValue`]
    /// carrying that value's display label.
    #[serde(
        rename = "enum",
        default,
        deserialize_with = "written",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<EnumEntry>"))]
    pub enum_values: Option<Vec<EnumEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_items: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_items: Option<u64>,
    /// Required child keys (objects only). A key is satisfied by any
    /// present, non-`null` value, an empty string included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    /// Child schemas (objects only). Iteration order is sorted; display
    /// order is the GUI's own (order-preserving) parse, not the engine's.
    #[serde(
        default,
        deserialize_with = "nesting::properties",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub properties: BTreeMap<String, Schema>,
    /// The element schema (arrays only).
    #[serde(
        default,
        deserialize_with = "nesting::items",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Schema"))]
    pub items: Option<Box<Schema>>,
    /// The field's own currency code override (`currency` format).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<u32>,
    /// Semantic unit key (`item`, …); display words live in the locale
    /// layer, never here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The field's blank-form default: drawn verbatim when a binding to
    /// it resolves to an absent/`null`/`""` value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The field's default DISPLAY variant (applied when the placement
    /// picks nothing) — distinct from the data-semantic `format`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_format: Option<String>,
    /// Declared display variants (the GUI format selector): at most
    /// [`MAX_DISPLAY_FORMATS`] unless the reader is given another limit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub display_formats: Vec<FormatVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_style: Option<serde_json::Value>,
}

impl Schema {
    /// A schema of this type with every other field unset or empty. Set them
    /// after.
    pub fn new(schema_type: SchemaType) -> Self {
        Schema {
            schema_type,
            format: None,
            title: None,
            description: None,
            example: None,
            enum_values: None,
            min_length: None,
            max_length: None,
            minimum: None,
            maximum: None,
            min_items: None,
            max_items: None,
            required: Vec::new(),
            properties: BTreeMap::new(),
            items: None,
            currency: None,
            precision: None,
            unit: None,
            placeholder: None,
            display_format: None,
            display_formats: Vec::new(),
            recommended_style: None,
        }
    }
}

/// Reads a key that is written, so that one with no value is refused as it is
/// at the other lists and mappings. An `Option` alone would take it as a key
/// that is not there, and the check it declares would be silently off.
fn written<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// A named display-format variant a field supports.
#[cfg_attr(
    doc,
    doc = "\nBuild one with [`FormatVariant::new`]: a minor version may add a field."
)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct FormatVariant {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl FormatVariant {
    /// The variant `id`, without a label.
    pub fn new(id: impl Into<String>) -> Self {
        FormatVariant {
            id: id.into(),
            label: None,
        }
    }
}

/// The JSON-Schema base types the engine understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum SchemaType {
    String,
    Number,
    Integer,
    Boolean,
    Object,
    Array,
}

impl SchemaType {
    /// The wire spelling, for diagnostics.
    pub fn as_str(self) -> &'static str {
        match self {
            SchemaType::String => "string",
            SchemaType::Number => "number",
            SchemaType::Integer => "integer",
            SchemaType::Boolean => "boolean",
            SchemaType::Object => "object",
            SchemaType::Array => "array",
        }
    }
}
