//! The error of reading a document.
//!
//! [`Error::from_yaml`] makes it from a refusal of the YAML door
//! ([`crate::yaml`]). The steps of a read, which return it, are in
//! [`crate::read`].

use crate::echo::Echo;
use crate::yaml::{MAX_INPUT_BYTES, YamlError, YamlErrorKind};

/// Why a document could not be read.
///
/// Every field that quotes the input back is an [`Echo`], not a `String`:
/// this type's job is to tell an author which key they mistyped, and the key
/// comes from a document nobody vetted. The parser's failures keep the
/// message rather than the error value, because an [`Echo`] cannot smuggle an
/// escape sequence onto a terminal the way a raw parser error's rendering can.
///
/// `what` names the document: `definitions` or `params`. `bytes` and `limit`
/// are the input's size and [`MAX_INPUT_BYTES`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The input is not well-formed YAML or JSON, or it holds more than a limit
    /// of [`crate::yaml`] allows.
    #[error("failed to parse YAML/JSON: {0}")]
    Parse(Echo),
    /// The document was read, but could not be turned into JSON.
    #[error("failed to parse JSON: {0}")]
    Json(Echo),
    /// The document holds a NaN or an infinite number.
    #[error("{0} contains non-finite numbers (NaN/Infinity), which are not allowed")]
    NonFinite(&'static str),
    /// The input was refused unread for its SIZE. Both numbers are numbers by
    /// construction: a refusal must not quote back a document nobody vetted,
    /// and at this point nothing about it has been parsed anyway.
    #[error("{what} is {bytes} bytes, over the {limit}-byte input cap")]
    TooLarge {
        what: &'static str,
        bytes: usize,
        limit: usize,
    },
    /// A structural failure located to a field path. `path`
    /// (`properties.order.items`) plus the 1-based `line`/`column` pinpoint
    /// the offending key. `message` is the English default rendering; the
    /// structured fields are kept separate so a caller can map them without
    /// re-parsing the string.
    #[error("failed to parse {what} at `{path}`: {message}")]
    Located {
        what: &'static str,
        path: Echo,
        /// 1-based line, or 0 when the location is unavailable.
        line: usize,
        /// 1-based column, or 0 when the location is unavailable.
        column: usize,
        message: Echo,
    },
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Error::Json(Echo::from(err.to_string()))
    }
}

impl Error {
    /// The error for a refusal of the YAML door ([`crate::yaml`]), reading a
    /// `what` of `bytes` bytes. A refusal the door locates (a key, a
    /// duplicate, the depth, a number, a tag, or a typed read's field) is
    /// [`Error::Located`] with the door's path and line/column; the root
    /// is spelled `.`. Attacker-controlled text (an unbounded key name, a
    /// deep path) is already bounded by the [`Echo`] fields the door hands
    /// over.
    pub(crate) fn from_yaml(what: &'static str, bytes: usize, err: YamlError) -> Self {
        match err.kind {
            YamlErrorKind::OverLimit if err.line == 0 => Error::TooLarge {
                what,
                bytes,
                limit: MAX_INPUT_BYTES,
            },
            YamlErrorKind::OverLimit if err.path.is_none() => Error::Parse(err.message),
            YamlErrorKind::Syntax => Error::Parse(err.message),
            YamlErrorKind::NonFinite => Error::NonFinite(what),
            _ => Error::Located {
                what,
                path: err.path.unwrap_or(Echo::from(".")),
                line: err.line,
                column: err.column,
                message: err.message,
            },
        }
    }
}

#[cfg(test)]
mod tests;
