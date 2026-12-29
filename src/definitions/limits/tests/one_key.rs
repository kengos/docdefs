//! The YAML parser's own rule on one key, which no limit sets: a key written as
//! `key: value` takes at most 1,024 characters, its quotes included. A longer key
//! path is made of several keys.

use super::{SchemaLimits, read_under};
use crate::{Definitions, Error};

/// Reads `yaml` with as long a key path as there can be.
fn read(yaml: &str) -> Result<Definitions, Error> {
    read_under(yaml, SchemaLimits::default().with_key_path(usize::MAX))
}

/// Asserts that the only property of `yaml` has a name of `characters`.
fn reads(yaml: &str, characters: usize) {
    let defs = read(yaml).expect("a key of this length reads");
    let names: Vec<usize> = defs
        .properties
        .keys()
        .map(|name| name.chars().count())
        .collect();
    assert_eq!(names, [characters]);
}

/// Asserts that `yaml` is not well-formed at `line` and `column`.
fn not_well_formed(yaml: &str, at: (usize, usize)) {
    match read(yaml).map(|_| ()) {
        Err(Error::Syntax { line, column, .. }) => assert_eq!((line, column), at),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_plain_key_of_a_block_mapping_takes_1024_characters() {
    let of = |key: &str| format!("type: object\nproperties:\n  {key}: {{ type: string }}\n");
    reads(&of(&"k".repeat(1_024)), 1_024);
    not_well_formed(&of(&"k".repeat(1_025)), (3, 1_028));
    // Characters and not bytes.
    reads(&of(&"é".repeat(1_024)), 1_024);
    not_well_formed(&of(&"é".repeat(1_025)), (3, 1_028));
}

#[test]
fn a_quoted_key_of_a_json_mapping_takes_1022_characters_and_its_quotes() {
    let of = |key: &str| {
        format!("{{\"type\":\"object\",\"properties\":{{\"{key}\":{{\"type\":\"string\"}}}}}}")
    };
    reads(&of(&"k".repeat(1_022)), 1_022);
    not_well_formed(&of(&"k".repeat(1_023)), (1, 1_057));
    // An escape counts as it is written: two characters for one.
    reads(&of(&"\\t".repeat(511)), 511);
    not_well_formed(&of(&"\\t".repeat(512)), (1, 1_058));
}

#[test]
fn a_key_written_after_a_question_mark_can_be_longer() {
    let key = "k".repeat(5_000);
    reads(
        &format!("type: object\nproperties:\n  ? {key}\n  : {{ type: string }}\n"),
        5_000,
    );
}

#[test]
fn a_longer_key_path_is_made_of_several_keys() {
    let key = "k".repeat(1_000);
    let yaml = format!(
        "type: object\nproperties:\n  {key}:\n    type: object\n    properties:\n      {key}:\n        \
         type: object\n        properties:\n          {key}: {{ type: string }}\n"
    );
    // Three names and the two `.` between them.
    let of = |most| SchemaLimits::default().with_key_path(most);
    let defs = read_under(&yaml, of(3_002)).expect("each key is short enough");
    let innermost = &defs.properties[&key].properties[&key].properties;
    assert!(innermost.contains_key(&key));
    assert!(matches!(
        read_under(&yaml, of(3_001)),
        Err(Error::OverLimit {
            most: 3_001,
            given: Some(3_002),
            ..
        })
    ));
}
