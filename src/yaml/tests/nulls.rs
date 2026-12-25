//! `Document::typed_noting_nulls`: the typed read of the source, plus each
//! path where the typed read asked for a list, a mapping or a struct and the
//! YAML node is null (a key with no value, `~`, `null`). It reads what
//! `Document::typed` reads, value and error alike, and agrees with the strict
//! tree read (`yaml::strict::trace`) on where the first such null is.

use crate::yaml::nulls::{self, Found, NullAsEmpty, Walk, Wants};
use crate::yaml::parser::has_document;
use crate::yaml::strict::trace;
use crate::yaml::{Value, parse};
use serde::Deserialize;
use serde::de::{
    DeserializeOwned, Deserializer, EnumAccess, Error as _, IgnoredAny, IntoDeserializer,
    MapAccess, SeqAccess, Visitor,
};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::time::Duration;

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Inner {
    items: Vec<u8>,
    n: u8,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Doc {
    items: Vec<u8>,
    table: BTreeMap<String, u8>,
    lookup: HashMap<String, u8>,
    inner: Inner,
    list: Vec<Inner>,
    maybe: Option<Vec<u8>>,
    maybe_inner: Option<Inner>,
    wrapped: Wrapped,
    name: String,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
struct Wrapped(Vec<u8>);

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Groups {
    groups: BTreeMap<String, Vec<Inner>>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "type")]
enum Tagged {
    A { items: Vec<u8> },
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(untagged)]
enum Untagged {
    A { items: Vec<u8> },
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(bound(deserialize = "E: Deserialize<'de>"))]
struct Holder<E> {
    #[serde(default)]
    kind: Option<E>,
    #[serde(default)]
    items: Vec<u8>,
}

/// What `typed_noting_nulls` read, with each recorded null as `(path, wants)`.
fn noted<T: DeserializeOwned>(yaml: &str) -> (T, Vec<(String, Wants)>) {
    let (value, found) = parse(yaml)
        .expect("well-formed")
        .typed_noting_nulls()
        .unwrap_or_else(|err| panic!("{yaml}: {err:?}"));
    let found = found.into_iter().map(|n| (n.path, n.wants)).collect();
    (value, found)
}

fn at(path: &str, wants: Wants) -> (String, Wants) {
    (path.to_string(), wants)
}

#[test]
fn every_spelling_of_null_is_recorded_at_a_list_a_mapping_and_a_struct() {
    for spelling in ["", " ~", " null", " Null", " NULL"] {
        for (key, wants) in [
            ("items", Wants::Sequence),
            ("table", Wants::Mapping),
            ("inner", Wants::Mapping),
        ] {
            let (doc, found) = noted::<Doc>(&format!("{key}:{spelling}\n"));
            assert_eq!(doc, Doc::default());
            assert_eq!(found, [at(key, wants)], "{key}:{spelling}");
        }
    }
}

#[test]
fn a_null_is_recorded_at_its_path_through_a_struct_a_list_and_a_map() {
    let yaml = "groups:\n  g:\n    - n: 1\n    - items:\n      n: 2\n    -\n  h: ~\n";
    let (groups, found) = noted::<Groups>(yaml);
    assert_eq!(groups.groups["g"].len(), 3);
    assert_eq!(
        found,
        [
            at("groups.g[1].items", Wants::Sequence),
            at("groups.g[2]", Wants::Mapping),
            at("groups.h", Wants::Sequence),
        ]
    );
    let (_, found) = noted::<Vec<Inner>>("- n: 1\n- items: ~\n");
    assert_eq!(found, [at("[1].items", Wants::Sequence)]);
    let (_, found) = noted::<Doc>("wrapped:\nlookup:\ninner:\n  items:\n");
    assert_eq!(
        found,
        [
            at("wrapped", Wants::Sequence),
            at("lookup", Wants::Mapping),
            at("inner.items", Wants::Sequence),
        ]
    );
}

#[test]
fn a_root_null_is_recorded_at_the_root() {
    let (doc, found) = noted::<Doc>("---\n");
    assert_eq!(doc, Doc::default());
    assert_eq!(found, [at(".", Wants::Mapping)]);
    assert_eq!(noted::<Doc>("~").1, [at(".", Wants::Mapping)]);
    assert_eq!(noted::<Vec<u8>>("~").1, [at(".", Wants::Sequence)]);
    assert_eq!(
        noted::<BTreeMap<String, u8>>("null").1,
        [at(".", Wants::Mapping)]
    );
}

#[test]
fn an_input_with_no_document_is_not_recorded() {
    // serde-saphyr 2.1 reads a stream with no document (empty, blank or
    // comment-only input, a byte order mark alone, a lone `...`) as an empty
    // collection, so `typed_noting_nulls` records nothing for it.
    for yaml in [
        "",
        " \n",
        "\n\t\n",
        "# c\n",
        "  # c\n\n# d",
        "\u{feff}# c\n",
        "\u{feff}",
        "...",
        "...\n# c\n",
        "# c\r",
        "\r",
        "\u{feff}...\n",
    ] {
        let (doc, found) = noted::<Doc>(yaml);
        assert_eq!(doc, Doc::default(), "{yaml:?}");
        assert_eq!(found, [], "{yaml:?}");
        assert_eq!(noted::<Vec<u8>>(yaml).1, [], "{yaml:?}");
    }
}

#[test]
fn an_input_with_an_explicit_document_records_its_root_null() {
    for yaml in [
        "# c\n---\n",
        "# c\r---\n",
        "---\n...\n",
        "...\n---\n",
        "%YAML 1.2\n---\n",
    ] {
        assert_eq!(noted::<Doc>(yaml).1, [at(".", Wants::Mapping)], "{yaml:?}");
    }
}

#[test]
fn a_lone_carriage_return_ends_a_comment_line() {
    // YAML reads a lone `\r` as a line break, so `items:` is a key of the
    // document, not part of the comment before it.
    assert_eq!(
        noted::<Doc>("# c\ritems:\n").1,
        [at("items", Wants::Sequence)]
    );
}

#[test]
fn the_parser_says_whether_a_stream_holds_a_document() {
    // This test fails if the parser stops reporting a failed read of the null
    // it synthesizes for a stream with no document as `Eof`; `has_document`
    // depends on that `Eof`.
    for yaml in [
        "",
        " \n",
        "# c\n",
        "\u{feff}",
        "\u{feff}# c\n",
        "...",
        "...\n...\n",
        "# c\r",
        "\r",
        "# c\r\n\r\n",
    ] {
        assert!(!has_document(yaml), "{yaml:?}");
    }
    for yaml in [
        "---\n",
        "--- # c\n",
        "~",
        "null",
        "!!null ~",
        "# c\n---\n",
        "# c\r---\n",
        "---\n...\n",
        "...\n---\n",
        "%YAML 1.2\n---\n",
        "true",
        "a: 1",
    ] {
        assert!(has_document(yaml), "{yaml:?}");
    }
}

#[test]
fn an_empty_collection_an_absent_key_and_an_option_are_not_recorded() {
    let yaml = "items: []\ntable: {}\ninner: {}\nlist: []\nmaybe: ~\nmaybe_inner:\nname: x\n";
    let (doc, found) = noted::<Doc>(yaml);
    assert_eq!(doc, Doc::default_with_name("x"));
    assert_eq!(found, []);
    let (doc, found) = noted::<Doc>("maybe: [1]\nmaybe_inner: { n: 3 }\n");
    assert_eq!(doc.maybe, Some(vec![1]));
    assert_eq!(doc.maybe_inner.map(|i| i.n), Some(3));
    assert_eq!(found, []);
    assert_eq!(noted::<Doc>("{}").1, []);
}

impl Doc {
    fn default_with_name(name: &str) -> Doc {
        Doc {
            name: name.to_string(),
            ..Doc::default()
        }
    }
}

#[test]
fn a_null_below_an_option_is_recorded_where_the_option_is_some() {
    let (doc, found) = noted::<Doc>("maybe_inner:\n  items:\n");
    assert_eq!(doc.maybe_inner, Some(Inner::default()));
    assert_eq!(found, [at("maybe_inner.items", Wants::Sequence)]);
}

#[test]
fn a_null_in_a_buffered_enum_is_not_walked_and_fails_as_typed_does() {
    for yaml in ["type: A\nitems:\n", "items:\n"] {
        assert_same_read::<Tagged>(yaml);
        assert_same_read::<Untagged>(yaml);
        let document = parse(yaml).expect("well-formed");
        assert!(document.typed::<Tagged>().is_err());
        assert!(document.typed::<Untagged>().is_err());
    }
    let yaml = "kind: { type: A, items: [1] }\nitems:\n";
    let (holder, found) = noted::<Holder<Tagged>>(yaml);
    assert_eq!(holder.kind, Some(Tagged::A { items: vec![1] }));
    assert_eq!(found, [at("items", Wants::Sequence)]);
    let (_, found) = noted::<Holder<Untagged>>("kind: { items: [1] }\nitems:\n");
    assert_eq!(found, [at("items", Wants::Sequence)]);
}

#[test]
fn an_alias_of_a_null_is_recorded_at_the_alias() {
    let yaml = "inner: &empty\nlist:\n  - *empty\nitems: *empty\n";
    let (doc, found) = noted::<Doc>(yaml);
    assert_eq!(doc.list, [Inner::default()]);
    assert_eq!(
        found,
        [
            at("inner", Wants::Mapping),
            at("list[0]", Wants::Mapping),
            at("items", Wants::Sequence),
        ]
    );
}

#[test]
fn a_tree_that_does_not_match_the_source_records_nothing_below_the_mismatch() {
    // The door's own tree always matches its source. A hand-built tree that
    // does not match makes `Seed` read values with no tree node.
    let source = "items: [1, 2]\nlist:\n  - n: 1\ninner:\n  items:\n";
    let expected: Doc = parse(source).expect("well-formed").typed().expect("typed");
    for tree in [
        Value::Mapping(vec![]),
        Value::Sequence(vec![]),
        Value::Mapping(vec![
            ("items".to_string(), Value::Sequence(vec![Value::Int(1)])),
            ("list".to_string(), Value::Mapping(vec![])),
            ("inner".to_string(), Value::Sequence(vec![])),
        ]),
    ] {
        let (doc, found) = nulls::typed::<Doc>(source, &tree).expect("typed");
        assert_eq!(doc, expected);
        assert_eq!(found, []);
    }
}

#[test]
fn a_key_the_read_ignores_still_counts_as_an_entry_of_the_tree() {
    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Loose {
        items: Vec<u8>,
    }
    let (loose, found) = noted::<Loose>("extra: 1\nitems:\n");
    assert_eq!(loose, Loose::default());
    assert_eq!(found, [at("items", Wants::Sequence)]);
}

/// A byte read through the `seq` hint, taking it by `visit_u64` only.
#[derive(Debug)]
struct ByteBySeqHint(#[expect(dead_code, reason = "compared through the Debug output")] u64);

impl<'de> Deserialize<'de> for ByteBySeqHint {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Byte;
        impl Visitor<'_> for Byte {
            type Value = u64;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a byte")
            }

            fn visit_u64<E>(self, v: u64) -> Result<u64, E> {
                Ok(v)
            }
        }
        d.deserialize_seq(Byte).map(ByteBySeqHint)
    }
}

