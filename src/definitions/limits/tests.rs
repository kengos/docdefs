//! The default limits, and that a schema is checked against the limits it is
//! given: each lowered one refuses a small schema, and the refusal names its
//! value. (`raised.rs` has the limits above the defaults.)

mod one_key;
mod raised;

use super::SchemaLimits;
use crate::definitions::{parse_definitions, parse_definitions_with, read_definitions_with};
use crate::echo::Echo;
use crate::{Definitions, Error, Limit, LimitError, read, yaml};

fn read_under(yaml: &str, limits: SchemaLimits) -> Result<Definitions, Error> {
    parse_definitions_with(yaml, &yaml::Limits::default(), &limits)
}

fn of_depth(levels: usize) -> SchemaLimits {
    SchemaLimits::default()
        .with_depth(levels)
        .expect("at most 64")
}

fn reads(yaml: &str, limits: SchemaLimits) {
    read_under(yaml, limits).expect("the limit itself is read");
}

/// The refusal of a schema over `limit`, which is `most`, located at the path `at`.
fn over_limit(
    (limit, most, given): (Limit, usize, Option<usize>),
    at: &str,
    message: &str,
) -> Error {
    Error::OverLimit {
        what: "definitions",
        limit,
        most,
        given,
        path: Some(Echo::from(at)),
        line: 0,
        column: 0,
        message: Echo::from(message),
    }
}

/// Asserts the whole refusal of `yaml` under `limits`, `over` one of them; the
/// default limits read it.
fn refused(
    yaml: &str,
    limits: SchemaLimits,
    over: (Limit, usize, Option<usize>),
    at: &str,
    reason: &str,
) {
    parse_definitions(yaml).expect("the default limits read it");
    let err = read_under(yaml, limits).map(|_| ());
    assert_eq!(err, Err(over_limit(over, at, reason)));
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
fn each_limit_is_set_alone() {
    let limits = SchemaLimits::default()
        .with_depth(1)
        .expect("at most 64")
        .with_nodes(2)
        .with_enum_values(3)
        .with_display_formats(4)
        .with_key_path(5);
    assert_eq!(limits.depth(), 1);
    assert_eq!(limits.nodes(), 2);
    assert_eq!(limits.enum_values(), 3);
    assert_eq!(limits.display_formats(), 4);
    assert_eq!(limits.key_path(), 5);
}

#[test]
fn a_depth_past_the_most_it_can_be_is_refused() {
    for levels in [0, 64] {
        let limits = SchemaLimits::default().with_depth(levels);
        assert_eq!(limits.map(|limits| limits.depth()), Ok(levels));
    }
    let of = |given| LimitError {
        limit: Limit::SchemaDepth,
        given,
        most: 64,
    };
    assert_eq!(SchemaLimits::default().with_depth(65), Err(of(65)));
    assert_eq!(
        SchemaLimits::default().with_depth(usize::MAX),
        Err(of(usize::MAX))
    );
    assert_eq!(
        of(65).to_string(),
        "the limit `schema_depth` is 65, over the most it can be, 64"
    );
}

/// The most is not the default.
#[test]
fn the_most_the_depth_can_be_is_a_public_number() {
    assert_eq!(SchemaLimits::MOST_DEPTH, 64);
    assert_eq!(crate::MAX_SCHEMA_DEPTH, 16);
    let limits = SchemaLimits::default().with_depth(SchemaLimits::MOST_DEPTH);
    assert_eq!(limits.map(|limits| limits.depth()), Ok(64));
    let refused = SchemaLimits::default().with_depth(SchemaLimits::MOST_DEPTH + 1);
    assert_eq!(refused.map_err(|error| error.most), Err(64));
}

/// The limits of the document and the limits of its schema are two sets, and a
/// document that is already read is checked against the second.
#[test]
fn the_document_and_its_schema_each_have_their_limits() {
    let lowered = yaml::Limits::default().with_nodes(4);
    let schema = of_depth(1);
    let refused = |refused: Result<Definitions, Error>| match refused.map(|_| ()) {
        Err(Error::OverLimit { limit, most, .. }) => (limit, most),
        other => panic!("{other:?}"),
    };
    // The document is read first.
    assert_eq!(
        refused(parse_definitions_with(AB_C, &lowered, &schema)),
        (Limit::Nodes, 4)
    );
    let doc = read::document(AB_C, "definitions").expect("the default limits read it");
    assert_eq!(
        refused(read_definitions_with(&doc, &schema)),
        (Limit::SchemaDepth, 1)
    );
    read_definitions_with(&doc, &of_depth(2)).expect("the limit itself is read");
}

#[test]
fn a_lowered_depth_refuses_a_schema_one_level_deeper() {
    reads(AB_C, of_depth(2));
    refused(
        AB_C,
        of_depth(1),
        (Limit::SchemaDepth, 1, None),
        "properties.ab.properties.c",
        "schema nests deeper than 1 levels",
    );
}

#[test]
fn a_lowered_depth_counts_the_items_of_an_array() {
    refused(
        "type: object\nproperties:\n  rows: { type: array, items: { type: string } }\n",
        of_depth(1),
        (Limit::SchemaDepth, 1, None),
        "properties.rows.items",
        "schema nests deeper than 1 levels",
    );
}

#[test]
fn a_lowered_number_of_nodes_refuses_a_schema_of_more() {
    let of = |most| SchemaLimits::default().with_nodes(most);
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
    let of = |most| SchemaLimits::default().with_enum_values(most);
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
    let of = |most| SchemaLimits::default().with_display_formats(most);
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
    let of = |most| SchemaLimits::default().with_key_path(most);
    reads(AB_C, of(4));
    refused(
        AB_C,
        of(3),
        (Limit::KeyPath, 3, Some(4)),
        "properties.ab.properties.c",
        "a key path is longer than 3 characters",
    );
}
