//! Typed reads through the door — from a document's source and from a tree —
//! and the tree's own accessors.

use crate::yaml::{Value, YamlErrorKind, from_str, from_value, parse};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Doc {
    items: Vec<Entry>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
}

#[test]
fn a_typed_read_takes_the_parser_scalar_rules() {
    // A plain scalar lands in a string field as its text, which a tree,
    // having read `2024` as a number, would refuse.
    let doc: Doc = from_str("items:\n  - name: 2024\n").expect("reads");
    assert_eq!(doc.items[0].name, "2024");
    let tree = parse("items:\n  - name: 2024\n")
        .expect("parses")
        .into_tree();
    assert_eq!(
        from_value::<Doc>(&tree).expect_err("strict").kind,
        YamlErrorKind::Shape
    );
}

#[test]
fn a_typed_failure_carries_the_field_path_and_location() {
    let document = parse("items:\n  - name: a\n    bogus: x\n").expect("well-formed");
    assert!(document.tree().get("items").is_some());
    let err = document.typed::<Doc>().expect_err("unknown field");
    assert_eq!(err.kind, YamlErrorKind::Shape);
    assert_eq!(err.path.as_deref(), Some("items[0].bogus"));
    assert_eq!((err.line, err.column), (3, 5), "{err:?}");
    assert!(err.message.contains("unknown field `bogus`"), "{err:?}");
}

#[test]
fn a_typed_read_runs_every_check_first() {
    let err = from_str::<Doc>("items:\n  - name: .inf\n").expect_err("refused");
    // Read for its type alone, `.inf` would be the string a name is.
    assert_eq!(err.kind, YamlErrorKind::NonFinite);
}

#[derive(Debug, Deserialize, PartialEq)]
struct Count(u32);

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Fill {
    None,
    Solid(String),
}

#[derive(Debug, Deserialize, PartialEq)]
struct Shapes {
    count: Count,
    fills: Vec<Fill>,
    label: Option<String>,
    note: Option<String>,
}

#[test]
fn a_tree_reads_newtypes_options_and_both_variant_spellings() {
    let tree = parse("count: 3\nfills: [none, { solid: red }]\nlabel: ~\nnote: hi\n")
        .expect("parses")
        .into_tree();
    let shapes: Shapes = from_value(&tree).expect("reads");
    assert_eq!(
        shapes,
        Shapes {
            count: Count(3),
            fills: vec![Fill::None, Fill::Solid("red".to_owned())],
            label: None,
            note: Some("hi".to_owned()),
        }
    );
}

#[test]
fn a_tree_failure_carries_the_path_below_the_subtree_and_no_location() {
    let tree = parse("count: 3\nfills: [none, [solid]]\nlabel: ~\nnote: ~\n")
        .expect("parses")
        .into_tree();
    let err = from_value::<Shapes>(&tree).expect_err("a variant is a name or a one-key mapping");
    assert_eq!(err.path.as_deref(), Some("fills[1]"));
    assert_eq!((err.line, err.column), (0, 0));
    assert!(err.message.contains("expected a variant name"), "{err:?}");
    // A sequence longer than the tuple it fills is refused, not truncated.
    let pair = parse("[1, 2, 3]").expect("parses").into_tree();
    assert!(from_value::<(i64, i64)>(&pair).is_err());
}

#[test]
fn a_tree_converts_to_json_both_ways_through_serde() {
    let tree = parse("a: ~\nb: true\nc: -3\nd: 18446744073709551615\ne: 1.5\nf: [x]\n")
        .expect("parses")
        .into_tree();
    let json = serde_json::json!({
        "a": null, "b": true, "c": -3, "d": 18_446_744_073_709_551_615_u64, "e": 1.5, "f": ["x"]
    });
    assert_eq!(serde_json::to_value(&tree).expect("serializes"), json);
    assert_eq!(from_value::<serde_json::Value>(&tree).expect("reads"), json);
}

#[test]
fn get_finds_a_key_only_in_a_mapping() {
    let tree = parse("a: 1\nb: 2\n").expect("parses").into_tree();
    assert_eq!(tree.get("b"), Some(&Value::Int(2)));
    assert_eq!(tree.get("c"), None);
    assert_eq!(Value::Int(1).get("a"), None);
}

#[derive(Debug, Deserialize, PartialEq)]
struct Pair(u8, u8);

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Table {
    rows: Vec<u8>,
    names: std::collections::BTreeMap<String, String>,
}

#[test]
fn a_null_is_no_list_mapping_or_struct_in_a_tree() {
    for yaml in ["rows: ~\nnames: {}\n", "rows: []\nnames: ~\n", "~"] {
        let tree = parse(yaml).expect("parses").into_tree();
        let err = from_value::<Table>(&tree).expect_err("refused");
        assert!(err.message.contains("there is no value"), "{err:?}");
    }
    assert!(from_value::<(u8, u8)>(&Value::Null).is_err());
    assert!(from_value::<Pair>(&Value::Null).is_err());
    let pair = parse("[1, 2]\n").expect("parses").into_tree();
    assert_eq!(from_value::<Pair>(&pair).expect("reads"), Pair(1, 2));
    assert_eq!(from_value::<(u8, u8)>(&pair).expect("reads"), (1, 2));
}

