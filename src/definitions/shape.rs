//! Structural checks over a definitions schema: the root must be an
//! object, nesting/node/key-path/`enum`/`displayFormats` caps hold, and
//! structural keys sit on the right base types (serde can't express those conditionals).
//!
//! The nesting cap is the one check made BEFORE the typed parse, on the
//! pass-1 tree ([`check_depth`]): a `Schema` nests through `properties`
//! and `items`, and a deep enough chain inside the YAML door's own bound could
//! exhaust a thread's stack while being read into the model — an abort, not
//! an error. The rest run after it, over the parsed [`Definitions`].

use super::Definitions;
use super::schema::{
    MAX_DISPLAY_FORMATS, MAX_ENUM_VALUES, MAX_KEY_PATH, MAX_SCHEMA_DEPTH, MAX_SCHEMA_NODES, Schema,
    SchemaType,
};
use crate::echo::Echo;
use crate::error::Error;
use crate::yaml::Value;
use crate::yaml::trail::Trail;
use std::collections::BTreeMap;

/// Walk state: the running node budget, and the node the walk is at.
#[derive(Default)]
struct Walk<'a> {
    nodes: usize,
    trail: Trail<'a>,
    /// The characters of the key path at the node, `None` above the first
    /// name. The trail also holds `properties` and `items`, which the key
    /// path leaves out.
    key_path: Option<usize>,
}

/// Checks the parsed definitions' shape; any violation is a located
/// parse error (line 0 — the path names the offending schema node).
pub(super) fn check_shape(defs: &Definitions) -> Result<(), Error> {
    if defs.schema_type != SchemaType::Object {
        let mut trail = Trail::default();
        trail.push_key("type");
        return Err(err(
            &trail,
            "the definitions root must be `type: object` with `properties`",
        ));
    }
    let mut walk = Walk::default();
    walk.trail.push_key("required");
    check_required_declared(&walk.trail, &defs.required, &defs.properties)?;
    walk.trail.pop();
    check_properties(&mut walk, &defs.properties)
}

/// Refuses a schema nested deeper than [`MAX_SCHEMA_DEPTH`], on the pass-1
/// tree. It walks exactly what the typed parse would descend — a node's
/// `items`, then its `properties` in key order, as the parsed `BTreeMap`
/// iterates them — so the first path it reports is the one the post-parse
/// walk reported when the cap lived there. Being a pass of its own ahead of
/// the typed parse, it also wins over every other schema error: a file both
/// too deep and over the node or enum cap (or mistyped) reports the depth.
pub(super) fn check_depth(raw: &Value) -> Result<(), Error> {
    for_each_property(raw, &mut Trail::default(), 1)
}

fn depth_node<'a>(node: &'a Value, trail: &mut Trail<'a>, depth: usize) -> Result<(), Error> {
    if depth > MAX_SCHEMA_DEPTH {
        return Err(err(
            trail,
            &format!("schema nests deeper than {MAX_SCHEMA_DEPTH} levels"),
        ));
    }
    if let Some(items) = node.get("items") {
        trail.push_key("items");
        depth_node(items, trail, depth + 1)?;
        trail.pop();
    }
    for_each_property(node, trail, depth + 1)
}

/// Every schema under `node`'s `properties`, in key order.
fn for_each_property<'a>(
    node: &'a Value,
    trail: &mut Trail<'a>,
    depth: usize,
) -> Result<(), Error> {
    let Some(Value::Mapping(props)) = node.get("properties") else {
        return Ok(());
    };
    let mut named: Vec<&(String, Value)> = props.iter().collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    trail.push_key("properties");
    for (name, child) in named {
        trail.push_key(name);
        depth_node(child, trail, depth)?;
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
    walk.nodes += 1;
    if walk.nodes > MAX_SCHEMA_NODES {
        return Err(err(
            &walk.trail,
            &format!("definitions declare more than {MAX_SCHEMA_NODES} schema nodes"),
        ));
    }
    if walk.key_path.is_some_and(|len| len > MAX_KEY_PATH) {
        return Err(err(
            &walk.trail,
            &format!("a key path is longer than {MAX_KEY_PATH} characters"),
        ));
    }
    check_enum_entries(&walk.trail, schema)?;
    if schema.display_formats.len() > MAX_DISPLAY_FORMATS {
        return Err(err(
            &walk.trail,
            &format!("`displayFormats` lists more than {MAX_DISPLAY_FORMATS} formats"),
        ));
    }
    let is_object = schema.schema_type == SchemaType::Object;
    let is_array = schema.schema_type == SchemaType::Array;
    if !schema.properties.is_empty() && !is_object {
        return Err(err(&walk.trail, "`properties` requires `type: object`"));
    }
    if !schema.required.is_empty() && !is_object {
        return Err(err(&walk.trail, "`required` requires `type: object`"));
    }
    check_required_declared(&walk.trail, &schema.required, &schema.properties)?;
    if schema.items.is_some() && !is_array {
        return Err(err(&walk.trail, "`items` requires `type: array`"));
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
fn check_enum_entries(trail: &Trail<'_>, schema: &Schema) -> Result<(), Error> {
    let Some(values) = &schema.enum_values else {
        return Ok(());
    };
    if values.len() > MAX_ENUM_VALUES {
        return Err(err(
            trail,
            &format!("`enum` lists more than {MAX_ENUM_VALUES} values"),
        ));
    }
    for entry in values {
        if entry.label().is_some() && (entry.value().is_object() || entry.value().is_array()) {
            return Err(err(trail, "a labeled `enum` entry needs a scalar `value`"));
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
                "`required` names a key that is not a declared property",
            ));
        }
    }
    Ok(())
}

/// A located error with no line info: the schema path is the locator.
///
/// The path comes from the document; `message` is always a literal from this
/// module, but both take the same bounded type so the distinction never has
/// to be re-derived by whoever adds the next check.
fn err(trail: &Trail<'_>, message: &str) -> Error {
    Error::Located {
        what: "definitions",
        path: Echo::from(trail.spell()),
        line: 0,
        column: 0,
        message: Echo::from(message),
    }
}
