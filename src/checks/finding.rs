//! What the checks of definitions and params find, as data.
//!
//! The text of the document in a finding is not sanitized here: that belongs to
//! the surface that shows it. No finding holds a params string value: a value is
//! named by its type, its length or its number.

use crate::definitions::{FieldType, SchemaType};

/// One problem, with the dotted key it is at (`order.lines[2].name` in
/// params; `order.lines.name` in definitions, where a row's fields have no
/// index).
///
/// In the two range findings, `bound` says which declared limit was broken and
/// `limit` is its value.
///
/// `key` is built from the keys of the document, unsanitized: it may hold any
/// control characters. Sanitize it before it reaches a screen or a log, for
/// example with [`Echo`](crate::Echo). A key of more than
/// [`MAX_FINDING_KEY`](crate::MAX_FINDING_KEY) characters is cut there and ends
/// with `…`. `format` is always one of the known formats.
///
/// New findings may be added in a minor version. A caller that meets one it does
/// not know still has its name and its place:
///
/// ```
/// use docdefs::Finding;
///
/// fn describe(finding: &Finding) -> String {
///     match finding {
///         Finding::MissingRequired { key } => format!("`{key}` is missing"),
///         other => format!("{} at `{}`", other.code(), other.key()),
///     }
/// }
///
/// let missing = Finding::MissingRequired { key: "code".into() };
/// assert_eq!(describe(&missing), "`code` is missing");
/// let unknown = Finding::UnknownKey { key: "cod".into() };
/// assert_eq!(describe(&unknown), "unknown_key at `cod`");
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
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
    /// Params whose outermost value is not an object, so nothing in them is
    /// checked. It has no key. `actual` is the value's JSON type name.
    RootNotObject { actual: &'static str },
}

impl Finding {
    /// The name of the problem in `snake_case` (`missing_required`,
    /// `root_not_object`). It does not change between versions.
    pub fn code(&self) -> &'static str {
        match self {
            Finding::FormatIgnored { .. } => "format_ignored",
            Finding::EnumLabelsIgnored { .. } => "enum_labels_ignored",
            Finding::MissingRequired { .. } => "missing_required",
            Finding::UnknownKey { .. } => "unknown_key",
            Finding::TypeMismatch { .. } => "type_mismatch",
            Finding::LengthOutOfRange { .. } => "length_out_of_range",
            Finding::OutOfRange { .. } => "out_of_range",
            Finding::EnumMismatch { .. } => "enum_mismatch",
            Finding::RootNotObject { .. } => "root_not_object",
        }
    }

    /// The dotted key the problem is at, unsanitized. It is empty for a finding
    /// about the whole document, such as [`Finding::RootNotObject`], and also for
    /// a finding at a top-level key whose name is empty: [`Self::code`] tells
    /// which.
    pub fn key(&self) -> &str {
        match self {
            Finding::FormatIgnored { key, .. }
            | Finding::EnumLabelsIgnored { key, .. }
            | Finding::MissingRequired { key }
            | Finding::UnknownKey { key }
            | Finding::TypeMismatch { key, .. }
            | Finding::LengthOutOfRange { key, .. }
            | Finding::OutOfRange { key, .. }
            | Finding::EnumMismatch { key } => key,
            Finding::RootNotObject { .. } => "",
        }
    }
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
