//! The limit on the length of a key path, through `parse_definitions`. A path
//! is spelled as a finding's key is: names joined with `.`, `items` left out.

use super::super::*;
use super::parse_definitions;
use crate::{Echo, Limit};

/// A string property under `name`, in the explicit `? key` form, which YAML
/// reads at any length.
fn leaf(name: &str) -> String {
    format!("{{ ? \"{name}\" : {{ type: string }} }}")
}

/// An object holding one string property `name`, under `parent`.
fn inside(parent: &str, name: &str) -> String {
    format!(
        "type: object\nproperties:\n  ? \"{parent}\"\n  : {{ type: object, properties: {} }}\n",
        leaf(name)
    )
}

/// A string property `name` in the row of the array `rows`.
fn in_a_row(name: &str) -> String {
    format!(
        "type: object\nproperties:\n  rows: {{ type: array, items: {{ type: object, properties: {} }} }}\n",
        leaf(name)
    )
}

fn single(name: &str) -> String {
    format!("type: object\nproperties: {}\n", leaf(name))
}

fn read(yaml: &str) {
    parse_definitions(yaml).expect("a path of 1,000 characters is read");
}

/// The whole refusal of a path over the limit; `path` is the schema path as far as an echo holds it.
fn refused(yaml: &str, path: String) {
    // Every case is one character over.
    let over = (Limit::KeyPath, 1000, Some(1001));
    refused_for(
        yaml,
        path,
        over,
        "a key path is longer than 1000 characters",
    );
}

fn refused_for(
    yaml: &str,
    path: String,
    (limit, most, given): (Limit, usize, Option<usize>),
    why: &str,
) {
    let err = parse_definitions(yaml).map(|_| ());
    assert_eq!(
        err,
        Err(Error::OverLimit {
            what: "definitions",
            limit,
            most,
            given,
            // Not `Echo::from`, which would cut the `…` of a path that is cut.
            path: Some(Echo::clipped_to(&path, 201)),
            line: 0,
            column: 0,
            message: why.into(),
        })
    );
}

#[test]
fn one_name() {
    read(&single(&"a".repeat(1000)));
    refused(
        &single(&"a".repeat(1001)),
        format!("properties.{}…", "a".repeat(189)),
    );
}

#[test]
fn two_names_and_the_dot_between_them() {
    let parent = "p".repeat(500);
    read(&inside(&parent, &"c".repeat(499)));
    refused(
        &inside(&parent, &"c".repeat(500)),
        format!("properties.{}…", "p".repeat(189)),
    );
}

#[test]
fn a_name_in_the_row_of_an_array_leaves_items_out() {
    read(&in_a_row(&"b".repeat(995)));
    refused(
        &in_a_row(&"b".repeat(996)),
        format!("properties.rows.items.properties.{}…", "b".repeat(167)),
    );
}

#[test]
fn characters_are_counted_not_bytes() {
    read(&single(&"あ".repeat(1000)));
    refused(
        &single(&"あ".repeat(1001)),
        format!("properties.{}…", "あ".repeat(189)),
    );
}

#[test]
fn a_name_spelled_items_is_counted() {
    read(&inside("items", &"c".repeat(994)));
    refused(
        &inside("items", &"c".repeat(995)),
        format!("properties.items.properties.{}…", "c".repeat(172)),
    );
}

#[test]
fn an_empty_name_still_has_its_dot() {
    read(&inside("", &"c".repeat(999)));
    refused(
        &inside("", &"c".repeat(1000)),
        format!("properties..properties.{}…", "c".repeat(177)),
    );
}

#[test]
fn a_path_does_not_hold_the_names_beside_it() {
    let yaml = format!(
        "type: object\nproperties:\n  ? \"{}\"\n  : {{ type: object, properties: {} }}\n  ? \"{}\"\n  : {{ type: string }}\n",
        "a".repeat(600),
        leaf(&"b".repeat(399)),
        "c".repeat(1000),
    );
    read(&yaml);
}

#[test]
fn a_second_child_still_counts_its_parent() {
    let beside = |name: &str| {
        format!(
            "type: object\nproperties:\n  ? \"{}\"\n  : type: object\n    properties:\n      a: {{ type: string }}\n      ? \"{name}\"\n      : {{ type: string }}\n",
            "p".repeat(500),
        )
    };
    read(&beside(&"c".repeat(499)));
    refused(
        &beside(&"c".repeat(500)),
        format!("properties.{}…", "p".repeat(189)),
    );
}

/// An `enum` of 257 values, one over its own limit.
fn long_enum() -> String {
    format!("{{ type: integer, enum: [{}] }}", vec!["1"; 257].join(", "))
}

#[test]
fn the_length_is_refused_before_the_enum_of_the_node_and_before_its_children() {
    let name = "a".repeat(1001);
    let path = format!("properties.{}…", "a".repeat(189));
    refused(
        &format!(
            "type: object\nproperties:\n  ? \"{name}\"\n  : {}\n",
            long_enum()
        ),
        path.clone(),
    );
    refused(
        &format!(
            "type: object\nproperties:\n  ? \"{name}\"\n  : {{ type: object, properties: {{ b: {} }} }}\n",
            long_enum()
        ),
        path,
    );
}

#[test]
fn the_number_of_nodes_is_refused_before_the_length() {
    let mut yaml = String::from("type: object\nproperties:\n");
    for i in 0..4096 {
        yaml.push_str(&format!("  a{i}: {{ type: string }}\n"));
    }
    let name = "z".repeat(1001);
    yaml.push_str(&format!("  ? \"{name}\"\n  : {{ type: string }}\n"));
    refused_for(
        &yaml,
        format!("properties.{}…", "z".repeat(189)),
        (Limit::SchemaNodes, 4096, None),
        "definitions declare more than 4096 schema nodes",
    );
}
