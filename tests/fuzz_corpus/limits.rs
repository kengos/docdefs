//! The limits a fuzz input is read under besides the default ones, and what a
//! read under them may give. The `params` and `definitions` fuzz targets include
//! this file, and so does the replay of their corpus.
//!
//! The limits come from a hash of the input, so the whole input stays the
//! document: a seed reads as it did before there were limits to set.
//!
//! [`assert_same`] at the default limits is no independent check: a function
//! without `_with` calls the one with it. What the defaults give is recorded in
//! `tests/parse_positions/expected.txt`.

use docdefs::yaml::Limits;
use docdefs::{Error, Limit};
use serde_json::Value;
use std::fmt::Debug;

/// How a read under the drawn limits ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Read,
    /// Over one of the drawn limits.
    Over(Limit),
    /// Refused as it is under the default limits.
    Refused,
}

/// Numbers drawn from an input: the same ones for the same input and `round`.
pub struct Draw(u64);

impl Draw {
    pub fn new(input: &str, round: u64) -> Self {
        // FNV-1a.
        let hash = input.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        Draw(hash ^ round.wrapping_mul(0xd6e8_feb8_6659_fd93))
    }

    /// A number below `bound`, which is not 0.
    pub fn below(&mut self, bound: usize) -> usize {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % bound as u64) as usize
    }

    /// A number below `bound` half the time, and `otherwise` the other half: were
    /// every limit small, few documents would be read.
    pub fn small(&mut self, bound: usize, otherwise: usize) -> usize {
        if self.below(2) == 0 {
            self.below(bound)
        } else {
            otherwise
        }
    }
}

/// Limits of a document, each small or the default one, but for the events its
/// aliases replay, which are also up to four times the default. No other is
/// raised, so the size of the input and the nodes bound the memory of a read.
pub fn document(draw: &mut Draw, input: &str) -> Limits {
    let default = Limits::default();
    let limits = default
        .with_input_bytes(draw.small(2 * input.len() + 2, default.input_bytes()))
        .with_nodes(draw.small(64, default.nodes()))
        .with_alias_events(draw.small(16, default.alias_events()))
        .with_depth(draw.small(10, default.depth()))
        .expect("at most the default");
    let events = default.alias_events();
    if limits.alias_events() == events && draw.below(2) == 0 {
        limits.with_alias_events(events + 1 + draw.below(3 * events))
    } else {
        limits
    }
}

/// The number a refusal for `limit` gives when the document is read under
/// `limits`; `None` for a limit of a schema.
pub fn most(limits: &Limits, limit: Limit) -> Option<usize> {
    match limit {
        Limit::InputBytes | Limit::TextBytes | Limit::AnchoredTextBytes => {
            Some(limits.input_bytes())
        }
        Limit::Depth => Some(limits.depth()),
        Limit::Nodes => Some(limits.nodes()),
        Limit::AliasEvents => Some(limits.alias_events()),
        Limit::AnchoredValues => Some(2 * limits.alias_events()),
        _ => None,
    }
}

/// Whether `limits` have the limit that `refusal`, made under the default ones, is
/// over raised: only then may a document read that the default ones refuse, or be
/// refused for something else.
pub fn is_raised(limits: &Limits, refusal: &Error) -> bool {
    let Error::OverLimit {
        limit, most: by, ..
    } = refusal
    else {
        return false;
    };
    most(limits, *limit).is_some_and(|raised| raised > *by)
}

/// Whether a document of `input` that holds `held` is over `limit` as `limits`
/// have it; `None` when that is not counted here.
///
/// The bytes of the text, the events and what is under the anchors are not
/// counted: a value no longer shows how it was written, nor which alias it came
/// from. A refusal for one of those is taken at its word, but for its number.
///
/// An input with no document in it reads as null and counts for one node here.
pub fn is_over(limits: &Limits, limit: Limit, input: &str, held: &Held) -> Option<bool> {
    match limit {
        Limit::InputBytes => Some(input.len() > limits.input_bytes()),
        Limit::Depth => Some(held.depth > limits.depth()),
        Limit::Nodes => Some(held.nodes > limits.nodes()),
        _ => None,
    }
}

/// What a document holds, as the limits count it, its aliases expanded.
#[derive(Debug, Default)]
pub struct Held {
    /// Keys, values, lists and mappings.
    pub nodes: usize,
    /// How many collections deep they nest.
    pub depth: usize,
    /// The bytes of the keys and of the values that are strings.
    pub text: usize,
}

impl Held {
    pub fn of(value: &Value) -> Self {
        let mut held = Held::default();
        held.add(value, 0);
        held
    }

    /// Adds `value`, which is inside `above` collections.
    fn add(&mut self, value: &Value, above: usize) {
        self.nodes += 1;
        match value {
            Value::Array(items) => {
                self.depth = self.depth.max(above + 1);
                for item in items {
                    self.add(item, above + 1);
                }
            }
            Value::Object(entries) => {
                self.depth = self.depth.max(above + 1);
                for (key, value) in entries {
                    self.nodes += 1;
                    self.text += key.len();
                    self.add(value, above + 1);
                }
            }
            Value::String(text) => self.text += text.len(),
            Value::Null | Value::Bool(_) | Value::Number(_) => (),
        }
    }
}

/// Panics unless `read` and `expected` are the same, a refusal in every field.
pub fn assert_same<T: Debug>(read: &Result<T, Error>, expected: &Result<T, Error>, under: &str) {
    assert_eq!(format!("{read:?}"), format!("{expected:?}"), "{under}");
}
