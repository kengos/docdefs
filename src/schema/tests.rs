//! Tests for the hand-written `JsonSchema` impl: every form the schema
//! declares parses, and a form it does not declare is refused. Only the first
//! clause catches a schema that is too narrow, and only the second one that is
//! too wide.

use super::*;
use crate::Definitions;
use crate::yaml::from_str;
use schemars::generate::SchemaSettings;
use serde_json::json;

fn generator() -> SchemaGenerator {
    SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator()
}

#[test]
fn enum_entry_takes_the_labeled_object_or_a_bare_scalar() {
    for form in [
        "{ value: shipped, label: 出荷済み }",
        "shipped",
        "5",
        "true",
    ] {
        assert!(from_str::<EnumEntry>(form).is_ok(), "{form} is refused");
    }
    // An object goes to the labeled form, which refuses unknown keys.
    for form in ["{ value: shipped, labell: x }", "{ a: 1 }"] {
        assert!(from_str::<EnumEntry>(form).is_err(), "{form} is read");
    }
}

#[test]
fn enum_entry_declares_both_forms() {
    let schema = EnumEntry::json_schema(&mut generator()).to_value();
    assert_eq!(
        schema,
        json!({
            "oneOf": [
                { "$ref": "#/$defs/LabeledEnumValue" },
                { "type": ["string", "number", "boolean", "null", "array"] },
            ],
        })
    );
}

#[test]
fn the_definitions_schema_names_the_wire_keys() {
    let schema = generator().into_root_schema_for::<Definitions>().to_value();
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(schema["required"], json!(["type"]));
    assert_eq!(
        schema["$defs"]["Schema"]["properties"]["enum"]["items"]["$ref"],
        json!("#/$defs/EnumEntry")
    );
}
