//! The path a walk over a tree (a document's, a schema's, params') is at, kept
//! as segments borrowed from the tree and spelled out only when a walk reports
//! it.
//!
//! A walk that formatted the path at every node copied the whole prefix into
//! each child's string, so a long key above a long sequence cost their
//! product: an 8 MiB explicit key over a few million elements fits the input
//! cap and copied terabytes. Pushing a borrowed segment costs the same for
//! any key, and the string is built once, on the error path, in the spelling
//! the walks always reported (`a.b[3].c`). The two spellings differ only in a
//! path whose first key is empty ([`Trail::spell_every_key`]).

/// One step from a node to its child: a mapping key, or a sequence index.
#[derive(Clone, Copy)]
enum Segment<'a> {
    Key(&'a str),
    Index(usize),
}

/// The segments from the document root to the node a walk is visiting.
#[derive(Default)]
pub struct Trail<'a> {
    segments: Vec<Segment<'a>>,
}

impl<'a> Trail<'a> {
    pub fn push_key(&mut self, key: &'a str) {
        self.segments.push(Segment::Key(key));
    }

    pub fn push_index(&mut self, index: usize) {
        self.segments.push(Segment::Index(index));
    }

    pub fn pop(&mut self) {
        self.segments.pop();
    }

    /// How many segments deep the walk is — a mark [`Self::spell_to`] takes.
    pub fn depth(&self) -> usize {
        self.segments.len()
    }

    /// The whole path, spelled.
    pub fn spell(&self) -> String {
        self.spell_to(self.depth())
    }

    /// The path of the ancestor `depth` segments deep. A key joins with `.`
    /// unless nothing is spelled yet, so a root key and an empty key read as
    /// they always have.
    pub fn spell_to(&self, depth: usize) -> String {
        spell(&self.segments[..depth], |_, spelled| !spelled.is_empty())
    }

    /// The whole path, with a `.` before every key but the first segment's:
    /// `.a` is the key `a` inside an empty key. This is how a
    /// [`Finding`](crate::Finding) spells its key.
    pub(crate) fn spell_every_key(&self) -> String {
        spell(&self.segments, |position, _| position > 0)
    }
}

/// Spells `segments`. `dotted` says whether a key takes a `.` before it, from
/// its position and what is spelled so far.
fn spell(segments: &[Segment<'_>], dotted: impl Fn(usize, &str) -> bool) -> String {
    let mut out = String::new();
    for (position, segment) in segments.iter().enumerate() {
        match segment {
            Segment::Key(key) => {
                if dotted(position, &out) {
                    out.push('.');
                }
                out.push_str(key);
            }
            Segment::Index(i) => out.push_str(&format!("[{i}]")),
        }
    }
    out
}

#[cfg(test)]
mod tests;
