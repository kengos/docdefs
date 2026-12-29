//! The constraints on one value, each value checked on its own; and the one
//! helper branch the checks cannot reach: a `null` never gets to `json_type`,
//! because the blank skip catches it first.

use super::{check_constraints, json_type};
use crate::checks::tally::Tally;
use crate::yaml::trail::Trail;
use crate::{Bound, Counted, Finding, Schema, SchemaType};
use serde_json::{Value, json};

#[test]
fn json_type_names_every_value_kind() {
    assert_eq!(json_type(&serde_json::Value::Null), "null");
    assert_eq!(json_type(&json!(true)), "boolean");
    assert_eq!(json_type(&json!(1.5)), "number");
    assert_eq!(json_type(&json!("s")), "string");
    assert_eq!(json_type(&json!([1])), "array");
    assert_eq!(json_type(&json!({})), "object");
}

/// Everything found on `value` at the key `k`, checked against `schema`.
fn found(schema: &str, value: Value) -> Vec<Finding> {
    let schema: Schema = crate::yaml::from_str(schema).expect("a schema");
    let mut trail = Trail::default();
    trail.push_key("k");
    let mut found = Vec::new();
    let mut report = |finding| found.push(finding);
    let mut tally = Tally::new(usize::MAX, &mut report);
    check_constraints(&trail, &schema, &value, &mut tally);
    assert_eq!(tally.finish().unreported, 0);
    found
}

fn length(counted: Counted, count: u64, bound: Bound, limit: u64) -> Finding {
    Finding::LengthOutOfRange {
        key: "k".into(),
        counted,
        count,
        bound,
        limit,
    }
}

fn range(value: f64, bound: Bound, limit: f64) -> Finding {
    Finding::OutOfRange {
        key: "k".into(),
        value,
        bound,
        limit,
    }
}

fn not_in_enum() -> Finding {
    Finding::EnumMismatch { key: "k".into() }
}

#[test]
fn a_value_of_another_type_is_one_finding() {
    // Each schema also declares constraints the value would break.
    for (schema, value, expected, actual) in [
        ("type: object", json!([]), SchemaType::Object, "array"),
        (
            "{ type: array, minItems: 1 }",
            json!({}),
            SchemaType::Array,
            "object",
        ),
        (
            "{ type: string, minLength: 9, enum: [a] }",
            json!(1),
            SchemaType::String,
            "number",
        ),
        (
            "{ type: integer, maximum: 1, enum: [1] }",
            json!(1.5),
            SchemaType::Integer,
            "number",
        ),
        (
            "{ type: number, minimum: 1, enum: [1] }",
            json!("1"),
            SchemaType::Number,
            "string",
        ),
        (
            "{ type: boolean, enum: [true] }",
            json!("x"),
            SchemaType::Boolean,
            "string",
        ),
    ] {
        let mismatch = Finding::TypeMismatch {
            key: "k".into(),
            expected,
            actual,
        };
        assert_eq!(found(schema, value), [mismatch], "{schema}");
    }
}

#[test]
fn a_length_or_a_range_comes_before_the_enum() {
    let text = "{ type: string, minLength: 2, maxLength: 3, enum: [ab] }";
    let characters = |count, bound, limit| length(Counted::Characters, count, bound, limit);
    assert_eq!(found(text, json!("ab")), []);
    assert_eq!(
        found(text, json!("領")),
        [characters(1, Bound::Minimum, 2), not_in_enum()]
    );
    assert_eq!(
        found(text, json!("abcd")),
        [characters(4, Bound::Maximum, 3), not_in_enum()]
    );
    for number in ["integer", "number"] {
        let schema = format!("{{ type: {number}, minimum: 2, maximum: 3, enum: [2] }}");
        assert_eq!(found(&schema, json!(2)), []);
        assert_eq!(found(&schema, json!(3)), [not_in_enum()]);
        assert_eq!(
            found(&schema, json!(1)),
            [range(1.0, Bound::Minimum, 2.0), not_in_enum()]
        );
        assert_eq!(
            found(&schema, json!(4)),
            [range(4.0, Bound::Maximum, 3.0), not_in_enum()]
        );
    }
    assert_eq!(
        found("{ type: boolean, enum: [true] }", json!(false)),
        [not_in_enum()]
    );
}

#[test]
fn what_an_object_or_an_array_holds_is_not_checked_here() {
    let object = "{ type: object, required: [a], properties: { b: { type: string } } }";
    assert_eq!(found(object, json!({ "b": 1, "c": 1 })), []);
    let array = "{ type: array, minItems: 1, maxItems: 2, items: { type: string } }";
    let items = |count, bound, limit| length(Counted::Items, count, bound, limit);
    assert_eq!(found(array, json!([1, 2])), []);
    assert_eq!(found(array, json!([])), [items(0, Bound::Minimum, 1)]);
    assert_eq!(
        found(array, json!([1, 2, 3])),
        [items(3, Bound::Maximum, 2)]
    );
}
