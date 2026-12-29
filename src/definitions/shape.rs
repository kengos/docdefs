//! Structural checks over a definitions schema: the root must be an
//! object, the nesting/node/key-path/`enum`/`displayFormats` caps it is given
//! ([`SchemaLimits`]) hold, and structural keys sit on the right base types
//! (serde can't express those conditionals).
//!
//! The nesting cap is the one check made BEFORE the typed parse, on the
//! pass-1 tree ([`check_depth`]): a `Schema` nests through `properties`
//! and `items`, and a chain deep enough inside the YAML door's own bound could
//! exhaust a thread's stack while being read into the model. The model itself
//! only refuses one past the most the limit can be (`schema/nesting.rs`), and
//! without the place in an [`Error::OverLimit`]. The rest run after it, over the
//! parsed [`Definitions`].

use super::Definitions;
use super::limits::SchemaLimits;
use super::schema::{Schema, SchemaType};
use crate::echo::Echo;
use crate::error::{Error, Reason};
use crate::limit::Limit;
use crate::yaml::Value;
use crate::yaml::trail::Trail;
use std::collections::BTreeMap;

/// Walk state: the limits, the running node count, and the node the walk is
/// at.
struct Walk<'a> {
    limits: &'a SchemaLimits,
    nodes: usize,
    trail: Trail<'a>,
    /// The characters of the key path at the node, `None` above the first
    /// name. The trail also holds `properties` and `items`, which the key
    /// path leaves out.
    key_path: Option<usize>,
}

/// Checks the parsed definitions' shape; any violation is an error with a path
/// (line 0 — the path names the offending schema node).
pub(super) fn check_shape(defs: &Definitions, limits: &SchemaLimits) -> Result<(), Error> {
    if defs.schema_type != SchemaType::Object {
        let mut trail = Trail::default();
        trail.push_key("type");
        return Err(err(
            &trail,
            Reason::RootNotObject,
            "the definitions root must be `type: object` with `properties`",
        ));
    }
    let mut walk = Walk {
        limits,
        nodes: 0,
        trail: Trail::default(),
        key_path: None,
    };
    walk.trail.push_key("required");
    check_required_declared(&walk.trail, &defs.required, &defs.properties)?;
    walk.trail.pop();
    check_properties(&mut walk, &defs.properties)
}

/// Refuses a schema nested deeper than `limits` allow, on the pass-1
/// tree. It walks exactly what the typed parse would descend — a node's
/// `items`, then its `properties` in key order, as the parsed `BTreeMap`
/// iterates them — so the first path it reports is the one the post-parse
/// walk reported when the cap lived there. Being a pass of its own ahead of
/// the typed parse, it also wins over every other schema error: a file both
/// too deep and over the node or enum cap (or mistyped) reports the depth.
pub(super) fn check_depth(raw: &Value, limits: &SchemaLimits) -> Result<(), Error> {
    for_each_property(raw, &mut Trail::default(), 1, limits)
}

fn depth_node<'a>(
    node: &'a Value,
    trail: &mut Trail<'a>,
    depth: usize,
    limits: &SchemaLimits,
) -> Result<(), Error> {
    let most = limits.depth();
    if depth > most {
        let message = format!("schema nests deeper than {most} levels");
        return Err(over(trail, Limit::SchemaDepth, most, None, &message));
    }
    if let Some(items) = node.get("items") {
        trail.push_key("items");
        depth_node(items, trail, depth + 1, limits)?;
        trail.pop();
    }
    for_each_property(node, trail, depth + 1, limits)
}

/// Every schema under `node`'s `properties`, in key order.
fn for_each_property<'a>(
    node: &'a Value,
    trail: &mut Trail<'a>,
    depth: usize,
    limits: &SchemaLimits,
) -> Result<(), Error> {
    let Some(Value::Mapping(props)) = node.get("properties") else {
        return Ok(());
    };
    let mut named: Vec<&(String, Value)> = props.iter().collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    trail.push_key("properties");
    for (name, child) in named {
        trail.push_key(name);
        depth_node(child, trail, depth, limits)?;
        trail.pop();
    }
    trail.pop();
    Ok(())
}

fn check_properties<'a>(
    walk: &mut Walk<'a>,
    properties: &'a BTreeMap<String, Schema>,
) -> Result<(), Error> {
    walk.trail.push_key("properties");
    for (name, schema) in properties {
        let above = walk.key_path;
        // A `.` joins a name to the ones above it, empty ones included.
        walk.key_path = Some(above.map_or(0, |len| len + 1) + name.chars().count());
        walk.trail.push_key(name);
        check_node(walk, schema)?;
        walk.trail.pop();
        walk.key_path = above;
    }
    walk.trail.pop();
    Ok(())
}

