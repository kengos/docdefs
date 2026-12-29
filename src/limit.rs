//! The names of the limits a document is read under, whichever part of the
//! crate holds the number: the YAML reader ([`crate::yaml`]) or the checks of a
//! definitions schema ([`crate::definitions`]). With them, the error of setting
//! one past the most it can be ([`LimitError`]).

/// A limit on what a document may hold.
///
/// Four are set with [`crate::yaml::Limits`] and three follow from them, as
/// [`Limit::setting`] says. The five of a definitions schema are set with
/// [`crate::SchemaLimits`].
///
/// New limits may be added in a minor version. A caller that meets one it does
/// not know still has its name ([`Limit::as_str`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Limit {
    /// The size of the input, in bytes. The default is
    /// [`crate::yaml::MAX_INPUT_BYTES`].
    InputBytes,
    /// How many collections deep a document nests. The default is
    /// [`crate::yaml::MAX_DEPTH`], and the most it can be is
    /// [`crate::yaml::Limits::MOST_DEPTH`]. In a typed read each newtype
    /// struct counts as one level too.
    Depth,
    /// How many keys, values, lists and mappings a document holds, with its
    /// aliases expanded. The default is 4,000,000.
    Nodes,
    /// How many events the aliases of a document replay in all. The default is
    /// [`crate::yaml::MAX_ALIAS_EVENTS`].
    AliasEvents,
    /// The bytes of text a document holds, with its aliases expanded.
    TextBytes,
    /// The bytes of text copied for the anchors (`&name`) of a document.
    AnchoredTextBytes,
    /// How many values a document holds under its anchors, used or not.
    AnchoredValues,
    /// How many levels deep a definitions schema nests. The default is
    /// [`crate::MAX_SCHEMA_DEPTH`], and the most it can be is
    /// [`crate::SchemaLimits::MOST_DEPTH`].
    SchemaDepth,
    /// How many schema nodes definitions declare. The default is
    /// [`crate::MAX_SCHEMA_NODES`].
    SchemaNodes,
    /// How many values one `enum` lists. The default is
    /// [`crate::MAX_ENUM_VALUES`].
    EnumValues,
    /// How many formats one `displayFormats` lists. The default is
    /// [`crate::MAX_DISPLAY_FORMATS`].
    DisplayFormats,
    /// The characters of a key path. The default is [`crate::MAX_KEY_PATH`].
    KeyPath,
}

impl Limit {
    /// The name of the limit in `snake_case` (`input_bytes`, `schema_depth`).
    /// It does not change between versions.
    pub fn as_str(self) -> &'static str {
        match self {
            Limit::InputBytes => "input_bytes",
            Limit::Depth => "depth",
            Limit::Nodes => "nodes",
            Limit::AliasEvents => "alias_events",
            Limit::TextBytes => "text_bytes",
            Limit::AnchoredTextBytes => "anchored_text_bytes",
            Limit::AnchoredValues => "anchored_values",
            Limit::SchemaDepth => "schema_depth",
            Limit::SchemaNodes => "schema_nodes",
            Limit::EnumValues => "enum_values",
            Limit::DisplayFormats => "display_formats",
            Limit::KeyPath => "key_path",
        }
    }

    /// The limit whose number decides this one: the one to raise when a document
    /// is over this. The two limits on text follow
    /// [`Limit::InputBytes`], and [`Limit::AnchoredValues`] follows
    /// [`Limit::AliasEvents`]; any other limit is its own.
    pub fn setting(self) -> Limit {
        match self {
            Limit::TextBytes | Limit::AnchoredTextBytes => Limit::InputBytes,
            Limit::AnchoredValues => Limit::AliasEvents,
            Limit::InputBytes
            | Limit::Depth
            | Limit::Nodes
            | Limit::AliasEvents
            | Limit::SchemaDepth
            | Limit::SchemaNodes
            | Limit::EnumValues
            | Limit::DisplayFormats
            | Limit::KeyPath => self,
        }
    }
}

/// A limit was set past the most it can be.
///
/// It is not an [`Error`](crate::Error): no document has been read yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the limit `{}` is {given}, over the most it can be, {most}", .limit.as_str())]
#[non_exhaustive]
pub struct LimitError {
    /// Which limit.
    pub limit: Limit,
    /// The number it was given.
    pub given: usize,
    /// The most it can be.
    pub most: usize,
}

#[cfg(test)]
mod tests;
