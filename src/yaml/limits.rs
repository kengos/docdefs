//! How much a document may hold: the four values a read is given ([`Limits`]),
//! and the ones that follow from them.
//!
//! What is refused over a limit, and in which words, is decided where the
//! document is read (`build.rs`, `parser.rs` and `parser/refusal.rs`).

use super::{MAX_ALIAS_EVENTS, MAX_DEPTH, MAX_INPUT_BYTES};

/// The limits of one read. The default is what every public function reads
/// with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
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
    /// The largest input, in bytes.
    pub(crate) fn input_bytes(&self) -> usize {
        self.input_bytes
    }

    /// How many collections deep a document may nest, counting the outermost.
    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    /// How many keys, values, lists and mappings a document may hold, with its
    /// aliases expanded.
    pub(crate) fn nodes(&self) -> usize {
        self.nodes
    }

    /// How many events the aliases of a document may replay in all.
    pub(crate) fn alias_events(&self) -> usize {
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
