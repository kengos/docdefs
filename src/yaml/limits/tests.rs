//! The default limits and what follows from them, and that a read keeps to the
//! limits it is given: each lowered one refuses a small document, and the
//! refusal names its value.

mod located;

use super::Limits;
use crate::echo::Echo;
use crate::yaml::parser::{Read, options, read};
use crate::yaml::{Document, YamlError, YamlErrorKind, parse, parse_within};
use serde::Deserialize;
use serde::de::IgnoredAny;

/// A refusal without a path, at `line` 1 and `column`.
fn refusal(kind: YamlErrorKind, column: usize, message: &str) -> YamlError {
    YamlError {
        kind,
        path: None,
        line: 1,
        column,
        message: Echo::from(message),
        fault: None,
    }
}

/// The refusal of `input` read under `limits`; the default limits read it.
fn refused(input: &str, limits: Limits) -> YamlError {
    parse(input).expect("the default limits read it");
    parse_within(input, &limits)
        .map(|_| ())
        .expect_err("the lowered limit refuses it")
}

fn reads(input: &str, limits: Limits) {
    parse_within(input, &limits).expect("the limit itself is read");
}

fn of_input_bytes(input_bytes: usize) -> Limits {
    Limits {
        input_bytes,
        ..Limits::default()
    }
}

fn of_depth(depth: usize) -> Limits {
    Limits {
        depth,
        ..Limits::default()
    }
}

fn of_nodes(nodes: usize) -> Limits {
    Limits {
        nodes,
        ..Limits::default()
    }
}

fn of_alias_events(alias_events: usize) -> Limits {
    Limits {
        alias_events,
        ..Limits::default()
    }
}

#[test]
fn the_defaults_are_the_documented_numbers() {
    let limits = Limits::default();
    assert_eq!(limits.input_bytes(), 16_777_216);
    assert_eq!(limits.depth(), 120);
    assert_eq!(limits.nodes(), 4_000_000);
    assert_eq!(limits.alias_events(), 100_000);
}

#[test]
fn the_text_the_anchors_and_the_parsers_depth_follow_from_the_defaults() {
    let limits = Limits::default();
    assert_eq!(limits.text_bytes(), 16_777_216);
    assert_eq!(limits.anchored_text_bytes(), 16_777_216);
    assert_eq!(limits.anchored_values(), 200_000);
    assert_eq!(limits.parser_depth(), 128);
}

#[test]
fn what_follows_from_the_largest_number_does_not_overflow() {
    let limits = Limits {
        input_bytes: usize::MAX,
        depth: usize::MAX,
        nodes: usize::MAX,
        alias_events: usize::MAX,
    };
    assert_eq!(limits.text_bytes(), usize::MAX);
    assert_eq!(limits.anchored_text_bytes(), usize::MAX);
    assert_eq!(limits.anchored_values(), usize::MAX);
    assert_eq!(limits.parser_depth(), usize::MAX);
}

#[test]
fn the_parser_is_set_to_the_limits_of_the_read() {
    let limits = Limits {
        input_bytes: 1_000,
        depth: 20,
        nodes: 300,
        alias_events: 40,
    };
    for which in [Read::Tree, Read::Typed] {
        let options = options(which, &limits);
        let budget = options.budget.expect("the parser has a budget");
        assert_eq!(budget.max_depth, 28);
        assert_eq!(budget.max_nodes, 300);
        assert_eq!(budget.max_recorded_anchor_events, 80);
        assert_eq!(budget.max_recorded_anchor_bytes, 1_000);
        assert_eq!(budget.max_total_scalar_bytes, 1_000);
        assert_eq!(options.alias_limits.max_total_replayed_events, 40);
        assert_eq!(options.alias_limits.max_replay_stack_depth, 28);
        // These do not follow the limits: they are at or above what a document
        // inside the default limits can hold.
        assert_eq!(budget.max_events, 16_777_216);
        assert_eq!(budget.max_aliases, 16_777_216);
        assert_eq!(budget.max_anchors, 16_777_216);
    }
}

#[test]
fn a_lowered_input_size_refuses_a_longer_input() {
    reads("{\"a\": 1}", of_input_bytes(8));
    assert_eq!(
        refused("{\"a\": 12}", of_input_bytes(8)),
        YamlError {
            line: 0,
            ..refusal(
                YamlErrorKind::TooLarge,
                0,
                "the input is 9 bytes, over the 8-byte input cap"
            )
        }
    );
}

