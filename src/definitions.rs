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
use crate::yaml::{Document, Limits};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod limits;
#[cfg(doctest)]
mod outside;
mod schema;
mod shape;
#[cfg(test)]
mod tests;

pub use limits::{
    MAX_DISPLAY_FORMATS, MAX_ENUM_VALUES, MAX_KEY_PATH, MAX_SCHEMA_DEPTH, MAX_SCHEMA_NODES,
    SchemaLimits,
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
           `enum` and the formats of a `displayFormats` ([`SchemaLimits`]) are \
           checked there, not by this type's `Deserialize`: \
           a `Definitions` read with `serde` directly has none of them, nor the checks \
           that the root is `type: object` and that each key sits on a type it applies to. \
           Such a read only refuses a schema nested deeper than 64 levels \
           ([`SchemaLimits::MOST_DEPTH`]).\n\n\
           Build one with [`Definitions::new`]: a minor version may add a field."
)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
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

impl Definitions {
    /// Definitions that declare nothing: `type: object`, and every other field
    /// empty. Set the fields after.
    ///
    /// ```
    /// use docdefs::{Definitions, Schema, SchemaType};
    ///
    /// let mut code = Schema::new(SchemaType::String);
    /// code.max_length = Some(10);
    /// let mut definitions = Definitions::new();
    /// definitions.properties.insert("code".into(), code);
    /// ```
    pub fn new() -> Self {
        Definitions {
            version: None,
            schema_type: SchemaType::Object,
            title: None,
            description: None,
            required: Vec::new(),
            properties: BTreeMap::new(),
        }
    }
}

/// [`Definitions::new`].
impl Default for Definitions {
    fn default() -> Self {
        Self::new()
    }
}

/// Parses definitions from YAML (or JSON, which is a YAML subset): refuses
/// non-finite numbers, locates structural errors to their field path, and
/// enforces the schema caps.
///
/// It reads under the default [`Limits`] and [`SchemaLimits`];
/// [`parse_definitions_with`] takes others.
pub fn parse_definitions(input: &str) -> Result<Definitions, Error> {
    parse_definitions_with(input, &Limits::default(), &SchemaLimits::default())
}

/// [`parse_definitions`], with the document read under the limits of `document`
/// and its schema checked against those of `schema`.
pub fn parse_definitions_with(
    input: &str,
    document: &Limits,
    schema: &SchemaLimits,
) -> Result<Definitions, Error> {
    read_definitions_with(
        &read::document_with(input, "definitions", document)?,
        schema,
    )
}

/// [`parse_definitions`] over a document that [`crate::yaml::parse`] has
/// already read, for a caller that also looks at its tree.
pub fn read_definitions(doc: &Document<'_>) -> Result<Definitions, Error> {
    read_definitions_with(doc, &SchemaLimits::default())
}

/// [`read_definitions`] with the schema checked against the limits of `schema`.
/// The typed read is under the limits the document was read with.
pub fn read_definitions_with(
    doc: &Document<'_>,
    schema: &SchemaLimits,
) -> Result<Definitions, Error> {
    shape::check_depth(doc.tree(), schema)?;
    let defs: Definitions = read::typed(doc, "definitions")?;
    shape::check_shape(&defs, schema)?;
    Ok(defs)
}
