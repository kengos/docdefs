//! Unit tests for the `definitions` schema wire: parse basics, typo
//! safety, and round-trip discipline. Caps and the
//! field-type mapping live in the child modules.

mod caps;
mod deep;
mod display_formats;
mod key_path;
mod mapping;
mod size;
mod typed;

use super::*;
use crate::Reason;

const SAMPLE: &str = r#"
version: 0.2.0
type: object
required: [order]
properties:
  order:
    type: object
    title: 注文
    properties:
      code:
        type: string
        title: 注文コード
        example: ORDER1
      ordered_at:
        type: string
        format: date-time
        title: 注文日時
        displayFormats:
          - id: default
            label: 標準
          - id: ja
            label: 日本語表記
  order_items:
    type: array
    title: 注文明細
    items:
      type: object
      title: 注文明細行
      properties:
        quantity:
          type: integer
          format: quantity
          unit: item
        unit_price_ex_tax:
          type: number
          format: currency
"#;

#[test]
fn parses_sample_definitions() {
    let defs = parse_definitions(SAMPLE).expect("parse");
    assert_eq!(defs.version.as_deref(), Some("0.2.0"));
    assert_eq!(defs.required, vec!["order"]);

    let order = &defs.properties["order"];
    assert_eq!(order.schema_type, SchemaType::Object);
    assert_eq!(order.title.as_deref(), Some("注文"));
    let code = &order.properties["code"];
    assert_eq!(code.field_type(), FieldType::String);
    assert_eq!(code.example, Some(serde_json::json!("ORDER1")));
    assert_eq!(order.properties["ordered_at"].display_formats.len(), 2);

    let items = &defs.properties["order_items"];
    assert_eq!(items.schema_type, SchemaType::Array);
    let row = items.items.as_deref().expect("items schema");
    assert_eq!(row.properties["quantity"].unit.as_deref(), Some("item"));
}

#[test]
fn field_type_from_name() {
    assert_eq!(FieldType::from_name("currency"), Some(FieldType::Currency));
    assert_eq!(FieldType::from_name("datetime"), Some(FieldType::Datetime));
    assert_eq!(FieldType::from_name("image"), Some(FieldType::Image));
    assert_eq!(FieldType::from_name("bogus"), None);
}

#[test]
fn every_field_type_name_round_trips() {
    // `as_str` is the spelling a message reports a field's effective type
    // as; it must stay the one `{key:type}` overrides parse.
    for field_type in [
        FieldType::String,
        FieldType::Number,
        FieldType::Currency,
        FieldType::Datetime,
        FieldType::Date,
        FieldType::Quantity,
        FieldType::Percentage,
        FieldType::Boolean,
        FieldType::Image,
    ] {
        assert_eq!(FieldType::from_name(field_type.as_str()), Some(field_type));
    }
}

#[test]
fn rejects_misspelled_schema_type() {
    // A value typo is a located parse error, never a silent fallback.
    let err = parse_definitions("type: object\nproperties:\n  a:\n    type: strng\n")
        .expect_err("must reject");
    assert!(matches!(err, Error::Located { .. }), "got: {err:?}");
}

#[test]
fn rejects_unknown_top_level_key() {
    let err = parse_definitions("locale: ja-JP\ntype: object\nproperties: {}\n")
        .expect_err("must reject");
    let Error::Located { what, message, .. } = &err else { panic!("{err:?}") };
    assert_eq!(what, &"definitions");
    assert!(message.contains("locale"), "message: {message}");
}

#[test]
fn rejects_unknown_schema_key_with_path() {
    let err =
        parse_definitions("type: object\nproperties:\n  a:\n    type: string\n    zzz: nope\n")
            .expect_err("must reject");
    let Error::Located { path, line, .. } = &err else { panic!("{err:?}") };
    assert_eq!(path, "properties.a.zzz");
    assert_eq!(*line, 5);
}

#[test]
fn root_must_be_an_object() {
    let err = parse_definitions("type: string\n").expect_err("must reject");
    let Error::Located { path, message, .. } = &err else { panic!("{err:?}") };
    assert_eq!(path, "type");
    assert!(message.contains("type: object"), "message: {message}");
}