#[test]
fn an_element_deserializer_that_is_not_the_parsers_own_is_read_directly() {
    // The parser reads each byte of a `!!binary` list through a
    // `U8Deserializer`, which calls `visit_u8` whatever the hint. The tree
    // holds the `!!binary` scalar as a string, so a byte has no tree node and
    // its `U8Deserializer` is not wrapped in `Walk`; the value equals
    // `typed`'s.
    assert_same_read::<Vec<ByteBySeqHint>>("!!binary AQI=");
    let (bytes, found) = noted::<Vec<ByteBySeqHint>>("!!binary AQI=");
    assert_eq!(format!("{bytes:?}"), "[ByteBySeqHint(1), ByteBySeqHint(2)]");
    assert_eq!(found, []);
}

#[test]
fn a_binary_scalar_read_as_a_list_keeps_later_nulls_at_their_paths() {
    let (doc, found) = noted::<Doc>("items: !!binary AQI=\nlist:\n  -\n");
    assert_eq!(doc.items, [1, 2]);
    assert_eq!(found, [at("list[0]", Wants::Mapping)]);
}

/// Asserts the two reads of `yaml` agree: the same value, or the same error
/// in every field.
fn assert_same_read<T: DeserializeOwned + fmt::Debug>(yaml: &str) {
    let document = parse(yaml).expect("well-formed");
    let typed = document.typed::<T>();
    let noting = document.typed_noting_nulls::<T>().map(|(value, _)| value);
    assert_eq!(format!("{typed:?}"), format!("{noting:?}"), "{yaml}");
}

