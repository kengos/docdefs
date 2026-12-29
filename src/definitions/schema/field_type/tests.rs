//! The names of the field types, and the field type of every known format on
//! every base type.

use super::*;

/// Every field type and its name.
const NAMES: [(FieldType, &str); 9] = [
    (FieldType::String, "string"),
    (FieldType::Number, "number"),
    (FieldType::Currency, "currency"),
    (FieldType::Datetime, "datetime"),
    (FieldType::Date, "date"),
    (FieldType::Quantity, "quantity"),
    (FieldType::Percentage, "percentage"),
    (FieldType::Boolean, "boolean"),
    (FieldType::Image, "image"),
];

#[test]
fn a_field_type_has_one_name_everywhere() {
    for (field_type, name) in NAMES {
        assert_eq!(field_type.as_str(), name);
        assert_eq!(FieldType::from_name(name), Some(field_type));
        let written = serde_json::to_value(field_type).expect("a name");
        assert_eq!(written, name);
        let read: FieldType = serde_json::from_value(written).expect("a field type");
        assert_eq!(read, field_type);
    }
}

/// `serde` lists the names of all variants, so a field type that is added
/// without a row in `NAMES` fails here.
#[test]
fn the_names_above_are_all_the_names_serde_reads() {
    let refused = serde_json::from_str::<FieldType>("\"bogus\"").expect_err("not a name");
    let names = NAMES.map(|(_, name)| format!("`{name}`")).join(", ");
    assert_eq!(
        refused.to_string(),
        format!("unknown variant `bogus`, expected one of {names} at line 1 column 7")
    );
}

#[test]
fn each_format_refines_the_types_it_sits_on_and_is_ignored_on_the_others() {
    use FieldType::{
        Boolean, Currency, Date, Datetime, Image, Number, Percentage, Quantity, String,
    };
    let formats = [
        "date-time",
        "date",
        "image",
        "currency",
        "percentage",
        "quantity",
        "person-name",
        "Date",
    ];
    let on_text = [
        (Datetime, false),
        (Date, false),
        (Image, false),
        (String, true),
        (String, true),
        (String, true),
        (String, false),
        (String, false),
    ];
    let on_number = [
        (Number, true),
        (Number, true),
        (Number, true),
        (Currency, false),
        (Percentage, false),
        (Quantity, false),
        (Number, false),
        (Number, false),
    ];
    let ignored_on = |base| [true, true, true, true, true, true, false, false].map(|i| (base, i));
    for (schema_type, expected) in [
        ("string", on_text),
        ("number", on_number),
        ("integer", on_number),
        ("boolean", ignored_on(Boolean)),
        ("object", ignored_on(String)),
        ("array", ignored_on(String)),
    ] {
        let mapped = formats.map(|format| {
            let yaml = format!("type: {schema_type}\nformat: {format}\n");
            let schema: Schema = crate::yaml::from_str(&yaml).expect("a schema");
            schema.mapped()
        });
        assert_eq!(mapped, expected, "{schema_type}");
    }
}
