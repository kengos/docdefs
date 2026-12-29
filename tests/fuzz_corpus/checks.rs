//! The property of the `check` fuzz target, which includes this file: the
//! findings a check reports are the first of all of them, and it counts the rest;
//! params are one finding when they are not an object, and `null` is an empty one.

use docdefs::{
    Finding, Findings, check_definitions, check_params, parse_definitions, parse_params,
};

/// Checks the definitions and the params of `text`, a schema, a line `---`, and
/// the params, and panics when the property does not hold for the number `keep`
/// gives for a count of findings. Returns every finding; `None` when `text` does
/// not read.
pub fn check(text: &str, keep: impl Fn(usize) -> usize) -> Option<Vec<Finding>> {
    let (defs, params) = text.split_once("\n---\n")?;
    let defs = parse_definitions(defs).ok()?;
    let params = parse_params(params).ok()?;
    let mut all = first_of_all(&keep, |keep| check_definitions(&defs, keep));
    let of_params = first_of_all(&keep, |keep| check_params(&defs, &params, keep));
    let refused = matches!(&of_params[..], [Finding::RootNotObject { .. }]);
    assert_eq!(refused, !params.is_object() && !params.is_null());
    if params.is_null() {
        let empty = check_params(&defs, &serde_json::json!({}), usize::MAX);
        assert_eq!(of_params, empty.reported);
    }
    all.extend(of_params);
    Some(all)
}

/// Every finding of `check`, which reports the first ones when it keeps fewer.
fn first_of_all(keep: impl Fn(usize) -> usize, check: impl Fn(usize) -> Findings) -> Vec<Finding> {
    let all = check(usize::MAX);
    assert_eq!(all.unreported, 0);
    for finding in &all.reported {
        assert!(!finding.code().is_empty());
        assert!(finding.key().chars().count() <= 1001, "{}", finding.code());
        if matches!(finding, Finding::RootNotObject { .. }) {
            assert_eq!(finding.key(), "");
        }
    }
    let count = all.reported.len();
    let keep = keep(count);
    let first = check(keep);
    let reported = keep.min(count);
    assert_eq!(first.reported, all.reported[..reported], "keep {keep}");
    assert_eq!(first.unreported, (count - reported) as u64, "keep {keep}");
    assert_eq!(first.is_empty(), count == 0, "keep {keep}");
    all.reported
}
