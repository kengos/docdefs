//! How much a definitions schema may declare: the public constants, and the
//! limits a check of one is given ([`SchemaLimits`]), whose default they are.
//!
//! What is refused over a limit, and in which words, is `shape.rs`'s.

/// Deepest object/array nesting a definitions schema may declare.
pub const MAX_SCHEMA_DEPTH: usize = 16;
/// Total schema nodes (properties + items) a definitions file may declare.
pub const MAX_SCHEMA_NODES: usize = 4096;
/// Longest `enum` list a single schema node may declare.
pub const MAX_ENUM_VALUES: usize = 256;
/// Longest `displayFormats` list a single schema node may declare.
pub const MAX_DISPLAY_FORMATS: usize = 256;
/// Longest key path (`order.lines.name`) of a definitions schema, in
/// characters: the names joined with `.`. The `items` of an array adds nothing.
pub const MAX_KEY_PATH: usize = 1000;

/// The limits one definitions schema is checked against. The default is what
/// every public function checks with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SchemaLimits {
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
    /// The deepest object/array nesting.
    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    /// How many schema nodes (properties + items) in all.
    pub(crate) fn nodes(&self) -> usize {
        self.nodes
    }

    /// The longest `enum` list of one node.
    pub(crate) fn enum_values(&self) -> usize {
        self.enum_values
    }

    /// The longest `displayFormats` list of one node.
    pub(crate) fn display_formats(&self) -> usize {
        self.display_formats
    }

    /// The longest key path, in characters, as [`MAX_KEY_PATH`] counts them.
    pub(crate) fn key_path(&self) -> usize {
        self.key_path
    }
}

#[cfg(test)]
mod tests;
