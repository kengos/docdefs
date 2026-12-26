//! The check of params against a definitions schema: required keys, value
//! types, lengths, ranges, enum membership and unknown keys.

use super::tally::{Checked, Tally};
use super::{Bound, Counted, Finding, Report};
use crate::definitions::{Definitions, Schema, SchemaType};
use crate::params::is_blank;
use crate::yaml::trail::Trail;
use expected::{Expected, Fields, Required};
use serde_json::{Map, Value};

mod expected;
#[cfg(test)]
mod tests;

/// Checks params against the definitions, and reports the first `keep`
/// problems. The rest are counted in [`Checked::unreported`].
///
/// The walk descends only where the schema declares a matching object
/// property, so a hostile params document cannot drive unbounded recursion: an
/// unknown key is reported at its top and never entered. A key that `required`
/// lists twice is one problem when it is missing.
///
/// Params whose outermost value is not an object are not checked and count as
/// no problem, so a caller that needs an object checks for one itself.
///
/// ```
/// use docdefs::{Finding, check_params_within, parse_definitions, parse_params};
///
/// let defs = parse_definitions(
///     r#"
/// type: object
/// required: [a, b]
/// properties:
///   a: { type: string }
///   b: { type: string }
/// "#,
/// )?;
/// let params = parse_params(r#"{ "c": 1 }"#)?;
///
/// let mut found = Vec::new();
/// let checked = check_params_within(&defs, &params, 1, &mut |finding| found.push(finding));
/// assert_eq!(found, [Finding::MissingRequired { key: "a".into() }]);
/// assert_eq!(checked.unreported, 2);
/// # Ok::<(), docdefs::Error>(())
/// ```
pub fn check_params_within(
    defs: &Definitions,
    params: &Value,
    keep: usize,
    report: Report<'_>,
) -> Checked {
    let mut tally = Tally::new(keep, report);
    if let Some(object) = params.as_object() {
        let fields = Fields::of_root(defs);
        check_object(&mut Trail::default(), &fields, object, &mut tally);
    }
    tally.finish()
}

/// Checks params against the definitions as [`check_params_within`] does, and
/// reports every problem, however many there are.
#[deprecated(
    since = "0.1.2",
    note = "use `check_params_within`, which limits how many findings it reports"
)]
pub fn check_params(defs: &Definitions, params: &Value, report: Report<'_>) {
    let _ = check_params_within(defs, params, usize::MAX, report);
}

fn check_object<'a>(
    trail: &mut Trail<'a>,
    fields: &Fields<'a>,
    object: &'a Map<String, Value>,
    tally: &mut Tally<'_>,
) {
    check_required(trail, &fields.required, object, tally);
    for (key, value) in object {
        trail.push_key(key);
        match fields.properties.get(key.as_str()) {
            Some(expected) => check_value(trail, expected, value, tally),
            None => tally.add(|| Finding::UnknownKey {
                key: trail.spell_every_key(),
            }),
        }
        trail.pop();
    }
}

/// Counts the missing keys from the ones the object holds, and looks for them
/// by name only as far as they are reported.
fn check_required<'a>(
    trail: &mut Trail<'a>,
    required: &Required<'a>,
    object: &Map<String, Value>,
    tally: &mut Tally<'_>,
) {
    let present = object
        .iter()
        .filter(|(key, value)| is_given(value) && required.names.contains(key.as_str()))
        .count();
    let missing = required.in_order.len() - present;
    let reported = missing.min(tally.room());
    let absent = |key: &&&str| !object.get(**key).is_some_and(is_given);
    for key in required.in_order.iter().filter(absent).take(reported) {
        trail.push_key(key);
        tally.add(|| Finding::MissingRequired {
            key: trail.spell_every_key(),
        });
        trail.pop();
    }
    tally.leave_out((missing - reported) as u64);
}

/// Whether a value satisfies `required`: any but `null`.
fn is_given(value: &Value) -> bool {
    !value.is_null()
}

fn check_value<'a>(
    trail: &mut Trail<'a>,
    expected: &Expected<'a>,
    value: &'a Value,
    tally: &mut Tally<'_>,
) {
    // A blank (`null`/`""` — the shared predicate) is left to
    // whoever fills the form in, whatever the declared type: a blank-form
    // params variant fills number fields with `""` by convention, and that
    // must not read as a type mismatch. Empty arrays are NOT blank and
    // stay checked (`minItems`).
    if is_blank(Some(value)) {
        return;
    }
    let schema = expected.schema;
    match schema.schema_type {
        SchemaType::Object => match value.as_object() {
            Some(object) => check_object(trail, &expected.fields, object, tally),
            None => mismatch(trail, SchemaType::Object, value, tally),
        },
        SchemaType::Array => match value.as_array() {
            Some(items) => check_array(trail, expected, items, tally),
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

fn check_array<'a>(
    trail: &mut Trail<'a>,
    expected: &Expected<'a>,
    items: &'a [Value],
    tally: &mut Tally<'_>,
) {
    check_length(
        trail,
        Counted::Items,
        items.len() as u64,
        expected.schema,
        tally,
    );
    if let Some(element) = &expected.items {
        for (i, value) in items.iter().enumerate() {
            trail.push_index(i);
            check_value(trail, element, value, tally);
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
            key: trail.spell_every_key(),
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
fn check_enum(trail: &Trail<'_>, schema: &Schema, value: &Value, tally: &mut Tally<'_>) {
    if let Some(values) = &schema.enum_values
        && !values.iter().any(|entry| entry.value() == value)
    {
        tally.add(|| Finding::EnumMismatch {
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

fn mismatch(trail: &Trail<'_>, expected: SchemaType, value: &Value, tally: &mut Tally<'_>) {
    tally.add(|| Finding::TypeMismatch {
        key: trail.spell_every_key(),
        expected,
        actual: json_type(value),
    });
}
