//! `definitions` — the data dictionary of a document's params.
//!
//! Definitions are *not* required at render time; they enrich validation
//! (do bound keys exist? do the params match the declared shapes?) and let
//! a renderer know a field's type without guessing from the JSON value.
//!
//! The wire is an OpenAPI-style schema isomorphic to the params JSON:
//! `type: object` + `properties` at the root, `type: array` + `items` for
//! table/repeat/list sources, JSON-Schema constraint keys
//! (`required`/`minLength`/`minimum`/`enum`/…), `format` as the OPEN
//! data-semantic vocabulary, and `displayFormat`/`displayFormats` for the
//! presentation variants.

use crate::error::Error;
use crate::read;
use crate::yaml::Document;
use limits::SchemaLimits;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod limits;
mod schema;
mod shape;
#[cfg(test)]
mod tests;

pub use limits::{
    MAX_DISPLAY_FORMATS, MAX_ENUM_VALUES, MAX_KEY_PATH, MAX_SCHEMA_DEPTH, MAX_SCHEMA_NODES,
};
pub use schema::{EnumEntry, FieldType, FormatVariant, LabeledEnumValue, Schema, SchemaType};

/// Top-level definitions document: the root object schema. Unknown keys
/// are parse errors (like the template wire): a mistyped top-level key is
/// loud, not a silently dropped dictionary that would flood every binding
/// with `unknown_data_key`.
// `cfg_attr(doc, …)`: for the readers of the Rust docs only. A plain doc
// comment would also go into the JSON Schema's description.
#[cfg_attr(
    doc,
    doc = "\nRead a document with [`parse_definitions`]. The limits on its depth, its \
           number of schema nodes, the length of its key paths, the values of an \
           `enum` and the formats of a `displayFormats` ([`MAX_SCHEMA_DEPTH`], \
           [`MAX_SCHEMA_NODES`], [`MAX_KEY_PATH`], [`MAX_ENUM_VALUES`], \
           [`MAX_DISPLAY_FORMATS`]) are checked there, not by this type's `Deserialize`: \
           a `Definitions` read with `serde` directly has none of them, nor the checks \
           that the root is `type: object` and that each key sits on a type it applies to."
)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Definitions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Must be `object` — checked after parse so the error names the key.
    #[serde(rename = "type")]
    pub schema_type: SchemaType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Required top-level keys. A key is satisfied by any present,
    /// non-`null` value, an empty string included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    /// The top-level properties: scalar fields, object groups, and array
    /// (table/repeat/list) sources — binding keys are the dotted paths.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, Schema>,
}

/// Parses definitions from YAML (or JSON, which is a YAML subset): refuses
/// non-finite numbers, locates structural errors to their field path, and
/// enforces the schema caps.
pub fn parse_definitions(input: &str) -> Result<Definitions, Error> {
    read_definitions(&read::document(input, "definitions")?)
}

/// [`parse_definitions`] over a document that [`crate::yaml::parse`] has
/// already read, for a caller that also looks at its tree.
pub fn read_definitions(doc: &Document<'_>) -> Result<Definitions, Error> {
    read_within(doc, &SchemaLimits::default())
}

/// [`read_definitions`] under `limits`.
fn read_within(doc: &Document<'_>, limits: &SchemaLimits) -> Result<Definitions, Error> {
    shape::check_depth(doc.tree(), limits)?;
    let defs: Definitions = read::typed(doc, "definitions")?;
    shape::check_shape(&defs, limits)?;
    Ok(defs)
}
