//! Limits of a schema raised above their defaults: each reads a schema at exactly
//! its value, which the default refuses, and refuses one past it.

use super::{SchemaLimits, code, of_depth, over_limit, read_under};
use crate::definitions::parse_definitions;
use crate::{Definitions, Error, Finding, Limit, check_params_within, parse_params};

/// Reads `at` under `limits`, over whose `limit` the default refuses it, and
/// checks the whole refusal of `past` for the same limit, which is `most`: the path
/// it is `located` at and its message.
fn raised(
    at: &str,
    past: &str,
    limits: SchemaLimits,
    (limit, most, given): (Limit, usize, Option<usize>),
    located: &str,
    message: &str,
) -> Definitions {
    let refused = parse_definitions(at).map(|_| ());
    assert!(
        matches!(&refused, Err(Error::OverLimit { limit: by, .. }) if *by == limit),
        "{refused:?}"
    );
    assert_eq!(
        read_under(past, limits).map(|_| ()),
        Err(over_limit((limit, most, given), located, message))
    );
    read_under(at, limits).expect("the raised limit reads it")
}

#[test]
fn a_raised_depth() {
    // `items` in `items`: a level each.
    let of = |depth: usize| {
        format!(
            "type: object\nproperties:\n  a: {}{{ type: string }}{}\n",
            "{ type: array, items: ".repeat(depth - 1),
            " }".repeat(depth - 1)
        )
    };
    raised(
        &of(17),
        &of(18),
        of_depth(17),
        (Limit::SchemaDepth, 17, None),
        &format!("properties.a{}", ".items".repeat(17)),
        "schema nests deeper than 17 levels",
    );
}

#[test]
fn a_raised_number_of_nodes() {
    let of = |nodes: usize| {
        let mut yaml = String::from("type: object\nproperties:\n");
        for i in 0..nodes {
            yaml.push_str(&format!("  k{i}: {{ type: string }}\n"));
        }
        yaml
    };
    let limits = SchemaLimits::default().with_nodes(5_000);
    raised(
        &of(5_000),
        &of(5_001),
        limits,
        (Limit::SchemaNodes, 5_000, None),
        // The last in the order of the names.
        "properties.k999",
        "definitions declare more than 5000 schema nodes",
    );
    let defs = read_under(&of(4_097), limits).expect("under the raised limit");
    assert_eq!(defs.properties.len(), 4_097);
}

#[test]
fn a_raised_number_of_enum_values() {
    let of = |values: usize| {
        let values: Vec<String> = (1..=values).map(|i| format!("v{i}")).collect();
        code(&format!("enum: [{}]", values.join(", ")))
    };
    let defs = raised(
        &of(300),
        &of(301),
        SchemaLimits::default().with_enum_values(300),
        (Limit::EnumValues, 300, Some(301)),
        "properties.code",
        "`enum` lists more than 300 values",
    );
    // Params are checked against every value, those past the default too.
    let found = |params: &str| {
        let params = parse_params(params).expect("params");
        let mut found = Vec::new();
        let checked = check_params_within(&defs, &params, 10, &mut |finding| found.push(finding));
        assert_eq!(checked.unreported, 0);
        found
    };
    assert_eq!(found("code: v257"), []);
    assert_eq!(found("code: v300"), []);
    assert_eq!(
        found("code: v301"),
        [Finding::EnumMismatch { key: "code".into() }]
    );
}

#[test]
fn a_raised_number_of_display_formats() {
    let of = |formats: usize| {
        let formats: Vec<String> = (1..=formats).map(|i| format!("{{ id: f{i} }}")).collect();
        code(&format!("displayFormats: [{}]", formats.join(", ")))
    };
    let defs = raised(
        &of(300),
        &of(301),
        SchemaLimits::default().with_display_formats(300),
        (Limit::DisplayFormats, 300, Some(301)),
        "properties.code",
        "`displayFormats` lists more than 300 formats",
    );
    assert_eq!(defs.properties["code"].display_formats.len(), 300);
}

#[test]
fn a_raised_key_path() {
    let of = |characters: usize| {
        format!(
            "type: object\nproperties:\n  {}: {{ type: string }}\n",
            "k".repeat(characters)
        )
    };
    raised(
        &of(1_001),
        &of(1_002),
        SchemaLimits::default().with_key_path(1_001),
        (Limit::KeyPath, 1_001, Some(1_002)),
        &format!("properties.{}", "k".repeat(1_002)),
        "a key path is longer than 1001 characters",
    );
}

#[test]
fn the_largest_numbers_read_a_schema_as_the_defaults_do() {
    let most = of_depth(64)
        .with_nodes(usize::MAX)
        .with_enum_values(usize::MAX)
        .with_display_formats(usize::MAX)
        .with_key_path(usize::MAX);
    let yaml = code("enum: [a, b], displayFormats: [{ id: x }]");
    let shown = |read: Result<Definitions, Error>| format!("{read:?}");
    assert_eq!(
        shown(read_under(&yaml, most)),
        shown(parse_definitions(&yaml))
    );
}
