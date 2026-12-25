//! The checks through their two entry points, the findings compared whole
//! and in order, and the one helper branch neither can reach (a `null` never
//! gets to `json_type`: the blank skip catches it first).

use super::{Bound, Counted, Finding, check_definitions, check_params, json_type};
use crate::definitions::{Definitions, FieldType, SchemaType};
use crate::parse_definitions;
use serde_json::json;

#[test]
fn json_type_names_every_value_kind() {
    assert_eq!(json_type(&serde_json::Value::Null), "null");
    assert_eq!(json_type(&json!(true)), "boolean");
    assert_eq!(json_type(&json!(1.5)), "number");
    assert_eq!(json_type(&json!("s")), "string");
    assert_eq!(json_type(&json!([1])), "array");
    assert_eq!(json_type(&json!({})), "object");
}

fn definitions(yaml: &str) -> Definitions {
    parse_definitions(yaml).expect("definitions")
}

#[test]
fn the_definitions_check_reports_ignored_formats_and_labels_in_key_order() {
    let defs = definitions(
        r#"
type: object
properties:
  rows:
    type: array
    items:
      type: object
      properties:
        at: { type: number, format: date-time }
  due:
    type: string
    format: date
    enum: [{ value: "2026-01-01", label: first }]
  hint: { type: string, format: person-name }
"#,
    );
    let mut found = Vec::new();
    check_definitions(&defs, &mut |finding| found.push(finding));
    assert_eq!(
        found,
        vec![
            Finding::EnumLabelsIgnored {
                key: "due".into(),
                field_type: FieldType::Date,
            },
            Finding::FormatIgnored {
                key: "rows.at".into(),
                format: "date-time".into(),
                schema_type: SchemaType::Number,
            },
        ]
    );
}

#[test]
fn the_params_check_reports_every_kind_missing_keys_first() {
    let defs = definitions(
        r#"
type: object
required: [absent]
properties:
  absent: { type: string }
  a: { type: string, minLength: 3 }
  b: { type: string, enum: [x, y] }
  c: { type: integer, maximum: 9 }
  d: { type: number, minimum: 0.5 }
  e:
    type: array
    maxItems: 1
    items: { type: boolean }
"#,
    );
    let params = json!({
        "a": "領収",
        "b": "z",
        "c": 10,
        "d": 0.25,
        "e": [true, "no"],
        "f": { "never": "entered" },
    });
    let mut found = Vec::new();
    check_params(&defs, &params, &mut |finding| found.push(finding));
    assert_eq!(
        found,
        vec![
            Finding::MissingRequired {
                key: "absent".into(),
            },
            Finding::LengthOutOfRange {
                key: "a".into(),
                counted: Counted::Characters,
                count: 2,
                bound: Bound::Minimum,
                limit: 3,
            },
            Finding::EnumMismatch { key: "b".into() },
            Finding::OutOfRange {
                key: "c".into(),
                value: 10.0,
                bound: Bound::Maximum,
                limit: 9.0,
            },
            Finding::OutOfRange {
                key: "d".into(),
                value: 0.25,
                bound: Bound::Minimum,
                limit: 0.5,
            },
            Finding::LengthOutOfRange {
                key: "e".into(),
                counted: Counted::Items,
                count: 2,
                bound: Bound::Maximum,
                limit: 1,
            },
            Finding::TypeMismatch {
                key: "e[1]".into(),
                expected: SchemaType::Boolean,
                actual: "string",
            },
            Finding::UnknownKey { key: "f".into() },
        ]
    );
}

#[test]
fn a_value_exactly_at_a_bound_is_inside_it() {
    let defs = definitions(
        r#"
type: object
properties:
  text: { type: string, minLength: 2, maxLength: 2 }
  number: { type: number, minimum: 1.5, maximum: 1.5 }
  list: { type: array, minItems: 1, maxItems: 1 }
"#,
    );
    let mut found = Vec::new();
    check_params(
        &defs,
        &json!({ "text": "ab", "number": 1.5, "list": [1] }),
        &mut |finding| found.push(finding),
    );
    assert_eq!(found, vec![]);
}

