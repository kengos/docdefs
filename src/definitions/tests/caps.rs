//! Hostile-input caps and structural-key checks on the schema walk.

use super::super::*;
use super::parse_definitions;
use crate::echo::Echo;
use crate::{Error, Limit};

/// A chain of `depth` nested objects ending in one string leaf.
fn nested(depth: usize) -> String {
    let mut yaml = String::from("type: object\nproperties:\n");
    let mut indent = String::from("  ");
    for level in 0..depth.saturating_sub(1) {
        yaml.push_str(&format!(
            "{indent}n{level}:\n{indent}  type: object\n{indent}  properties:\n"
        ));
        indent.push_str("    ");
    }
    yaml.push_str(&format!("{indent}leaf:\n{indent}  type: string\n"));
    yaml
}

#[test]
#[allow(deprecated)] // `check_params`
fn depth_at_the_cap_parses_and_its_params_are_checked() {
    // The cap's admitted maximum must WORK downstream, not just parse: a
    // params tree mirroring the at-cap schema with a type violation at the
    // leaf is still found (and nothing overflows).
    let defs = parse_definitions(&nested(MAX_SCHEMA_DEPTH)).expect("parse at cap");
    let mut value = serde_json::json!({ "leaf": 42 });
    for level in (0..MAX_SCHEMA_DEPTH - 1).rev() {
        value = serde_json::json!({ (format!("n{level}")): value });
    }
    let mut found = Vec::new();
    crate::check_params(&defs, &value, &mut |finding| found.push(finding));
    let key = (0..15)
        .map(|level| format!("n{level}"))
        .chain(std::iter::once("leaf".to_string()))
        .collect::<Vec<_>>()
        .join(".");
    assert!(
        matches!(&found[..], [crate::Finding::TypeMismatch { key: at, .. }] if *at == key),
        "{found:?}"
    );
}

#[test]
fn depth_past_the_cap_is_an_error() {
    let err = parse_definitions(&nested(MAX_SCHEMA_DEPTH + 1)).expect_err("reject");
    let Error::OverLimit { message, .. } = &err else { panic!("{err:?}") };
    assert!(message.contains("deeper than"), "message: {message}");
}

/// `depth` schema levels chained through `key` (`properties.a` or `items`),
/// flow-style so a hostile depth stays one line.
fn chained(depth: usize, key: &str) -> String {
    let mut node = "{ type: string }".to_owned();
    for _ in 1..depth {
        node = match key {
            "items" => format!("{{ type: array, items: {node} }}"),
            _ => format!("{{ type: object, properties: {{ a: {node} }} }}"),
        };
    }
    format!("type: object\nproperties:\n  a: {node}\n")
}

fn depth_refusal(yaml: &str) -> String {
    let err = parse_definitions(yaml).expect_err("reject");
    let Error::OverLimit {
        what: "definitions",
        limit: Limit::SchemaDepth,
        most: 16,
        given: None,
        path: Some(path),
        line: 0,
        column: 0,
        message,
    } = &err
    else {
        panic!("{err:?}")
    };
    assert_eq!(message.as_str(), "schema nests deeper than 16 levels");
    path.as_str().to_owned()
}

#[test]
fn depth_is_refused_at_the_first_node_past_the_cap_along_either_key() {
    assert!(parse_definitions(&chained(MAX_SCHEMA_DEPTH, "items")).is_ok());
    let past = MAX_SCHEMA_DEPTH + 1;
    assert_eq!(
        depth_refusal(&chained(past, "items")),
        format!("properties.a{}", ".items".repeat(16))
    );
    let expected = format!("properties.a{}", ".properties.a".repeat(16));
    assert_eq!(
        depth_refusal(&chained(past, "properties")),
        Echo::from(expected).as_str()
    );
}

#[test]
fn the_first_too_deep_branch_is_the_first_in_key_order() {
    // The parsed map iterates in key order, and the refusal names the branch
    // that order reaches first — whatever order the document wrote them in.
    let deep = chained(MAX_SCHEMA_DEPTH, "items").replace("type: object\nproperties:\n  a: ", "");
    let yaml = format!(
        "type: object\nproperties:\n  b: {{ type: array, items: {deep} }}\n  a: {{ type: array, items: {deep} }}\n"
    );
    assert!(depth_refusal(&yaml).starts_with("properties.a."));
}

