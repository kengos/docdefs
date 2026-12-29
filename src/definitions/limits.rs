//! How much a definitions schema may declare: the public constants, and the
//! limits a caller sets ([`SchemaLimits`]), whose default they are.
//!
//! What is refused over a limit, and in which words, is `shape.rs`'s.

use crate::limit::{Limit, LimitError};

/// Deepest object/array nesting a definitions schema may declare, by default
/// ([`SchemaLimits::with_depth`]).
pub const MAX_SCHEMA_DEPTH: usize = 16;
/// Total schema nodes (properties + items) a definitions file may declare, by
/// default ([`SchemaLimits::with_nodes`]).
pub const MAX_SCHEMA_NODES: usize = 4096;
/// Longest `enum` list a single schema node may declare, by default
/// ([`SchemaLimits::with_enum_values`]).
pub const MAX_ENUM_VALUES: usize = 256;
/// Longest `displayFormats` list a single schema node may declare, by default
/// ([`SchemaLimits::with_display_formats`]).
pub const MAX_DISPLAY_FORMATS: usize = 256;
/// Longest key path (`order.lines.name`) of a definitions schema, in
/// characters: the names joined with `.`. The `items` of an array adds nothing.
/// The default, which [`SchemaLimits::with_key_path`] changes.
pub const MAX_KEY_PATH: usize = 1000;

/// The limits a definitions schema is checked against.
/// [`parse_definitions_with`](crate::parse_definitions_with) and
/// [`read_definitions_with`](crate::read_definitions_with) take them; the
/// functions without `_with` check against the default.
///
/// A limit can be lowered to 0, and raised as far as a `usize` goes, except the
/// depth, which is at most [`SchemaLimits::MOST_DEPTH`]: a deeper schema can
/// overflow the stack rather than give an error. The document has limits of its own ([`crate::yaml::Limits`]).
///
/// ```
/// use docdefs::{Error, Limit, SchemaLimits, parse_definitions_with, yaml};
///
/// let codes = "type: object\nproperties:\n  code: { type: string, enum: [a, b, c] }\n";
/// let document = yaml::Limits::default();
/// let schema = SchemaLimits::default().with_enum_values(3);
/// assert!(parse_definitions_with(codes, &document, &schema).is_ok());
/// match parse_definitions_with(codes, &document, &schema.with_enum_values(2)) {
///     Err(Error::OverLimit { limit, most, given, .. }) => {
///         assert_eq!((limit, most, given), (Limit::EnumValues, 2, Some(3)));
///     }
///     other => panic!("{other:?}"),
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaLimits {
    depth: usize,
    nodes: usize,
    enum_values: usize,
    display_formats: usize,
    key_path: usize,
}

impl Default for SchemaLimits {
    fn default() -> Self {
        SchemaLimits {
            depth: MAX_SCHEMA_DEPTH,
            nodes: MAX_SCHEMA_NODES,
            enum_values: MAX_ENUM_VALUES,
            display_formats: MAX_DISPLAY_FORMATS,
            key_path: MAX_KEY_PATH,
        }
    }
}

impl SchemaLimits {
    /// The most [`Self::with_depth`] takes, for a caller that shows or checks a
    /// setting of its own. The default is lower: [`MAX_SCHEMA_DEPTH`].
    // Measured against `DEEP_DOCUMENT_STACK` in a debug build: 64 levels of
    // `items` are read and checked with 2.5 MiB, and 64 of `properties` and
    // `items` that fill a document of 120 levels with 3.5 MiB (`tests/deep.rs`).
    pub const MOST_DEPTH: usize = 64;

    /// Sets [`Self::depth`], up to [`Self::MOST_DEPTH`]: reading a schema
    /// nested deeper can overflow the stack, which ends the process. One of that
    /// many levels reads on
    /// [`DEEP_DOCUMENT_STACK`](crate::yaml::DEEP_DOCUMENT_STACK).
    ///
    /// The depth of the document counts too
    /// ([`MAX_DEPTH`](crate::yaml::MAX_DEPTH)): a level of `properties` takes two
    /// of its levels, so it holds at most 59 of them, and a level of `items` one.
    pub fn with_depth(self, levels: usize) -> Result<Self, LimitError> {
        if levels > Self::MOST_DEPTH {
            return Err(LimitError {
                limit: Limit::SchemaDepth,
                given: levels,
                most: Self::MOST_DEPTH,
            });
        }
        Ok(SchemaLimits {
            depth: levels,
            ..self
        })
    }

    /// Sets [`Self::nodes`].
    #[must_use]
    pub fn with_nodes(self, nodes: usize) -> Self {
        SchemaLimits { nodes, ..self }
    }

    /// Sets [`Self::enum_values`].
    #[must_use]
    pub fn with_enum_values(self, values: usize) -> Self {
        SchemaLimits {
            enum_values: values,
            ..self
        }
    }

    /// Sets [`Self::display_formats`].
    #[must_use]
    pub fn with_display_formats(self, formats: usize) -> Self {
        SchemaLimits {
            display_formats: formats,
            ..self
        }
    }

    /// Sets [`Self::key_path`]. The key of a finding is cut at
    /// [`MAX_FINDING_KEY`](crate::MAX_FINDING_KEY) characters whatever this is.
    ///
    /// One key written as `key: value` is at most 1,024 characters whatever the
    /// limits, its quotes included: the YAML reader refuses a longer one as not
    /// well-formed ([`Error::Syntax`](crate::Error::Syntax)). A longer key path is
    /// made of several keys.
    #[must_use]
    pub fn with_key_path(self, characters: usize) -> Self {
        SchemaLimits {
            key_path: characters,
            ..self
        }
    }

    /// The deepest object/array nesting. The default is [`MAX_SCHEMA_DEPTH`].
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// How many schema nodes (properties + items) in all. The default is
    /// [`MAX_SCHEMA_NODES`].
    pub fn nodes(&self) -> usize {
        self.nodes
    }

    /// The longest `enum` list of one node. The default is
    /// [`MAX_ENUM_VALUES`].
    pub fn enum_values(&self) -> usize {
        self.enum_values
    }

    /// The longest `displayFormats` list of one node. The default is
    /// [`MAX_DISPLAY_FORMATS`].
    pub fn display_formats(&self) -> usize {
        self.display_formats
    }

    /// The longest key path, in characters, as [`MAX_KEY_PATH`] counts them,
    /// which is the default.
    pub fn key_path(&self) -> usize {
        self.key_path
    }
}

#[cfg(test)]
mod tests;
