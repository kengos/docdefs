//! [`Walk`]: the parser's `Deserializer` wrapped together with the door's tree
//! node at the position the parser reads. What each hint does is in the
//! parent module's header.

use super::visit::{MapVisit, NewtypeVisit, OptionVisit, SeqVisit};
use super::{Found, Wants};
use crate::yaml::value::Value;
use serde::de::{Deserializer, Visitor};

/// Wraps the parser's deserializer; `node` is the tree node at the position
/// the parser reads.
pub(in crate::yaml) struct Walk<'s, 't, D> {
    inner: D,
    node: &'t Value,
    state: &'s mut Found<'t>,
}

impl<'s, 't, D> Walk<'s, 't, D> {
    pub(in crate::yaml) fn new(inner: D, tree: &'t Value, state: &'s mut Found<'t>) -> Self {
        Self::at(inner, tree, state)
    }

    pub(super) fn at(inner: D, node: &'t Value, state: &'s mut Found<'t>) -> Self {
        Walk { inner, node, state }
    }

    /// Records the current path when the tree node is `Value::Null`, which
    /// serde-saphyr 2.0 reads as an empty list or mapping.
    fn note_null(&mut self, wants: Wants) {
        if matches!(self.node, Value::Null) {
            self.state.note(wants);
        }
    }
}

/// Forwards each named hint to the parser's deserializer, visitor untouched.
macro_rules! forward {
    ($($hint:ident($($arg:ident: $ty:ty),*))+) => {
        $(
            fn $hint<V: Visitor<'de>>(
                self,
                $($arg: $ty,)*
                visitor: V,
            ) -> Result<V::Value, D::Error> {
                self.inner.$hint($($arg,)* visitor)
            }
        )+
    };
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for Walk<'_, '_, D> {
    type Error = D::Error;

    forward! {
        deserialize_any() deserialize_bool() deserialize_i8() deserialize_i16()
        deserialize_i32() deserialize_i64() deserialize_i128() deserialize_u8()
        deserialize_u16() deserialize_u32() deserialize_u64() deserialize_u128()
        deserialize_f32() deserialize_f64() deserialize_char() deserialize_str()
        deserialize_string() deserialize_bytes() deserialize_byte_buf()
        deserialize_unit() deserialize_identifier() deserialize_ignored_any()
        deserialize_unit_struct(name: &'static str)
        deserialize_tuple(len: usize)
        deserialize_tuple_struct(name: &'static str, len: usize)
        deserialize_enum(name: &'static str, variants: &'static [&'static str])
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, D::Error> {
        let (node, state) = (self.node, self.state);
        self.inner
            .deserialize_option(OptionVisit::new(visitor, node, state))
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        let (node, state) = (self.node, self.state);
        self.inner
            .deserialize_newtype_struct(name, NewtypeVisit::new(visitor, node, state))
    }

    fn deserialize_seq<V: Visitor<'de>>(mut self, visitor: V) -> Result<V::Value, D::Error> {
        self.note_null(Wants::Sequence);
        let (node, state) = (self.node, self.state);
        self.inner
            .deserialize_seq(SeqVisit::new(visitor, node, state))
    }

    fn deserialize_map<V: Visitor<'de>>(mut self, visitor: V) -> Result<V::Value, D::Error> {
        self.note_null(Wants::Mapping);
        let (node, state) = (self.node, self.state);
        self.inner
            .deserialize_map(MapVisit::new(visitor, node, state))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        mut self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, D::Error> {
        self.note_null(Wants::Mapping);
        let (node, state) = (self.node, self.state);
        self.inner
            .deserialize_struct(name, fields, MapVisit::new(visitor, node, state))
    }
}
