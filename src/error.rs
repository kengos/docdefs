//! The error of reading a document.
//!
//! [`Error::from_yaml`] makes it from a refusal of the YAML door
//! ([`crate::yaml`]), and the checks of a definitions schema
//! ([`crate::definitions`]) from a rule of their own. The steps of a read,
//! which return it, are in [`crate::read`].

use crate::echo::Echo;
use crate::limit::Limit;
use crate::yaml::fault::Fault;
use crate::yaml::{Over, YamlError, YamlErrorKind};

/// Why a document could not be read: it is not well-formed, it is over a
/// limit, or something at one place of it breaks a rule.
///
/// `what` names the document: `definitions` or `params`. `line` and `column`
/// are 1-based, or 0 when the place is unavailable. `message` is the reason in
/// English; branch on the variant, on `limit` and on `reason`, not on it.
///
/// Every field that quotes the input back is an [`Echo`], not a `String`:
/// this type's job is to tell an author which key they mistyped, and the key
/// comes from a document nobody vetted. The parser's failures keep the
/// message rather than the error value, because an [`Echo`] cannot smuggle an
/// escape sequence onto a terminal the way a raw parser error's rendering can.
///
/// ```
/// use docdefs::{Error, Limit, Reason, parse_definitions, parse_params};
///
/// match parse_params("a: 1\na: 2\n") {
///     Err(Error::Located { path, line, reason, .. }) => {
///         assert_eq!((path.as_str(), line), (".", 2));
///         assert_eq!(reason, Reason::DuplicateKey);
///     }
///     other => panic!("{other:?}"),
/// }
///
/// // A document over a limit is not a broken one.
/// let values = vec!["1"; 257].join(", ");
/// let long = format!("type: object\nproperties:\n  n: {{ type: integer, enum: [{values}] }}\n");
/// match parse_definitions(&long) {
///     Err(Error::OverLimit { limit, most, given, .. }) => {
///         assert_eq!((limit, most, given), (Limit::EnumValues, 256, Some(257)));
///     }
///     other => panic!("{other:?}"),
/// }
/// ```
#[derive(Debug, thiserror::Error)]
#[cfg_attr(test, derive(PartialEq))]
pub enum Error {
    /// The input is not well-formed YAML or JSON.
    #[error("failed to parse YAML/JSON: {message}")]
    Syntax {
        what: &'static str,
        line: usize,
        column: usize,
        message: Echo,
    },
    /// The document is over a limit.
    #[error("{what} is over a limit{}: {message}", at(.path))]
    OverLimit {
        what: &'static str,
        /// Which limit.
        limit: Limit,
        /// Its value when the document was read.
        most: usize,
        /// What the document has, when it was counted to the end.
        given: Option<usize>,
        /// The path of the node that goes over it, where the reader has one: the
        /// depth of the document's tree, and every limit of a schema. `None`
        /// otherwise.
        path: Option<Echo>,
        line: usize,
        column: usize,
        message: Echo,
    },
    /// The document is well-formed, and what is at `path`
    /// (`properties.order.items`, or `.` for the whole of it) breaks a rule.
    #[error("failed to parse {what} at `{path}`: {message}")]
    Located {
        what: &'static str,
        path: Echo,
        line: usize,
        column: usize,
        /// Which rule.
        reason: Reason,
        message: Echo,
    },
}

/// The rule a place of a document breaks.
///
/// New reasons may be added in a minor version, and a document whose reason is
/// [`Reason::Shape`] may get one of them. A caller that meets one it does not
/// know still has its name ([`Reason::as_str`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// A key of a mapping is not a string.
    NonStringKey,
    /// A key appears twice in one mapping.
    DuplicateKey,
    /// A local YAML tag (`!name`).
    Tag,
    /// A NaN, or a number that is infinite.
    NonFinite,
    /// A key that does not exist there. A mistyped key inside a labeled `enum`
    /// entry is [`Reason::Shape`].
    UnknownKey,
    /// A key that must be there is not. A key missing from a labeled `enum`
    /// entry is [`Reason::Shape`].
    MissingKey,
    /// A value of another type than the one that belongs there, as `serde`
    /// reports it when a type is read from a tree
    /// ([`crate::yaml::from_value`]). `parse_definitions` and `parse_params` do
    /// not return it in this version: the YAML parser refuses such a value of a
    /// document in its own words, and that is [`Reason::Shape`] (under the
    /// `type` of a schema, [`Reason::UnknownVariant`]).
    WrongType,
    /// A name that is not one of the names that can be there.
    UnknownVariant,
    /// Anything else that cannot be read there.
    Shape,
    /// The root of definitions is not `type: object`.
    RootNotObject,
    /// `properties` on a schema that is not `type: object`.
    PropertiesOnNonObject,
    /// `required` on a schema that is not `type: object`.
    RequiredOnNonObject,
    /// `items` on a schema that is not `type: array`.
    ItemsOnNonArray,
    /// `required` names a key that `properties` does not declare.
    RequiredNotDeclared,
    /// An `enum` entry with a label whose value is a list or a mapping.
    LabeledEnumNotScalar,
    /// A value that cannot be written as YAML. No read of a document reports
    /// it.
    Write,
}