#[test]
fn a_finding_keeps_the_key_as_the_document_spells_it() {
    // Bounding and sanitizing belong to whoever shows the key: a clip here
    // would add a marker the caller did not ask for.
    let key = format!("\u{1b}[31m{}", "k".repeat(300));
    let mut found = Vec::new();
    check_params(
        &definitions("type: object\nproperties: {}\n"),
        &json!({ (key.clone()): 1 }),
        &mut |finding| found.push(finding),
    );
    assert_eq!(found, vec![Finding::UnknownKey { key }]);
}

#[test]
fn an_integer_is_any_whole_number_a_signed_or_an_unsigned_64_bit_one_holds() {
    let defs = definitions("type: object\nproperties:\n  n: { type: integer }\n");
    let found = |value: serde_json::Value| {
        let mut found = Vec::new();
        check_params(&defs, &json!({ "n": value }), &mut |finding| {
            found.push(finding)
        });
        found
    };
    assert_eq!(found(json!(i64::MIN)), vec![]);
    assert_eq!(found(json!(-1)), vec![]);
    assert_eq!(found(json!(u64::MAX)), vec![]);
    assert_eq!(
        found(json!(1.0)),
        vec![Finding::TypeMismatch {
            key: "n".into(),
            expected: SchemaType::Integer,
            actual: "number",
        }]
    );
}

fn params_findings(yaml: &str, params: serde_json::Value) -> Vec<Finding> {
    let mut found = Vec::new();
    check_params(&definitions(yaml), &params, &mut |finding| {
        found.push(finding)
    });
    found
}

const EVERY_TYPE: &str = r#"
type: object
properties:
  a: { type: object, required: [x], properties: { x: { type: string } } }
  b: { type: array, minItems: 1, items: { type: object, properties: { x: { type: number } } } }
  c: { type: string, minLength: 1 }
  d: { type: integer }
  e: { type: number }
  f: { type: boolean }
"#;

#[test]
fn a_value_of_another_type_is_a_mismatch_for_every_declared_type() {
    let found = params_findings(
        EVERY_TYPE,
        json!({ "a": [], "b": {}, "c": 1, "d": 1.5, "e": true, "f": "no" }),
    );
    let mismatch = |key: &str, expected, actual| Finding::TypeMismatch {
        key: key.into(),
        expected,
        actual,
    };
    assert_eq!(
        found,
        vec![
            mismatch("a", SchemaType::Object, "array"),
            mismatch("b", SchemaType::Array, "object"),
            mismatch("c", SchemaType::String, "number"),
            mismatch("d", SchemaType::Integer, "number"),
            mismatch("e", SchemaType::Number, "boolean"),
            mismatch("f", SchemaType::Boolean, "string"),
        ]
    );
}

#[test]
fn a_blank_value_is_checked_for_nothing_whatever_its_type() {
    for blank in [json!(null), json!("")] {
        let params = json!({
            "a": blank, "b": blank, "c": blank, "d": blank, "e": blank, "f": blank,
        });
        assert_eq!(params_findings(EVERY_TYPE, params), vec![], "{blank}");
    }
}

#[test]
fn an_empty_array_is_not_blank() {
    let found = params_findings(EVERY_TYPE, json!({ "b": [] }));
    assert!(
        matches!(&found[..], [Finding::LengthOutOfRange { key, count: 0, .. }] if key == "b"),
        "{found:?}"
    );
}

#[test]
fn a_nested_finding_names_its_whole_path() {
    let params = json!({ "a": { "y": 1 }, "b": [{ "x": 1 }, { "x": "no" }] });
    assert_eq!(
        params_findings(EVERY_TYPE, params),
        vec![
            Finding::MissingRequired { key: "a.x".into() },
            Finding::UnknownKey { key: "a.y".into() },
            Finding::TypeMismatch {
                key: "b[1].x".into(),
                expected: SchemaType::Number,
                actual: "string",
            },
        ]
    );
}

