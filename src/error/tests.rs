//! Unit tests for the error a `serde_json` failure becomes.

use super::*;

#[test]
fn a_json_failure_stays_a_json_error() {
    let refused = serde_json::from_str::<i32>("{").expect_err("not a number");
    let err = Error::from(refused);
    assert!(matches!(err, Error::Json(_)), "got: {err:?}");
}
