//! How much a document may hold: the four values a caller sets ([`Limits`]),
//! and the ones that follow from them.
//!
//! What is refused over a limit, and in which words, is decided where the
//! document is read (`build.rs`, `parser.rs` and `parser/refusal.rs`).

use super::{MAX_ALIAS_EVENTS, MAX_DEPTH, MAX_INPUT_BYTES};
use crate::limit::{Limit, LimitError};

/// The limits a document is read under. [`parse_with`](super::parse_with) and
/// the other functions that end in `_with` take them; every other function
/// reads under the default.
///
/// A limit can be lowered to 0, and raised as far as a `usize` goes, except the
/// depth ([`Limits::MOST_DEPTH`]). What a document inside raised limits takes to
/// read, in time and in memory, is the caller's to bound. The other limits on a document follow from
/// these ([`Limit::setting`]): its text, and the text copied for its anchors, may
/// each be as many bytes as the input, and the values under its anchors twice as
/// many as the events its aliases replay.
///
/// ```
/// use docdefs::Limit;
/// use docdefs::yaml::{self, Limits};
///
/// let limits = Limits::default().with_input_bytes(8).with_depth(2)?;
/// assert!(yaml::parse_with("{\"a\": 1}", &limits).is_ok());
/// let refused = yaml::parse_with("{\"a\": 12}", &limits).expect_err("9 bytes");
/// let over = refused.over.expect("a limit");
/// assert_eq!((over.limit, over.most, over.given), (Limit::InputBytes, 8, Some(9)));
///
/// let error = Limits::default().with_depth(121).expect_err("over the most");
/// assert_eq!(Limits::MOST_DEPTH, 120);
/// assert_eq!((error.limit, error.given, error.most), (Limit::Depth, 121, 120));
/// # Ok::<(), docdefs::LimitError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    input_bytes: usize,
    depth: usize,
    nodes: usize,
    alias_events: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            input_bytes: MAX_INPUT_BYTES,
            depth: MAX_DEPTH,
            nodes: 4_000_000,
            alias_events: MAX_ALIAS_EVENTS,
        }
    }
}

impl Limits {
    /// The most [`Self::with_depth`] takes, for a caller that shows or checks a
    /// setting of its own. The default, [`MAX_DEPTH`], is the same number.
    pub const MOST_DEPTH: usize = 120;

    /// Sets [`Self::input_bytes`]. A document is refused for its text too when
    /// that is over this number, and some of it counts for more bytes than are
    /// written: a standard tag (`!!int`) for its expanded name, the escapes
    /// `\L` and `\P` for three bytes, an alias for the text it stands for. So an
    /// input inside the limit may be refused all the same.
    #[must_use]
    pub fn with_input_bytes(self, bytes: usize) -> Self {
        Limits {
            input_bytes: bytes,
            ..self
        }
    }

    /// Sets [`Self::depth`], up to [`Self::MOST_DEPTH`]: reading a document
    /// nested deeper can overflow the stack, which ends the process.
    pub fn with_depth(self, levels: usize) -> Result<Self, LimitError> {
        if levels > Self::MOST_DEPTH {
            return Err(LimitError {
                limit: Limit::Depth,
                given: levels,
                most: Self::MOST_DEPTH,
            });
        }
        Ok(Limits {
            depth: levels,
            ..self
        })
    }

    /// Sets [`Self::nodes`].
    #[must_use]
    pub fn with_nodes(self, nodes: usize) -> Self {
        Limits { nodes, ..self }
    }

    /// Sets [`Self::alias_events`]. It bounds memory as well as time: the reader
    /// keeps every value under an anchor, used or not, up to twice this many of
    /// them, whatever the size of the input and whatever [`Self::nodes`] is. A
    /// caller short of memory lowers [`Self::input_bytes`], [`Self::nodes`] and this.
    #[must_use]
    pub fn with_alias_events(self, events: usize) -> Self {
        Limits {
            alias_events: events,
            ..self
        }
    }

    /// The largest input, in bytes. The default is [`MAX_INPUT_BYTES`].
    pub fn input_bytes(&self) -> usize {
        self.input_bytes
    }

    /// How many collections deep a document may nest, counting the outermost.
    /// The default is [`MAX_DEPTH`].
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// How many keys, values, lists and mappings a document may hold, with its
    /// aliases expanded. The default is 4,000,000.
    pub fn nodes(&self) -> usize {
        self.nodes
    }

    /// How many events the aliases of a document may replay in all. The default
    /// is [`MAX_ALIAS_EVENTS`].
    pub fn alias_events(&self) -> usize {
        self.alias_events
    }
}

/// What follows from the values above.
impl Limits {
    /// How many bytes of text a document may hold: keys and values with its
    /// aliases expanded, and expanded standard tags once where they are
    /// written. As many as the input may have, so that aliases do not make a
    /// reader hold more text than it agreed to read.
    pub(super) fn text_bytes(&self) -> usize {
        self.input_bytes
    }

    /// How many bytes of text the parser may copy to keep the content of
    /// anchors: text it built anew (an escape, a folded line, a block scalar)
    /// and expanded tags, for every anchor they are under.
    pub(super) fn anchored_text_bytes(&self) -> usize {
        self.input_bytes
    }

    /// How many events the parser may copy to keep the content of anchors: a
    /// value, a key, and the start and the end of a list or a mapping are one
    /// each, for every anchor they are under. Twice [`Self::alias_events`]: a
    /// document that uses every anchor it has and is over this is over that
    /// limit too, so only one with unused anchors is refused for this alone.
    pub(super) fn anchored_values(&self) -> usize {
        self.alias_events.saturating_mul(2)
    }

    /// The depth the parser is set to: a few levels more than the door allows,
    /// so the door's refusal, with its path, is the one that fires.
    pub(super) fn parser_depth(&self) -> usize {
        self.depth.saturating_add(8)
    }
}

#[cfg(test)]
mod tests;
