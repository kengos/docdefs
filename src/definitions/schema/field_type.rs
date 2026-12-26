//! The field types, and the `(type, format)` → field-type mapping.

use super::{Schema, SchemaType};
use serde::{Deserialize, Serialize};

/// The set of field types the engine understands (unchanged vocabulary —
/// `{key:type}` interpolation overrides keep using these names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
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
        match name {
            "string" => Some(Self::String),
            "number" => Some(Self::Number),
            "currency" => Some(Self::Currency),
            "datetime" => Some(Self::Datetime),
            "date" => Some(Self::Date),
            "quantity" => Some(Self::Quantity),
            "percentage" => Some(Self::Percentage),
            "boolean" => Some(Self::Boolean),
            "image" => Some(Self::Image),
            _ => None,
        }
    }
}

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
        let semantic = match (self.schema_type, format) {
            (SchemaType::String, "date-time") => Some(FieldType::Datetime),
            (SchemaType::String, "date") => Some(FieldType::Date),
            (SchemaType::String, "image") => Some(FieldType::Image),
            (SchemaType::Number | SchemaType::Integer, "currency") => Some(FieldType::Currency),
            (SchemaType::Number | SchemaType::Integer, "percentage") => Some(FieldType::Percentage),
            (SchemaType::Number | SchemaType::Integer, "quantity") => Some(FieldType::Quantity),
            _ => None,
        };
        if let Some(refined) = semantic {
            return (refined, false);
        }
        let known = matches!(
            format,
            "date-time" | "date" | "image" | "currency" | "percentage" | "quantity"
        );
        (base, known)
    }
}
