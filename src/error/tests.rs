//! The error each failure is, whole, and the line it shows: every reason, and
//! every limit on a document under the default limits, from the public
//! functions. (`definitions/tests/` has the limits of a schema.)

use super::*;
use crate::yaml::on_a_deep_document_stack;
use crate::{parse_definitions, parse_params};

fn params(input: &str) -> Error {
    parse_params(input).expect_err("refused")
}

fn definitions(input: &str) -> Error {
    parse_definitions(input).map(|_| ()).expect_err("refused")
}

fn located(what: &'static str, at: (&str, usize, usize), reason: Reason, message: &str) -> Error {
    let (path, line, column) = at;
    Error::Located {
        what,
        path: path.into(),
        line,
        column,
        reason,
        message: message.into(),
    }
}

/// Definitions with one property `a`, the mapping `schema`, on line 3 from
/// column 6.
fn property(schema: &str) -> String {
    format!("type: object\nproperties:\n  a: {{ {schema} }}\n")
}

#[test]
fn what_is_not_well_formed_is_a_syntax_error_with_its_place() {
    let err = params("{unterminated");
    assert_eq!(
        err,
        Error::Syntax {
            what: "params",
            line: 1,
            column: 1,
            message: "unclosed bracket '{' at line 1, column 1".into(),
        }
    );
    assert_eq!(
        err.to_string(),
        "failed to parse YAML/JSON: unclosed bracket '{' at line 1, column 1"
    );
}

#[test]
fn every_reason_the_reader_has() {
    for (input, at, reason, message) in [
        (
            "a: { 5: x }",
            ("a", 1, 6),
            Reason::NonStringKey,
            "mapping key `5` is not a string; every key must be one (quote it if it is a name)",
        ),
        (
            "{\"a\": 1, \"a\": 2}",
            (".", 1, 10),
            Reason::DuplicateKey,
            "the key `a` appears twice in one mapping",
        ),
        (
            "a: !money 5",
            ("a", 1, 11),
            Reason::Tag,
            "local YAML tags (`!name`) are not supported",
        ),
        (
            "a: .nan",
            ("a", 1, 4),
            Reason::NonFinite,
            "the number `NaN` is not finite; NaN and infinity are not allowed",
        ),
    ] {
        assert_eq!(params(input), located("params", at, reason, message));
    }
}

#[test]
fn every_reason_a_typed_read_has() {
    for (schema, at, reason, message) in [
        (
            "type: string, titel: x",
            ("properties.a.titel", 3, 22),
            Reason::UnknownKey,
            "properties.a.titel: unknown field `titel`, expected one of `type`, `format`, \
             `title`, `description`, `example`, `enum`, `minLength`, `maxLength`, `minimum`, \
             `maximum`, `minItems`, `maxItems`, `required`, `properties`, `items`, `currency`, \
             `precision`, `unit`, `placeholder`, `displayFormat`, `displayFormats`, \
             `recommendedStyle` at line 3, column 22",
        ),
        (
            "title: x",
            ("properties.a", 3, 6),
            Reason::MissingKey,
            "properties.a: missing field `type` at line 3, column 6",
        ),
        (
            "type: { text: x }",
            ("properties.a.type", 3, 16),
            Reason::UnknownVariant,
            "properties.a.type: unknown variant `text`, expected one of `string`, `number`, \
             `integer`, `boolean`, `object`, `array` at line 3, column 16",
        ),
        (
            "type: string, maxLength: x",
            ("properties.a.maxLength", 3, 33),
            Reason::Shape,
            "properties.a.maxLength: invalid u64 at line 3, column 33",
        ),
    ] {
        assert_eq!(
            definitions(&property(schema)),
            located("definitions", at, reason, message)
        );
    }
}

