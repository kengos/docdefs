//! What the YAML door reports when it refuses a document, or cannot write
//! a value out.

use super::fault::Fault;
use super::parser::{Place, Refusal, RefusalKind};
use crate::echo::Echo;
use crate::limit::Limit;
use thiserror::Error;

/// Why the door refused a document, or could not write a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum YamlErrorKind {
    /// Over one of the limits on a document: [`YamlError::over`] says which.
    OverLimit,
    /// Refused by the parser itself: not well-formed YAML, or a value its
    /// standard tag cannot be read as (`!!int abc`).
    Syntax,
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

/// The limit a document is over.
///
/// ```
/// use docdefs::{Limit, yaml};
///
/// let refused = yaml::parse(&" ".repeat(16_777_217)).unwrap_err();
/// assert_eq!(refused.kind, yaml::YamlErrorKind::OverLimit);
/// let over = refused.over.unwrap();
/// assert_eq!((over.limit, over.most), (Limit::InputBytes, 16_777_216));
/// assert_eq!(over.given, Some(16_777_217));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Over {
    /// Which limit.
    pub limit: Limit,
    /// Its value when the document was read.
    pub most: usize,
    /// What the document has, when the door counts that far: it stops reading
    /// at the limit, so only the size of the input is known.
    pub given: Option<usize>,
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
    /// when the failure is not in the tree (a syntax error, and every limit but
    /// the depth of the tree).
    /// The root is spelled `.`.
    pub path: Option<Echo>,
    /// 1-based line, or 0 when the location is unavailable.
    pub line: usize,
    /// 1-based column, or 0 when the location is unavailable.
    pub column: usize,
    /// The reason, in English.
    pub message: Echo,
    /// The limit the document is over: `Some` when [`Self::kind`] is
    /// [`YamlErrorKind::OverLimit`].
    pub over: Option<Over>,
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
    /// parser's line/column, and a syntax error or a limit the parser counts
    /// its line/column, so those are returned as they are; any other refusal
    /// gains its path and, when known, its line/column — after the message, so
    /// a long path is what a bounded rendering clips, not the reason.
    pub fn located_message(&self) -> String {
        let says_where = match self.kind {
            YamlErrorKind::Syntax => true,
            YamlErrorKind::Shape => self.line > 0,
            // Only the depth of the tree has a path, and its message has no
            // place. (A size has neither a path nor a place to add.)
            YamlErrorKind::OverLimit => self.path.is_none(),
            YamlErrorKind::NonStringKey
            | YamlErrorKind::DuplicateKey
            | YamlErrorKind::NonFinite
            | YamlErrorKind::Tag
            | YamlErrorKind::Write => false,
        };
        if says_where {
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
            over: None,
            fault: None,
        }
    }

    /// The refusal of a document over a limit.
    pub(super) fn over_limit(over: Over, message: impl AsRef<str>) -> Self {
        YamlError {
            over: Some(over),
            ..YamlError::new(YamlErrorKind::OverLimit, message)
        }
    }

    pub(super) fn with_fault(mut self, fault: Option<Fault>) -> Self {
        self.fault = fault.map(Box::new);
        self
    }

    /// The refusal of a read the parser stopped. `path` spells where the read
    /// stopped (`None` when it failed after the value was complete, e.g. on
    /// trailing content). A document the parser cannot read, or refuses over a
    /// limit, is located by line/column alone, so its path is never spelled.
    pub(super) fn from_refusal(refusal: Refusal, path: &dyn Fn() -> Option<String>) -> Self {
        let kind = match refusal.kind {
            RefusalKind::OverLimit { limit, most } => {
                let over = Over {
                    limit,
                    most,
                    given: None,
                };
                return YamlError::over_limit(over, refusal.message).located(refusal.place);
            }
            RefusalKind::Unreadable => {
                return YamlError::new(YamlErrorKind::Syntax, refusal.message)
                    .located(refusal.place);
            }
            RefusalKind::LocalTag => YamlErrorKind::Tag,
            RefusalKind::NonFinite => YamlErrorKind::NonFinite,
            RefusalKind::NotAList | RefusalKind::NotAMapping | RefusalKind::Mismatch => {
                YamlErrorKind::Shape
            }
        };
        let mut error = YamlError::new(kind, refusal.message)
            .with_fault(refusal.fault)
            .located(refusal.place);
        error.path = path().map(Echo::from);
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
