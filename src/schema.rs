//! The hand-written `JsonSchema` impl of [`EnumEntry`].
//!
//! Every other wire type derives its schema, which is correct exactly when
//! serde's own derive is what parses it. `EnumEntry` parses through a
//! hand-written `Deserialize`, so the derive would describe the Rust enum
//! while the parser accepts something else. The accepted forms are spelled
//! out here, and a test feeds each one through the real `Deserialize`.

use crate::definitions::{EnumEntry, LabeledEnumValue};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use std::borrow::Cow;

/// A `definitions` enum member: either the labeled object form
/// `{ value, label }`, or a bare scalar. The parser branches on
/// `Value::is_object()`, so an object goes to the labeled form and
/// everything else is taken verbatim as the bare value.
impl JsonSchema for EnumEntry {
    fn schema_name() -> Cow<'static, str> {
        "EnumEntry".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let labeled = generator.subschema_for::<LabeledEnumValue>().to_value();
        json_schema!({
            "oneOf": [
                labeled,
                { "type": ["string", "number", "boolean", "null", "array"] },
            ],
        })
    }
}

#[cfg(test)]
mod tests;
