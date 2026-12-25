//! A typed read of a document's source that records each path where the
//! typed read asked for a list, a mapping or a struct and the YAML node is
//! null. serde-saphyr 2.0 reads such a null as an empty value; 2.1 refuses it.
//!
//! [`Walk`] wraps the parser's `Deserializer` and keeps, for each value the
//! parser reads, the [`Value`] node of the door's tree at the same position,
//! so a recorded path is spelled from the tree's keys and indexes (through
//! `Trail`, root `.`) and the parser does not have to report where it is.
//! Every hint is forwarded to the parser's deserializer with the caller's
//! visitor, except the five hints whose visitor reads child values:
//!
//! - `seq`, `map` and `struct` (a struct and a map are both
//!   [`Wants::Mapping`]) record a null node, then pass the parser a visitor
//!   whose access reads each child through `Walk`. serde-saphyr's own
//!   deserializer calls only `visit_seq` for `deserialize_seq` and only
//!   `visit_map` for `deserialize_map` and `deserialize_struct`, a null
//!   included (with an empty access), so those are the visit methods the
//!   wrappers override;
//! - `option`: the parser calls `visit_some` (the value is then read at the
//!   same node) or `visit_none`, which is why `Option<Vec<_>>` set to null is
//!   not recorded;
//! - `newtype_struct`: the parser calls `visit_newtype_struct`, and the inner
//!   type is read at the same node.
//!
//! `Walk` is only ever handed to serde-saphyr's own deserializer: every child
//! read with a tree node is passed to the caller by serde-saphyr's
//! deserializer. serde-saphyr passes a seed a deserializer of another type
//! only for the bytes of a `!!binary` list (a `U8Deserializer`); the tree
//! holds a string there, so a byte has no tree node and is read directly,
//! without `Walk`.
//!
//! Whether the source holds a document at all is asked of the parser
//! (`parser::has_document`): serde-saphyr 2.1 reads a stream with no
//! document (empty, blank or comment-only input, a byte order mark alone, a
//! lone `...`) as an empty collection, so the root `Value::Null` the door's
//! tree holds for it is not recorded, while the root null of an explicit
//! `---`, `~` or `null` is recorded.
//!
//! Hints read through `deserialize_any` (an internally tagged or untagged
//! enum, a flattened field, all buffered by serde) are not walked: serde's
//! buffered-content deserializer already returns an error for a null read as
//! a list. Nulls at or below a tuple, a tuple struct or an externally tagged
//! enum payload are not recorded either; 2.1 refuses those too, and no wire
//! type of this crate uses them.
//!
//! When the tree has no node at a position (a different kind than the read
//! expects, or no entry), nulls below it are not recorded; every error comes
//! from the parser's read alone.

use super::error::YamlError;
use super::parser;
use super::read::keeping_path;
use super::trail::Trail;
use super::value::Value;
use serde::de::DeserializeOwned;
use std::cell::Cell;

mod access;
mod visit;
mod walk;

pub(in crate::yaml) use walk::Walk;

/// The kind of value the typed read asked for at a null node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    /// A list.
    Sequence,
    /// A mapping or a struct.
    Mapping,
}

/// A null node that serde-saphyr 2.0 read as an empty list or mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NullAsEmpty {
    /// The path of the null node, spelled as the door spells a path
    /// (`a.b[3]`; `.` is the root).
    pub path: String,
    /// What it was read as an empty one of.
    pub wants: Wants,
}

/// The walk's state: the path of the node being read, and the null nodes
/// recorded so far.
#[derive(Default)]
pub(in crate::yaml) struct Found<'t> {
    trail: Trail<'t>,
    found: Vec<NullAsEmpty>,
}

impl Found<'_> {
    fn note(&mut self, wants: Wants) {
        let path = match self.trail.spell() {
            path if path.is_empty() => ".".to_string(),
            path => path,
        };
        self.found.push(NullAsEmpty { path, wants });
    }
}

/// Reads `source` into `T` as `Document::typed` does, and records each null
/// node read as an empty list or mapping, walking `tree` (the tree the door
/// built from the same source) beside it.
pub(super) fn typed<T: DeserializeOwned>(
    source: &str,
    tree: &Value,
) -> Result<(T, Vec<NullAsEmpty>), YamlError> {
    let mut state = Found::default();
    let path = Cell::new(None);
    let value = parser::read(source, |de| {
        serde_path_to_error::deserialize(Walk::new(de, tree, &mut state))
            .map_err(keeping_path(&path))
    })
    .map_err(|err| YamlError::of_typed_read(&err, path.take()))?;
    let found = if parser::has_document(source) {
        state.found
    } else {
        Vec::new()
    };
    Ok((value, found))
}