#[test]
fn a_tag_or_a_non_string_key_is_refused_before_the_walk() {
    // Neither can hide a level from the walk: the YAML door refuses both
    // while the tree is read.
    let deep = chained(MAX_SCHEMA_DEPTH, "items").replace("type: object\nproperties:\n  a: ", "");
    for (yaml, refusal) in [
        (
            format!("type: object\nproperties:\n  a: !t {{ type: array, items: {deep} }}\n"),
            "local YAML tags",
        ),
        (
            format!("type: object\nproperties:\n  1: {{ type: array, items: {deep} }}\n"),
            "is not a string",
        ),
    ] {
        let err = parse_definitions(&yaml).expect_err("refused");
        assert!(
            matches!(&err, Error::Located { message, .. } if message.as_str().contains(refusal)),
            "{err:?}"
        );
    }
}

#[test]
fn a_scalar_where_a_schema_belongs_nests_nothing() {
    let deep = chained(MAX_SCHEMA_DEPTH, "items").replace("type: object\nproperties:\n  a: ", "");
    let scalar =
        format!("type: object\nproperties:\n  a: 5\n  b: {{ type: array, items: {deep} }}\n");
    assert!(depth_refusal(&scalar).starts_with("properties.b.items"));
}

#[test]
fn the_deepest_schema_the_door_reads_is_refused_before_the_typed_parse() {
    // 59 levels is as deep as the YAML door's bound lets this shape go (two
    // collections a level, plus the root's and the innermost's: 2 × 59 + 1 =
    // 119). The innermost schema names a type that does not exist, which the
    // typed parse would refuse in its own words: the depth's refusal is what
    // comes back, so the typed parse never ran.
    let misspelt =
        |depth: usize| chained(depth, "properties").replace("type: string", "type: strng");
    let typed = parse_definitions(&misspelt(1)).expect_err("an unknown type");
    assert!(
        matches!(&typed, Error::Located { message, .. } if message.as_str().contains("strng")),
        "{typed:?}"
    );
    let on_a_deep_stack = |depth: usize| {
        let yaml = misspelt(depth);
        crate::yaml::on_a_deep_document_stack(move || parse_definitions(&yaml).map(|_| ()))
    };
    let deepest = on_a_deep_stack(59);
    assert!(
        matches!(&deepest, Err(Error::OverLimit { limit: Limit::SchemaDepth, message, .. }) if message.as_str().starts_with("schema nests deeper")),
        "{deepest:?}"
    );
    let past_the_door = on_a_deep_stack(60);
    assert!(
        matches!(&past_the_door, Err(Error::OverLimit { limit: Limit::Depth, message, .. }) if message.as_str().contains("the document nests deeper")),
        "{past_the_door:?}"
    );
}

#[test]
fn hostile_deep_nesting_errors_instead_of_crashing() {
    // Far past every cap: the parser layer (or the walk) must return an
    // error — never a stack overflow.
    assert!(parse_definitions(&nested(5000)).is_err());
}

#[test]
fn node_count_past_the_cap_is_an_error() {
    let mut yaml = String::from("type: object\nproperties:\n");
    for i in 0..MAX_SCHEMA_NODES {
        yaml.push_str(&format!("  k{i}:\n    type: string\n"));
    }
    // The root is not counted: this many properties is the cap itself.
    parse_definitions(&yaml).expect("the cap itself parses");
    yaml.push_str("  past:\n    type: string\n");
    let err = parse_definitions(&yaml).expect_err("reject");
    assert_eq!(
        err,
        Error::OverLimit {
            what: "definitions",
            limit: Limit::SchemaNodes,
            most: 4096,
            given: None,
            path: Some("properties.past".into()),
            line: 0,
            column: 0,
            message: "definitions declare more than 4096 schema nodes".into(),
        }
    );
    assert_eq!(
        err.to_string(),
        "definitions is over a limit at `properties.past`: definitions declare more than 4096 \
         schema nodes"
    );
}

#[test]
fn enum_list_past_the_cap_is_an_error() {
    let values: Vec<String> = (0..=MAX_ENUM_VALUES).map(|i| format!("v{i}")).collect();
    let yaml = format!(
        "type: object\nproperties:\n  status:\n    type: string\n    enum: [{}]\n",
        values.join(", ")
    );
    let err = parse_definitions(&yaml).expect_err("reject");
    assert_eq!(
        err,
        Error::OverLimit {
            what: "definitions",
            limit: Limit::EnumValues,
            most: 256,
            given: Some(257),
            path: Some("properties.status".into()),
            line: 0,
            column: 0,
            message: "`enum` lists more than 256 values".into(),
        }
    );

    // The cap itself is admitted — the boundary is what a hostile list has
    // to clear, so pin both sides of it.
    let values: Vec<String> = (0..MAX_ENUM_VALUES).map(|i| format!("v{i}")).collect();
    let yaml = format!(
        "type: object\nproperties:\n  status:\n    type: string\n    enum: [{}]\n",
        values.join(", ")
    );
    parse_definitions(&yaml).expect("the cap itself parses");
}

