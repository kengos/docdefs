//! The check of params against a definitions schema: the walk of the params
//! next to the schema, with the required and the unknown keys. What one value
//! must meet is in `constraints`.

use super::Finding;
use super::key::finding_key;
use super::tally::{Findings, Tally};
use crate::definitions::{Definitions, SchemaType};
use crate::params::is_blank;
use crate::yaml::trail::Trail;
use constraints::{check_constraints, json_type};
use expected::{Expected, Fields, Required};
use serde_json::{Map, Value};

mod constraints;
mod expected;

/// Checks params against the definitions. The first `keep` problems are in
/// [`Findings::reported`], and the rest are counted in
/// [`Findings::unreported`].
///
/// `keep` is the most findings the result holds, each with a key of up to
/// [`MAX_FINDING_KEY`](crate::MAX_FINDING_KEY) characters: for params you do not
/// trust, give the number you would show, not `usize::MAX`.
///
/// The walk descends only where the schema declares a matching object
/// property, so a hostile params document cannot drive unbounded recursion: an
/// unknown key is reported at its top and never entered. A key that `required`
/// lists twice is one problem when it is missing.
///
/// Params whose outermost value is not an object are one problem,
/// [`Finding::RootNotObject`], and nothing in them is checked. `null`, which an
/// empty document reads as, is checked as an empty object: each required key is
/// missing.
///
/// ```
/// use docdefs::{Finding, check_params, parse_definitions, parse_params};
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
/// let findings = check_params(&defs, &params, 1);
/// assert_eq!(findings.reported, [Finding::MissingRequired { key: "a".into() }]);
/// assert_eq!(findings.unreported, 2);
/// # Ok::<(), docdefs::Error>(())
/// ```
pub fn check_params(defs: &Definitions, params: &Value, keep: usize) -> Findings {
    let mut tally = Tally::new(keep);
    let nothing = Map::new();
    let root = match params {
        Value::Object(object) => object,
        Value::Null => &nothing,
        other => {
            tally.add(|| Finding::RootNotObject {
                actual: json_type(other),
            });
            return tally.finish();
        }
    };
    let fields = Fields::of_root(defs);
    check_object(&mut Trail::default(), &fields, root, &mut tally);
    tally.finish()
}

fn check_object<'a>(
    trail: &mut Trail<'a>,
    fields: &Fields<'a>,
    object: &'a Map<String, Value>,
    tally: &mut Tally,
) {
    check_required(trail, &fields.required, object, tally);
    for (key, value) in object {
        trail.push_key(key);
        match fields.properties.get(key.as_str()) {
            Some(expected) => check_value(trail, expected, value, tally),
            None => tally.add(|| Finding::UnknownKey {
                key: finding_key(trail),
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
    tally: &mut Tally,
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
            key: finding_key(trail),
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
    tally: &mut Tally,
) {
    // A blank (`null`/`""` — the shared predicate) is left to
    // whoever fills the form in, whatever the declared type: a blank-form
    // params variant fills number fields with `""` by convention, and that
    // must not read as a type mismatch. Empty arrays are NOT blank and
    // stay checked (`minItems`).
    if is_blank(Some(value)) {
        return;
    }
    check_constraints(trail, expected.schema, value, tally);
    match expected.schema.schema_type {
        SchemaType::Object => {
            if let Some(object) = value.as_object() {
                check_object(trail, &expected.fields, object, tally);
            }
        }
        SchemaType::Array => {
            if let (Some(element), Some(items)) = (&expected.items, value.as_array()) {
                check_items(trail, element, items, tally);
            }
        }
        SchemaType::String | SchemaType::Integer | SchemaType::Number | SchemaType::Boolean => {}
    }
}

fn check_items<'a>(
    trail: &mut Trail<'a>,
    element: &Expected<'a>,
    items: &'a [Value],
    tally: &mut Tally,
) {
    for (i, value) in items.iter().enumerate() {
        trail.push_index(i);
        check_value(trail, element, value, tally);
        trail.pop();
    }
}
