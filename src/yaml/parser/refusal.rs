//! What the parser's error says, as a value of this crate: the one place that
//! looks inside `serde_saphyr::Error`, so a new version of the parser changes
//! nothing above it.
//!
//! The two reads tell different refusals apart. The tree read tells a local tag
//! from everything else, and words the limits of the read ([`Limits`]). The
//! typed read runs on a document the tree read has passed, so it keeps what the
//! target type refused, as a [`Fault`] when `serde` reported it.

use super::Read;
use crate::yaml::fault::{Fault, NO_LIST, NO_MAPPING, NON_FINITE};
use crate::yaml::limits::Limits;
use serde_saphyr::budget::BudgetBreach;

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
    /// A tree read: anything else, such as text that is not well-formed or a
    /// document over a limit.
    Unreadable,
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
            Read::Typed => Self::of_typed(err),
        }
    }

    fn of_tree(err: &serde_saphyr::Error, limits: &Limits) -> Self {
        let place = place_of(err);
        let (kind, message) = match err.original_error() {
            serde_saphyr::Error::UnsupportedTag { .. } => (
                RefusalKind::LocalTag,
                "local YAML tags (`!name`) are not supported".to_owned(),
            ),
            _ => {
                let message = match limit_reason(err, limits) {
                    Some(reason) => with_place(&reason, place),
                    None => err.to_string(),
                };
                (RefusalKind::Unreadable, message)
            }
        };
        Refusal {
            kind,
            fault: None,
            place,
            message,
        }
    }

    fn of_typed(err: &serde_saphyr::Error) -> Self {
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
            _ => (RefusalKind::Mismatch, err.to_string()),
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
            RefusalKind::NotAList | RefusalKind::NotAMapping | RefusalKind::Mismatch => {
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

/// Why the parser refused a document over one of the `limits` it is set to;
/// `None` for any other error.
#[expect(
    clippy::disallowed_types,
    reason = "the door itself: the parser's error is read for the limit it names"
)]
fn limit_reason(err: &serde_saphyr::Error, limits: &Limits) -> Option<String> {
    match err.budget_breach() {
        Some(BudgetBreach::RecordedAnchorEvents { .. }) => Some(format!(
            "the anchors (&name) of the document hold more than {} values in all; \
             anchor less content, or remove the anchors that no alias uses",
            limits.anchored_values()
        )),
        Some(BudgetBreach::ScalarBytes { .. }) => Some(format!(
            "the text of the document, aliases expanded, is over {} bytes in all",
            limits.text_bytes()
        )),
        Some(BudgetBreach::RecordedAnchorBytes { .. }) => Some(format!(
            "the text under the anchors (&name) of the document is over {} \
             bytes in all",
            limits.anchored_text_bytes()
        )),
        Some(BudgetBreach::Nodes { .. }) => Some(format!(
            "the document holds more than {} keys, values, lists and mappings in all, \
             aliases expanded",
            limits.nodes()
        )),
        _ => None,
    }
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

#[cfg(test)]
mod tests;
