//! The length a finding's key is cut to, in characters, through the two entry
//! points.

use super::params_findings;
use crate::{Definitions, Finding, SchemaType, check_definitions};
use serde_json::json;

const NOTHING_DECLARED: &str = "type: object\nproperties: {}\n";

fn unknown(key: String) -> Vec<Finding> {
    vec![Finding::UnknownKey { key }]
}

#[test]
fn a_key_of_1000_characters_is_whole_and_a_longer_one_is_cut_and_marked() {
    for (length, expected) in [
        (999, "k".repeat(999)),
        (1000, "k".repeat(1000)),
        (1001, format!("{}…", "k".repeat(1000))),
        (3000, format!("{}…", "k".repeat(1000))),
    ] {
        let params = json!({ ("k".repeat(length)): 1 });
        assert_eq!(
            params_findings(NOTHING_DECLARED, params),
            unknown(expected),
            "{length}"
        );
    }
}

#[test]
fn a_key_is_cut_by_characters_and_not_by_bytes() {
    let whole = "領".repeat(1000);
    assert_eq!(
        params_findings(NOTHING_DECLARED, json!({ (whole.clone()): 1 })),
        unknown(whole.clone())
    );
    assert_eq!(
        params_findings(NOTHING_DECLARED, json!({ (format!("{whole}収")): 1 })),
        unknown(format!("{whole}…"))
    );
}

/// The key of the finding for `{ "<outer>": { "<inner>": 1 } }`.
fn nested(outer: usize, inner: &str) -> Vec<Finding> {
    let outer = "o".repeat(outer);
    params_findings(
        &format!("type: object\nproperties:\n  {outer}: {{ type: object, properties: {{}} }}\n"),
        json!({ (outer): { (inner): 1 } }),
    )
}

#[test]
fn the_limit_is_of_the_whole_path() {
    let outer = |length: usize| "o".repeat(length);
    assert_eq!(nested(996, "abc"), unknown(format!("{}.abc", outer(996))));
    assert_eq!(nested(997, "abc"), unknown(format!("{}.ab…", outer(997))));
    // The `.` between two keys counts.
    assert_eq!(nested(999, ""), unknown(format!("{}.", outer(999))));
    assert_eq!(nested(999, "abc"), unknown(format!("{}.…", outer(999))));
    assert_eq!(nested(1000, ""), unknown(format!("{}…", outer(1000))));
}

#[test]
fn an_index_is_cut_like_a_key() {
    let found = |length: usize| {
        let list = "l".repeat(length);
        let yaml = format!(
            "type: object\nproperties:\n  {list}: {{ type: array, items: {{ type: string }} }}\n"
        );
        let mut items = vec![json!("a"); 12];
        items.push(json!(1));
        params_findings(&yaml, json!({ (list): items }))
    };
    let mismatch = |key: String| {
        vec![Finding::TypeMismatch {
            key,
            expected: SchemaType::String,
            actual: "number",
        }]
    };
    assert_eq!(found(996), mismatch(format!("{}[12]", "l".repeat(996))));
    assert_eq!(found(998), mismatch(format!("{}[1…", "l".repeat(998))));
}

#[test]
fn the_definitions_check_cuts_its_keys_too() {
    // Read with `serde`: `parse_definitions` refuses a path this long.
    let defs: Definitions = crate::yaml::from_str(&format!(
        "type: object\nproperties:\n  {}: {{ type: string, format: currency }}\n",
        "k".repeat(1001)
    ))
    .expect("definitions");
    let mut found = Vec::new();
    check_definitions(&defs, &mut |finding| found.push(finding));
    assert_eq!(
        found,
        vec![Finding::FormatIgnored {
            key: format!("{}…", "k".repeat(1000)),
            format: "currency".into(),
            schema_type: SchemaType::String,
        }]
    );
}