impl Reason {
    /// The name of the reason in `snake_case` (`duplicate_key`,
    /// `unknown_key`). It does not change between versions.
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::NonStringKey => "non_string_key",
            Reason::DuplicateKey => "duplicate_key",
            Reason::Tag => "tag",
            Reason::NonFinite => "non_finite",
            Reason::UnknownKey => "unknown_key",
            Reason::MissingKey => "missing_key",
            Reason::WrongType => "wrong_type",
            Reason::UnknownVariant => "unknown_variant",
            Reason::Shape => "shape",
            Reason::RootNotObject => "root_not_object",
            Reason::PropertiesOnNonObject => "properties_on_non_object",
            Reason::RequiredOnNonObject => "required_on_non_object",
            Reason::ItemsOnNonArray => "items_on_non_array",
            Reason::RequiredNotDeclared => "required_not_declared",
            Reason::LabeledEnumNotScalar => "labeled_enum_not_scalar",
            Reason::Write => "write",
        }
    }
}

/// How the one-line error says where a document goes over a limit.
fn at(path: &Option<Echo>) -> String {
    path.as_ref()
        .map_or_else(String::new, |path| format!(" at `{path}`"))
}

impl Error {
    /// The error for a refusal of the YAML door ([`crate::yaml`]), reading a
    /// `what`. A refusal that the door gives no path is at the root, which is
    /// spelled `.`. Attacker-controlled text (an unbounded key name, a deep
    /// path) is already bounded by the [`Echo`] fields the door hands over.
    pub(crate) fn from_yaml(what: &'static str, err: YamlError) -> Self {
        let YamlError {
            kind,
            path,
            line,
            column,
            message,
            over,
            fault,
        } = err;
        // The kind decides, as it does in `YamlError::located_message`; `over`
        // is read for `OverLimit` only.
        let reason = match (kind, over) {
            (YamlErrorKind::OverLimit, Some(Over { limit, most, given })) => {
                return Error::OverLimit {
                    what,
                    limit,
                    most,
                    given,
                    path,
                    line,
                    column,
                    message,
                };
            }
            // The door names the limit whenever it reports one, so `None` is
            // from a caller that changed the error: its fields are public.
            (YamlErrorKind::Syntax, _) | (YamlErrorKind::OverLimit, None) => {
                return Error::Syntax {
                    what,
                    line,
                    column,
                    message,
                };
            }
            (YamlErrorKind::NonStringKey, _) => Reason::NonStringKey,
            (YamlErrorKind::DuplicateKey, _) => Reason::DuplicateKey,
            (YamlErrorKind::NonFinite, _) => Reason::NonFinite,
            (YamlErrorKind::Tag, _) => Reason::Tag,
            (YamlErrorKind::Shape, _) => shape_reason(fault.as_deref()),
            (YamlErrorKind::Write, _) => Reason::Write,
        };
        Error::Located {
            what,
            path: path.unwrap_or(Echo::from(".")),
            line,
            column,
            reason,
            message,
        }
    }
}

/// Why a typed read failed, from what `serde` failed on. The parser's own
/// refusals have no fault.
fn shape_reason(fault: Option<&Fault>) -> Reason {
    match fault {
        Some(Fault::UnknownField { .. }) => Reason::UnknownKey,
        Some(Fault::MissingField(_)) => Reason::MissingKey,
        Some(Fault::InvalidType { .. }) => Reason::WrongType,
        Some(Fault::UnknownVariant { .. }) => Reason::UnknownVariant,
        Some(
            Fault::Custom(_)
            | Fault::InvalidValue { .. }
            | Fault::InvalidLength { .. }
            | Fault::DuplicateField(_),
        )
        | None => Reason::Shape,
    }
}

#[cfg(test)]
mod tests;