/// Every other fault of a typed read, read from a tree: the parser refuses a
/// value of the wrong type in words of its own when it reads the source.
#[test]
fn a_wrong_type_is_named_and_what_has_no_name_is_a_shape() {
    fn read<T: serde::de::DeserializeOwned>(input: &str) -> Error {
        let tree = crate::yaml::parse(input).expect("well-formed").into_tree();
        let refused = crate::yaml::from_value::<T>(&tree).map(|_| ());
        Error::from_yaml("doc", refused.expect_err("refused"))
    }
    type Bytes = std::collections::BTreeMap<String, u8>;
    let expected = |at, reason, message| located("doc", (at, 0, 0), reason, message);
    assert_eq!(
        read::<Bytes>("a: x"),
        expected(
            "a",
            Reason::WrongType,
            "invalid type: string \"x\", expected u8"
        )
    );
    assert_eq!(
        read::<Bytes>("a: 300"),
        expected(
            "a",
            Reason::Shape,
            "invalid value: integer `300`, expected u8"
        )
    );
    assert_eq!(
        read::<[u8; 2]>("[1]"),
        expected(
            ".",
            Reason::Shape,
            "invalid length 1, expected an array of length 2"
        )
    );
}

#[test]
fn every_rule_of_a_schema_is_a_reason() {
    let at = |path| (path, 0, 0);
    assert_eq!(
        definitions("type: string\n"),
        located(
            "definitions",
            at("type"),
            Reason::RootNotObject,
            "the definitions root must be `type: object` with `properties`"
        )
    );
    for (schema, reason, message) in [
        (
            "type: string, properties: { b: { type: string } }",
            Reason::PropertiesOnNonObject,
            "`properties` requires `type: object`",
        ),
        (
            "type: array, required: [b]",
            Reason::RequiredOnNonObject,
            "`required` requires `type: object`",
        ),
        (
            "type: object, items: { type: string }",
            Reason::ItemsOnNonArray,
            "`items` requires `type: array`",
        ),
        (
            "type: object, required: [b]",
            Reason::RequiredNotDeclared,
            "`required` names a key that is not a declared property",
        ),
        (
            "type: string, enum: [{ value: [1], label: b }]",
            Reason::LabeledEnumNotScalar,
            "a labeled `enum` entry needs a scalar `value`",
        ),
    ] {
        assert_eq!(
            definitions(&property(schema)),
            located("definitions", at("properties.a"), reason, message)
        );
    }
    assert_eq!(
        definitions("type: object\nrequired: [b]\n"),
        located(
            "definitions",
            at("required"),
            Reason::RequiredNotDeclared,
            "`required` names a key that is not a declared property"
        )
    );
}

#[test]
fn a_value_that_cannot_be_written_is_at_the_root() {
    struct Refusing;
    impl serde::Serialize for Refusing {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("not writable"))
        }
    }
    let refused = crate::yaml::to_string(&Refusing).expect_err("refused");
    assert_eq!(
        Error::from_yaml("doc", refused),
        located("doc", (".", 0, 0), Reason::Write, "not writable")
    );
}

#[test]
fn every_reason_has_its_name() {
    for (reason, name) in [
        (Reason::NonStringKey, "non_string_key"),
        (Reason::DuplicateKey, "duplicate_key"),
        (Reason::Tag, "tag"),
        (Reason::NonFinite, "non_finite"),
        (Reason::UnknownKey, "unknown_key"),
        (Reason::MissingKey, "missing_key"),
        (Reason::WrongType, "wrong_type"),
        (Reason::UnknownVariant, "unknown_variant"),
        (Reason::Shape, "shape"),
        (Reason::RootNotObject, "root_not_object"),
        (Reason::PropertiesOnNonObject, "properties_on_non_object"),
        (Reason::RequiredOnNonObject, "required_on_non_object"),
        (Reason::ItemsOnNonArray, "items_on_non_array"),
        (Reason::RequiredNotDeclared, "required_not_declared"),
        (Reason::LabeledEnumNotScalar, "labeled_enum_not_scalar"),
        (Reason::Write, "write"),
    ] {
        assert_eq!(reason.as_str(), name);
    }
}

