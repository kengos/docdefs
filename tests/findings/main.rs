//! What a check returns, through the public functions alone: the findings up to
//! the number asked for, and the count of the others.
//!
//! `Findings` cannot be built outside the crate, so its two fields are compared
//! one by one.

use docdefs::{
    Bound, Counted, Definitions, FieldType, Finding, SchemaType, check_definitions, check_params,
    parse_definitions, parse_params,
};
use serde_json::{Value, json};

/// Definitions with one required string, `code`.
fn code() -> Definitions {
    parse_definitions("type: object\nrequired: [code]\nproperties:\n  code: { type: string }\n")
        .expect("definitions")
}

/// The findings of `params` against [`code`], and whether there is no problem.
fn checked(params: Value, keep: usize) -> (Vec<Finding>, u64, bool) {
    let findings = check_params(&code(), &params, keep);
    let none = findings.is_empty();
    (findings.reported, findings.unreported, none)
}

fn missing_code() -> Finding {
    Finding::MissingRequired { key: "code".into() }
}

#[test]
fn params_that_do_not_fit_are_reported_up_to_the_number_asked_for() {
    let unknown = Finding::UnknownKey { key: "cod".into() };
    let params = || json!({ "cod": "A-1" });
    let both = vec![missing_code(), unknown];
    assert_eq!(checked(params(), 100), (both.clone(), 0, false));
    assert_eq!(checked(params(), usize::MAX), (both, 0, false));
    assert_eq!(checked(params(), 1), (vec![missing_code()], 1, false));
    assert_eq!(checked(params(), 0), (vec![], 2, false));
}

#[test]
fn params_that_fit_have_no_finding() {
    for keep in [0, 100] {
        assert_eq!(checked(json!({ "code": "A-1" }), keep), (vec![], 0, true));
    }
}

#[test]
fn params_that_are_not_an_object_are_one_finding() {
    for (params, actual) in [
        (json!([1]), "array"),
        (json!([]), "array"),
        (json!("a"), "string"),
        (json!(""), "string"),
        (json!(1), "number"),
        (json!(false), "boolean"),
    ] {
        let not_an_object = Finding::RootNotObject { actual };
        assert_eq!(
            checked(params.clone(), 100),
            (vec![not_an_object], 0, false)
        );
        assert_eq!(checked(params, 0), (vec![], 1, false));
    }
}

#[test]
fn params_that_are_null_are_checked_as_an_empty_object() {
    assert_eq!(checked(json!(null), 100), (vec![missing_code()], 0, false));
    assert_eq!(checked(json!({}), 100), (vec![missing_code()], 0, false));
    assert_eq!(checked(json!(null), 0), (vec![], 1, false));
    // An empty document reads as `null`, and nothing is wrong with it when
    // nothing is required.
    let defs = parse_definitions("type: object\nproperties:\n  code: { type: string }\n")
        .expect("definitions");
    let empty = parse_params("").expect("an empty document");
    assert!(check_params(&defs, &empty, 100).is_empty());
}

#[test]
fn definitions_are_reported_up_to_the_number_asked_for() {
    let ignored = Finding::FormatIgnored {
        key: "total".into(),
        format: "currency".into(),
        schema_type: SchemaType::String,
    };
    let defs = parse_definitions(
        "type: object\nproperties:\n  total: { type: string, format: currency }\n",
    )
    .expect("definitions");
    for (keep, reported, unreported) in [(100, vec![ignored], 0), (0, vec![], 1)] {
        let findings = check_definitions(&defs, keep);
        assert!(!findings.is_empty());
        assert_eq!(
            (findings.reported, findings.unreported),
            (reported, unreported),
            "keep {keep}"
        );
    }
    assert!(check_definitions(&code(), 0).is_empty());
}

#[test]
fn every_finding_has_a_name_and_a_place() {
    assert_eq!(
        (missing_code().code(), missing_code().key()),
        ("missing_required", "code")
    );
    let key = || "a.b".to_string();
    for (finding, code, at) in [
        (
            Finding::FormatIgnored {
                key: key(),
                format: "currency".into(),
                schema_type: SchemaType::String,
            },
            "format_ignored",
            "a.b",
        ),
        (
            Finding::EnumLabelsIgnored {
                key: key(),
                field_type: FieldType::Date,
            },
            "enum_labels_ignored",
            "a.b",
        ),
        (
            Finding::MissingRequired { key: key() },
            "missing_required",
            "a.b",
        ),
        (Finding::UnknownKey { key: key() }, "unknown_key", "a.b"),
        (
            Finding::TypeMismatch {
                key: key(),
                expected: SchemaType::String,
                actual: "number",
            },
            "type_mismatch",
            "a.b",
        ),
        (
            Finding::LengthOutOfRange {
                key: key(),
                counted: Counted::Items,
                count: 2,
                bound: Bound::Maximum,
                limit: 1,
            },
            "length_out_of_range",
            "a.b",
        ),
        (
            Finding::OutOfRange {
                key: key(),
                value: 2.0,
                bound: Bound::Maximum,
                limit: 1.0,
            },
            "out_of_range",
            "a.b",
        ),
        (Finding::EnumMismatch { key: key() }, "enum_mismatch", "a.b"),
        (
            Finding::RootNotObject { actual: "array" },
            "root_not_object",
            "",
        ),
    ] {
        assert_eq!((finding.code(), finding.key()), (code, at));
    }
}
