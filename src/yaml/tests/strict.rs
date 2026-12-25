//! The tree read as `serde` re-reads a buffered enum (`read.rs` lists how: a
//! `null` is a unit value, a unit takes `{}`, a unit struct `{}` or `[]`, a
//! non-negative integer is unsigned), through `trace`, which keeps the
//! failure's path as segments.

use crate::yaml::fault::Fault;
use crate::yaml::read::{Traced, trace};
use crate::yaml::{Value, parse};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, MapAccess, Visitor};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Deserialize)]
struct Pair {
    #[expect(dead_code, reason = "read only to make serde check it")]
    a: u8,
}

#[derive(Debug, Deserialize)]
struct Wrapped(u8);

#[derive(Debug, Deserialize)]
struct Marker;

#[derive(Debug, Deserialize)]
enum Shape {
    Dot,
    Line(u8),
}

/// Reads a mapping's first key and leaves the rest, as no derived type does.
struct FirstKey;

impl<'de> Deserialize<'de> for FirstKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(FirstKey)
    }
}

impl<'de> Visitor<'de> for FirstKey {
    type Value = FirstKey;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a mapping")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<FirstKey, A::Error> {
        map.next_key::<String>().map(|_| FirstKey)
    }
}

fn tree(yaml: &str) -> Value {
    parse(yaml).expect("well-formed").into_tree()
}

/// How `T` fails on `yaml`.
fn traced<T: DeserializeOwned>(yaml: &str) -> Traced {
    let Err(traced) = trace::<T>(&tree(yaml)) else { panic!("{yaml} reads") };
    traced
}

fn refused<T: DeserializeOwned>(yaml: &str) -> Fault {
    traced::<T>(yaml).fault
}

#[test]
fn every_kind_of_node_reads_as_itself() {
    let yaml = "[~, true, -1, 18446744073709551615, 1.5, x, [1], {k: 2}]";
    assert_eq!(
        trace::<Vec<serde_json::Value>>(&tree(yaml)).ok(),
        serde_json::json!([null, true, -1, 18_446_744_073_709_551_615_u64, 1.5, "x", [1], {"k": 2}])
            .as_array()
            .cloned()
    );
    let scalar = refused::<Vec<serde_json::Value>>("5");
    assert!(matches!(scalar, Fault::InvalidType { .. }), "{scalar:?}");
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "t")]
enum Tagged {
    First { n: u8 },
}

#[test]
fn a_variant_named_by_its_index_reads() {
    let first = trace::<Tagged>(&tree("{ t: 0, n: 3 }"));
    assert_eq!(first.ok(), Some(Tagged::First { n: 3 }));
    let other = refused::<Tagged>("{ t: 1, n: 3 }");
    assert!(matches!(other, Fault::InvalidValue { .. }), "{other:?}");
}

#[test]
fn a_null_list_mapping_or_struct_is_refused_and_a_null_option_is_none() {
    let unit = |expected: &str| Fault::InvalidType {
        unexpected: "unit value".to_owned(),
        expected: expected.to_owned(),
    };
    assert_eq!(refused::<Vec<u8>>("~"), unit("a sequence"));
    assert_eq!(refused::<BTreeMap<String, u8>>("~"), unit("a map"));
    assert_eq!(refused::<Pair>("~"), unit("struct Pair"));
    assert!(matches!(trace::<Option<Vec<u8>>>(&tree("~")), Ok(None)));
    assert!(matches!(
        refused::<Option<Vec<u8>>>("x"),
        Fault::InvalidType { .. }
    ));
}

#[test]
fn enums_and_newtype_structs_read() {
    assert!(matches!(trace::<Shape>(&tree("Dot")), Ok(Shape::Dot)));
    let line = trace::<Shape>(&tree("{ Line: 3 }")).ok();
    assert!(matches!(line, Some(Shape::Line(3))));
    assert!(matches!(refused::<Shape>("5"), Fault::Custom(_)));
    assert!(matches!(
        trace::<Wrapped>(&tree("7")).ok(),
        Some(Wrapped(7))
    ));
    assert!(matches!(refused::<Wrapped>("x"), Fault::InvalidType { .. }));
}

#[test]
fn an_enum_is_not_read_from_a_mapping_of_no_key_or_of_two() {
    for yaml in ["{}", "{ Line: 1, Dot: 2 }"] {
        let Fault::Custom(message) = refused::<Shape>(yaml) else { panic!("{yaml}") };
        assert!(message.contains("as its one key"), "{message}");
    }
}

#[test]
fn the_failure_path_is_kept_as_segments() {
    let path = traced::<Vec<Pair>>("[ { a: 1 }, { a: x } ]").path;
    let segments: Vec<String> = path.iter().map(ToString::to_string).collect();
    assert_eq!(segments, ["[1]", "a"]);
}

#[test]
fn a_list_or_mapping_read_only_in_part_is_refused() {
    let short = refused::<[u8; 2]>("[1, 2, 3]");
    assert!(
        matches!(short, Fault::InvalidLength { len: 3, .. }),
        "{short:?}"
    );
    let part = refused::<FirstKey>("{a: 1, b: 2}");
    assert!(matches!(part, Fault::InvalidLength { .. }), "{part:?}");
    let scalar = refused::<FirstKey>("5");
    assert!(matches!(scalar, Fault::InvalidType { .. }), "{scalar:?}");
}

#[test]
fn a_unit_takes_an_empty_mapping_and_a_unit_struct_an_empty_list_too() {
    // As serde's buffered re-read does.
    assert!(trace::<()>(&tree("{}")).is_ok());
    assert!(trace::<()>(&tree("~")).is_ok());
    assert!(matches!(refused::<()>("{a: 1}"), Fault::InvalidType { .. }));
    assert!(matches!(trace::<Marker>(&tree("{}")), Ok(Marker)));
    assert!(matches!(trace::<Marker>(&tree("[]")), Ok(Marker)));
    assert!(matches!(refused::<Marker>("5"), Fault::InvalidType { .. }));
    assert!(matches!(trace::<Shape>(&tree("{Dot: {}}")), Ok(Shape::Dot)));
    for held in ["{a: 1}", "[1]"] {
        let refusal = refused::<Marker>(held);
        assert!(matches!(refusal, Fault::InvalidType { .. }), "{refusal:?}");
    }
}
