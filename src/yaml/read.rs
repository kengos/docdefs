//! Typed reads: from a document's source, and from a [`Value`] subtree.
//!
//! The source read is the parser's, so a scalar is read by the parser's own
//! rules for the field it lands in (`text: 2024` is the string `"2024"`),
//! and the error carries its line/column. The subtree read is this module's
//! `Deserializer` over [`Value`], which is strict the way a tree is: a scalar
//! is the type it was read as. Its error keeps what `serde` failed on as a
//! [`Fault`], beside the message.
//!
//! In both, a `null` is no list, mapping or struct: only an `Option` (as
//! `None`) and a unit take it.
//!
//! The subtree read answers as `serde` does when it reads a buffered enum
//! again (its private `ContentDeserializer`): a non-negative integer is read
//! as unsigned, so a variant named by its index reads; a unit takes an empty
//! mapping, and a unit struct an empty mapping or list. A failure `serde`
//! reports from inside a buffered enum loses its path, and a caller finds it
//! by reading the same node from the tree ([`trace`]) and comparing the two
//! failures. Where the two still differ, they refuse in other words (e.g. an
//! enum read from neither a name nor a one-key mapping), and the caller knows
//! only that the failure is not the one it was looking for.
//!
//! A null where the hint is a list or a mapping is refused here, in words that
//! say what to write. Every other hinted read (the scalars, `str`, `seq`,
//! `map`, `struct`, `identifier`) forwards to `deserialize_any`, so it calls the visitor where
//! `serde` refuses a kind the hint does not name without calling it. The two
//! agree only while every visitor refuses a kind its hint does not name, as
//! every derived one does; a visitor that takes, say, an integer through
//! `deserialize_str` would read here and fail there.

use super::error::{YamlError, YamlErrorKind};
use super::fault::{Fault, NO_LIST, NO_MAPPING, TreeError};
use super::limits::Limits;
use super::parser;
use super::value::Value;
use serde::de::value::{MapAccessDeserializer, MapDeserializer, SeqDeserializer};
use serde::de::{DeserializeOwned, Deserializer, Error as _, IntoDeserializer, Visitor};
use serde_path_to_error::{Path, Segment};
use std::cell::Cell;

/// Reads `source` into `T`. `tree` is the tree of the same source, read under
/// the same `limits`: it tells a null from the other nodes a list or a mapping
/// is refused at.
pub(super) fn typed<T: DeserializeOwned>(
    source: &str,
    tree: &Value,
    limits: &Limits,
) -> Result<T, YamlError> {
    // The path of a structural failure, kept aside: the parser's error
    // type is what the read hands back.
    let path = Cell::new(None);
    parser::read(source, parser::Read::Typed, limits, |de| {
        serde_path_to_error::deserialize(de).map_err(|err| {
            path.set(Some(err.path().clone()));
            err.into_inner()
        })
    })
    .map_err(|refusal| {
        let path: Option<Path> = path.take();
        let at_null = path.as_ref().and_then(|path| node_at(tree, path)) == Some(&Value::Null);
        let refusal = if at_null { refusal.at_null() } else { refusal };
        let path = path.map(|path| path.to_string());
        let refusal = refusal.at_field(path.as_deref().unwrap_or("."));
        YamlError::from_refusal(refusal, &|| path.clone())
    })
}

/// The node `path` leads to below `tree`, when the tree holds it.
fn node_at<'t>(tree: &'t Value, path: &Path) -> Option<&'t Value> {
    path.iter()
        .try_fold(tree, |node, segment| match (node, segment) {
            (Value::Sequence(items), Segment::Seq { index }) => items.get(*index),
            _ => node.get(&segment.to_string()),
        })
}

pub(super) fn from_value<T: DeserializeOwned>(value: &Value) -> Result<T, YamlError> {
    serde_path_to_error::deserialize(value).map_err(|err| {
        let path = err.path().to_string();
        let inner = err.into_inner();
        YamlError::new(YamlErrorKind::Shape, inner.message)
            .at_path(path)
            .with_fault(Some(inner.fault))
    })
}

/// A failed [`trace`]: what `serde` failed on, and where below the value read.
pub struct Traced {
    pub path: Path,
    pub(crate) fault: Fault,
}

/// Reads a subtree as `from_value` does, keeping the failure's path as
/// segments, for a caller that follows it back down the tree.
pub fn trace<T: DeserializeOwned>(value: &Value) -> Result<T, Traced> {
    serde_path_to_error::deserialize(value).map_err(|err| Traced {
        path: err.path().clone(),
        fault: err.into_inner().fault,
    })
}

fn entries(
    entries: &[(String, Value)],
) -> MapDeserializer<'_, impl Iterator<Item = (&str, &Value)>, TreeError> {
    MapDeserializer::new(entries.iter().map(|(key, value)| (key.as_str(), value)))
}

impl<'de> Deserializer<'de> for &'de Value {
    type Error = TreeError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, TreeError> {
        match self {
            Value::Null => visitor.visit_unit(),
            Value::Bool(b) => visitor.visit_bool(*b),
            Value::Int(n) => match u64::try_from(*n) {
                Ok(n) => visitor.visit_u64(n),
                Err(_) => visitor.visit_i64(*n),
            },
            Value::UInt(n) => visitor.visit_u64(*n),
            Value::Float(f) => visitor.visit_f64(*f),
            Value::String(s) => visitor.visit_borrowed_str(s),
            Value::Sequence(items) => {
                let mut seq = SeqDeserializer::new(items.iter());
                let value = visitor.visit_seq(&mut seq)?;
                seq.end()?;
                Ok(value)
            }
            Value::Mapping(pairs) => {
                let mut map = entries(pairs);
                let value = visitor.visit_map(&mut map)?;
                map.end()?;
                Ok(value)
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, TreeError> {
        match self {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    /// A unit variant is its name; any other variant is a mapping with the
    /// name as its one key.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, TreeError> {
        match self {
            Value::String(s) => visitor.visit_enum(s.as_str().into_deserializer()),
            Value::Mapping(pairs) if pairs.len() == 1 => {
                visitor.visit_enum(MapAccessDeserializer::new(entries(pairs)))
            }
            _ => Err(TreeError::custom(
                "expected a variant name, or a mapping with the variant name as its one key",
            )),
        }
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, TreeError> {
        match self {
            Value::Null => Err(TreeError::at_null(NO_LIST, &visitor)),
            _ => self.deserialize_any(visitor),
        }
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, TreeError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, TreeError> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, TreeError> {
        match self {
            Value::Null => Err(TreeError::at_null(NO_MAPPING, &visitor)),
            _ => self.deserialize_any(visitor),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, TreeError> {
        self.deserialize_map(visitor)
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, TreeError> {
        match self {
            Value::Mapping(pairs) if pairs.is_empty() => visitor.visit_unit(),
            _ => self.deserialize_any(visitor),
        }
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, TreeError> {
        match self {
            Value::Mapping(pairs) if pairs.is_empty() => visitor.visit_unit(),
            Value::Sequence(items) if items.is_empty() => visitor.visit_unit(),
            _ => self.deserialize_any(visitor),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, TreeError> {
        visitor.visit_newtype_struct(self)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf identifier ignored_any
    }
}

impl<'de> IntoDeserializer<'de, TreeError> for &'de Value {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}
