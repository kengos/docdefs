//! The JSON Schema of `definitions.yml` that the `schema` feature gives,
//! recorded as a whole, and the nulls that it and the reader both refuse.
//!
//! Shojiku publishes this schema, so a change of a type, an attribute or a doc
//! comment shows here as a diff of `expected.json`. On a mismatch the test
//! prints the whole actual schema, which replaces the file if the change is
//! deliberate.
#![cfg(feature = "schema")]

use docdefs::{Definitions, Error, parse_definitions};
use schemars::generate::SchemaSettings;
use serde_json::Value;

#[test]
fn the_schema_is_the_recorded_one() {
    let actual = SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator()
        .into_root_schema_for::<Definitions>()
        .to_value();
    let expected: Value = serde_json::from_str(include_str!("expected.json")).expect("JSON");
    assert!(
        actual == expected,
        "the schema changed; the actual one follows, and it replaces \
         expected.json if the change is deliberate:\n{actual:#}"
    );
}

/// The recorded schema gives neither key the type `null`.
#[test]
fn a_null_enum_and_null_items_are_refused_by_the_reader_too() {
    for (key, message) in [
        (
            "enum",
            "properties.a.enum: a list is needed here, but there is no value \
             (an empty list is `[]`) at line 1, column 52",
        ),
        (
            "items",
            "properties.a.items: a mapping is needed here, but there is no value \
             (an empty mapping is `{}`) at line 1, column 53",
        ),
    ] {
        let input = format!("{{type: object, properties: {{a: {{type: array, {key}: null}}}}}}");
        let err = parse_definitions(&input).expect_err("refused");
        let Error::Located { message: got, .. } = &err else { panic!("{err:?}") };
        assert_eq!(got.as_str(), message);
    }
}