fn check_node<'a>(walk: &mut Walk<'a>, schema: &'a Schema) -> Result<(), Error> {
    let limits = walk.limits;
    walk.nodes += 1;
    let most = limits.nodes();
    if walk.nodes > most {
        let message = format!("definitions declare more than {most} schema nodes");
        return Err(over(&walk.trail, Limit::SchemaNodes, most, None, &message));
    }
    let (length, most) = (walk.key_path, limits.key_path());
    if length.is_some_and(|length| length > most) {
        let message = format!("a key path is longer than {most} characters");
        return Err(over(&walk.trail, Limit::KeyPath, most, length, &message));
    }
    check_enum_entries(&walk.trail, schema, limits)?;
    let (listed, most) = (schema.display_formats.len(), limits.display_formats());
    if listed > most {
        let message = format!("`displayFormats` lists more than {most} formats");
        let given = Some(listed);
        return Err(over(
            &walk.trail,
            Limit::DisplayFormats,
            most,
            given,
            &message,
        ));
    }
    let is_object = schema.schema_type == SchemaType::Object;
    let is_array = schema.schema_type == SchemaType::Array;
    if !schema.properties.is_empty() && !is_object {
        return Err(err(
            &walk.trail,
            Reason::PropertiesOnNonObject,
            "`properties` requires `type: object`",
        ));
    }
    if !schema.required.is_empty() && !is_object {
        return Err(err(
            &walk.trail,
            Reason::RequiredOnNonObject,
            "`required` requires `type: object`",
        ));
    }
    check_required_declared(&walk.trail, &schema.required, &schema.properties)?;
    if schema.items.is_some() && !is_array {
        return Err(err(
            &walk.trail,
            Reason::ItemsOnNonArray,
            "`items` requires `type: array`",
        ));
    }
    if let Some(items) = &schema.items {
        // Arrays nest anywhere the params do (a row can carry a list) —
        // the schema stays params-isomorphic; only the depth cap (checked
        // before the parse, in `check_depth`) bounds it.
        walk.trail.push_key("items");
        check_node(walk, items)?;
        walk.trail.pop();
    }
    check_properties(walk, &schema.properties)
}

/// The `enum` list stays within its cap, and a LABELED entry declares a
/// scalar value: a labeled container could never match a params value
/// (membership is checked for scalar-typed fields only), so accepting one
/// would promise a label that can never render.
fn check_enum_entries(
    trail: &Trail<'_>,
    schema: &Schema,
    limits: &SchemaLimits,
) -> Result<(), Error> {
    let Some(values) = &schema.enum_values else {
        return Ok(());
    };
    let (listed, most) = (values.len(), limits.enum_values());
    if listed > most {
        let message = format!("`enum` lists more than {most} values");
        return Err(over(trail, Limit::EnumValues, most, Some(listed), &message));
    }
    for entry in values {
        if entry.label().is_some() && (entry.value().is_object() || entry.value().is_array()) {
            return Err(err(
                trail,
                Reason::LabeledEnumNotScalar,
                "a labeled `enum` entry needs a scalar `value`",
            ));
        }
    }
    Ok(())
}

/// Every `required` entry must name a declared property — a typo there
/// would otherwise be reported as `Finding::MissingRequired` AND
/// `Finding::UnknownKey` at once on the same data (this closed subset has no
/// `additionalProperties`).
fn check_required_declared(
    trail: &Trail<'_>,
    required: &[String],
    properties: &BTreeMap<String, Schema>,
) -> Result<(), Error> {
    for key in required {
        if !properties.contains_key(key) {
            return Err(err(
                trail,
                Reason::RequiredNotDeclared,
                "`required` names a key that is not a declared property",
            ));
        }
    }
    Ok(())
}

/// A schema that breaks a rule, with no line info: the schema path is the
/// locator.
///
/// The path comes from the document; `message` is always a literal from this
/// module, but both take the same bounded type so the distinction never has
/// to be re-derived by whoever adds the next check.
fn err(trail: &Trail<'_>, reason: Reason, message: &str) -> Error {
    Error::Located {
        what: "definitions",
        path: Echo::from(trail.spell()),
        line: 0,
        column: 0,
        reason,
        message: Echo::from(message),
    }
}

/// A schema over `limit`, which is `most`, located as [`err`] does. `given` is
/// what it has, where the check counted all of it.
fn over(
    trail: &Trail<'_>,
    limit: Limit,
    most: usize,
    given: Option<usize>,
    message: &str,
) -> Error {
    Error::OverLimit {
        what: "definitions",
        limit,
        most,
        given,
        path: Some(Echo::from(trail.spell())),
        line: 0,
        column: 0,
        message: Echo::from(message),
    }
}