#[test]
fn the_value_and_the_error_are_those_of_typed() {
    for yaml in [
        "items: [1, 2]\nname: x\n",
        "items: [1, 2, 300]\n",
        "items: abc\n",
        "table: [1]\n",
        "inner: 5\n",
        "nope: 1\n",
        "list:\n  - items: [1, x]\n",
        "list:\n  - items: [1]\n  - n: 1\n    extra: 2\n",
        "wrapped: {a: 1}\n",
        "maybe: {a: 1}\n",
        "name: [1]\n",
        "list: [1]\n",
        "inner:\n  n: 256\n",
        "items:\ntable: x\n",
        "- 1\n",
        "\"quoted\"\n",
    ] {
        assert_same_read::<Doc>(yaml);
    }
    assert_same_read::<Groups>("groups:\n  g:\n    - items: [x]\n");
    assert_same_read::<Vec<Inner>>("- n: 1\n- n: x\n");
}

#[test]
fn the_first_recorded_null_is_where_the_strict_tree_read_fails() {
    for yaml in [
        "items:\n",
        "table: ~\nitems:\n",
        "name: x\ninner:\n  n: 1\n  items: null\n",
        "list:\n  - n: 1\n  - items:\n",
        "wrapped:\n",
        "lookup: NULL\n",
        "list:\n  -\n",
        "inner: &e\nlist:\n  - *e\n",
        "---\n",
    ] {
        let tree = parse(yaml).expect("well-formed").into_tree();
        let Err(traced) = trace::<Doc>(&tree) else {
            panic!("{yaml} reads strictly");
        };
        let (_, found) = noted::<Doc>(yaml);
        assert_eq!(traced.path.to_string(), found[0].0, "{yaml}");
    }
}

