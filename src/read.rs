//! The two steps every read of a document takes.
//!
//! [`document`] reads the source through the YAML door ([`crate::yaml`]),
//! which refuses what every document is refused for (size, depth, a
//! non-string or duplicate key, a non-finite or too-wide number, a local
//! tag). [`typed`] is the door's typed read of that source, so a structural
//! error (unknown key, wrong type, bad enum variant) carries the field PATH
//! and the YAML line/column. A reader whose model nests makes its own depth
//! check on the tree between the two, as `definitions` does for its schema.

use crate::error::Error;
use crate::yaml::{self, Document};
use serde::de::DeserializeOwned;

/// Reads `input` through the YAML door, as the `what` door's error.
pub fn document<'a>(input: &'a str, what: &'static str) -> Result<Document<'a>, Error> {
    yaml::parse(input).map_err(|err| Error::from_yaml(what, input.len(), err))
}

/// Reads `doc` into `T`, returning a located [`Error`] on any structural
/// failure. The caller has already refused a tree whose typed read would
/// recurse too deeply.
pub(crate) fn typed<T: DeserializeOwned>(
    doc: &Document<'_>,
    what: &'static str,
) -> Result<T, Error> {
    // A typed read is never refused for size, so no byte count is read.
    doc.typed().map_err(|err| Error::from_yaml(what, 0, err))
}

#[cfg(test)]
mod tests;
