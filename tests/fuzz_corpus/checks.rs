//! The property of the `check` fuzz target, which includes this file: the
//! findings a check reports are the first of all of them, and it counts the rest.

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
    all.extend(first_of_all(&keep, |keep| {
        check_params(&defs, &params, keep)
    }));
    Some(all)
}

/// Every finding of `check`, which reports the first ones when it keeps fewer.
fn first_of_all(keep: impl Fn(usize) -> usize, check: impl Fn(usize) -> Findings) -> Vec<Finding> {
    let all = check(usize::MAX);
    assert_eq!(all.unreported, 0);
    let count = all.reported.len();
    let keep = keep(count);
    let first = check(keep);
    let reported = keep.min(count);
    assert_eq!(first.reported, all.reported[..reported], "keep {keep}");
    assert_eq!(first.unreported, (count - reported) as u64, "keep {keep}");
    assert_eq!(first.is_empty(), count == 0, "keep {keep}");
    all.reported
}