/// How `T` fails when read through [`Walk`] from a string, and how it
/// fails read from the string directly.
fn failures_over_a_string<T: DeserializeOwned>() -> (String, String) {
    let de = || IntoDeserializer::<serde::de::value::Error>::into_deserializer("x");
    let mut state = Found::default();
    let walked = T::deserialize(Walk::new(de(), &Value::Null, &mut state)).err();
    let plain = T::deserialize(de()).err();
    (
        walked.expect("a string is not that").to_string(),
        plain.expect("a string is not that").to_string(),
    )
}

#[test]
fn a_visit_method_the_wrappers_do_not_override_fails_with_the_callers_expecting_message() {
    // When a collection is read from a scalar, the parser returns its own
    // error without calling the visitor, so a string deserializer is used to
    // call the default visit methods.
    for (walked, plain) in [
        failures_over_a_string::<Vec<u8>>(),
        failures_over_a_string::<BTreeMap<String, u8>>(),
        failures_over_a_string::<Inner>(),
        failures_over_a_string::<Option<Vec<u8>>>(),
        failures_over_a_string::<Wrapped>(),
    ] {
        assert_eq!(walked, plain);
    }
}

// ---- every other hint goes to the parser's deserializer unchanged ----

/// A `Deserialize` that asks for the hint numbered `K`, takes whatever the
/// parser gives it, and returns the name of the visit method the parser called.
#[derive(Debug)]
struct Hinted<const K: u8>(
    #[expect(dead_code, reason = "compared through the Debug output")] String,
);

struct Anything;