#[test]
fn properties_on_a_non_object_is_an_error() {
    let err = parse_definitions(
        "type: object\nproperties:\n  a:\n    type: string\n    properties:\n      b:\n        type: string\n",
    )
    .expect_err("reject");
    let Error::Located { path, message, .. } = &err else { panic!("{err:?}") };
    assert_eq!(path, "properties.a");
    assert!(
        message.contains("`properties` requires"),
        "message: {message}"
    );
}

#[test]
fn required_on_a_non_object_is_an_error() {
    let err =
        parse_definitions("type: object\nproperties:\n  a:\n    type: array\n    required: [x]\n")
            .expect_err("reject");
    let Error::Located { message, .. } = &err else { panic!("{err:?}") };
    assert!(
        message.contains("`required` requires"),
        "message: {message}"
    );
}

#[test]
fn items_on_a_non_array_is_an_error() {
    let err = parse_definitions(
        "type: object\nproperties:\n  a:\n    type: object\n    items:\n      type: string\n",
    )
    .expect_err("reject");
    let Error::Located { message, .. } = &err else { panic!("{err:?}") };
    assert!(message.contains("`items` requires"), "message: {message}");
}

#[test]
fn arrays_nest_inside_array_rows_and_inside_arrays() {
    // A row can carry a list, and an array's items can be arrays: the schema
    // stays isomorphic to the params.
    let defs = parse_definitions(
        "type: object\nproperties:\n  rows:\n    type: array\n    items:\n      type: object\n      properties:\n        name:\n          type: string\n        inner:\n          type: array\n          items:\n            type: string\n  grid:\n    type: array\n    items:\n      type: array\n      items:\n        type: number\n",
    )
    .expect("parse");
    let items = |schema: &Schema| schema.items.as_deref().expect("items").clone();
    let row = items(&defs.properties["rows"]);
    let inner = &row.properties["inner"];
    assert_eq!(items(inner).schema_type, SchemaType::String);
    let grid = items(&items(&defs.properties["grid"]));
    assert_eq!(grid.schema_type, SchemaType::Number);
}

#[test]
fn required_must_name_a_declared_property() {
    let root =
        parse_definitions("type: object\nrequired: [ghost]\nproperties:\n  a:\n    type: string\n")
            .expect_err("reject");
    let Error::Located { message, .. } = &root else { panic!("{root:?}") };
    assert!(message.contains("not a declared property"), "{message}");

    let nested = parse_definitions(
        "type: object\nproperties:\n  o:\n    type: object\n    required: [zzz]\n    properties:\n      a:\n        type: string\n",
    )
    .expect_err("reject");
    assert!(matches!(nested, Error::Located { .. }), "{nested:?}");
}

#[test]
fn a_refused_schema_is_named_by_its_whole_path() {
    let refused = |yaml: &str| {
        let err = parse_definitions(yaml).expect_err("reject");
        let Error::Located { path, .. } = &err else { panic!("{err:?}") };
        path.as_str().to_owned()
    };
    for (node, path) in [
        ("{ type: string, required: [x] }", "properties."),
        ("{ type: object, required: [x] }", "properties."),
        (
            "{ type: object, properties: { a: { type: string, required: [x] } } }",
            "properties..properties.a",
        ),
        (
            "{ type: array, items: { type: object, properties: { \"\": { type: string, required: [x] } } } }",
            "properties..items.properties.",
        ),
    ] {
        let yaml = format!("type: object\nproperties:\n  \"\": {node}\n");
        assert_eq!(refused(&yaml), path, "{node}");
    }
    let sibling = "type: object\nproperties:\n  a: { type: array, items: { type: object, properties: { x: { type: string } } } }\n  b: { type: string, required: [x] }\n";
    assert_eq!(refused(sibling), "properties.b");
    assert_eq!(
        refused("type: object\nrequired: [x]\nproperties: {}\n"),
        "required"
    );
}

#[test]
fn a_too_deep_schema_is_named_by_its_own_path_after_other_nodes() {
    let whole = chained(MAX_SCHEMA_DEPTH, "properties");
    let (_, deep) = whole
        .trim_end()
        .split_once("  a: ")
        .expect("the chain's node");
    let yaml = format!(
        "type: object\nproperties:\n  a: {{ type: object, properties: {{ x: {{ type: string }} }} }}\n  b: {{ type: array, items: {{ type: string }}, properties: {{ c: {deep} }} }}\n"
    );
    let path = depth_refusal(&yaml);
    assert!(
        path.starts_with("properties.b.properties.c.properties."),
        "{path}"
    );
}
