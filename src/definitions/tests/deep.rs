//! The deepest schemas that can be read, with the depth of a schema raised to 64
//! levels in a document of at most 120, and the checks over them, which go as
//! deep: all on the stack the crate documents (`DEEP_DOCUMENT_STACK`).

use super::super::{Schema, SchemaLimits, parse_definitions, parse_definitions_with};
use crate::yaml::{Limits, on_a_deep_document_stack};
use crate::{
    Error, Finding, Limit, Reason, SchemaType, check_definitions, check_params_within, parse_params,
};

fn of_depth(levels: usize) -> SchemaLimits {
    SchemaLimits::default()
        .with_depth(levels)
        .expect("at most 64")
}

/// Definitions of `depth` levels: `before` and `after` around each but the
/// innermost, a string whose `format` is for numbers.
fn nested(depth: usize, before: &str, after: &str) -> String {
    format!(
        "type: object\nproperties:\n  a: {}{{ type: string, format: currency }}{}\n",
        before.repeat(depth - 1),
        after.repeat(depth - 1)
    )
}

/// `properties` in `properties`: two levels of the document each.
fn objects(depth: usize) -> String {
    nested(depth, "{ type: object, properties: { a: ", " } }")
}

/// `items` in `items`: one level of the document each.
fn arrays(depth: usize) -> String {
    nested(depth, "{ type: array, items: ", " }")
}

/// Reads `yaml` with the depth of a schema raised to `depth`, and checks it and
/// `params`: the findings of both, one after the other.
fn findings(yaml: &str, params: &str, depth: usize) -> Vec<Finding> {
    let defs = parse_definitions_with(yaml, &Limits::default(), &of_depth(depth))
        .expect("the raised depth");
    let params = parse_params(params).expect("params as deep");
    let mut found = Vec::new();
    check_definitions(&defs, &mut |finding| found.push(finding));
    let checked = check_params_within(&defs, &params, 10, &mut |finding| found.push(finding));
    assert_eq!(checked.unreported, 0);
    found
}

/// What the innermost schema, whose key is `schema`, and the number in its
/// place, at `value`, are reported as.
fn at_the_innermost(schema: &str, value: &str) -> [Finding; 2] {
    [
        Finding::FormatIgnored {
            key: schema.into(),
            format: "currency".into(),
            schema_type: SchemaType::String,
        },
        Finding::TypeMismatch {
            key: value.into(),
            expected: SchemaType::String,
            actual: "number",
        },
    ]
}

/// The limit `yaml` is over with the depth of a schema raised to `depth`.
fn over(yaml: &str, depth: usize) -> Option<(Limit, usize)> {
    match parse_definitions_with(yaml, &Limits::default(), &of_depth(depth)) {
        Err(Error::OverLimit { limit, most, .. }) => Some((limit, most)),
        _ => None,
    }
}

/// 59 levels and not 64: each takes two levels of the document, and the root's
/// two with them make 119 of the 120.
#[test]
fn the_deepest_schema_of_objects_is_read_and_checked() {
    on_a_deep_document_stack(|| {
        let params = format!("{}1{}", "{\"a\":".repeat(59), "}".repeat(59));
        let key = vec!["a"; 59].join(".");
        assert_eq!(
            findings(&objects(59), &params, 64),
            at_the_innermost(&key, &key)
        );
        // It is over a lower limit, and the document holds no deeper one.
        assert_eq!(over(&objects(59), 58), Some((Limit::SchemaDepth, 58)));
        assert_eq!(over(&objects(60), 64), Some((Limit::Depth, 120)));
    });
}

#[test]
fn the_deepest_schema_of_arrays_is_read_and_checked() {
    on_a_deep_document_stack(|| {
        let params = format!("{{\"a\": {}1{}}}", "[".repeat(63), "]".repeat(63));
        assert_eq!(
            findings(&arrays(64), &params, 64),
            // The key of a schema leaves the `items` out.
            at_the_innermost("a", &format!("a{}", "[0]".repeat(63)))
        );
        assert_eq!(over(&arrays(64), 63), Some((Limit::SchemaDepth, 63)));
        assert_eq!(over(&arrays(65), 64), Some((Limit::SchemaDepth, 64)));
    });
}

