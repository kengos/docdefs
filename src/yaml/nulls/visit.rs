//! The visitors [`Walk`](super::Walk) passes the parser for the hints whose
//! visitor reads child values. Each forwards `expecting` to the caller's
//! visitor, so a visit method it does not override fails with the message the
//! caller's visitor would give, and passes the parser's access (or
//! deserializer) to it wrapped in `SeqWalk`, `MapWalk` or `Walk` at the
//! current tree node.

use super::Found;
use super::access::{MapWalk, SeqWalk};
use super::walk::Walk;
use crate::yaml::value::Value;
use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};
use std::fmt;

/// Defines a visitor wrapper holding the caller's visitor, the node and the
/// walk's state, with `expecting` forwarded.
macro_rules! wrapper {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        pub(super) struct $name<'s, 't, V> {
            inner: V,
            node: &'t Value,
            state: &'s mut Found<'t>,
        }

        impl<'s, 't, V> $name<'s, 't, V> {
            pub(super) fn new(
                inner: V,
                node: &'t Value,
                state: &'s mut Found<'t>,
            ) -> Self {
                $name { inner, node, state }
            }
        }
    };
}

wrapper!(
    /// For `deserialize_seq`: the parser calls `visit_seq`.
    SeqVisit
);
wrapper!(
    /// For `deserialize_map` and `deserialize_struct`: the parser calls
    /// `visit_map`.
    MapVisit
);
wrapper!(
    /// For `deserialize_option`: the parser calls `visit_some` or `visit_none`.
    OptionVisit
);
wrapper!(
    /// For `deserialize_newtype_struct`: the parser calls
    /// `visit_newtype_struct`.
    NewtypeVisit
);

impl<'de, V: Visitor<'de>> Visitor<'de> for SeqVisit<'_, '_, V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<V::Value, A::Error> {
        self.inner
            .visit_seq(SeqWalk::new(seq, self.node, self.state))
    }
}

impl<'de, V: Visitor<'de>> Visitor<'de> for MapVisit<'_, '_, V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<V::Value, A::Error> {
        self.inner
            .visit_map(MapWalk::new(map, self.node, self.state))
    }
}

impl<'de, V: Visitor<'de>> Visitor<'de> for OptionVisit<'_, '_, V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }

    fn visit_none<E: Error>(self) -> Result<V::Value, E> {
        self.inner.visit_none()
    }

    fn visit_some<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        self.inner.visit_some(Walk::at(de, self.node, self.state))
    }
}

impl<'de, V: Visitor<'de>> Visitor<'de> for NewtypeVisit<'_, '_, V> {
    type Value = V::Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(self, de: D) -> Result<V::Value, D::Error> {
        self.inner
            .visit_newtype_struct(Walk::at(de, self.node, self.state))
    }
}
