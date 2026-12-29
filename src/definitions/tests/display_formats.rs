//! The limit on the number of `displayFormats` of one field, through
//! `parse_definitions`.

use super::parse_definitions;
use crate::{Error, Limit};

/// A string schema with `count` display formats.
fn field(count: usize) -> String {
    let formats: Vec<String> = (0..count).map(|i| format!("{{ id: f{i} }}")).collect();
    format!(
        "{{ type: string, displayFormats: [{}] }}",
        formats.join(", ")
    )
}

fn total(schema: &str) -> String {
    format!("type: object\nproperties:\n  total: {schema}\n")
}

/// The whole refusal, over `limit` with 257 of what it allows 256 of.
fn refused_for(limit: Limit, yaml: &str, path: &str, why: &str) {
    assert_eq!(
        parse_definitions(yaml).map(|_| ()),
        Err(Error::OverLimit {
            what: "definitions",
            limit,
            most: 256,
            given: Some(257),
            path: Some(path.into()),
            line: 0,
            column: 0,
            message: why.into(),
        })
    );
}

fn refused(yaml: &str, path: &str, why: &str) {
    refused_for(Limit::DisplayFormats, yaml, path, why);
}

const TOO_MANY: &str = "`displayFormats` lists more than 256 formats";

#[test]
fn a_field_holds_256_formats_and_no_more() {
    let defs = parse_definitions(&total(&field(256))).expect("256 formats are read");
    assert_eq!(defs.properties["total"].display_formats.len(), 256);
    refused(&total(&field(257)), "properties.total", TOO_MANY);
}

#[test]
fn a_repeated_id_is_counted() {
    let formats = vec!["{ id: a }"; 257].join(", ");
    refused(
        &total(&format!("{{ type: string, displayFormats: [{formats}] }}")),
        "properties.total",
        TOO_MANY,
    );
}

#[test]
fn a_field_in_the_row_of_an_array_has_the_same_limit() {
    let rows = |count| {
        format!(
            "type: object\nproperties:\n  rows: {{ type: array, items: {{ type: object, properties: {{ total: {} }} }} }}\n",
            field(count)
        )
    };
    parse_definitions(&rows(256)).expect("256 formats are read");
    refused(
        &rows(257),
        "properties.rows.items.properties.total",
        TOO_MANY,
    );
}

#[test]
fn the_enum_of_the_field_is_refused_first() {
    let schema = field(257).replace(
        "type: string",
        &format!("type: string, enum: [{}]", vec!["a"; 257].join(", ")),
    );
    refused_for(
        Limit::EnumValues,
        &total(&schema),
        "properties.total",
        "`enum` lists more than 256 values",
    );
}

#[test]
fn the_elements_of_an_array_have_the_same_limit() {
    let rows = |count| {
        format!(
            "type: object\nproperties:\n  rows: {{ type: array, items: {} }}\n",
            field(count)
        )
    };
    parse_definitions(&rows(256)).expect("256 formats are read");
    refused(&rows(257), "properties.rows.items", TOO_MANY);
}

#[test]
fn the_formats_are_refused_before_the_required_and_the_children_of_the_field() {
    refused(
        &total(&field(257).replace("type: string", "type: string, required: [x]")),
        "properties.total",
        TOO_MANY,
    );
    let child = format!(
        "type: object, properties: {{ a: {{ type: string, enum: [{}] }} }}",
        vec!["a"; 257].join(", ")
    );
    refused(
        &total(&field(257).replace("type: string", &child)),
        "properties.total",
        TOO_MANY,
    );
}