#[test]
fn enum_key_parses_into_enum_values() {
    let defs = parse_definitions(
        "type: object\nproperties:\n  status:\n    type: string\n    enum: [draft, sent]\n",
    )
    .expect("parse");
    let status = &defs.properties["status"];
    let values = status.enum_values.as_ref().expect("enum");
    assert_eq!(values.len(), 2);
    assert_eq!(values[0].value(), &serde_json::json!("draft"));
    assert_eq!(values[0].label(), None);
}

#[test]
fn enum_members_mix_bare_and_labeled_forms() {
    let defs = parse_definitions(
        "type: object\nproperties:\n  status:\n    type: string\n    enum:\n      - { value: backorder, label: （入荷待ち） }\n      - arrived\n",
    )
    .expect("parse");
    let values = defs.properties["status"]
        .enum_values
        .as_ref()
        .expect("enum");
    assert_eq!(values[0].value(), &serde_json::json!("backorder"));
    assert_eq!(values[0].label(), Some("（入荷待ち）"));
    assert_eq!(values[1].value(), &serde_json::json!("arrived"));
    assert_eq!(values[1].label(), None);
}

#[test]
fn each_enum_member_round_trips_in_its_authored_form() {
    // A bare member stays bare — an editor's "only touched keys change"
    // write policy reaches inside the list.
    let src = "type: object\nproperties:\n  status:\n    type: string\n    enum:\n    - value: backorder\n      label: 入荷待ち\n    - arrived\n";
    let defs = parse_definitions(src).expect("parse");
    let yaml = crate::yaml::to_string(&defs).expect("serialize");
    assert!(yaml.contains("- arrived"), "bare member changed: {yaml}");
    assert!(yaml.contains("label: 入荷待ち"), "label lost: {yaml}");
    assert_eq!(yaml.matches("value:").count(), 1, "got: {yaml}");
}

#[test]
fn a_typo_in_a_labeled_enum_member_is_a_parse_error() {
    // The reason the entry is not an untagged fallback to a free-form
    // value: a mistyped key must be loud, not silently kept as an object
    // member no params value could ever match.
    let err = parse_definitions(
        "type: object\nproperties:\n  status:\n    type: string\n    enum:\n      - { value: a, lable: b }\n",
    )
    .expect_err("typo must not parse");
    let message = err.to_string();
    assert!(message.contains("lable"), "message: {message}");
}

#[test]
fn a_labeled_enum_member_needs_a_scalar_value() {
    let err = parse_definitions(
        "type: object\nproperties:\n  status:\n    type: string\n    enum:\n      - value: [1, 2]\n        label: pair\n",
    )
    .expect_err("container value must not parse");
    assert!(err.to_string().contains("scalar `value`"), "message: {err}");
}

#[test]
fn a_labeled_enum_member_needs_a_string_label() {
    let err = parse_definitions(
        "type: object\nproperties:\n  status:\n    type: string\n    enum:\n      - value: a\n        label: [x]\n",
    )
    .expect_err("non-string label must not parse");
    assert!(!err.to_string().is_empty());
}

#[test]
fn round_trips_without_injected_nulls() {
    let defs =
        parse_definitions("type: object\nproperties:\n  a:\n    type: string\n").expect("parse");
    // Serialize the leaf node ALONE: unset optionals are skipped — no
    // `title: null`, no `minLength: null` (an editor's write policy).
    let yaml = crate::yaml::to_string(&defs.properties["a"]).expect("serialize");
    assert!(!yaml.contains("null"), "unexpected null in: {yaml}");
    let doc = crate::yaml::to_string(&defs).expect("serialize");
    assert!(!doc.contains("version"), "version leaked: {doc}");
    let again = parse_definitions(&doc).expect("reparse");
    assert_eq!(again.properties.len(), 1);
}

#[test]
fn placeholder_parses_and_round_trips() {
    let defs = parse_definitions(
        "type: object\nproperties:\n  birth_date:\n    type: string\n    format: date\n    placeholder: \"　年　月　日\"\n  name:\n    type: string\n",
    )
    .expect("parse");
    assert_eq!(
        defs.properties["birth_date"].placeholder.as_deref(),
        Some("　年　月　日")
    );
    assert!(defs.properties["name"].placeholder.is_none());
    let yaml = crate::yaml::to_string(&defs).expect("serialize");
    assert_eq!(yaml.matches("placeholder:").count(), 1, "got: {yaml}");
}

