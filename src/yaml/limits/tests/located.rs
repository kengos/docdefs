//! The one line `YamlError::located_message` gives for a document over each
//! limit, word for word: whichever read refuses it, and whether the message
//! already says where or the path and the place are added to it.

use super::{Chain, of_alias_events, of_depth, of_input_bytes, of_nodes};
use crate::Limit;
use crate::yaml::limits::Limits;
use crate::yaml::parser::{Read, Refusal, read};
use crate::yaml::{Document, Over, YamlError, from_str, parse, parse_within};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use std::collections::BTreeMap;

/// The line for `input`, whose tree is refused under `limits`.
fn tree_line(input: &str, limits: Limits) -> String {
    parse_within(input, &limits)
        .map(|_| ())
        .expect_err("over the limit")
        .located_message()
}

/// The line for `input`, whose tree is read under the default limits and whose
/// typed read is refused under `limits`.
fn typed_line<T: DeserializeOwned>(input: &str, limits: Limits) -> String {
    let document = Document {
        limits,
        ..parse(input).expect("the default limits read it")
    };
    let refused = document.typed::<T>().map(|_| ());
    refused.expect_err("over the limit").located_message()
}

#[test]
fn a_tree_over_each_limit() {
    for (input, limits, line) in [
        (
            "{\"a\": 12}",
            of_input_bytes(8),
            "the input is 9 bytes, over the 8-byte input cap",
        ),
        (
            "{\"a\":{\"b\":{\"c\":1}}}",
            of_depth(2),
            "the document nests deeper than 2 levels at `a.b`, line 1 column 11",
        ),
        (
            "[1, 2, 3]",
            of_nodes(3),
            "the document holds more than 3 keys, values, lists and mappings in all, aliases \
             expanded at line 1, column 8",
        ),
        (
            "[&a 1, *a, *a]",
            of_alias_events(1),
            "alias replay limit exceeded: total_replayed_events=2 > 1 at line 1, column 5",
        ),
        (
            "[&a 1, *a]",
            of_alias_events(0),
            "the anchors (&name) of the document hold more than 0 values in all; anchor less \
             content, or remove the anchors that no alias uses at line 1, column 5",
        ),
        (
            "\"\\L\\L\\L\"",
            of_input_bytes(8),
            "the text of the document, aliases expanded, is over 8 bytes in all at line 1, \
             column 1",
        ),
        (
            "&a [&b \"\\L\\L\\L\"]",
            of_input_bytes(16),
            "the text under the anchors (&name) of the document is over 16 bytes in all at line \
             1, column 8",
        ),
    ] {
        assert_eq!(tree_line(input, limits), line, "{input}");
    }
}

#[test]
fn a_typed_read_over_each_limit_the_parser_counts() {
    type Lists = BTreeMap<String, Vec<u8>>;
    assert_eq!(
        typed_line::<Lists>("a: [1, 2, 3]", of_nodes(4)),
        "a: budget breached: Nodes { nodes: 5 } at line 1, column 8"
    );
    assert_eq!(
        typed_line::<Vec<u8>>("[&a 1, *a, *a]", of_alias_events(1)),
        "alias replay limit exceeded: total_replayed_events=2 > 1 at line 1, column 5"
    );
    assert_eq!(
        typed_line::<Lists>("a: [&a 1, &b 2, &c 3]", of_alias_events(1)),
        "a: budget breached: RecordedAnchorEvents { recorded_anchor_events: 3 } at line 1, \
         column 20"
    );
    assert_eq!(
        typed_line::<Vec<String>>("[\"\\L\\L\\L\"]", of_input_bytes(8)),
        "budget breached: ScalarBytes { total_scalar_bytes: 9 } at line 1, column 2"
    );
    assert_eq!(
        typed_line::<Vec<Vec<String>>>("&a [&b [\"\\L\\L\\L\"]]", of_input_bytes(16)),
        "[0]: budget breached: RecordedAnchorBytes { recorded_anchor_bytes: 18 } at line 1, \
         column 9"
    );
}

#[test]
fn the_parsers_own_depth() {
    let refused = |input: &str| from_str::<BTreeMap<String, Chain>>(input).map(|_| ());
    assert_eq!(
        refused("k: x").expect_err("too deep").located_message(),
        "k: budget breached: Depth { depth: 129 } at line 1, column 4"
    );
    let err = from_str::<Chain>("x").expect_err("too deep");
    assert_eq!(
        err.located_message(),
        "budget breached: Depth { depth: 129 } at line 1, column 1"
    );
    // The tree is refused by this crate before the parser's depth, unless its
    // visitor counts no levels.
    let nested = format!("{}{}", "[".repeat(11), "]".repeat(11));
    let refusal = read(&nested, Read::Tree, &of_depth(2), |de| {
        IgnoredAny::deserialize(de)
    })
    .map(|_| ())
    .expect_err("too deep");
    assert_eq!(
        YamlError::from_refusal(refusal, &|| Some("k".to_owned())).located_message(),
        "budget breached: Depth { depth: 11 } at line 1, column 11"
    );
}

/// The refusal of aliases nested past the parser's own limit. No document is
/// known to reach it before another limit, so the read hands the error back.
fn nested_aliases(which: Read) -> Refusal {
    read("[1]", which, &Limits::default(), |de| {
        let elsewhere = String::deserialize(de).expect_err("a list is no string");
        Err::<(), _>(serde_saphyr::Error::AliasReplayStackDepthExceeded {
            depth: 129,
            max_depth: 128,
            location: elsewhere.location().expect("a place"),
        })
    })
    .expect_err("handed back")
}

#[test]
fn aliases_nested_past_the_parsers_limit() {
    let line = "alias replay stack depth exceeded: depth=129 > 128 at line 1, column 1";
    let tree = YamlError::from_refusal(nested_aliases(Read::Tree), &|| Some("k".to_owned()));
    assert_eq!(tree.located_message(), line);
    let refusal = nested_aliases(Read::Typed).at_field("k");
    let typed = YamlError::from_refusal(refusal, &|| Some("k".to_owned()));
    assert_eq!(typed.located_message(), format!("k: {line}"));
    // The limit is the depth of the read, not the parser's own.
    let depth = Over {
        limit: Limit::Depth,
        most: 120,
        given: None,
    };
    assert_eq!((tree.over, typed.over), (Some(depth), Some(depth)));
}
