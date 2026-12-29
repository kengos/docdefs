//! The one door YAML (and JSON, a subset of it) is read through, and the one
//! it is written out through ([`to_string`]).
//!
//! Every refusal that does not depend on WHICH document a door reads is made
//! HERE, while the document is being read into a [`Value`], so that no
//! caller can forget one. (A bound that belongs to one document, such as
//! a definitions schema's depth, stays with that document's reader.) How much a
//! document may hold is set with [`Limits`], for [`parse_with`] and
//! [`from_str_with`]; the numbers below are the defaults, which every other
//! read is under. What the door refuses:
//!
//! - an input over [`MAX_INPUT_BYTES`], refused unread;
//! - a document nested deeper than [`MAX_DEPTH`] collections — counted here,
//!   so the bound does not depend on the parser having one of its own;
//! - a mapping key that is not a string. Every authored registry is keyed by
//!   name and the wire mirrors JSON, while `serde`'s buffering of a tagged
//!   enum can MISREAD an integer key as a field number;
//! - a duplicate key in one mapping;
//! - a non-finite number (`.nan`, `.inf`, and a number too large for an
//!   `f64`), which poisons every computation and which `serde_json` would
//!   silently turn into `null`. An integer wider than 64 bits is a float in
//!   the tree, rounded. A typed read from the source rounds it for a float
//!   field, but for a [`serde_json::Value`] or inside an untagged enum refuses
//!   one of 65 to 128 bits. Quote one to keep its digits;
//! - a local YAML tag (`!name`), which no document read here uses.
//!   The standard tags (`!!str`) are the parser's to resolve; a value its
//!   standard tag cannot be read as (`!!int abc`) is the parser's refusal,
//!   reported as [`YamlErrorKind::Syntax`];
//! - a document whose aliases replay more than [`MAX_ALIAS_EVENTS`] events
//!   in all, counted by the parser;
//! - a document that holds too much in all, counted by the parser:
//!   - more than 4,000,000 keys, values, lists and mappings, with its aliases
//!     expanded;
//!   - more than 200,000 values under its anchors, used or not (a key, and the
//!     start and the end of a list or a mapping, are one each);
//!   - more than 16 MiB of text: keys and values with its aliases expanded,
//!     and expanded standard tags, once where they are written;
//!   - more than 16 MiB of text copied for its anchors: expanded standard
//!     tags, and what the parser built anew (an escape, a folded line, a
//!     block scalar).
//!
//!   What is under two anchors counts twice for them.
//!
//! The two limits on text are the size of the input, and the one on the values
//! under anchors is twice the number of replayed events: they follow what a
//! caller sets for those.
//!
//! A document over any of these limits is a [`YamlErrorKind::OverLimit`], and
//! [`YamlError::over`] names the limit.
//!
//! [`Value`] is this crate's own tree rather than the parser's, and it is
//! built through `serde`'s data model, so the walks over a document are
//! written against a type that outlives the parser and the parser shows up
//! in one call. A typed read goes through [`Document::typed`], which reads
//! the SOURCE again (the parser's own scalar rules, and its line/column) and
//! reports the field path of a structural failure; [`from_value`] reads a
//! subtree, with the path but without a location.
//!
//! The scalar rules are the parser's (see `parser.rs` for its settings):
//! only `true` and `false` (also `True`, `TRUE`, …) are booleans, a plain
//! number is a number however
//! it is written (`0123` and `1_000` included), and `<<` is an ordinary key.
//! A `null` (`~`, `null`, or a key with no value) is no list and no mapping:
//! an empty one is written `[]` or `{}`. An input that holds no document at
//! all still reads as an empty mapping or list from the source; its tree is
//! [`Value::Null`], which [`from_value`] refuses there.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// How many collections deep a document may nest, counting the outermost: the
/// default, which is also the most it can be ([`Limits::MOST_DEPTH`]).
///
/// Counted by the door itself, and the parser is set to refuse only a few
/// levels deeper, so this bound, with its path, is the one that decides.
pub const MAX_DEPTH: usize = 120;

/// The largest input the door reads, in bytes: the default, which
/// [`Limits::with_input_bytes`] changes.
///
/// 16 MiB: few documents are anywhere near it, while a hostile one cannot
/// make its reader hold and walk an arbitrarily large tree. The limit a refused
/// document was read under is in the refusal ([`Over::most`]).
pub const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;

/// How many events the aliases of one document may replay in all: the default,
/// which [`Limits::with_alias_events`] changes.
///
/// A fixed number rather than one that grows with the document, so a small
/// document cannot expand into a tree far larger than itself (the
/// "billion laughs"). One style of a few keys shared 500 times reads well
/// inside it.
pub const MAX_ALIAS_EVENTS: usize = 100_000;