#[test]
fn a_key_with_no_value_where_a_mapping_belongs_is_refused() {
    let input = "type: object\nproperties:\n  a:\n    type: object\n    properties:\n";
    let err = parse_definitions(input).expect_err("refused");
    let Error::Located {
        path,
        line,
        message,
        ..
    } = &err
    else {
        panic!("{err:?}")
    };
    assert_eq!(path, "properties.a.properties");
    assert_eq!(*line, 5);
    assert!(message.contains("is `{}`"), "message: {message}");
}

#[test]
fn an_enum_or_items_with_no_value_is_refused_too() {
    for (key, what) in [("enum", "a list"), ("items", "a mapping")] {
        let input = format!("type: object\nproperties:\n  a:\n    type: array\n    {key}:\n");
        let err = parse_definitions(&input).expect_err("refused");
        let Error::Located { path, message, .. } = &err else { panic!("{err:?}") };
        assert_eq!(*path, *format!("properties.a.{key}"));
        assert!(message.contains(&format!("{what} is needed")), "{message}");
    }
}

#[test]
fn a_quoted_number_is_no_number_and_a_signed_nan_no_bound() {
    let with = |line: &str| {
        let input = format!("type: object\nproperties:\n  a:\n    type: string\n    {line}\n");
        parse_definitions(&input).expect_err("refused")
    };
    let quoted = with("maxLength: \"10\"");
    let Error::Located { path, .. } = &quoted else { panic!("{quoted:?}") };
    assert_eq!(*path, "properties.a.maxLength");
    let nan = with("minimum: +.nan");
    assert_eq!(
        nan,
        Error::Located {
            what: "definitions",
            path: "properties.a.minimum".into(),
            line: 5,
            column: 14,
            reason: Reason::NonFinite,
            message: "the number `+.nan` is not finite; NaN and infinity are not allowed".into(),
        }
    );
}

#[test]
fn an_example_past_64_bits_is_refused_where_it_stands() {
    let input =
        "type: object\nproperties:\n  a:\n    type: string\n    example: 123456789012345678901\n";
    let err = parse_definitions(input).expect_err("refused");
    let Error::Located {
        path,
        line,
        message,
        ..
    } = &err
    else {
        panic!("{err:?}")
    };
    assert_eq!(
        (path.as_str(), *line),
        ("properties.a.example", 5),
        "{message}"
    );
    assert!(message.contains("out of range"), "{message}");
    let quoted = input.replace("123456789012345678901", "\"123456789012345678901\"");
    parse_definitions(&quoted).expect("a quoted one reads");
}

#[test]
fn a_document_already_read_gives_the_same_definitions() {
    let doc = crate::yaml::parse(SAMPLE).expect("well-formed");
    let defs = read_definitions(&doc).expect("reads");
    assert_eq!(
        crate::yaml::to_string(&defs).expect("serialize"),
        crate::yaml::to_string(&parse_definitions(SAMPLE).expect("parse")).expect("serialize")
    );
}

#[test]
fn an_integer_past_64_bits_is_rounded_only_where_a_number_belongs() {
    let bound = parse_definitions(
        "type: object\nproperties:\n  n: { type: number, maximum: 18446744073709551616 }\n",
    )
    .expect("reads");
    assert_eq!(
        bound.properties["n"].maximum,
        Some(18_446_744_073_709_551_616.0)
    );
    for (key, value) in [
        ("example", "18446744073709551616"),
        ("enum", "[18446744073709551616]"),
        ("recommendedStyle", "{ width: 18446744073709551616 }"),
    ] {
        let err = parse_definitions(&format!(
            "type: object\nproperties:\n  n: {{ type: number, {key}: {value} }}\n"
        ))
        .expect_err("refused");
        let Error::Located { path, message, .. } = &err else { panic!("{err:?}") };
        assert!(path.starts_with(&format!("properties.n.{key}")), "{err:?}");
        assert!(message.contains("out of range"), "{err:?}");
    }
}
