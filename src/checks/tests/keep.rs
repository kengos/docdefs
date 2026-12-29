//! Which findings a check reports when it keeps a number of them, and the count
//! of the others.

use super::{definitions, every, params_findings};
use crate::{FieldType, Finding, Findings, Schema, SchemaType, check_definitions, check_params};
use serde_json::json;

fn findings(reported: Vec<Finding>, unreported: u64) -> Findings {
    Findings {
        reported,
        unreported,
    }
}

fn missing(keys: &[&str]) -> Vec<Finding> {
    keys.iter()
        .map(|key| Finding::MissingRequired { key: (*key).into() })
        .collect()
}

const ROWS: &str = r#"
type: object
properties:
  rows:
    type: array
    items:
      type: object
      required: [a, b, c]
      properties:
        a: { type: integer }
        b: { type: integer }
        c: { type: integer }
"#;

#[test]
fn the_first_findings_are_reported_and_the_others_counted() {
    let defs = definitions(ROWS);
    let params = json!({ "rows": [{}, { "b": 1 }, {}] });
    let all = [
        "rows[0].a",
        "rows[0].b",
        "rows[0].c",
        "rows[1].a",
        "rows[1].c",
        "rows[2].a",
        "rows[2].b",
        "rows[2].c",
    ];
    for (keep, reported, unreported) in [
        (4, &all[..4], 4),
        (0, &all[..0], 8),
        (8, &all[..], 0),
        (usize::MAX, &all[..], 0),
    ] {
        assert_eq!(
            check_params(&defs, &params, keep),
            findings(missing(reported), unreported),
            "keep {keep}"
        );
    }
}

#[test]
fn params_that_are_not_an_object_are_counted_as_one() {
    let defs = definitions("type: object\nrequired: [a]\nproperties:\n  a: { type: string }\n");
    assert_eq!(check_params(&defs, &json!([1]), 0), findings(vec![], 1));
}

#[test]
fn every_kind_of_finding_is_counted_in_its_place() {
    let yaml = r#"
type: object
required: [absent, a, gone]
properties:
  absent: { type: string }
  gone: { type: string }
  a: { type: string, minLength: 3 }
  b: { type: string, enum: [x, y] }
  c: { type: integer, maximum: 9 }
  e:
    type: array
    maxItems: 1
    items:
      type: object
      required: [x, y]
      properties: { x: { type: boolean }, y: { type: boolean } }
"#;
    let params = json!({
        "a": "ab",
        "b": "z",
        "c": 10,
        "e": [{ "x": "no", "z": 1 }, 5, {}],
        "f": 1,
    });
    let all = params_findings(yaml, params.clone());
    let kinds: std::collections::HashSet<_> = all.iter().map(std::mem::discriminant).collect();
    assert_eq!((all.len(), kinds.len()), (13, 6), "{all:?}");
    let defs = definitions(yaml);
    for keep in 0..=all.len() + 1 {
        let reported = keep.min(all.len());
        assert_eq!(
            check_params(&defs, &params, keep),
            findings(all[..reported].to_vec(), (all.len() - reported) as u64),
            "keep {keep}"
        );
    }
}

#[test]
fn a_required_key_that_is_there_is_not_counted() {
    let defs = definitions(
        "type: object\nrequired: [a, b, c]\nproperties:\n  a: { type: string }\n  b: { type: string }\n  c: { type: string }\n  d: { type: string }\n",
    );
    // A null is missing, an empty string is not, and `d` is not required.
    let params = json!({ "a": "", "b": null, "d": "d", "extra": 1 });
    let unknown = Finding::UnknownKey {
        key: "extra".into(),
    };
    let mut all = missing(&["b", "c"]);
    all.push(unknown);
    assert_eq!(check_params(&defs, &params, 3), findings(all.clone(), 0));
    assert_eq!(
        check_params(&defs, &params, 1),
        findings(missing(&["b"]), 2)
    );
    assert_eq!(check_params(&defs, &params, 0), findings(vec![], 3));
}

#[test]
fn a_required_key_listed_twice_is_reported_once() {
    let yaml = "type: object\nrequired: [a, b, a]\nproperties:\n  a: { type: string }\n  b: { type: string }\n";
    let defs = definitions(yaml);
    assert_eq!(params_findings(yaml, json!({})), missing(&["a", "b"]));
    assert_eq!(check_params(&defs, &json!({}), 0), findings(vec![], 2));
    assert_eq!(
        check_params(&defs, &json!({ "a": "1" }), 9),
        findings(missing(&["b"]), 0)
    );
}

/// `parse_definitions` may be passed by: a caller can build `Definitions`.
#[test]
fn a_required_key_with_no_property_is_checked() {
    let mut defs =
        definitions("type: object\nproperties:\n  a: { type: object, properties: {} }\n");
    defs.required = vec!["ghost".into()];
    let a: &mut Schema = defs.properties.get_mut("a").expect("a");
    a.required = vec!["inner".into()];
    assert_eq!(
        check_params(&defs, &json!({ "a": {} }), 9),
        findings(missing(&["ghost", "a.inner"]), 0)
    );
    assert_eq!(
        check_params(&defs, &json!({ "a": { "inner": 1 }, "ghost": 1 }), 9),
        findings(
            vec![
                Finding::UnknownKey {
                    key: "a.inner".into()
                },
                Finding::UnknownKey {
                    key: "ghost".into()
                },
            ],
            0
        )
    );
}

#[test]
fn the_definitions_check_keeps_the_first_ones_too() {
    let defs = definitions(
        r#"
type: object
properties:
  a: { type: string, format: currency, enum: [{ value: x, label: X }] }
  b: { type: string, format: date, enum: [{ value: "2026-01-01", label: first }] }
  c: { type: array, items: { type: number, format: date } }
  d: { type: object, properties: { e: { type: integer, format: date-time } } }
"#,
    );
    let ignored = |key: &str, format: &str, schema_type| Finding::FormatIgnored {
        key: key.into(),
        format: format.into(),
        schema_type,
    };
    let all = vec![
        ignored("a", "currency", SchemaType::String),
        Finding::EnumLabelsIgnored {
            key: "b".into(),
            field_type: FieldType::Date,
        },
        ignored("c", "date", SchemaType::Number),
        ignored("d.e", "date-time", SchemaType::Integer),
    ];
    assert_eq!(every(check_definitions(&defs, usize::MAX)), all);
    for keep in 0..=5 {
        let reported = keep.min(4);
        assert_eq!(
            check_definitions(&defs, keep),
            findings(all[..reported].to_vec(), (4 - reported) as u64),
            "keep {keep}"
        );
    }
}
