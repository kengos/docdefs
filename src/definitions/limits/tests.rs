//! The default limits, and that a schema is checked against the limits it is
//! given: each lowered one refuses a small schema, and the refusal names its
//! value.

use super::SchemaLimits;
use crate::definitions::{parse_definitions, read_within};
use crate::echo::Echo;
use crate::{Definitions, Error, Limit, read};

fn read_under(yaml: &str, limits: SchemaLimits) -> Result<Definitions, Error> {
    let doc = read::document(yaml, "definitions").expect("the YAML door reads it");
    read_within(&doc, &limits)
}

fn reads(yaml: &str, limits: SchemaLimits) {
    read_under(yaml, limits).expect("the limit itself is read");
}

/// Asserts the whole refusal of `yaml` under `limits`, over `limit`; the
/// default limits read it.
fn refused(
    yaml: &str,
    limits: SchemaLimits,
    (limit, most, given): (Limit, usize, Option<usize>),
    at: &str,
    reason: &str,
) {
    parse_definitions(yaml).expect("the default limits read it");
    let err = read_under(yaml, limits).map(|_| ());
    assert_eq!(
        err,
        Err(Error::OverLimit {
            what: "definitions",
            limit,
            most,
            given,
            path: Some(Echo::from(at)),
            line: 0,
            column: 0,
            message: Echo::from(reason),
        })
    );
}

/// An object `ab` that holds a string `c`: two levels, two nodes, and a key
/// path of four characters.
const AB_C: &str =
    "type: object\nproperties:\n  ab: { type: object, properties: { c: { type: string } } }\n";

/// A string property `code` with `key` beside its type.
fn code(key: &str) -> String {
    format!("type: object\nproperties:\n  code: {{ type: string, {key} }}\n")
}

#[test]
fn the_defaults_are_the_documented_numbers() {
    let limits = SchemaLimits::default();
    assert_eq!(limits.depth(), 16);
    assert_eq!(limits.nodes(), 4_096);
    assert_eq!(limits.enum_values(), 256);
    assert_eq!(limits.display_formats(), 256);
    assert_eq!(limits.key_path(), 1_000);
}

#[test]
fn a_lowered_depth_refuses_a_schema_one_level_deeper() {
    let of = |depth| SchemaLimits {
        depth,
        ..SchemaLimits::default()
    };
    reads(AB_C, of(2));
    refused(
        AB_C,
        of(1),
        (Limit::SchemaDepth, 1, None),
        "properties.ab.properties.c",
        "schema nests deeper than 1 levels",
    );
}

#[test]
fn a_lowered_depth_counts_the_items_of_an_array() {
    let limits = SchemaLimits {
        depth: 1,
        ..SchemaLimits::default()
    };
    refused(
        "type: object\nproperties:\n  rows: { type: array, items: { type: string } }\n",
        limits,
        (Limit::SchemaDepth, 1, None),
        "properties.rows.items",
        "schema nests deeper than 1 levels",
    );
}

#[test]
fn a_lowered_number_of_nodes_refuses_a_schema_of_more() {
    let of = |nodes| SchemaLimits {
        nodes,
        ..SchemaLimits::default()
    };
    let yaml = "type: object\nproperties:\n  a: { type: string }\n  b: { type: string }\n  c: { type: string }\n";
    reads(yaml, of(3));
    refused(
        yaml,
        of(2),
        (Limit::SchemaNodes, 2, None),
        "properties.c",
        "definitions declare more than 2 schema nodes",
    );
}

#[test]
fn a_lowered_number_of_enum_values_refuses_a_longer_list() {
    let of = |enum_values| SchemaLimits {
        enum_values,
        ..SchemaLimits::default()
    };
    let yaml = code("enum: [a, b, c]");
    reads(&yaml, of(3));
    refused(
        &yaml,
        of(2),
        (Limit::EnumValues, 2, Some(3)),
        "properties.code",
        "`enum` lists more than 2 values",
    );
}

#[test]
fn a_lowered_number_of_display_formats_refuses_a_longer_list() {
    let of = |display_formats| SchemaLimits {
        display_formats,
        ..SchemaLimits::default()
    };
    let yaml = code("displayFormats: [{ id: a }, { id: b }, { id: c }]");
    reads(&yaml, of(3));
    refused(
        &yaml,
        of(2),
        (Limit::DisplayFormats, 2, Some(3)),
        "properties.code",
        "`displayFormats` lists more than 2 formats",
    );
}

#[test]
fn a_lowered_key_path_refuses_a_longer_one() {
    let of = |key_path| SchemaLimits {
        key_path,
        ..SchemaLimits::default()
    };
    reads(AB_C, of(4));
    refused(
        AB_C,
        of(3),
        (Limit::KeyPath, 3, Some(4)),
        "properties.ab.properties.c",
        "a key path is longer than 3 characters",
    );
}
