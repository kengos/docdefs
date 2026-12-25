//! Not part of this crate's API: what `shojiku-core` uses to read its
//! templates through the same YAML door, with the same errors. It may change
//! in any minor version, without a note in the changelog; a patch version
//! leaves it alone, so `docdefs = "0.1"` stays safe for that crate.
//!
//! A template holds internally tagged enums, which `serde` buffers and reads
//! again, so a failure inside one loses its path. `shojiku-core` finds the
//! path by reading the same node again from the tree ([`trace`]) and
//! comparing the two failures ([`Failure`]).

use crate::error::Error;
use crate::yaml::fault::Fault;
use crate::yaml::{Document, NullAsEmpty, YamlError};
use serde::de::DeserializeOwned;

pub use crate::error::document;
pub use crate::yaml::strict::{Traced, trace};
pub use crate::yaml::trail::Trail;

/// What a typed read failed on, for comparing two failures without matching
/// their text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure(Fault);

impl Failure {
    /// The failure of a typed read of the source; `None` when `err` is
    /// another refusal.
    pub fn of(err: &YamlError) -> Option<Failure> {
        err.fault.as_deref().cloned().map(Failure)
    }

    /// The failure of a [`trace`].
    pub fn of_trace(traced: &Traced) -> Failure {
        Failure(traced.fault.clone())
    }

    /// The rejected key, when the failure is a key the struct does not have.
    pub fn unknown_field(&self) -> Option<&str> {
        self.0.unknown_field()
    }
}

/// [`Document::typed`], and each place where a null was read as an empty
/// list, mapping or struct, in document order.
pub fn typed_noting_nulls<T: DeserializeOwned>(
    doc: &Document<'_>,
) -> Result<(T, Vec<NullAsEmpty>), YamlError> {
    doc.typed_noting_nulls()
}

/// The [`Error`] for a refusal of the YAML door, reading a `what` of `bytes`
/// bytes.
pub fn error_from_yaml(what: &'static str, bytes: usize, err: YamlError) -> Error {
    Error::from_yaml(what, bytes, err)
}

#[cfg(test)]
mod tests;
