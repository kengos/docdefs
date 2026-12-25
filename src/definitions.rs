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

use crate::error::{self, Error};
use crate::yaml::{Document, NullAsEmpty};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod schema;
mod shape;
#[cfg(test)]
mod tests;

pub use schema::{
    EnumEntry, FieldType, FormatVariant, LabeledEnumValue, MAX_ENUM_VALUES, MAX_SCHEMA_DEPTH,
    MAX_SCHEMA_NODES, Schema, SchemaType,
};

/// Top-level definitions document: the root object schema. Unknown keys
/// are parse errors (like the template wire): a mistyped top-level key is
/// loud, not a silently dropped dictionary that would flood every binding
/// with `unknown_data_key`.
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
    /// Required top-level keys (present and non-`null` in params).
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
///
/// Also returns the path of each key with no value, `~` or `null` where a
/// list or a mapping belongs. It is read as an empty one; a caller that wants
/// to warn about it, or to refuse it, has what it needs.
pub fn parse_definitions(input: &str) -> Result<(Definitions, Vec<NullAsEmpty>), Error> {
    read_definitions(&error::document(input, "definitions")?)
}

/// [`parse_definitions`] over a document that [`crate::yaml::parse`] has
/// already read, for a caller that also looks at its tree.
pub fn read_definitions(doc: &Document<'_>) -> Result<(Definitions, Vec<NullAsEmpty>), Error> {
    shape::check_depth(doc.tree())?;
    let (defs, nulls) = error::typed(doc, "definitions")?;
    shape::check_shape(&defs)?;
    Ok((defs, nulls))
}
