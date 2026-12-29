//! How deep a [`Schema`] may nest when `serde` reads it, whatever reads it: at
//! most [`SchemaLimits::MOST_DEPTH`] levels.
//!
//! `parse_definitions` checks the depth on the document's tree before it reads the
//! types, against the limit it is given, and says where the schema goes over it.
//! Every other read (`yaml::from_str`, `serde_json`, …) comes only here. `serde`
//! hands a nested type nothing but its reader, so the level is counted on the
//! side, for the thread: a read starts and ends on one.

use super::Schema;
use crate::definitions::limits::SchemaLimits;
use serde::de::{Deserialize, Deserializer, Error};
use std::cell::Cell;
use std::collections::BTreeMap;

thread_local! {
    /// How many schemas the one being read on this thread is inside.
    static AROUND: Cell<usize> = const { Cell::new(0) };
}

/// One schema around those read while it lives. Dropping it takes the level off
/// again, so a read that fails or panics leaves nothing counted.
struct Level;

impl Level {
    fn enter<E: Error>() -> Result<Self, E> {
        let most = SchemaLimits::MOST_DEPTH;
        let around = AROUND.get() + 1;
        // The schema about to be read is a level too.
        if around >= most {
            return Err(E::custom(format_args!(
                "schema nests deeper than {most} levels"
            )));
        }
        AROUND.set(around);
        Ok(Level)
    }
}

impl Drop for Level {
    fn drop(&mut self) {
        AROUND.set(AROUND.get().saturating_sub(1));
    }
}

/// Reads the `items` of a schema. One with no value is refused, as in
/// [`super::written`].
pub(super) fn items<'de, D>(deserializer: D) -> Result<Option<Box<Schema>>, D::Error>
where
    D: Deserializer<'de>,
{
    let _level = Level::enter()?;
    Box::deserialize(deserializer).map(Some)
}

/// A schema that `properties` hold. Boxed, because each level of a read keeps a
/// few of them on the stack.
struct Property(Box<Schema>);

impl<'de> Deserialize<'de> for Property {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let _level = Level::enter()?;
        Box::deserialize(deserializer).map(Property)
    }
}

/// Reads the `properties` of a schema.
pub(super) fn properties<'de, D>(deserializer: D) -> Result<BTreeMap<String, Schema>, D::Error>
where
    D: Deserializer<'de>,
{
    let read = BTreeMap::<String, Property>::deserialize(deserializer)?;
    Ok(read
        .into_iter()
        .map(|(key, Property(schema))| (key, *schema))
        .collect())
}
