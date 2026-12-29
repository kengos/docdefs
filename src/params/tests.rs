//! Unit tests for the `params` runtime-data model.

use super::*;
use crate::parse_params;
use serde_json::json;

#[test]
fn parses_json_params() {
    let params = parse_params(r#"{"order": {"code": "ORDER1"}}"#).expect("parse");
    assert_eq!(params["order"]["code"], json!("ORDER1"));
}

#[test]
fn parses_yaml_params() {
    let params = parse_params("order:\n  code: ORDER1\n").expect("parse");
    assert_eq!(params["order"]["code"], json!("ORDER1"));
}

#[test]
fn every_kind_of_value_becomes_the_json_it_is() {
    let params = parse_params(
        "[~, true, -3, 7, 18446744073709551615, 1.5, -0.0, text, [], {}, { b: [1], a: x }]",
    )
    .expect("parse");
    let expected = json!([
        null,
        true,
        -3,
        7,
        18_446_744_073_709_551_615_u64,
        1.5,
        -0.0,
        "text",
        [],
        {},
        { "b": [1], "a": "x" }
    ]);
    assert_eq!(params, expected);
    // `-0.0 == 0.0`, so the text is compared too.
    assert_eq!(params.to_string(), expected.to_string());
}

#[test]
fn a_tree_no_document_has_becomes_what_serde_json_makes_of_it() {
    // Built by hand: a key twice, and numbers that are not finite.
    let entry = |value| (String::from("a"), value);
    let tree = Node::Mapping(vec![
        entry(Node::Int(1)),
        entry(Node::Sequence(vec![
            Node::Float(f64::NAN),
            Node::Float(f64::INFINITY),
        ])),
    ]);
    let by_serde_json = serde_json::to_value(&tree).expect("serializes");
    assert_eq!(by_serde_json, json!({ "a": [null, null] }));
    assert_eq!(super::json(tree), by_serde_json);
}

#[test]
fn rejects_non_finite_numbers() {
    let err = parse_params("amount:\n  total: .inf\n").expect_err("must reject");
    assert_eq!(
        err.to_string(),
        "failed to parse params at `amount.total`: the number `inf` is not finite; NaN and \
         infinity are not allowed"
    );
}

#[test]
fn resolves_nested_path() {
    let params = json!({"a": {"b": {"c": 42}}});
    assert_eq!(resolve_path(&params, "a.b.c"), Some(&json!(42)));
}

#[test]
fn missing_path_is_none() {
    let params = json!({"a": {"b": 1}});
    assert_eq!(resolve_path(&params, "a.x"), None);
    assert_eq!(resolve_path(&params, "a.b.c"), None);
}

#[test]
fn resolves_array_value_as_whole() {
    let params = json!({"items": [1, 2, 3]});
    assert_eq!(resolve_path(&params, "items"), Some(&json!([1, 2, 3])));
}

#[test]
fn absent_null_and_empty_string_are_blank() {
    assert!(is_blank(None));
    assert!(is_blank(Some(&json!(null))));
    assert!(is_blank(Some(&json!(""))));
}

#[test]
fn whitespace_zero_and_false_are_not_blank() {
    // Authored whitespace is content a form may want drawn; `0`/`false`
    // are real values a placeholder must never mask.
    assert!(!is_blank(Some(&json!(" "))));
    assert!(!is_blank(Some(&json!("　"))));
    assert!(!is_blank(Some(&json!(0))));
    assert!(!is_blank(Some(&json!(false))));
}

#[test]
fn empty_containers_are_not_blank() {
    // A list or a record with nothing in it is data, not a blank to fill.
    assert!(!is_blank(Some(&json!([]))));
    assert!(!is_blank(Some(&json!({}))));
}
