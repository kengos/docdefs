//! Reads a document into a [`Value`], refusing what the door refuses at the
//! node that breaks the rule rather than in a walk afterwards.
//!
//! The parser drives `serde`'s data model and this module is the visitor, so
//! the checks run once, during the one read, and the parser appears only in
//! [`tree`]. A refusal is raised as the parser's own error (that is how a
//! visitor stops a read, and it is where the line/column comes from), and
//! its error and path are kept beside it in [`State`]: the path is
//! gathered as the error unwinds through each enclosing collection, so it
//! costs nothing unless something is refused.

use super::error::{Over, YamlError, YamlErrorKind};
use super::fault::NON_FINITE;
use super::limits::Limits;
use super::parser;
use super::trail::Trail;
use super::value::Value;
use crate::limit::Limit;
use key::Key;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;

/// What stopped the read: the door's own refusal, if it was one, and the
/// path to where the read stopped, innermost first, whoever stopped it.
#[derive(Default)]
struct Stop {
    refusal: Option<YamlError>,
    segments: Vec<Segment>,
}

enum Segment {
    Key(String),
    Index(usize),
}

type State = RefCell<Stop>;

/// Reads `input` into a checked tree, under `limits`.
pub(super) fn tree(input: &str, limits: &Limits) -> Result<Value, YamlError> {
    let (bytes, most) = (input.len(), limits.input_bytes());
    if bytes > most {
        let over = Over {
            limit: Limit::InputBytes,
            most,
            given: Some(bytes),
        };
        let message = format!("the input is {bytes} bytes, over the {most}-byte input cap");
        return Err(YamlError::over_limit(over, message));
    }
    let state = State::default();
    let node = Node {
        state: &state,
        limits,
        depth: 0,
    };
    let read = parser::read(input, parser::Read::Tree, limits, |de| node.deserialize(de));
    read.map_err(|parser_refusal| {
        let stop = state.into_inner();
        match stop.refusal {
            Some(refusal) => refusal
                .at_path(spell(&stop.segments))
                .located(parser_refusal.place),
            // The parser's own refusal of a local tag sits at a node too.
            None => YamlError::from_refusal(parser_refusal, &|| Some(spell(&stop.segments))),
        }
    })
}

/// The path, root first, in the spelling the typed read uses (`a.b[3].c`,
/// and `.` for the root itself).
fn spell(innermost_first: &[Segment]) -> String {
    let mut trail = Trail::default();
    for segment in innermost_first.iter().rev() {
        match segment {
            Segment::Key(key) => trail.push_key(key),
            Segment::Index(i) => trail.push_index(*i),
        }
    }
    let path = trail.spell();
    if path.is_empty() {
        ".".to_owned()
    } else {
        path
    }
}

/// Records a refusal and returns the error that stops the read.
fn refuse<E: de::Error>(state: &State, refusal: YamlError) -> E {
    let error = E::custom(&refusal.message);
    state.borrow_mut().refusal = Some(refusal);
    error
}

/// Adds the step an unwinding error passed through.
fn blame<E>(state: &State, segment: Segment, error: E) -> E {
    state.borrow_mut().segments.push(segment);
    error
}

/// The visitor for one node, `depth` collections below the root.
#[derive(Clone, Copy)]
struct Node<'s> {
    state: &'s State,
    limits: &'s Limits,
    depth: usize,
}

impl<'s> Node<'s> {
    /// The visitor for a child of this node, which is a collection.
    fn enter<E: de::Error>(self) -> Result<Node<'s>, E> {
        let most = self.limits.depth();
        if self.depth >= most {
            let message = format!("the document nests deeper than {most} levels");
            let over = Over {
                limit: Limit::Depth,
                most,
                given: None,
            };
            return Err(refuse(self.state, YamlError::over_limit(over, message)));
        }
        Ok(Node {
            depth: self.depth + 1,
            ..self
        })
    }
}

impl<'de> DeserializeSeed<'de> for Node<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Node<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a YAML value")
    }

    /// `null`, `~`, an empty value, and an empty document.
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: de::Error>(self, b: bool) -> Result<Value, E> {
        Ok(Value::Bool(b))
    }

    fn visit_i64<E: de::Error>(self, n: i64) -> Result<Value, E> {
        Ok(Value::Int(n))
    }

    fn visit_u64<E: de::Error>(self, n: u64) -> Result<Value, E> {
        Ok(i64::try_from(n).map_or(Value::UInt(n), Value::Int))
    }

    // The parser hands over an integer of 65 to 128 bits as itself, and a wider
    // decimal one as a float: both are floats in the tree. (A wider one in
    // another form, `0x…` or `1_0…`, is a string.)
    fn visit_i128<E: de::Error>(self, n: i128) -> Result<Value, E> {
        Ok(Value::Float(n as f64))
    }

    fn visit_u128<E: de::Error>(self, n: u128) -> Result<Value, E> {
        Ok(Value::Float(n as f64))
    }

    fn visit_f64<E: de::Error>(self, f: f64) -> Result<Value, E> {
        if f.is_finite() {
            return Ok(Value::Float(f));
        }
        let message = format!("the number `{f}` is not finite; {NON_FINITE}");
        let refusal = YamlError::new(YamlErrorKind::NonFinite, message);
        Err(refuse(self.state, refusal))
    }

    fn visit_str<E: de::Error>(self, s: &str) -> Result<Value, E> {
        Ok(Value::String(s.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let child = self.enter()?;
        let mut items = Vec::new();
        loop {
            match seq.next_element_seed(child) {
                Ok(Some(item)) => items.push(item),
                Ok(None) => return Ok(Value::Sequence(items)),
                Err(e) => return Err(blame(self.state, Segment::Index(items.len()), e)),
            }
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let child = self.enter()?;
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        let state = self.state;
        while let Some(key) = map.next_key_seed(Key { state, seen: &seen })? {
            seen.insert(key.clone());
            match map.next_value_seed(child) {
                Ok(value) => entries.push((key, value)),
                Err(e) => return Err(blame(self.state, Segment::Key(key), e)),
            }
        }
        Ok(Value::Mapping(entries))
    }
}

mod key;
#[cfg(test)]
mod tests;
