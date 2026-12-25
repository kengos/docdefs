//! What the checks of definitions and params find, as data.
//!
//! The `key` of a finding (and the `format` of [`Finding::FormatIgnored`]) is
//! text of the document exactly as it was written: unbounded, and possibly
//! holding control characters. Whoever shows it to a person has to bound and
//! sanitize it first, for example with [`Echo`](crate::Echo). It is not
//! sanitized here because the bound belongs to the surface that shows it. No
//! finding holds a params string value: a value is named by its type, its
//! length or its number.

use crate::definitions::{FieldType, SchemaType};

/// One problem, with the dotted key it is at (`order.lines[2].name` in
/// params; `order.lines.name` in definitions, where a row's fields have no
/// index).
///
/// In the two range findings, `bound` says which declared limit was broken and
/// `limit` is its value.
#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    /// A known semantic `format` on a base type it does not apply to.
    FormatIgnored {
        key: String,
        format: String,
        schema_type: SchemaType,
    },
    /// `enum` labels on a field whose type is not plain text.
    EnumLabelsIgnored { key: String, field_type: FieldType },
    /// A required key that is absent from the params, or `null`.
    MissingRequired { key: String },
    /// A params key the definitions do not declare.
    UnknownKey { key: String },
    /// A params value of another type than the declared one. `actual` is the
    /// value's JSON type name.
    TypeMismatch {
        key: String,
        expected: SchemaType,
        actual: &'static str,
    },
    /// A string or an array outside its declared length.
    LengthOutOfRange {
        key: String,
        counted: Counted,
        count: u64,
        bound: Bound,
        limit: u64,
    },
    /// A number outside its declared range.
    OutOfRange {
        key: String,
        value: f64,
        bound: Bound,
        limit: f64,
    },
    /// A scalar that is not one of the declared `enum` values.
    EnumMismatch { key: String },
}

/// What a length counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    /// The characters of a string (`minLength`, `maxLength`).
    Characters,
    /// The elements of an array (`minItems`, `maxItems`).
    Items,
}

/// Which declared bound a value breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// The value is below the declared minimum.
    Minimum,
    /// The value is above the declared maximum.
    Maximum,
}
