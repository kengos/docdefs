//! The field types, and the `(type, format)` → field-type mapping.

use super::{Schema, SchemaType};
use serde::{Deserialize, Serialize};

/// The set of field types the engine understands (unchanged vocabulary —
/// `{key:type}` interpolation overrides keep using these names).
// `cfg_attr(doc, …)`: for the readers of the Rust docs only, as in
// `definitions.rs`.
#[cfg_attr(
    doc,
    doc = "\nA minor version may add a field type, for a `format` that gains a meaning. A \
           caller that meets one it does not know still has its name ([`Self::as_str`]), and \
           can treat the field as its [`Schema::schema_type`] says."
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum FieldType {
    String,
    Number,
    Currency,
    Datetime,
    Date,
    Quantity,
    Percentage,
    Boolean,
    Image,
}

impl FieldType {
    /// Every field type, for [`Self::from_name`] to search.
    const ALL: [Self; 9] = [
        Self::String,
        Self::Number,
        Self::Currency,
        Self::Datetime,
        Self::Date,
        Self::Quantity,
        Self::Percentage,
        Self::Boolean,
        Self::Image,
    ];

    /// The type's name, as spelled in `{key:type}` overrides and reported
    /// by diagnostics that name a field's effective type.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Currency => "currency",
            Self::Datetime => "datetime",
            Self::Date => "date",
            Self::Quantity => "quantity",
            Self::Percentage => "percentage",
            Self::Boolean => "boolean",
            Self::Image => "image",
        }
    }

    /// Parses a type name as used in `{key:type}` interpolation overrides.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|field_type| field_type.as_str() == name)
    }
}

/// The formats that carry a meaning: the name, the types it may sit on, and
/// the field type it makes of them.
const FORMATS: [(&str, &[SchemaType], FieldType); 6] = [
    ("date-time", &[SchemaType::String], FieldType::Datetime),
    ("date", &[SchemaType::String], FieldType::Date),
    ("image", &[SchemaType::String], FieldType::Image),
    ("currency", NUMERIC, FieldType::Currency),
    ("percentage", NUMERIC, FieldType::Percentage),
    ("quantity", NUMERIC, FieldType::Quantity),
];

const NUMERIC: &[SchemaType] = &[SchemaType::Number, SchemaType::Integer];

impl Schema {
    /// The field type this leaf maps to (see [`Schema::mapped`]).
    pub fn field_type(&self) -> FieldType {
        self.mapped().0
    }

    /// Maps `(type, format)` to the field type. The second value
    /// is true when a KNOWN semantic format sits on a base type it does
    /// not apply to ([`check_definitions`](crate::check_definitions) reports it);
    /// unknown formats are generation hints and never warn.
    pub fn mapped(&self) -> (FieldType, bool) {
        let base = match self.schema_type {
            SchemaType::Number | SchemaType::Integer => FieldType::Number,
            SchemaType::Boolean => FieldType::Boolean,
            _ => FieldType::String,
        };
        let Some(format) = self.format.as_deref() else {
            return (base, false);
        };
        let Some((_, sits_on, refined)) = FORMATS.iter().find(|(name, ..)| *name == format) else {
            return (base, false);
        };
        if sits_on.contains(&self.schema_type) {
            (*refined, false)
        } else {
            (base, true)
        }
    }
}

#[cfg(test)]
mod tests;