impl<'de> Visitor<'de> for Anything {
    type Value = String;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("anything")
    }

    fn visit_bool<E>(self, v: bool) -> Result<String, E> {
        Ok(format!("bool {v}"))
    }

    fn visit_i64<E>(self, v: i64) -> Result<String, E> {
        Ok(format!("i64 {v}"))
    }

    fn visit_u64<E>(self, v: u64) -> Result<String, E> {
        Ok(format!("u64 {v}"))
    }

    fn visit_i128<E>(self, v: i128) -> Result<String, E> {
        Ok(format!("i128 {v}"))
    }

    fn visit_u128<E>(self, v: u128) -> Result<String, E> {
        Ok(format!("u128 {v}"))
    }

    fn visit_f64<E>(self, v: f64) -> Result<String, E> {
        Ok(format!("f64 {v}"))
    }

    fn visit_str<E>(self, v: &str) -> Result<String, E> {
        Ok(format!("str {v}"))
    }

    fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<String, E> {
        Ok(format!("bytes {v:?}"))
    }

    fn visit_unit<E>(self) -> Result<String, E> {
        Ok("unit".to_string())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<String, A::Error> {
        let mut len = 0;
        while seq.next_element::<IgnoredAny>()?.is_some() {
            len += 1;
        }
        Ok(format!("seq {len}"))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<String, A::Error> {
        let mut len = 0;
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {
            len += 1;
        }
        Ok(format!("map {len}"))
    }

    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<String, A::Error> {
        let (name, _) = data.variant::<String>()?;
        Ok(format!("variant {name}"))
    }
}

impl<'de, const K: u8> Deserialize<'de> for Hinted<K> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let seen = match K {
            0 => d.deserialize_any(Anything),
            1 => d.deserialize_bool(Anything),
            2 => d.deserialize_i8(Anything),
            3 => d.deserialize_i16(Anything),
            4 => d.deserialize_i32(Anything),
            5 => d.deserialize_i64(Anything),
            6 => d.deserialize_i128(Anything),
            7 => d.deserialize_u8(Anything),
            8 => d.deserialize_u16(Anything),
            9 => d.deserialize_u32(Anything),
            10 => d.deserialize_u64(Anything),
            11 => d.deserialize_u128(Anything),
            12 => d.deserialize_f32(Anything),
            13 => d.deserialize_f64(Anything),
            14 => d.deserialize_char(Anything),
            15 => d.deserialize_str(Anything),
            16 => d.deserialize_string(Anything),
            17 => d.deserialize_bytes(Anything),
            18 => d.deserialize_byte_buf(Anything),
            19 => d.deserialize_unit(Anything),
            20 => d.deserialize_unit_struct("Marker", Anything),
            21 => d.deserialize_tuple(2, Anything),
            22 => d.deserialize_tuple_struct("Pair", 2, Anything),
            23 => d.deserialize_enum("E", &["A", "B"], Anything),
            24 => d.deserialize_identifier(Anything),
            25 => d.deserialize_ignored_any(Anything),
            _ => return Err(D::Error::custom("no such hint")),
        };
        seen.map(Hinted)
    }
}

macro_rules! hinted_reads {
    ($yaml:expr; $($k:literal)+) => {
        $( assert_same_read::<Hinted<$k>>($yaml); )+
    };
}

#[test]
fn every_other_hint_reads_what_the_parser_reads_for_it() {
    for yaml in [
        "1",
        "-1",
        "300",
        "1.5",
        "true",
        "x",
        "'a'",
        "~",
        "",
        "[1, 2]",
        "[1, 2, 3]",
        "{a: 1}",
        "{}",
        "[]",
        "A",
        "{A: 1}",
        "!!binary AQI=",
        "340282366920938463463374607431768211455",
    ] {
        hinted_reads!(yaml; 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25);
    }
    // No such hint: this runs the `_` arm of `Hinted::deserialize`.
    assert!(
        parse("1")
            .expect("well-formed")
            .typed::<Hinted<26>>()
            .is_err()
    );
}

// ---- the walk is linear in the number of keys ----

#[test]
fn a_hundred_thousand_null_keys_are_read_within_the_deadline() {
    // Looking each key up by name in the tree, or spelling the path at every
    // node, would be quadratic: 10^10 steps, far past the deadline.
    let yaml: String = (0..100_000).map(|i| format!("k{i}: ~\n")).collect();
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let read = parse(&yaml).map(|doc| doc.typed_noting_nulls::<BTreeMap<String, Vec<u8>>>());
        // The receiver is gone only after the deadline already failed.
        send.send(read).ok();
    });
    let read = recv
        .recv_timeout(Duration::from_secs(60))
        .expect("the walk finishes in time");
    let (map, found) = read.expect("well-formed").expect("typed");
    assert_eq!(map.len(), 100_000);
    assert_eq!(found.len(), 100_000);
    assert_eq!(found[99_999].path, "k99999");
    assert_eq!(found[99_999].wants, Wants::Sequence);
}

#[test]
fn a_recorded_null_prints_its_path_and_wants_in_debug_output() {
    let found = NullAsEmpty {
        path: "a".to_string(),
        wants: Wants::Mapping,
    };
    assert_eq!(
        format!("{found:?}"),
        r#"NullAsEmpty { path: "a", wants: Mapping }"#
    );
}
