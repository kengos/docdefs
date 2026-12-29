//! Unit tests for what `shojiku-core` uses: two failures compare equal
//! exactly when they are the same, and each function is the crate's own read.

use super::*;
use crate::Limit;
use crate::yaml::{Limits, Value, parse};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Doc {
    #[serde(default)]
    #[expect(dead_code, reason = "read only to make serde check it")]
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

/// The tree and the typed read are both under the limits given: the input is
/// over the default ones.
#[test]
fn a_document_is_read_under_the_limits_given() {
    let input = format!("[&a 1{}]", ", *a".repeat(100_001));
    let refused = document(&input, "doc").expect_err("over the default");
    assert!(
        matches!(
            refused,
            Error::OverLimit {
                what: "doc",
                limit: Limit::AliasEvents,
                most: 100_000,
                ..
            }
        ),
        "{refused:?}"
    );
    let raised = Limits::default().with_alias_events(100_001);
    let read = document_with(&input, "doc", &raised).expect("the raised limit reads it");
    assert_eq!(read.typed::<Vec<u8>>(), Ok(vec![1; 100_002]));

    let lowered = Limits::default().with_nodes(2);
    assert_eq!(
        document_with("[1, 2]", "doc", &lowered).map(|_| ()),
        Err(Error::OverLimit {
            what: "doc",
            limit: Limit::Nodes,
            most: 2,
            given: None,
            path: None,
            line: 1,
            column: 5,
            message: "the document holds more than 2 keys, values, lists and mappings in all, \
                      aliases expanded at line 1, column 5"
                .into(),
        })
    );
}

#[test]
fn a_door_refusal_becomes_the_named_documents_error() {
    let err = error_from_yaml("doc", from_source("nope: 1"));
    assert!(
        matches!(&err, Error::Located { what: "doc", path, .. } if path == "nope"),
        "{err:?}"
    );
}
