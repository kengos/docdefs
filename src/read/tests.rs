//! Unit tests for the two steps every read takes: which error each failure is.

use super::*;
use crate::Reason;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Doc {
    items: Vec<Item>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Item {
    #[allow(dead_code)]
    name: String,
}

/// The two passes over a document with no bound of its own.
fn parse_checked<T: serde::de::DeserializeOwned>(input: &str) -> Result<T, Error> {
    let value = typed(&document(input, "doc")?, "doc")?;
    Ok(value)
}

#[test]
fn parses_valid_input() {
    let doc: Doc = parse_checked("items:\n  - name: a\n").expect("parse");
    assert_eq!(doc.items.len(), 1);
}

#[test]
fn unknown_key_error_carries_path_and_location() {
    let err = parse_checked::<Doc>("items:\n  - name: a\n    bogus: x\n").expect_err("must reject");
    // Plain structs (no tagged enum) keep the full path — the unknown
    // key is appended — and an accurate location.
    let Error::Located { path, line, .. } = &err else { panic!("{err:?}") };
    assert_eq!(path, "items[0].bogus");
    assert_eq!(*line, 3);
}

#[test]
fn non_finite_is_rejected_before_typed_parse() {
    // Guard order: the finiteness check runs on pass 1, so `.inf`
    // is not finite, never a value of the wrong type.
    let err = parse_checked::<Doc>("items:\n  - name: .inf\n").expect_err("reject");
    assert_eq!(
        err,
        Error::Located {
            what: "doc",
            path: "items[0].name".into(),
            line: 2,
            column: 11,
            reason: Reason::NonFinite,
            message: "the number `inf` is not finite; NaN and infinity are not allowed".into(),
        }
    );
}

#[test]
fn malformed_yaml_surfaces_as_a_syntax_error() {
    let err = parse_checked::<Doc>("items: [unterminated\n").expect_err("reject");
    assert_eq!(
        err,
        Error::Syntax {
            what: "doc",
            line: 1,
            column: 8,
            message: "unclosed bracket '[' at line 1, column 8".into(),
        }
    );
}
