//! The path a walk over a tree (a document's, a schema's, params') is at, kept
//! as segments borrowed from the tree and spelled out only when a walk reports
//! it.
//!
//! Pushing a borrowed segment costs the same for a key of any length, and the
//! string is built once, on the error path, in the spelling the walks always
//! reported (`a.b[3].c`). A [`Finding`](crate::Finding) has a spelling of its
//! own ([`Trail::spell_every_key`]).

/// The most characters of a key a [`Finding`](crate::Finding) spells. A longer
/// key is cut there and followed by `…`, which is not counted.
pub const MAX_FINDING_KEY: usize = 1000;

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
        spell(&self.segments[..depth], usize::MAX, |_, spelled| {
            !spelled.is_empty()
        })
    }

    /// The whole path, with a `.` before every key but the first segment's:
    /// `.a` is the key `a` inside an empty key. This is how a
    /// [`Finding`](crate::Finding) spells its key, cut to [`MAX_FINDING_KEY`].
    pub(crate) fn spell_every_key(&self) -> String {
        spell(&self.segments, MAX_FINDING_KEY, |position, _| position > 0)
    }
}

/// Spells `segments`, up to `limit` characters. `dotted` says whether a key
/// takes a `.` before it, from its position and what is spelled so far.
fn spell(segments: &[Segment<'_>], limit: usize, dotted: impl Fn(usize, &str) -> bool) -> String {
    let mut spelling = Spelling {
        text: String::new(),
        room: limit,
    };
    for (position, segment) in segments.iter().enumerate() {
        let whole = match segment {
            Segment::Key(key) => {
                (!dotted(position, &spelling.text) || spelling.push(".")) && spelling.push(key)
            }
            Segment::Index(i) => spelling.push(&format!("[{i}]")),
        };
        if !whole {
            break;
        }
    }
    spelling.text
}

/// A path as far as it is spelled, and how many characters it has room for.
struct Spelling {
    text: String,
    room: usize,
}

impl Spelling {
    /// Adds `piece` whole, or what fits of it and `…`, and says whether it was
    /// whole. Nothing is read past the first character that does not fit.
    fn push(&mut self, piece: &str) -> bool {
        match piece.char_indices().nth(self.room) {
            Some((end, _)) => {
                self.text.push_str(&piece[..end]);
                self.text.push('…');
                false
            }
            None => {
                self.text.push_str(piece);
                self.room -= piece.chars().count();
                true
            }
        }
    }
}

#[cfg(test)]
mod tests;
