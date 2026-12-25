//! The length each access announces is the wrapped one's, which is what a
//! `Vec` or a map reserves room by. serde-saphyr announces none today, so no
//! read through the crate would show a wrong one.

use super::*;
use serde::de::value::{Error, MapDeserializer, SeqDeserializer};

#[test]
fn a_sequence_announces_the_length_of_the_one_it_wraps() {
    let mut found = Found::default();
    let inner = SeqDeserializer::<_, Error>::new(vec![1u8, 2, 3].into_iter());
    let walk = SeqWalk::new(inner, &Value::Null, &mut found);
    assert_eq!(walk.size_hint(), Some(3));
}

#[test]
fn a_mapping_announces_the_length_of_the_one_it_wraps() {
    let mut found = Found::default();
    let inner = MapDeserializer::<_, Error>::new(vec![("a", 1u8), ("b", 2)].into_iter());
    let walk = MapWalk::new(inner, &Value::Null, &mut found);
    assert_eq!(walk.size_hint(), Some(2));
}
