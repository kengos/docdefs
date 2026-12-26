//! What `from_value` reads from a document's tree and `from_str` refuses in
//! the document itself.

use crate::yaml::{YamlError, YamlErrorKind, from_str, from_value, parse};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

/// `input` read from its tree, asserting that it is refused from its source.
fn only_from_the_tree<T: DeserializeOwned + std::fmt::Debug>(input: &str) -> T {
    let refusal: YamlError = from_str::<T>(input).expect_err("refused from the source");
    assert_eq!(refusal.kind, YamlErrorKind::Shape, "{refusal:?}");
    let tree = parse(input).expect("well-formed").into_tree();
    from_value(&tree).expect("read from the tree")
}

#[derive(Debug, Deserialize, PartialEq)]
struct Marker;

#[derive(Debug, Deserialize, PartialEq)]
enum Shape {
    Dot,
    Line { from: u8, to: u8 },
}

#[derive(Debug, Deserialize, PartialEq)]
struct Pair {
    n: u8,
    name: String,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "t")]
enum Tagged {
    First { n: u8 },
    Second { n: u8 },
}

#[test]
fn a_list_is_the_fields_of_a_struct_in_order() {
    assert_eq!(
        only_from_the_tree::<Pair>("[1, x]"),
        Pair {
            n: 1,
            name: "x".to_owned()
        }
    );
    assert_eq!(
        only_from_the_tree::<Shape>("{Line: [1, 2]}"),
        Shape::Line { from: 1, to: 2 }
    );
}

#[test]
fn an_empty_mapping_is_a_unit() {
    only_from_the_tree::<()>("{}");
}

#[test]
fn an_empty_mapping_is_a_unit_struct() {
    assert_eq!(only_from_the_tree::<Marker>("{}"), Marker);
}

#[test]
fn an_empty_list_is_a_unit_struct() {
    assert_eq!(only_from_the_tree::<Marker>("[]"), Marker);
}

#[test]
fn an_empty_mapping_is_the_content_of_a_unit_variant() {
    assert_eq!(only_from_the_tree::<Shape>("{Dot: {}}"), Shape::Dot);
}

#[test]
fn an_integer_is_the_index_of_a_tagged_variant() {
    assert_eq!(
        only_from_the_tree::<Tagged>("{t: 0, n: 3}"),
        Tagged::First { n: 3 }
    );
    assert_eq!(
        only_from_the_tree::<Tagged>("{t: 1, n: 3}"),
        Tagged::Second { n: 3 }
    );
}

#[test]
fn an_integer_of_65_to_128_bits_is_rounded_into_a_json_value() {
    for (integer, rounded) in [
        // 2^64, 2^128 - 1, -2^63 - 1 and -2^127.
        ("18446744073709551616", 18_446_744_073_709_551_616.0),
        (
            "340282366920938463463374607431768211455",
            340_282_366_920_938_463_463_374_607_431_768_211_456.0,
        ),
        ("-9223372036854775809", -9_223_372_036_854_775_808.0),
        (
            "-170141183460469231731687303715884105728",
            -170_141_183_460_469_231_731_687_303_715_884_105_728.0,
        ),
    ] {
        let read: serde_json::Value = only_from_the_tree(integer);
        assert_eq!(read, json!(rounded), "{integer}");
    }
}

#[test]
fn both_read_an_integer_of_any_other_width_into_a_json_value() {
    // 2^64 - 1 and 2^128.
    for (integer, value) in [
        (
            "18446744073709551615",
            json!(18_446_744_073_709_551_615_u64),
        ),
        (
            "340282366920938463463374607431768211456",
            json!(340_282_366_920_938_463_463_374_607_431_768_211_456.0),
        ),
    ] {
        let tree = parse(integer).expect("well-formed").into_tree();
        assert_eq!(from_str::<serde_json::Value>(integer).as_ref(), Ok(&value));
        assert_eq!(from_value::<serde_json::Value>(&tree).as_ref(), Ok(&value));
    }
}