/// The most of both limits at once: 55 levels of `properties` around 9 of `items`,
/// in a document of 120 levels.
#[test]
fn the_deepest_schema_in_the_deepest_document_is_read_and_checked() {
    on_a_deep_document_stack(|| {
        let yaml = format!(
            "type: object\nproperties:\n  a: {}{}{{ type: string, format: currency }}{}{}\n",
            "{ type: object, properties: { a: ".repeat(54),
            "{ type: array, items: ".repeat(9),
            " }".repeat(9),
            " } }".repeat(54)
        );
        let (open, close) = ("{\"a\":".repeat(55), "}".repeat(55));
        let params = format!("{open}{}1{}{close}", "[".repeat(9), "]".repeat(9));
        let key = vec!["a"; 55].join(".");
        assert_eq!(
            findings(&yaml, &params, 64),
            at_the_innermost(&key, &format!("{key}{}", "[0]".repeat(9)))
        );
        assert_eq!(over(&yaml, 63), Some((Limit::SchemaDepth, 63)));
        let shallower = Limits::default().with_depth(119).expect("at most 120");
        assert!(matches!(
            parse_definitions_with(&yaml, &shallower, &of_depth(64)),
            Err(Error::OverLimit {
                limit: Limit::Depth,
                most: 119,
                ..
            })
        ));
    });
}

/// 64 levels of `items`, the innermost, at level 66 of the document, with `key`
/// beside its type.
fn arrays_with(key: &str) -> String {
    format!(
        "type: object\nproperties:\n  a: {}{{ type: string, format: currency, {key} }}{}\n",
        "{ type: array, items: ".repeat(63),
        " }".repeat(63)
    )
}

/// `levels` mappings, one in the other.
fn mappings(levels: usize) -> String {
    format!("{}1{}", "{ a: ".repeat(levels), " }".repeat(levels))
}

/// 64 levels of `items` around a free value of 54 mappings, which goes down to
/// level 120 of the document.
fn a_free_value_under_the_deepest_schema(key: &'static str) {
    on_a_deep_document_stack(move || {
        let yaml = |levels| arrays_with(&format!("{key}: {}", mappings(levels)));
        let params = format!("{{\"a\": {}1{}}}", "[".repeat(63), "]".repeat(63));
        assert_eq!(
            findings(&yaml(54), &params, 64),
            at_the_innermost("a", &format!("a{}", "[0]".repeat(63)))
        );
        assert_eq!(over(&yaml(55), 64), Some((Limit::Depth, 120)));
    });
}

#[test]
fn an_example_as_deep_as_the_document_under_the_deepest_schema_is_read() {
    a_free_value_under_the_deepest_schema("example");
}

#[test]
fn a_recommended_style_as_deep_as_the_document_under_the_deepest_schema_is_read() {
    a_free_value_under_the_deepest_schema("recommendedStyle");
}

/// 64 levels of `items`, an `enum` in the innermost, and an entry in it, at level
/// 68 of the document, whose value is 52 mappings: down to level 120. A labeled
/// entry is read from a value of its own, and both of its refusals drop it.
#[test]
fn a_labeled_enum_value_as_deep_as_the_document_is_refused() {
    on_a_deep_document_stack(|| {
        let yaml = |levels, label: &str| {
            let value = mappings(levels);
            arrays_with(&format!("enum: [{{ value: {value}, {label}: x }}]"))
        };
        let reason =
            |yaml: &str| match parse_definitions_with(yaml, &Limits::default(), &of_depth(64))
                .map(|_| ())
            {
                Err(Error::Located { reason, .. }) => reason,
                other => panic!("{other:?}"),
            };
        assert_eq!(reason(&yaml(52, "label")), Reason::LabeledEnumNotScalar);
        assert_eq!(reason(&yaml(52, "lable")), Reason::Shape);
        assert_eq!(over(&yaml(53, "label"), 64), Some((Limit::Depth, 120)));
    });
}

/// The limit counts levels of either kind, and what is read is whole.
#[test]
fn a_schema_past_the_default_depth_keeps_every_level() {
    let yaml = objects(17);
    let refused = parse_definitions(&yaml).map(|_| ());
    assert!(
        matches!(
            &refused,
            Err(Error::OverLimit {
                limit: Limit::SchemaDepth,
                most: 16,
                ..
            })
        ),
        "{refused:?}"
    );
    let defs = parse_definitions_with(&yaml, &Limits::default(), &of_depth(17)).expect("17 levels");
    let mut levels = 1;
    let mut schema: &Schema = &defs.properties["a"];
    while let Some(child) = schema.properties.get("a") {
        levels += 1;
        schema = child;
    }
    assert_eq!(levels, 17);
}
