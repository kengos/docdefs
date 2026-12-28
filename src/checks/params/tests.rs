//! The one helper branch `check_params_within` cannot reach: a `null` never gets to
//! `json_type`, because the blank skip catches it first.

use super::json_type;
use serde_json::json;

#[test]
fn json_type_names_every_value_kind() {
    assert_eq!(json_type(&serde_json::Value::Null), "null");
    assert_eq!(json_type(&json!(true)), "boolean");
    assert_eq!(json_type(&json!(1.5)), "number");
    assert_eq!(json_type(&json!("s")), "string");
    assert_eq!(json_type(&json!([1])), "array");
    assert_eq!(json_type(&json!({})), "object");
}
