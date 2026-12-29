//! What a document may hold in all: the content under its anchors, its text,
//! and its nodes. Each limit is read exactly at its value and refused one past
//! it, by its name and in words that say it.

use super::refused;
use crate::yaml::{MAX_INPUT_BYTES, Over, YamlError, YamlErrorKind, parse};
use crate::{Error, Limit, parse_definitions, parse_params};

/// Asserts that `input` is refused over `limit`, which is `most`, with `reason`
/// and the place it stopped at.
fn refused_for(input: &str, limit: Limit, most: usize, reason: &str) -> YamlError {
    let err = refused(input, YamlErrorKind::OverLimit);
    assert_eq!(err.path, None);
    assert_eq!(
        err.over,
        Some(Over {
            limit,
            most,
            given: None,
        })
    );
    assert!(err.line > 0 && err.column > 0, "{err:?}");
    assert_eq!(
        err.message.as_str(),
        format!("{reason} at line {}, column {}", err.line, err.column)
    );
    err
}

/// Two anchored lists, which count for `events` in all: each its items, its
/// start and its end.
fn anchored_lists(events: usize) -> String {
    let list = |items: usize| vec!["1"; items].join(", ");
    format!(
        "a: &a [{}]\nb: &b [{}]\n",
        list(events / 2 - 2),
        list(events - events / 2 - 2)
    )
}

const ANCHORED_EVENTS: &str = "the anchors (&name) of the document hold more than 200000 values \
                               in all; anchor less content, or remove the anchors that no alias uses";

#[test]
fn the_content_under_every_anchor_is_bounded_by_one_total() {
    parse(&anchored_lists(200_000)).expect("the limit itself is read");
    let err = refused_for(
        &anchored_lists(200_001),
        Limit::AnchoredValues,
        200_000,
        ANCHORED_EVENTS,
    );
    assert_eq!(err.line, 2, "the total is passed in the second list");
}

#[test]
fn a_document_past_a_limit_is_over_it_at_both_doors() {
    let input = anchored_lists(200_001);
    let refused = |what, err| {
        let expected = Error::OverLimit {
            what,
            limit: Limit::AnchoredValues,
            most: 200_000,
            given: None,
            path: None,
            line: 2,
            column: 300_003,
            message: format!("{ANCHORED_EVENTS} at line 2, column 300003").into(),
        };
        assert_eq!(err, expected);
    };
    refused("params", parse_params(&input).expect_err("params"));
    refused(
        "definitions",
        parse_definitions(&input)
            .map(|_| ())
            .expect_err("definitions"),
    );
}

#[test]
fn the_text_of_a_document_is_bounded_with_its_aliases_expanded() {
    // An alias counts for the text it stands for, so half the limit twice is
    // the limit.
    let half = "x".repeat(MAX_INPUT_BYTES / 2);
    parse(&format!("[&a {half}, *a]")).expect("the limit itself is read");
    refused_for(
        &format!("[y, &a {half}, *a]"),
        Limit::TextBytes,
        16_777_216,
        "the text of the document, aliases expanded, is over 16777216 bytes in all",
    );
}

#[test]
fn a_standard_tag_counts_for_its_expanded_name() {
    let tag = "tag:yaml.org,2002:str".len();
    let text = |bytes: usize| format!("!!str {}", "x".repeat(bytes));
    parse(&text(MAX_INPUT_BYTES - tag)).expect("the limit itself is read");
    refused_for(
        &text(MAX_INPUT_BYTES - tag + 1),
        Limit::TextBytes,
        16_777_216,
        "the text of the document, aliases expanded, is over 16777216 bytes in all",
    );
}

#[test]
fn the_text_under_the_anchors_is_bounded_once_for_each_anchor() {
    // An escape makes the parser build the text anew, and only such text
    // counts. It is under two anchors here, so it counts twice.
    let half = format!("\"\\t{}\"", "x".repeat(MAX_INPUT_BYTES / 2 - 1));
    parse(&format!("&a [&b {half}]")).expect("the limit itself is read");
    refused_for(
        &format!("&a [&b {half}, \"\\t\"]"),
        Limit::AnchoredTextBytes,
        16_777_216,
        "the text under the anchors (&name) of the document is over 16777216 bytes in all",
    );
}

/// A document of `nodes` nodes. A key and an alias count for one here, like a
/// value and the list and the mapping around them.
fn holding(nodes: usize) -> String {
    format!("k: [&a 1, *a{}]", ",1".repeat(nodes - 5))
}

// The two sides of this limit are tests of their own, which run side by side:
// each reads a document of its size.

#[test]
fn a_document_of_as_many_nodes_as_the_limit_is_read() {
    parse(&holding(4_000_000)).expect("the limit itself is read");
}

#[test]
fn a_document_of_one_node_past_the_limit_is_refused() {
    refused_for(
        &holding(4_000_001),
        Limit::Nodes,
        4_000_000,
        "the document holds more than 4000000 keys, values, lists and mappings in all, aliases \
         expanded",
    );
}

#[test]
fn one_style_shared_five_thousand_times_is_read() {
    let mut src = String::from(
        "base: &s { fontSize: 9, fontWeight: bold, color: \"#000000\", textAlign: left }\nrows:\n",
    );
    src.push_str(&"  - *s\n".repeat(5_000));
    let tree = parse(&src).expect("parses").into_tree();
    let Some(crate::yaml::Value::Sequence(rows)) = tree.get("rows") else { panic!("{tree:?}") };
    assert_eq!(rows.len(), 5_000);
    assert!(rows.iter().all(|row| Some(row) == tree.get("base")));
}
