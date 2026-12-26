//! What a schema expects of params, in the form the check looks it up in: a
//! tree of the schema's own shape, built once before the params are walked.

use crate::definitions::{Definitions, Schema};
use std::collections::{BTreeMap, BTreeSet};

/// What one value is checked against.
pub struct Expected<'a> {
    pub schema: &'a Schema,
    pub fields: Fields<'a>,
    /// Of each element of an array.
    pub items: Option<Box<Expected<'a>>>,
}

/// The keys of an object.
pub struct Fields<'a> {
    pub required: Required<'a>,
    pub properties: BTreeMap<&'a str, Expected<'a>>,
}

/// The required keys, each once: in the order the schema lists them, and to
/// look one up. A key with no property is one of them too.
pub struct Required<'a> {
    pub in_order: Vec<&'a str>,
    pub names: BTreeSet<&'a str>,
}

impl<'a> Fields<'a> {
    pub fn of_root(defs: &'a Definitions) -> Self {
        Self::new(&defs.required, &defs.properties)
    }

    fn new(required: &'a [String], properties: &'a BTreeMap<String, Schema>) -> Self {
        Self {
            required: Required::new(required),
            properties: properties
                .iter()
                .map(|(name, schema)| (name.as_str(), Expected::new(schema)))
                .collect(),
        }
    }
}

impl<'a> Expected<'a> {
    fn new(schema: &'a Schema) -> Self {
        Self {
            schema,
            fields: Fields::new(&schema.required, &schema.properties),
            items: schema
                .items
                .as_deref()
                .map(|items| Box::new(Self::new(items))),
        }
    }
}

impl<'a> Required<'a> {
    fn new(listed: &'a [String]) -> Self {
        let mut names = BTreeSet::new();
        let in_order = listed
            .iter()
            .map(String::as_str)
            .filter(|name| names.insert(*name))
            .collect();
        Self { in_order, names }
    }
}