/// The error of params over `limit`, which the parser counts: without a path or
/// a number of the document's, and with a message that ends in the place.
fn counted(limit: Limit, most: usize, line: usize, column: usize, reason: &str) -> Error {
    Error::OverLimit {
        what: "params",
        limit,
        most,
        given: None,
        path: None,
        line,
        column,
        message: format!("{reason} at line {line}, column {column}").into(),
    }
}

#[test]
fn params_over_a_limit_the_parser_counts() {
    // 100,001 aliases of one value.
    assert_eq!(
        params(&format!("[&a 1{}]", ", *a".repeat(100_001))),
        counted(
            Limit::AliasEvents,
            100_000,
            1,
            5,
            "alias replay limit exceeded: total_replayed_events=100001 > 100000",
        )
    );
    // The first list holds the values the anchors may, its start and end too.
    assert_eq!(
        params(&format!("[&a [1{}], &b 2]", ",1".repeat(199_997))),
        counted(
            Limit::AnchoredValues,
            200_000,
            1,
            400_007,
            "the anchors (&name) of the document hold more than 200000 values in all; anchor \
             less content, or remove the anchors that no alias uses",
        )
    );
    // A list, 3,999,999 values, and one more.
    assert_eq!(
        params(&format!("[1{}]", ",1".repeat(3_999_999))),
        counted(
            Limit::Nodes,
            4_000_000,
            1,
            8_000_000,
            "the document holds more than 4000000 keys, values, lists and mappings in all, \
             aliases expanded",
        )
    );
    let half = "x".repeat(8 * 1024 * 1024);
    assert_eq!(
        params(&format!("[&a {half}, *a, y]")),
        counted(
            Limit::TextBytes,
            16_777_216,
            1,
            8_388_619,
            "the text of the document, aliases expanded, is over 16777216 bytes in all",
        )
    );
    // Text with an escape is copied for each anchor it is under, here two.
    assert_eq!(
        params(&format!("&a [&b \"\\t{half}\"]")),
        counted(
            Limit::AnchoredTextBytes,
            16_777_216,
            1,
            8,
            "the text under the anchors (&name) of the document is over 16777216 bytes in all",
        )
    );
}

#[test]
fn a_document_nested_too_deep_is_over_the_depth_at_its_path() {
    let nested = format!("{}{}", "[".repeat(121), "]".repeat(121));
    let err = on_a_deep_document_stack(move || params(&nested));
    let path = Echo::from("[0]".repeat(120));
    assert_eq!(
        err.to_string(),
        format!("params is over a limit at `{path}`: the document nests deeper than 120 levels")
    );
    assert_eq!(
        err,
        Error::OverLimit {
            what: "params",
            limit: Limit::Depth,
            most: 120,
            given: None,
            path: Some(path),
            line: 1,
            column: 121,
            message: "the document nests deeper than 120 levels".into(),
        }
    );
}

#[test]
fn the_line_of_each_kind_says_the_document_and_the_place() {
    // Input that is not read has no place, and a schema has a path.
    assert_eq!(
        params(&" ".repeat(16_777_217)).to_string(),
        "params is over a limit: the input is 16777217 bytes, over the 16777216-byte input cap"
    );
    let values = vec!["1"; 257].join(", ");
    assert_eq!(
        definitions(&property(&format!("type: integer, enum: [{values}]"))).to_string(),
        "definitions is over a limit at `properties.a`: `enum` lists more than 256 values"
    );
    assert_eq!(
        params("a: .nan").to_string(),
        "failed to parse params at `a`: the number `NaN` is not finite; NaN and infinity are \
         not allowed"
    );
}

#[test]
fn a_json_failure_stays_a_json_error() {
    let refused = serde_json::from_str::<i32>("{").expect_err("not a number");
    let err = Error::from(refused);
    assert!(matches!(err, Error::Json(_)), "got: {err:?}");
}
