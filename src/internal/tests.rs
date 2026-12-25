//! Unit tests for what `shojiku-core` uses: two failures compare equal
//! exactly when they are the same, and each function is the crate's own read.

use super::*;
use crate::yaml::{Value, Wants, parse};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    #[serde(default)]
    items: Vec<u8>,
}

fn from_source(input: &str) -> YamlError {
    parse(input)
        .expect("well-formed")
        .typed::<Doc>()
        .expect_err("refused")
}

fn from_tree(input: &str) -> Traced {
    let tree: Value = parse(input).expect("well-formed").into_tree();
    let Err(traced) = trace::<Doc>(&tree) else { panic!("{input} reads") };
    traced
}

#[test]
fn the_same_failure_read_from_the_source_and_the_tree_is_equal() {
    let source = Failure::of(&from_source("nope: 1")).expect("a typed read");
    assert_eq!(source, Failure::of_trace(&from_tree("nope: 1")));
    assert_ne!(source, Failure::of_trace(&from_tree("other: 1")));
    assert_eq!(source.unknown_field(), Some("nope"));
}

#[test]
fn only_an_unknown_key_names_a_field() {
    let wrong_type = Failure::of_trace(&from_tree("items: 1"));
    assert_eq!(wrong_type.unknown_field(), None);
}

#[test]
fn a_refusal_of_the_door_holds_no_failure() {
    let refused = parse("a: 1\na: 2\n").expect_err("a duplicate key");
    assert_eq!(Failure::of(&refused), None);
}

#[test]
fn a_null_read_as_empty_is_returned_with_the_value() {
    let doc = document("items:\n", "doc").expect("well-formed");
    let (value, nulls) = typed_noting_nulls::<Doc>(&doc).expect("reads");
    assert!(value.items.is_empty());
    let expected = NullAsEmpty {
        path: "items".to_owned(),
        wants: Wants::Sequence,
    };
    assert_eq!(nulls, vec![expected]);
}

#[test]
fn a_door_refusal_becomes_the_named_documents_error() {
    let err = error_from_yaml("doc", 9, from_source("nope: 1"));
    assert!(
        matches!(&err, Error::Located { what: "doc", path, .. } if path == "nope"),
        "{err:?}"
    );
}
