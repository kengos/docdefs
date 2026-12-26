//! The check of params against a definitions schema: required keys, value
//! types, lengths, ranges, enum membership and unknown keys.

use super::{Bound, Counted, Finding, Report};
use crate::definitions::{Definitions, Schema, SchemaType};
use crate::params::is_blank;
use crate::yaml::trail::Trail;
use serde_json::Value;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// Validates the params tree against the declared schema. Descends only
/// where the schema declares a matching object property, so a hostile
/// params document cannot drive unbounded recursion: an unknown key is
/// reported at its top and never entered.
///
/// Params whose outermost value is not an object are not checked and report
/// nothing, so a caller that needs an object checks for one itself.
pub fn check_params(defs: &Definitions, params: &Value, report: Report<'_>) {
    let Some(object) = params.as_object() else {
        return;
    };
    let mut trail = Trail::default();
    check_object(&mut trail, &defs.required, &defs.properties, object, report);
}

fn check_object<'a>(
    trail: &mut Trail<'a>,
    required: &'a [String],
    properties: &'a BTreeMap<String, Schema>,
    object: &'a serde_json::Map<String, Value>,
    report: Report<'_>,
) {
    for key in required {
        let present = object.get(key).is_some_and(|v| !v.is_null());
        if !present {
            trail.push_key(key);
            report(Finding::MissingRequired {
                key: trail.spell_every_key(),
            });
            trail.pop();
        }
    }
    for (key, value) in object {
        trail.push_key(key);
        match properties.get(key) {
            Some(schema) => check_value(trail, schema, value, report),
            None => report(Finding::UnknownKey {
                key: trail.spell_every_key(),
            }),
        }
        trail.pop();
    }
}

fn check_value<'a>(
    trail: &mut Trail<'a>,
    schema: &'a Schema,
    value: &'a Value,
    report: Report<'_>,
) {
    // A blank (`null`/`""` — the shared predicate) is left to
    // whoever fills the form in, whatever the declared type: a blank-form
    // params variant fills number fields with `""` by convention, and that
    // must not read as a type mismatch. Empty arrays are NOT blank and
    // stay checked (`minItems`).
    if is_blank(Some(value)) {
        return;
    }
    match schema.schema_type {
        SchemaType::Object => match value.as_object() {
            Some(object) => {
                check_object(trail, &schema.required, &schema.properties, object, report)
            }
            None => mismatch(trail, SchemaType::Object, value, report),
        },
        SchemaType::Array => match value.as_array() {
            Some(items) => check_array(trail, schema, items, report),
            None => mismatch(trail, SchemaType::Array, value, report),
        },
        SchemaType::String => match value.as_str() {
            Some(s) => {
                check_length(
                    trail,
                    Counted::Characters,
                    s.chars().count() as u64,
                    schema,
                    report,
                );
                check_enum(trail, schema, value, report);
            }
            None => mismatch(trail, SchemaType::String, value, report),
        },
        SchemaType::Integer => {
            if value.as_i64().is_some() || value.as_u64().is_some() {
                check_range(trail, value.as_f64(), schema, report);
                check_enum(trail, schema, value, report);
            } else {
                mismatch(trail, SchemaType::Integer, value, report);
            }
        }
        SchemaType::Number => match value.as_f64() {
            Some(_) => {
                check_range(trail, value.as_f64(), schema, report);
                check_enum(trail, schema, value, report);
            }
            None => mismatch(trail, SchemaType::Number, value, report),
        },
        SchemaType::Boolean => {
            if value.is_boolean() {
                check_enum(trail, schema, value, report);
            } else {
                mismatch(trail, SchemaType::Boolean, value, report);
            }
        }
    }
}

fn check_array<'a>(
    trail: &mut Trail<'a>,
    schema: &'a Schema,
    items: &'a [Value],
    report: Report<'_>,
) {
    check_length(trail, Counted::Items, items.len() as u64, schema, report);
    if let Some(element) = &schema.items {
        for (i, value) in items.iter().enumerate() {
            trail.push_index(i);
            check_value(trail, element, value, report);
            trail.pop();
        }
    }
}

/// Shared length check: strings count chars, arrays count elements.
fn check_length(
    trail: &Trail<'_>,
    counted: Counted,
    count: u64,
    schema: &Schema,
    report: Report<'_>,
) {
    let (min, max) = match counted {
        Counted::Characters => (schema.min_length, schema.max_length),
        Counted::Items => (schema.min_items, schema.max_items),
    };
    let violation = match (min, max) {
        (Some(min), _) if count < min => Some((Bound::Minimum, min)),
        (_, Some(max)) if count > max => Some((Bound::Maximum, max)),
        _ => None,
    };
    if let Some((bound, limit)) = violation {
        report(Finding::LengthOutOfRange {
            key: trail.spell_every_key(),
            counted,
            count,
            bound,
            limit,
        });
    }
}

fn check_range(trail: &Trail<'_>, value: Option<f64>, schema: &Schema, report: Report<'_>) {
    let Some(value) = value else { return };
    let violation = match (schema.minimum, schema.maximum) {
        (Some(min), _) if value < min => Some((Bound::Minimum, min)),
        (_, Some(max)) if value > max => Some((Bound::Maximum, max)),
        _ => None,
    };
    if let Some((bound, limit)) = violation {
        report(Finding::OutOfRange {
            key: trail.spell_every_key(),
            value,
            bound,
            limit,
        });
    }
}

/// Declared-enum membership over scalar values, matched against each
/// entry's VALUE (an entry's display label is presentation and never
/// participates). The expected list is never echoed — only the key names
/// the field.
fn check_enum(trail: &Trail<'_>, schema: &Schema, value: &Value, report: Report<'_>) {
    if let Some(values) = &schema.enum_values
        && !values.iter().any(|entry| entry.value() == value)
    {
        report(Finding::EnumMismatch {
            key: trail.spell_every_key(),
        });
    }
}

/// The JSON type word for a mismatch message; values are never echoed.
fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn mismatch(trail: &Trail<'_>, expected: SchemaType, value: &Value, report: Report<'_>) {
    report(Finding::TypeMismatch {
        key: trail.spell_every_key(),
        expected,
        actual: json_type(value),
    });
}
