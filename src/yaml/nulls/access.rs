//! The accesses [`Walk`](super::Walk) wraps the parser's with. Each access
//! passes the tree node of the child the parser reads next to that child's
//! deserializer. The n-th key the parser returns is paired with the n-th entry
//! of the tree mapping, never looked up by name, so a mapping of many keys is
//! read in linear time.

use super::Found;
use super::walk::Walk;
use crate::yaml::value::Value;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess};

/// A seed that reads its value through [`Walk`] at `node`. With no node (the
/// tree has nothing at this position) it reads with the caller's deserializer
/// directly: nothing below could be recorded, and a deserializer that is not
/// the parser's own (the `U8Deserializer` of a `!!binary` byte) is not
/// wrapped.
pub(super) struct Seed<'s, 't, T> {
    inner: T,
    node: Option<&'t Value>,
    state: &'s mut Found<'t>,
}

impl<'de, T: DeserializeSeed<'de>> DeserializeSeed<'de> for Seed<'_, '_, T> {
    type Value = T::Value;

    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<T::Value, D::Error> {
        match self.node {
            Some(node) => self.inner.deserialize(Walk::at(de, node, self.state)),
            None => self.inner.deserialize(de),
        }
    }
}

/// The elements of `node`, none when it is not a sequence.
fn items_of(node: &Value) -> &[Value] {
    match node {
        Value::Sequence(items) => items,
        _ => &[],
    }
}

/// The entries of `node`, none when it is not a mapping.
fn entries_of(node: &Value) -> &[(String, Value)] {
    match node {
        Value::Mapping(entries) => entries,
        _ => &[],
    }
}

/// Wraps the parser's `SeqAccess`; each element is read with the tree element
/// at the same index.
pub(super) struct SeqWalk<'s, 't, A> {
    inner: A,
    items: &'t [Value],
    index: usize,
    state: &'s mut Found<'t>,
}

impl<'s, 't, A> SeqWalk<'s, 't, A> {
    /// When `node` is not a sequence, every element is read with no tree
    /// node, so nothing below it is recorded.
    pub(super) fn new(inner: A, node: &'t Value, state: &'s mut Found<'t>) -> Self {
        SeqWalk {
            inner,
            items: items_of(node),
            index: 0,
            state,
        }
    }
}

impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for SeqWalk<'_, '_, A> {
    type Error = A::Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, A::Error> {
        let node = self.items.get(self.index);
        self.state.trail.push_index(self.index);
        let element = self.inner.next_element_seed(Seed {
            inner: seed,
            node,
            state: &mut *self.state,
        });
        self.state.trail.pop();
        self.index += 1;
        element
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

/// Wraps the parser's `MapAccess`; each value is read with the tree value of
/// the entry at the same position as its key. A key is deserialized by the
/// parser's deserializer directly, not through `Walk`.
pub(super) struct MapWalk<'s, 't, A> {
    inner: A,
    entries: &'t [(String, Value)],
    keys_read: usize,
    state: &'s mut Found<'t>,
}

impl<'s, 't, A> MapWalk<'s, 't, A> {
    /// When `node` is not a mapping, every value is read with no tree node,
    /// so nothing below it is recorded.
    pub(super) fn new(inner: A, node: &'t Value, state: &'s mut Found<'t>) -> Self {
        MapWalk {
            inner,
            entries: entries_of(node),
            keys_read: 0,
            state,
        }
    }
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for MapWalk<'_, '_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, A::Error> {
        // Every call counts, the `None` that ends the map too: no value is
        // read after it, so the count after it is never used.
        self.keys_read += 1;
        self.inner.next_key_seed(seed)
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, A::Error> {
        // When the tree has no entry at this index, the value is read with no
        // tree node: nothing below it is recorded, so the empty key segment
        // pushed here never appears in a recorded path.
        let entry = self
            .keys_read
            .checked_sub(1)
            .and_then(|last| self.entries.get(last));
        self.state
            .trail
            .push_key(entry.map_or("", |(key, _)| key.as_str()));
        let value = self.inner.next_value_seed(Seed {
            inner: seed,
            node: entry.map(|(_, value)| value),
            state: &mut *self.state,
        });
        self.state.trail.pop();
        value
    }

    fn size_hint(&self) -> Option<usize> {
        self.inner.size_hint()
    }
}

#[cfg(test)]
mod tests;
