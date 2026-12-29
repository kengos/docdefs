//! Limits raised above their defaults: each reads a document at exactly its
//! value, which the default refuses, and refuses one past it. The depth cannot
//! be raised.

use super::{of_alias_events, of_input_bytes, of_nodes, over};
use crate::Limit;
use crate::yaml::limits::Limits;
use crate::yaml::parser::{Read, options};
use crate::yaml::{Over, Value, YamlError, parse, parse_with};

/// The tree of `input`, which the default limits refuse over `limit`.
fn read_past_the_default(input: &str, limits: Limits, limit: Limit) -> Value {
    let refused = parse(input).expect_err("over the default");
    assert_eq!(refused.over.map(|over| over.limit), Some(limit));
    let document = parse_with(input, &limits).expect("the raised limit reads it");
    document.into_tree()
}

/// The whole refusal of `input` under `limits`.
fn refusal(input: &str, limits: Limits) -> YamlError {
    parse_with(input, &limits).expect_err("one past it")
}

#[test]
fn numbers_past_the_default_size_of_an_input_reach_the_parser() {
    let limits = Limits::default()
        .with_input_bytes(50_000_000)
        .with_nodes(30_000_000)
        .with_alias_events(20_000_000);
    for which in [Read::Tree, Read::Typed] {
        let options = options(which, &limits);
        let budget = options.budget.expect("the parser has a budget");
        assert_eq!(budget.max_nodes, 30_000_000);
        assert_eq!(budget.max_total_scalar_bytes, 50_000_000);
        assert_eq!(budget.max_recorded_anchor_bytes, 50_000_000);
        assert_eq!(budget.max_recorded_anchor_events, 40_000_000);
        assert_eq!(options.alias_limits.max_total_replayed_events, 20_000_000);
        // None of the parser's own counts stops a document before those do.
        assert_eq!(budget.max_events, usize::MAX);
        assert_eq!(budget.max_aliases, usize::MAX);
        assert_eq!(budget.max_anchors, usize::MAX);
    }
}

#[test]
fn a_raised_input_size() {
    let of = |bytes: usize| format!("a: 1{}", " ".repeat(bytes - 4));
    let raised = of_input_bytes(16_777_300);
    let tree = read_past_the_default(&of(16_777_300), raised, Limit::InputBytes);
    assert_eq!(tree.get("a"), Some(&Value::Int(1)));
    assert_eq!(
        refusal(&of(16_777_301), raised),
        YamlError {
            line: 0,
            over: Some(Over {
                limit: Limit::InputBytes,
                most: 16_777_300,
                given: Some(16_777_301),
            }),
            ..over(
                Limit::InputBytes,
                16_777_300,
                0,
                "the input is 16777301 bytes, over the 16777300-byte input cap"
            )
        }
    );
}

#[test]
fn a_raised_input_size_raises_the_text() {
    // An alias counts for the text it stands for: `half` twice, and one `y`
    // for each byte more.
    let half = "x".repeat(8 * 1024 * 1024);
    let raised = of_input_bytes(16_777_217);
    let input = format!("[&a {half}, *a, y]");
    read_past_the_default(&input, raised, Limit::TextBytes);
    assert_eq!(
        refusal(&format!("[&a {half}, *a, yy]"), raised),
        over(
            Limit::TextBytes,
            16_777_217,
            8_388_619,
            "the text of the document, aliases expanded, is over 16777217 bytes in all at line \
             1, column 8388619"
        )
    );
}

#[test]
fn a_raised_input_size_raises_the_text_under_the_anchors() {
    // Text with an escape counts once for each of the two anchors it is under.
    let half = format!("\\t{}", "x".repeat(8 * 1024 * 1024));
    let raised = of_input_bytes(16_777_218);
    let input = format!("&a [&b \"{half}\"]");
    read_past_the_default(&input, raised, Limit::AnchoredTextBytes);
    assert_eq!(
        refusal(&format!("&a [&b \"{half}\", \"\\t\"]"), raised),
        over(
            Limit::AnchoredTextBytes,
            16_777_218,
            8_388_622,
            "the text under the anchors (&name) of the document is over 16777218 bytes in all \
             at line 1, column 8388622"
        )
    );
}

/// A document of `nodes` nodes: a list, and a value for each of the others.
fn holding(nodes: usize) -> String {
    format!("[1{}]", ",1".repeat(nodes - 2))
}

// The two sides of this limit are tests of their own, which run side by side.

#[test]
fn a_raised_number_of_nodes_reads_as_many() {
    read_past_the_default(&holding(4_000_010), of_nodes(4_000_010), Limit::Nodes);
}

#[test]
fn a_raised_number_of_nodes_refuses_one_more() {
    assert_eq!(
        refusal(&holding(4_000_011), of_nodes(4_000_010)),
        over(
            Limit::Nodes,
            4_000_010,
            8_000_020,
            "the document holds more than 4000010 keys, values, lists and mappings in all, \
             aliases expanded at line 1, column 8000020"
        )
    );
}

#[test]
fn a_raised_number_of_alias_events() {
    let of = |aliases: usize| format!("[&a 1{}]", ", *a".repeat(aliases));
    let raised = of_alias_events(100_010);
    read_past_the_default(&of(100_010), raised, Limit::AliasEvents);
    assert_eq!(
        refusal(&of(100_011), raised),
        over(
            Limit::AliasEvents,
            100_010,
            5,
            "alias replay limit exceeded: total_replayed_events=100011 > 100010 at line 1, \
             column 5"
        )
    );
}

#[test]
fn a_raised_number_of_alias_events_raises_the_values_under_anchors() {
    // The list under the anchor counts for its start, its end and its values.
    let of = |values: usize| format!("&a [1{}]", ",1".repeat(values - 3));
    let raised = of_alias_events(100_010);
    read_past_the_default(&of(200_020), raised, Limit::AnchoredValues);
    assert_eq!(
        refusal(&of(200_021), raised),
        over(
            Limit::AnchoredValues,
            200_020,
            400_042,
            "the anchors (&name) of the document hold more than 200020 values in all; anchor \
             less content, or remove the anchors that no alias uses at line 1, column 400042"
        )
    );
}