#[test]
fn a_required_key_that_is_null_is_missing_and_an_empty_string_is_not() {
    let yaml = "type: object\nrequired: [a]\nproperties:\n  a: { type: string }\n";
    assert_eq!(
        params_findings(yaml, json!({ "a": null })),
        vec![Finding::MissingRequired { key: "a".into() }]
    );
    assert_eq!(params_findings(yaml, json!({ "a": "" })), vec![]);
}

#[test]
fn enum_membership_is_of_the_value_for_every_scalar_type() {
    let yaml = r#"
type: object
properties:
  s: { type: string, enum: [{ value: a, label: Alpha }, b] }
  i: { type: integer, enum: [1, 2] }
  n: { type: number, enum: [0.5] }
  b: { type: boolean, enum: [true] }
"#;
    let members = json!({ "s": "a", "i": 2, "n": 0.5, "b": true });
    assert_eq!(params_findings(yaml, members), vec![]);
    let others = json!({ "s": "Alpha", "i": 3, "n": 0.75, "b": false });
    let mismatch = |key: &str| Finding::EnumMismatch { key: key.into() };
    assert_eq!(
        params_findings(yaml, others),
        vec![mismatch("b"), mismatch("i"), mismatch("n"), mismatch("s")]
    );
}

#[test]
fn params_that_are_not_an_object_are_not_checked() {
    let yaml = "type: object\nrequired: [a]\nproperties:\n  a: { type: string }\n";
    assert_eq!(params_findings(yaml, json!([1])), vec![]);
    assert_eq!(params_findings(yaml, json!(null)), vec![]);
}

#[test]
fn a_format_that_fits_and_labels_on_plain_text_are_not_reported() {
    let defs = definitions(
        r#"
type: object
properties:
  total: { type: number, format: currency }
  status: { type: string, enum: [{ value: a, label: Alpha }] }
  day: { type: string, format: date, enum: ["2026-01-01"] }
"#,
    );
    let mut found = Vec::new();
    check_definitions(&defs, &mut |finding| found.push(finding));
    assert_eq!(found, vec![]);
}

#[test]
fn an_empty_key_keeps_its_place_in_the_path() {
    // Every key but the first follows a `.`, an empty first key included, so
    // `.a` (inside the key ``) is not taken for the root's `a`.
    let defs = definitions(
        r#"
type: object
properties:
  "":
    type: object
    required: [b]
    properties:
      "": { type: object, properties: { c: { type: string, format: currency } } }
      a: { type: string }
      b: { type: string }
      rows: { type: array, items: { type: number, format: date } }
"#,
    );
    let mut found = Vec::new();
    check_definitions(&defs, &mut |finding| found.push(finding));
    let ignored = |key: &str, format: &str, schema_type| Finding::FormatIgnored {
        key: key.into(),
        format: format.into(),
        schema_type,
    };
    assert_eq!(
        found,
        vec![
            ignored("..c", "currency", SchemaType::String),
            ignored(".rows", "date", SchemaType::Number),
        ]
    );

    let params = json!({ "": { "": { "c": 1 }, "a": 1, "rows": [1, "no"], "z": 1 } });
    let mut found = Vec::new();
    check_params(&defs, &params, &mut |finding| found.push(finding));
    let mismatch = |key: &str, expected, actual| Finding::TypeMismatch {
        key: key.into(),
        expected,
        actual,
    };
    assert_eq!(
        found,
        vec![
            Finding::MissingRequired { key: ".b".into() },
            mismatch("..c", SchemaType::String, "number"),
            mismatch(".a", SchemaType::String, "number"),
            mismatch(".rows[1]", SchemaType::Number, "string"),
            Finding::UnknownKey { key: ".z".into() },
        ]
    );
}
