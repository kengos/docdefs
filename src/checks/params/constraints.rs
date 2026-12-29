//! What a schema asks of one value on its own: its type, its length, its range
//! and its `enum`. What an object or an array holds is the walk's to check.

use crate::checks::key::finding_key;
use crate::checks::tally::Tally;
use crate::checks::{Bound, Counted, Finding};
use crate::definitions::{Schema, SchemaType};
use crate::yaml::trail::Trail;
use serde_json::Value;

/// Checks `value`, which is not blank, against what `schema` declares for it.
/// A value of another type is one finding, and nothing else of it is checked.
pub(super) fn check_constraints(
    trail: &Trail<'_>,
    schema: &Schema,
    value: &Value,
    tally: &mut Tally<'_>,
) {
    match schema.schema_type {
        SchemaType::Object => {
            if !value.is_object() {
                mismatch(trail, SchemaType::Object, value, tally);
            }
        }
        SchemaType::Array => match value.as_array() {
            Some(items) => {
                check_length(trail, Counted::Items, items.len() as u64, schema, tally);
            }
            None => mismatch(trail, SchemaType::Array, value, tally),
        },
        SchemaType::String => match value.as_str() {
            Some(s) => {
                check_length(
                    trail,
                    Counted::Characters,
                    s.chars().count() as u64,
                    schema,
                    tally,
                );
                check_enum(trail, schema, value, tally);
            }
            None => mismatch(trail, SchemaType::String, value, tally),
        },
        SchemaType::Integer => {
            if value.as_i64().is_some() || value.as_u64().is_some() {
                check_range(trail, value.as_f64(), schema, tally);
                check_enum(trail, schema, value, tally);
            } else {
                mismatch(trail, SchemaType::Integer, value, tally);
            }
        }
        SchemaType::Number => match value.as_f64() {
            Some(_) => {
                check_range(trail, value.as_f64(), schema, tally);
                check_enum(trail, schema, value, tally);
            }
            None => mismatch(trail, SchemaType::Number, value, tally),
        },
        SchemaType::Boolean => {
            if value.is_boolean() {
                check_enum(trail, schema, value, tally);
            } else {
                mismatch(trail, SchemaType::Boolean, value, tally);
            }
        }
    }
}

/// Shared length check: strings count chars, arrays count elements.
fn check_length(
    trail: &Trail<'_>,
    counted: Counted,
    count: u64,
    schema: &Schema,
    tally: &mut Tally<'_>,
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
        tally.add(|| Finding::LengthOutOfRange {
            key: finding_key(trail),
            counted,
            count,
            bound,
            limit,
        });
    }
}

fn check_range(trail: &Trail<'_>, value: Option<f64>, schema: &Schema, tally: &mut Tally<'_>) {
    let Some(value) = value else { return };
    let violation = match (schema.minimum, schema.maximum) {
        (Some(min), _) if value < min => Some((Bound::Minimum, min)),
        (_, Some(max)) if value > max => Some((Bound::Maximum, max)),
        _ => None,
    };
    if let Some((bound, limit)) = violation {
        tally.add(|| Finding::OutOfRange {
            key: finding_key(trail),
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
fn check_enum(trail: &Trail<'_>, schema: &Schema, value: &Value, tally: &mut Tally<'_>) {
    if let Some(values) = &schema.enum_values
        && !values.iter().any(|entry| entry.value() == value)
    {
        tally.add(|| Finding::EnumMismatch {
            key: finding_key(trail),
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

fn mismatch(trail: &Trail<'_>, expected: SchemaType, value: &Value, tally: &mut Tally<'_>) {
    tally.add(|| Finding::TypeMismatch {
        key: finding_key(trail),
        expected,
        actual: json_type(value),
    });
}

#[cfg(test)]
mod tests;
