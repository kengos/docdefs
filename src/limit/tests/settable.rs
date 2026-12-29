//! Every limit a caller sets, through the public functions that take them: what
//! reads at exactly the limit, and the whole error one past it.

use crate::echo::Echo;
use crate::yaml::Limits;
use crate::{
    Error, Limit, SchemaLimits, parse_definitions, parse_definitions_with, parse_params,
    parse_params_with,
};
use serde_json::json;

fn limits() -> Limits {
    Limits::default()
}

fn of_depth(levels: usize) -> Limits {
    limits().with_depth(levels).expect("at most 120")
}

/// A row of the table: the input, the limits, and the fields of the refusal.
struct Refused<'a> {
    input: &'a str,
    under: Limits,
    limit: Limit,
    most: usize,
    given: Option<usize>,
    path: Option<&'a str>,
    /// The line and the column.
    at: (usize, usize),
    message: &'a str,
}

#[test]
fn params_over_each_limit_of_a_document() {
    let rows = [
        Refused {
            input: "{\"a\": 12}",
            under: limits().with_input_bytes(8),
            limit: Limit::InputBytes,
            most: 8,
            given: Some(9),
            path: None,
            at: (0, 0),
            message: "the input is 9 bytes, over the 8-byte input cap",
        },
        Refused {
            input: "{\"a\":{\"b\":{\"c\":1}}}",
            under: of_depth(2),
            limit: Limit::Depth,
            most: 2,
            given: None,
            path: Some("a.b"),
            at: (1, 11),
            message: "the document nests deeper than 2 levels",
        },
        Refused {
            input: "[1, 2, 3]",
            under: limits().with_nodes(3),
            limit: Limit::Nodes,
            most: 3,
            given: None,
            path: None,
            at: (1, 8),
            message: "the document holds more than 3 keys, values, lists and mappings in all, \
                      aliases expanded at line 1, column 8",
        },
        Refused {
            input: "[&a 1, *a, *a]",
            under: limits().with_alias_events(1),
            limit: Limit::AliasEvents,
            most: 1,
            given: None,
            path: None,
            at: (1, 5),
            message: "alias replay limit exceeded: total_replayed_events=2 > 1 at line 1, column 5",
        },
        Refused {
            input: "[&a 1, *a]",
            under: limits().with_alias_events(0),
            limit: Limit::AnchoredValues,
            most: 0,
            given: None,
            path: None,
            at: (1, 5),
            message: "the anchors (&name) of the document hold more than 0 values in all; anchor \
                      less content, or remove the anchors that no alias uses at line 1, column 5",
        },
        Refused {
            input: "\"\\L\\L\\L\"",
            under: limits().with_input_bytes(8),
            limit: Limit::TextBytes,
            most: 8,
            given: None,
            path: None,
            at: (1, 1),
            message: "the text of the document, aliases expanded, is over 8 bytes in all at line \
                      1, column 1",
        },
        Refused {
            input: "!!int 1",
            under: limits().with_input_bytes(7),
            limit: Limit::TextBytes,
            most: 7,
            given: None,
            path: None,
            at: (1, 7),
            message: "the text of the document, aliases expanded, is over 7 bytes in all at line \
                      1, column 7",
        },
        Refused {
            input: "&a [&b \"\\L\\L\\L\"]",
            under: limits().with_input_bytes(16),
            limit: Limit::AnchoredTextBytes,
            most: 16,
            given: None,
            path: None,
            at: (1, 8),
            message: "the text under the anchors (&name) of the document is over 16 bytes in all \
                      at line 1, column 8",
        },
    ];
    for row in rows {
        parse_params(row.input).expect("the default limits read it");
        assert_eq!(
            parse_params_with(row.input, &row.under),
            Err(Error::OverLimit {
                what: "params",
                limit: row.limit,
                most: row.most,
                given: row.given,
                path: row.path.map(Echo::from),
                line: row.at.0,
                column: row.at.1,
                message: row.message.into(),
            })
        );
    }
}

#[test]
fn params_at_exactly_each_limit() {
    for (input, under, value) in [
        (
            "{\"a\": 1}",
            limits().with_input_bytes(8),
            json!({ "a": 1 }),
        ),
        ("a: 1", limits().with_input_bytes(4), json!({ "a": 1 })),
        ("1", limits().with_input_bytes(1), json!(1)),
        ("[]", limits().with_input_bytes(2), json!([])),
        (
            "[&a 1, *a, *a]",
            limits().with_input_bytes(14),
            json!([1, 1, 1]),
        ),
        ("{\"a\":{\"b\":1}}", of_depth(2), json!({ "a": { "b": 1 } })),
        ("1", of_depth(0), json!(1)),
        ("[1, 2]", limits().with_nodes(3), json!([1, 2])),
        ("[&a 1, *a]", limits().with_alias_events(1), json!([1, 1])),
    ] {
        assert_eq!(parse_params_with(input, &under), Ok(value), "{input}");
    }
}

#[test]
fn definitions_over_each_limit_of_a_schema() {
    let schema = SchemaLimits::default();
    let property =
        |name: &str, schema: &str| format!("type: object\nproperties:\n  {name}: {{ {schema} }}\n");
    for (input, under, (limit, most, given), path, message) in [
        (
            property("a", "type: object, properties: { b: { type: string } }"),
            schema.with_depth(1).expect("at most 64"),
            (Limit::SchemaDepth, 1, None),
            "properties.a.properties.b",
            "schema nests deeper than 1 levels",
        ),
        (
            "type: object\nproperties:\n  a: { type: string }\n  b: { type: string }\n  c: { \
             type: string }\n"
                .to_owned(),
            schema.with_nodes(2),
            (Limit::SchemaNodes, 2, None),
            "properties.c",
            "definitions declare more than 2 schema nodes",
        ),
        (
            property("code", "type: string, enum: [a, b, c]"),
            schema.with_enum_values(2),
            (Limit::EnumValues, 2, Some(3)),
            "properties.code",
            "`enum` lists more than 2 values",
        ),
        (
            property(
                "code",
                "type: string, displayFormats: [{ id: a }, { id: b }, { id: c }]",
            ),
            schema.with_display_formats(2),
            (Limit::DisplayFormats, 2, Some(3)),
            "properties.code",
            "`displayFormats` lists more than 2 formats",
        ),
        (
            property("ab", "type: object, properties: { c: { type: string } }"),
            schema.with_key_path(3),
            (Limit::KeyPath, 3, Some(4)),
            "properties.ab.properties.c",
            "a key path is longer than 3 characters",
        ),
    ] {
        parse_definitions(&input).expect("the default limits read it");
        assert_eq!(
            parse_definitions_with(&input, &limits(), &under).map(|_| ()),
            Err(Error::OverLimit {
                what: "definitions",
                limit,
                most,
                given,
                path: Some(path.into()),
                line: 0,
                column: 0,
                message: message.into(),
            })
        );
    }
}

#[test]
fn definitions_over_a_limit_of_the_document() {
    assert_eq!(
        parse_definitions_with(
            "{type: object}",
            &limits().with_input_bytes(13),
            &SchemaLimits::default()
        )
        .map(|_| ()),
        Err(Error::OverLimit {
            what: "definitions",
            limit: Limit::InputBytes,
            most: 13,
            given: Some(14),
            path: None,
            line: 0,
            column: 0,
            message: "the input is 14 bytes, over the 13-byte input cap".into(),
        })
    );
}