pub use error::{Over, YamlError, YamlErrorKind};
pub use fault::TreeError;
pub use limits::Limits;
pub use value::Value;

/// A document that passed every check of this door: its tree, and the source
/// it was read from, which a typed read reads again under the same limits.
#[derive(Debug)]
pub struct Document<'a> {
    source: &'a str,
    tree: Value,
    limits: Limits,
}

impl<'a> Document<'a> {
    /// The document's tree.
    pub fn tree(&self) -> &Value {
        &self.tree
    }

    /// The document's tree, without the source.
    pub fn into_tree(self) -> Value {
        self.tree
    }

    /// Reads the document into `T`. A structural failure (an unknown key, a
    /// wrong type, a bad variant) carries the field path and the parser's
    /// line/column.
    ///
    /// A quoted number (`"10"`) is a string and is refused where `T` wants a
    /// number. Each newtype struct counts as one more level of nesting, so a
    /// recursive one is refused before the document reaches the depth it may nest
    /// to.
    pub fn typed<T: DeserializeOwned>(&self) -> Result<T, YamlError> {
        read::typed(self.source, &self.tree, &self.limits)
    }
}

/// Reads `input` through every check this door makes, under the default
/// [`Limits`].
pub fn parse(input: &str) -> Result<Document<'_>, YamlError> {
    parse_with(input, &Limits::default())
}

/// [`parse`] under `limits`. [`Document::typed`] then reads under the same
/// ones.
pub fn parse_with<'a>(input: &'a str, limits: &Limits) -> Result<Document<'a>, YamlError> {
    let tree = build::tree(input, limits)?;
    Ok(Document {
        source: input,
        tree,
        limits: *limits,
    })
}

/// The stack a document at [`Limits::MOST_DEPTH`] needs: what the door, and a typed
/// read after it, take there in a debug build, with some room. Read a
/// document of unknown depth on a thread with at least this much stack in a
/// debug build.
///
/// Measured: the reads of this crate's tests at [`MAX_DEPTH`] pass with 3.5 MiB
/// in a debug build, those of a definitions schema of 64 levels included, the
/// most [`SchemaLimits::with_depth`](crate::SchemaLimits::with_depth) takes. A
/// release build needs less.
pub const DEEP_DOCUMENT_STACK: usize = 4 << 20;

/// Runs `read` on a thread of [`DEEP_DOCUMENT_STACK`]. An overflow aborts
/// the whole test binary, so a regression is loud rather than a failed
/// assertion.
#[cfg(test)]
pub(crate) fn on_a_deep_document_stack<T: Send + 'static>(
    read: impl FnOnce() -> T + Send + 'static,
) -> T {
    std::thread::Builder::new()
        .stack_size(DEEP_DOCUMENT_STACK)
        .spawn(read)
        .expect("spawn")
        .join()
        .expect("no panic")
}

/// [`parse`], then [`Document::typed`].
pub fn from_str<T: DeserializeOwned>(input: &str) -> Result<T, YamlError> {
    parse(input)?.typed()
}

/// [`parse_with`], then [`Document::typed`].
pub fn from_str_with<T: DeserializeOwned>(input: &str, limits: &Limits) -> Result<T, YamlError> {
    parse_with(input, limits)?.typed()
}

/// Writes `value` as a YAML document. The other half of the door: a document
/// is written by the parser crate it is read back with, so
/// replacing the parser replaces both in one place. A value is written as its
/// type serializes it, including what the read refuses on the way back in: a
/// non-finite float (written as `.nan` or `.inf`).
pub fn to_string<T: Serialize + ?Sized>(value: &T) -> Result<String, YamlError> {
    write::to_string(value)
}

/// Reads a tree (or a subtree) into `T`. A failure carries the field path
/// below `value`; there is no line/column, since a tree has no source.
///
/// A scalar is the type the tree holds: a string field refuses `2024`, which
/// [`from_str`] reads as text. In the other direction, this reads some of what
/// [`from_str`] refuses in a document, for example:
///
/// - a list as a struct or a struct variant, its values taken in the order of
///   the fields;
/// - `{}` as a unit or a unit struct, and `[]` as a unit struct;
/// - `{A: {}}` as the unit variant `A`;
/// - an integer as the tag of an internally tagged enum, naming a variant by
///   its index;
/// - an integer of 65 to 128 bits as a [`serde_json::Value`], rounded, since
///   the tree holds it as a float.
pub fn from_value<T: DeserializeOwned>(value: &Value) -> Result<T, YamlError> {
    read::from_value(value)
}

mod build;
mod error;
pub(crate) mod fault;
mod limits;
mod parser;
pub(crate) mod read;
#[cfg(test)]
mod tests;
pub(crate) mod trail;
mod value;
mod write;