#[test]
fn a_key_with_no_value_is_refused_with_what_to_write_instead() {
    let list = "a list is needed here, but there is no value (an empty list is `[]`)";
    let mapping = "a mapping is needed here, but there is no value (an empty mapping is `{}`)";
    for null in ["", "~", "null", "Null", "NULL"] {
        for (yaml, path, reason) in [
            (format!("rows: {null}\n"), "rows", list),
            (format!("names: {null}\n"), "names", mapping),
        ] {
            let err = from_str::<Table>(&yaml).expect_err("refused");
            assert_eq!(err.kind, YamlErrorKind::Shape);
            assert_eq!(err.path.as_deref(), Some(path), "{yaml:?}");
            assert_eq!(err.line, 1, "{yaml:?}");
            let at = format!("at line {}, column {}", err.line, err.column);
            assert_eq!(err.message, *format!("{path}: {reason} {at}"), "{yaml:?}");
            // The message names where it is, so nothing is added to it.
            assert_eq!(err.located_message(), err.message.as_str());
            // A tree has no line, and gives the same reason.
            let tree = parse(&yaml).expect("parses").into_tree();
            let err = from_value::<Table>(&tree).expect_err("refused");
            assert_eq!((err.path.as_deref(), &*err.message), (Some(path), reason));
        }
    }
    // At the root there is no path to name.
    let root = from_str::<Table>("---\n~\n").expect_err("refused");
    assert_eq!(root.message, *format!("{mapping} at line 2, column 1"));
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Holder {
    Tables(#[expect(dead_code, reason = "read only to make serde check it")] Vec<Table>),
}

#[test]
fn a_missing_value_is_named_below_a_list_and_a_variant_too() {
    let err =
        from_str::<Vec<Holder>>("- tables: [{ rows: [] }, { rows: }]\n").expect_err("refused");
    assert_eq!(err.path.as_deref(), Some("[0].tables[1].rows"));
    assert!(err.message.contains("is `[]`"), "{err:?}");
}

#[test]
fn another_value_where_a_list_or_mapping_belongs_keeps_the_parsers_words() {
    for (yaml, wants) in [("rows: 5\n", "sequence"), ("names: 5\n", "mapping")] {
        let err = from_str::<Table>(yaml).expect_err("refused");
        let words = format!("expected {wants} start");
        assert!(err.message.contains(&words), "{err:?}");
    }
    let scalar = from_str::<(u8, bool)>("[1, ~]\n").expect_err("refused");
    assert!(!scalar.message.contains("no value"), "{scalar:?}");
}

#[test]
fn an_input_with_no_document_reads_as_an_empty_mapping_or_list() {
    for input in ["", "\n", "# only a comment\n"] {
        assert_eq!(from_str::<Table>(input).expect("reads"), Table::default());
        assert!(from_str::<Vec<u8>>(input).expect("reads").is_empty());
    }
}

#[test]
fn a_missing_value_reached_through_an_alias_is_named_too() {
    let err = from_str::<Table>("other: &n ~\nrows: *n\n").expect_err("refused");
    assert_eq!(err.path.as_deref(), Some("rows"));
    assert!(err.message.contains("is `[]`"), "{err:?}");
    assert_eq!(err.line, 2, "{err:?}");
}

#[test]
fn a_nan_the_tree_reads_as_a_string_is_no_number() {
    for literal in ["+.nan", "-.nan", "-.NaN", "-.NAN"] {
        let input = format!("- 1\n- {literal}\n");
        let err = from_str::<Vec<f64>>(&input).expect_err("refused");
        assert_eq!(err.kind, YamlErrorKind::NonFinite, "{literal}");
        assert_eq!(err.path.as_deref(), Some("[1]"), "{literal}");
        assert_eq!((err.line, err.column), (2, 3), "{literal}");
        assert!(err.message.contains("not finite"), "{err:?}");
        assert!(err.located_message().contains("line 2"), "{err:?}");
    }
}

#[test]
fn a_nan_message_names_the_number_and_not_the_path() {
    let err = from_str::<Vec<f64>>("- 1\n- +.nan\n").expect_err("refused");
    assert!(err.message.starts_with("the number `"), "{err:?}");
    assert!(
        err.message
            .ends_with("` is not finite; NaN and infinity are not allowed"),
        "{err:?}"
    );
    assert_eq!(err.fault, None);
}

#[test]
fn a_quoted_number_or_boolean_is_a_string() {
    assert!(from_str::<u64>("\"10\"\n").is_err());
    assert!(from_str::<f64>("'1.5'\n").is_err());
    assert!(from_str::<bool>("\"true\"\n").is_err());
    assert_eq!(from_str::<u64>("10\n").expect("reads"), 10);
}
