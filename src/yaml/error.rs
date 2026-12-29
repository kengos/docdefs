//! What the YAML door reports when it refuses a document, or cannot write
//! a value out.

use super::fault::Fault;
use super::parser::{Place, Refusal, RefusalKind};
use crate::echo::Echo;
use thiserror::Error;

/// Why the door refused a document, or could not write a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum YamlErrorKind {
    /// Over [`super::MAX_INPUT_BYTES`]; nothing was read.
    TooLarge,
    /// Refused by the parser itself: not well-formed YAML, a value its
    /// standard tag cannot be read as (`!!int abc`), or a document over a
    /// limit on what it holds in all: [`super::MAX_ALIAS_EVENTS`] events
    /// replayed by aliases, 200,000 values under anchors, 16 MiB of text and
    /// 4,000,000 keys, values, lists and mappings with the aliases expanded,
    /// and 16 MiB of text copied for the anchors.
    Syntax,
    /// Nested deeper than [`super::MAX_DEPTH`].
    TooDeep,
    /// A mapping key that is not a string.
    NonStringKey,
    /// The same key twice in one mapping.
    DuplicateKey,
    /// A NaN or infinite number.
    NonFinite,
    /// A local YAML tag (`!name`). The standard tags (`!!str`, `!!int`, …)
    /// are the parser's to resolve and are read as the scalar they name.
    Tag,
    /// Well-formed, but not the shape the typed read expects.
    Shape,
    /// A value [`super::to_string`] could not write: one whose `Serialize`
    /// reports an error, or a shape YAML cannot hold.
    Write,
}

/// A refusal, located as far as the door can locate it.
///
/// Every text field is an [`Echo`]: a key or a path is the document's, which
/// nobody vetted.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
#[non_exhaustive]
pub struct YamlError {
    /// Which kind of refusal.
    pub kind: YamlErrorKind,
    /// Where in the tree: the mapping holding a refused key, the node a
    /// refused value sits at, or the field a typed read failed on. `None`
    /// when the failure is not in the tree (a size refusal, a syntax error).
    /// The root is spelled `.`.
    pub path: Option<Echo>,
    /// 1-based line, or 0 when the location is unavailable.
    pub line: usize,
    /// 1-based column, or 0 when the location is unavailable.
    pub column: usize,
    /// The reason, in English.
    pub message: Echo,
    /// What a typed read failed on, for comparing two failures without
    /// matching their text (see [`crate::internal`]). `None` for every other
    /// error, so two errors alike in every shown field still differ when only
    /// one came from a typed read. Boxed: it is rare, and the error is
    /// returned by value everywhere.
    pub(crate) fault: Option<Box<Fault>>,
}

impl YamlError {
    /// The message with where it happened, for a door whose error is one
    /// string. A typed read's message already names its field and the
    /// parser's line/column, and a syntax error its line/column, so those
    /// are returned as they are; any other refusal gains its path and, when
    /// known, its line/column — after the message, so a long path is what
    /// a bounded rendering clips, not the reason.
    pub fn located_message(&self) -> String {
        if self.kind == YamlErrorKind::Syntax
            || (self.kind == YamlErrorKind::Shape && self.line > 0)
        {
            return self.message.to_string();
        }
        let mut text = self.message.to_string();
        if let Some(path) = &self.path {
            text.push_str(&format!(" at `{path}`"));
        }
        if self.line > 0 {
            text.push_str(&format!(", line {} column {}", self.line, self.column));
        }
        text
    }

    pub(super) fn new(kind: YamlErrorKind, message: impl AsRef<str>) -> Self {
        YamlError {
            kind,
            path: None,
            line: 0,
            column: 0,
            message: Echo::from(message.as_ref()),
            fault: None,
        }
    }

    pub(super) fn with_fault(mut self, fault: Option<Fault>) -> Self {
        self.fault = fault.map(Box::new);
        self
    }

    /// The refusal of a read the parser stopped. `path` spells where the read
    /// stopped (`None` when it failed after the value was complete, e.g. on
    /// trailing content). A document the parser cannot read is located by
    /// line/column alone, so its path is never spelled.
    ///
    /// The message of a structural failure starts with the path below the
    /// root, the way `YamlError`'s one-line display shows a path.
    pub(super) fn from_refusal(refusal: Refusal, path: impl FnOnce() -> Option<String>) -> Self {
        let kind = kind_of(refusal.kind);
        let path = (kind != YamlErrorKind::Syntax).then(path).flatten();
        let message = match path.as_deref() {
            Some(at) if kind == YamlErrorKind::Shape && at != "." => {
                format!("{at}: {}", refusal.message)
            }
            _ => refusal.message,
        };
        let mut error = YamlError::new(kind, message)
            .with_fault(refusal.fault)
            .located(refusal.place);
        error.path = path.map(Echo::from);
        error
    }

    pub(super) fn at_path(mut self, path: String) -> Self {
        self.path = Some(Echo::from(path));
        self
    }

    /// Takes the parser's location, when it has one.
    pub(super) fn located(mut self, place: Option<Place>) -> Self {
        if let Some(at) = place {
            self.line = at.line;
            self.column = at.column;
        }
        self
    }
}

/// What the door calls a read the parser stopped.
fn kind_of(refusal: RefusalKind) -> YamlErrorKind {
    match refusal {
        RefusalKind::Unreadable => YamlErrorKind::Syntax,
        RefusalKind::LocalTag => YamlErrorKind::Tag,
        RefusalKind::NonFinite => YamlErrorKind::NonFinite,
        RefusalKind::NotAList | RefusalKind::NotAMapping | RefusalKind::Mismatch => {
            YamlErrorKind::Shape
        }
    }
}
