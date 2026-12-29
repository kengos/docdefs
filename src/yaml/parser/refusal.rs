//! What the parser's error says, as a value of this crate: the one place that
//! looks inside `serde_saphyr::Error`, so a new version of the parser changes
//! nothing above it.
//!
//! The two reads tell different refusals apart. The tree read tells a local tag
//! from everything else, and words the limits of the read (`breach.rs`). The
//! typed read runs on a document the tree read has passed, so it keeps what the
//! target type refused, as a [`Fault`] when `serde` reported it.

use super::Read;
use crate::limit::Limit;
use crate::yaml::fault::{Fault, NO_LIST, NO_MAPPING, NON_FINITE};
use crate::yaml::limits::Limits;
use breach::Breach;

/// Why the parser stopped a read.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::yaml) struct Refusal {
    pub(in crate::yaml) kind: RefusalKind,
    /// What `serde` failed on. `None` for the parser's own refusals, and for
    /// every refusal of a tree read.
    pub(in crate::yaml) fault: Option<Fault>,
    /// Where the parser stopped, when it says.
    pub(in crate::yaml) place: Option<Place>,
    /// The reason, in English. It may quote the document as it is written.
    pub(in crate::yaml) message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::yaml) enum RefusalKind {
    /// A tree read: a local tag (`!name`).
    LocalTag,
    /// A tree read: anything else, such as text that is not well-formed.
    Unreadable,
    /// The document is over `limit`, which was `most` in this read.
    OverLimit { limit: Limit, most: usize },
    /// A typed read: a NaN or an infinity.
    NonFinite,
    /// A typed read: a node that is not a list where the type reads one.
    NotAList,
    /// A typed read: a node that is not a mapping where the type reads one.
    NotAMapping,
    /// A typed read: anything else the type does not take.
    Mismatch,
}

/// A 1-based line and column of the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::yaml) struct Place {
    pub(in crate::yaml) line: usize,
    pub(in crate::yaml) column: usize,
}

#[expect(
    clippy::disallowed_types,
    reason = "the door itself: the one place the parser's error is read"
)]
impl Refusal {
    /// What `err`, which stopped the read `which` under `limits`, says.
    pub(super) fn new(err: &serde_saphyr::Error, which: Read, limits: &Limits) -> Self {
        match which {
            Read::Tree => Self::of_tree(err, limits),
            Read::Typed => Self::of_typed(err, limits),
        }
    }

    fn of_tree(err: &serde_saphyr::Error, limits: &Limits) -> Self {
        let place = place_of(err);
        let (kind, message) = match err.original_error() {
            serde_saphyr::Error::UnsupportedTag { .. } => (
                RefusalKind::LocalTag,
                "local YAML tags (`!name`) are not supported".to_owned(),
            ),
            _ => match Breach::of(err, limits) {
                Some(breach) => (
                    breach.kind(),
                    breach
                        .words
                        .map_or_else(|| err.to_string(), |words| with_place(&words, place)),
                ),
                None => (RefusalKind::Unreadable, err.to_string()),
            },
        };
        Refusal {
            kind,
            fault: None,
            place,
            message,
        }
    }

    /// A limit is named here as the parser names it: the tree read, which comes
    /// first, refuses every document over one but a type that nests too deep.
    fn of_typed(err: &serde_saphyr::Error, limits: &Limits) -> Self {
        use serde_saphyr::Error as E;
        let (kind, message) = match err.original_error() {
            E::NonFiniteFloat { value, .. } => (
                RefusalKind::NonFinite,
                format!("the number `{value}` is not finite; {NON_FINITE}"),
            ),
            E::Unexpected { expected, .. } if *expected == "sequence start" => {
                (RefusalKind::NotAList, err.to_string())
            }
            E::Unexpected { expected, .. } if *expected == "mapping start" => {
                (RefusalKind::NotAMapping, err.to_string())
            }
            _ => (
                Breach::of(err, limits).map_or(RefusalKind::Mismatch, |breach| breach.kind()),
                err.to_string(),
            ),
        };
        Refusal {
            kind,
            fault: fault_of(err),
            place: place_of(err),
            message,
        }
    }
}

impl Refusal {
    /// The refusal, when the node it is at is a null: one of a missing list or
    /// mapping then says what to write. Any other stays as it is.
    pub(in crate::yaml) fn at_null(mut self) -> Self {
        let reason = match self.kind {
            RefusalKind::NotAList => NO_LIST,
            RefusalKind::NotAMapping => NO_MAPPING,
            RefusalKind::LocalTag
            | RefusalKind::Unreadable
            | RefusalKind::OverLimit { .. }
            | RefusalKind::NonFinite
            | RefusalKind::Mismatch => return self,
        };
        self.message = with_place(reason, self.place);
        self
    }

    /// The refusal of a typed read at the field `path`: the message starts with
    /// the path, unless it is the root's (`.`). That of a number that is not
    /// finite stays as it is.
    pub(in crate::yaml) fn at_field(mut self, path: &str) -> Self {
        match self.kind {
            RefusalKind::NotAList
            | RefusalKind::NotAMapping
            | RefusalKind::OverLimit { .. }
            | RefusalKind::Mismatch => {
                if path != "." {
                    self.message = format!("{path}: {}", self.message);
                }
            }
            RefusalKind::LocalTag | RefusalKind::Unreadable | RefusalKind::NonFinite => (),
        }
        self
    }
}

/// `reason`, followed by the place the parser stopped at, as its own messages
/// end.
fn with_place(reason: &str, place: Option<Place>) -> String {
    let at = place.map_or_else(String::new, |at| {
        format!(" at line {}, column {}", at.line, at.column)
    });
    format!("{reason}{at}")
}

#[expect(
    clippy::disallowed_types,
    reason = "the door itself: the parser's error is read for its location"
)]
fn place_of(err: &serde_saphyr::Error) -> Option<Place> {
    err.location().map(|at| Place {
        line: usize::try_from(at.line()).unwrap_or(usize::MAX),
        column: usize::try_from(at.column()).unwrap_or(usize::MAX),
    })
}

/// The kind of a failure the parser reported for a typed read, when it is
/// one `serde` reports. `None` for the parser's own errors.
#[expect(
    clippy::disallowed_types,
    reason = "the door itself: the parser's error is read for what serde failed on"
)]
fn fault_of(err: &serde_saphyr::Error) -> Option<Fault> {
    use serde_saphyr::Error as E;
    Some(match err.original_error() {
        E::Message { msg, .. } => Fault::Custom(msg.clone()),
        E::SerdeInvalidType {
            unexpected,
            expected,
            ..
        } => Fault::InvalidType {
            unexpected: unexpected.clone(),
            expected: expected.clone(),
        },
        E::SerdeInvalidValue {
            unexpected,
            expected,
            ..
        } => Fault::InvalidValue {
            unexpected: unexpected.clone(),
            expected: expected.clone(),
        },
        E::SerdeInvalidLength { len, expected, .. } => Fault::InvalidLength {
            len: *len,
            expected: expected.clone(),
        },
        E::SerdeUnknownVariant {
            variant, expected, ..
        } => Fault::UnknownVariant {
            variant: variant.clone(),
            expected: expected.clone(),
        },
        E::SerdeUnknownField {
            field, expected, ..
        } => Fault::UnknownField {
            field: field.clone(),
            expected: expected.clone(),
        },
        E::SerdeMissingField { field, .. } => Fault::MissingField((*field).to_owned()),
        _ => return None,
    })
}

mod breach;
#[cfg(test)]
mod tests;
