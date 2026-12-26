//! `check_params_within`: which findings it reports, and the count of the
//! others.

use super::{definitions, params_findings};
use crate::{Checked, Definitions, Finding, Schema, check_params_within};
use serde_json::{Value, json};

fn within(defs: &Definitions, params: &Value, keep: usize) -> (Vec<Finding>, Checked) {
    let mut found = Vec::new();
    let checked = check_params_within(defs, params, keep, &mut |finding| found.push(finding));
    (found, checked)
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
            within(&defs, &params, keep),
            (missing(reported), Checked { unreported }),
            "keep {keep}"
        );
    }
}

#[test]
fn params_that_are_not_an_object_leave_nothing_unreported() {
    let defs = definitions("type: object\nrequired: [a]\nproperties:\n  a: { type: string }\n");
    assert_eq!(
        within(&defs, &json!([1]), 0),
        (vec![], Checked { unreported: 0 })
    );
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
            within(&defs, &params, keep),
            (
                all[..reported].to_vec(),
                Checked {
                    unreported: (all.len() - reported) as u64,
                }
            ),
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
    assert_eq!(
        within(&defs, &params, 3),
        (all.clone(), Checked { unreported: 0 })
    );
    assert_eq!(
        within(&defs, &params, 1),
        (missing(&["b"]), Checked { unreported: 2 })
    );
    assert_eq!(
        within(&defs, &params, 0),
        (vec![], Checked { unreported: 3 })
    );
}

#[test]
fn a_required_key_listed_twice_is_reported_once() {
    let yaml = "type: object\nrequired: [a, b, a]\nproperties:\n  a: { type: string }\n  b: { type: string }\n";
    let defs = definitions(yaml);
    assert_eq!(params_findings(yaml, json!({})), missing(&["a", "b"]));
    assert_eq!(
        within(&defs, &json!({}), 0),
        (vec![], Checked { unreported: 2 })
    );
    assert_eq!(
        within(&defs, &json!({ "a": "1" }), 9),
        (missing(&["b"]), Checked { unreported: 0 })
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
        within(&defs, &json!({ "a": {} }), 9),
        (missing(&["ghost", "a.inner"]), Checked { unreported: 0 })
    );
    assert_eq!(
        within(&defs, &json!({ "a": { "inner": 1 }, "ghost": 1 }), 9),
        (
            vec![
                Finding::UnknownKey {
                    key: "a.inner".into()
                },
                Finding::UnknownKey {
                    key: "ghost".into()
                },
            ],
            Checked { unreported: 0 }
        )
    );
}
