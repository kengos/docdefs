//! `params` — runtime data supplied by the calling application.

use crate::error::Error;
use crate::read;
use crate::yaml::{Limits, Value as Node};
use serde_json::Value;

/// Parses params from JSON or YAML into a JSON value tree, through the YAML
/// door ([`crate::yaml`]; YAML is a superset of JSON). Non-finite numbers
/// are refused there: `serde_json` would silently turn them into `null`,
/// hiding data problems from the checks.
///
/// It reads under the default [`Limits`]; [`parse_params_with`] takes others.
pub fn parse_params(input: &str) -> Result<Value, Error> {
    parse_params_with(input, &Limits::default())
}

/// [`parse_params`] under `limits`.
///
/// ```
/// use docdefs::yaml::Limits;
/// use docdefs::{Error, Limit, parse_params_with};
///
/// let limits = Limits::default().with_input_bytes(8);
/// assert_eq!(parse_params_with("{\"a\": 1}", &limits)?["a"], 1);
/// match parse_params_with("{\"a\": 12}", &limits) {
///     Err(Error::OverLimit { limit, most, given, .. }) => {
///         assert_eq!((limit, most, given), (Limit::InputBytes, 8, Some(9)));
///     }
///     other => panic!("{other:?}"),
/// }
/// # Ok::<(), Error>(())
/// ```
pub fn parse_params_with(input: &str, limits: &Limits) -> Result<Value, Error> {
    Ok(json(
        read::document_with(input, "params", limits)?.into_tree(),
    ))
}

/// The tree as JSON. Of two entries with one key the later one stays, and a
/// number that is not finite is `null`; a document's tree has neither.
fn json(tree: Node) -> Value {
    match tree {
        Node::Null => Value::Null,
        Node::Bool(b) => Value::from(b),
        Node::Int(n) => Value::from(n),
        Node::UInt(n) => Value::from(n),
        Node::Float(f) => Value::from(f),
        Node::String(s) => Value::from(s),
        Node::Sequence(items) => items.into_iter().map(json).collect(),
        Node::Mapping(entries) => entries
            .into_iter()
            .map(|(key, value)| (key, json(value)))
            .collect(),
    }
}

/// Resolves a dotted binding path like `order.code` against a params tree.
///
/// Only object traversal is supported; an array
/// element has no path of this form.
pub fn resolve_path<'a>(params: &'a Value, key: &str) -> Option<&'a Value> {
    let mut current = params;
    for part in key.split('.') {
        current = current.as_object()?.get(part)?;
    }
    Some(current)
}

/// Whether a resolved binding value counts as "intentionally blank" — the
/// trigger for a `placeholder`. The three blank spellings a form author
/// reaches for: the key is absent, it is `null`, or it is `""`.
///
/// Deliberately narrow: whitespace (`" "`, `"　"`) is real authored content
/// a form may want drawn, `0` and `false` are real values, and an empty
/// array or object is a list or a record with nothing in it. Anything
/// present but unusable (a `"abc"` date) is not blank either: a data bug
/// must not hide behind a placeholder.
pub fn is_blank(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(_) => false,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod size_tests;