#[test]
fn a_lowered_depth_refuses_a_document_one_level_deeper() {
    reads("{\"a\":{\"b\":1}}", of_depth(2));
    assert_eq!(
        refused("{\"a\":{\"b\":{\"c\":1}}}", of_depth(2)),
        YamlError {
            path: Some(Echo::from("a.b")),
            ..refusal(
                YamlErrorKind::TooDeep,
                11,
                "the document nests deeper than 2 levels"
            )
        }
    );
}

#[test]
fn a_lowered_depth_lowers_the_parsers_own() {
    // `IgnoredAny` does not count levels, so the parser's depth, eight more
    // than the limit, is what stops this read.
    let nested = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
    let ignore = |input: &str| {
        read(input, Read::Tree, &of_depth(2), |de| {
            IgnoredAny::deserialize(de)
        })
        .map(|_| ())
    };
    assert_eq!(ignore(&nested(10)), Ok(()));
    ignore(&nested(11)).expect_err("one level past the parser's depth");
}

#[test]
fn a_lowered_number_of_nodes_refuses_a_document_of_more() {
    reads("[1, 2]", of_nodes(3));
    assert_eq!(
        refused("[1, 2, 3]", of_nodes(3)),
        refusal(
            YamlErrorKind::Syntax,
            8,
            "the document holds more than 3 keys, values, lists and mappings in all, aliases \
             expanded at line 1, column 8"
        )
    );
}

#[test]
fn a_lowered_number_of_alias_events_refuses_one_alias_more() {
    reads("[&a 1, *a]", of_alias_events(1));
    assert_eq!(
        refused("[&a 1, *a, *a]", of_alias_events(1)),
        refusal(
            YamlErrorKind::Syntax,
            5,
            "alias replay limit exceeded: total_replayed_events=2 > 1 at line 1, column 5"
        )
    );
}

#[test]
fn a_lowered_number_of_alias_events_lowers_the_values_under_anchors() {
    reads("[&a 1, &b 2]", of_alias_events(1));
    assert_eq!(
        refused("[&a 1, &b 2, &c 3]", of_alias_events(1)),
        refusal(
            YamlErrorKind::Syntax,
            17,
            "the anchors (&name) of the document hold more than 2 values in all; anchor less \
             content, or remove the anchors that no alias uses at line 1, column 17"
        )
    );
}

#[test]
fn a_lowered_input_size_lowers_the_text_of_a_document() {
    // `\L` is two bytes of input and three of text.
    reads("\"\\L\\L\"", of_input_bytes(8));
    assert_eq!(
        refused("\"\\L\\L\\L\"", of_input_bytes(8)),
        refusal(
            YamlErrorKind::Syntax,
            1,
            "the text of the document, aliases expanded, is over 8 bytes in all at line 1, \
             column 1"
        )
    );
}

#[test]
fn a_lowered_input_size_lowers_the_text_under_the_anchors() {
    // Nine bytes of text under two anchors count for eighteen.
    reads("&a [&b \"\\L\\L\\L\"]", of_input_bytes(18));
    assert_eq!(
        refused("&a [&b \"\\L\\L\\L\"]", of_input_bytes(16)),
        refusal(
            YamlErrorKind::Syntax,
            8,
            "the text under the anchors (&name) of the document is over 16 bytes in all at line \
             1, column 8"
        )
    );
}

#[test]
fn a_typed_read_keeps_to_the_limits_its_document_was_read_under() {
    // Over the default limit on alias events: both reads need the raised one.
    let input = format!("[&a 1{}]", ", *a".repeat(100_001));
    let doc = parse_within(&input, &of_alias_events(100_001)).expect("the raised limit reads it");
    let read: Vec<u8> = doc.typed().expect("the typed read has the same limit");
    assert_eq!(read, vec![1; 100_002]);

    let lowered = Document {
        limits: of_alias_events(1),
        ..parse("[&a 1, *a, *a]").expect("the default limits read it")
    };
    let err = lowered.typed::<Vec<u8>>().expect_err("one alias too many");
    assert_eq!(
        err,
        YamlError {
            path: Some(Echo::from(".")),
            ..refusal(
                YamlErrorKind::Shape,
                5,
                "alias replay limit exceeded: total_replayed_events=2 > 1 at line 1, column 5"
            )
        }
    );
}
