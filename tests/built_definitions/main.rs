//! Definitions a program builds instead of reading: each type is made with its
//! `new`, and then its public fields are set. What is built is compared with what
//! `parse_definitions` reads, both written as YAML, because the types cannot be
//! compared themselves.

use docdefs::{
    Definitions, EnumEntry, FieldType, FormatVariant, LabeledEnumValue, Schema, SchemaType,
    parse_definitions, yaml,
};
use serde_json::json;

fn written(definitions: &Definitions) -> String {
    yaml::to_string(definitions).expect("definitions can be written")
}

/// What `input` is read as, written out.
fn read(input: &str) -> String {
    written(&parse_definitions(input).expect("definitions"))
}

#[test]
fn new_definitions_are_an_object_that_declares_nothing() {
    assert_eq!(written(&Definitions::new()), read("type: object"));
    assert_eq!(written(&Definitions::default()), read("type: object"));
    assert_eq!(written(&Definitions::new()), "type: object\n");
}

#[test]
fn a_new_schema_has_its_type_and_nothing_else() {
    for (schema_type, name) in [
        (SchemaType::String, "string"),
        (SchemaType::Number, "number"),
        (SchemaType::Integer, "integer"),
        (SchemaType::Boolean, "boolean"),
        (SchemaType::Object, "object"),
        (SchemaType::Array, "array"),
    ] {
        let mut built = Definitions::new();
        built
            .properties
            .insert("a".into(), Schema::new(schema_type));
        let input = format!("type: object\nproperties:\n  a: {{ type: {name} }}\n");
        assert_eq!(written(&built), read(&input));
    }
}

#[test]
fn definitions_built_with_new_are_the_ones_that_are_read() {
    let mut status = Schema::new(SchemaType::String);
    status.max_length = Some(10);
    status.enum_values = Some(vec![
        EnumEntry::Bare(json!("draft")),
        EnumEntry::Labeled(LabeledEnumValue::new(json!("sent"), "Sent out")),
    ]);

    let mut total = Schema::new(SchemaType::Number);
    total.format = Some("currency".into());
    let mut short = FormatVariant::new("short");
    short.label = Some("Short".into());
    total.display_formats = vec![FormatVariant::new("default"), short];

    let mut line = Schema::new(SchemaType::Object);
    line.properties.insert("total".into(), total);
    let mut lines = Schema::new(SchemaType::Array);
    lines.items = Some(Box::new(line));

    let mut built = Definitions::new();
    built.title = Some("Order".into());
    built.required = vec!["status".into()];
    built.properties.insert("status".into(), status);
    built.properties.insert("lines".into(), lines);

    assert_eq!(
        written(&built),
        read(
            "
type: object
title: Order
required: [status]
properties:
  status:
    type: string
    maxLength: 10
    enum: [draft, { value: sent, label: Sent out }]
  lines:
    type: array
    items:
      type: object
      properties:
        total:
          type: number
          format: currency
          displayFormats: [{ id: default }, { id: short, label: Short }]
"
        )
    );
}

/// A caller has an arm for the field types a later version may add, and the name
/// for it.
#[test]
fn a_field_type_a_caller_does_not_handle_still_has_its_name() {
    let column = |field_type: FieldType| match field_type {
        FieldType::Date | FieldType::Datetime => "a time".to_owned(),
        other => format!("text ({})", other.as_str()),
    };
    assert_eq!(column(FieldType::Date), "a time");
    assert_eq!(column(FieldType::Quantity), "text (quantity)");
}
