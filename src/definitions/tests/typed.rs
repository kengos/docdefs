//! `Definitions` and `Schema` read by `serde` without `parse_definitions`: a
//! schema of 64 levels is read, and one level more is refused, whatever the
//! reader. The YAML reads run on the stack the crate documents
//! (`DEEP_DOCUMENT_STACK`).

use super::super::{Definitions, Schema};
use crate::yaml::fault::Fault;
use crate::yaml::{self, Value, YamlErrorKind, on_a_deep_document_stack};
use serde::de::value::MapDeserializer;
use serde::de::{Deserialize, Deserializer, Visitor};
use serde_json::json;

const STRING: &str = r#"{"type": "string"}"#;

/// A schema of `levels` levels, as JSON: `objects` levels of `properties` around
/// levels of `items`, and a string innermost.
fn schema(levels: usize, objects: usize) -> String {
    let arrays = levels - objects - 1;
    format!(
        "{}{}{STRING}{}{}",
        r#"{"type": "object", "properties": {"a": "#.repeat(objects),
        r#"{"type": "array", "items": "#.repeat(arrays),
        "}".repeat(arrays),
        "}}".repeat(objects)
    )
}

/// Definitions whose one property is `schema`.
fn definitions(schema: &str) -> String {
    format!(r#"{{"type": "object", "properties": {{"a": {schema}}}}}"#)
}

/// How many levels the schemas under `a` go down.
fn levels(defs: &Definitions) -> usize {
    let mut levels = 0;
    let mut next = defs.properties.get("a");
    while let Some(schema) = next {
        levels += 1;
        next = schema.items.as_deref().or(schema.properties.get("a"));
    }
    levels
}

/// Checks that `yaml` is refused in line 1, at `column`, for a path that starts
/// with `path`. The path is longer than an error quotes, and the message starts
/// with it, so what `serde` was told is read as well.
fn assert_refused(yaml: &str, column: usize, path: &str) {
    let err = yaml::from_str::<Definitions>(yaml).expect_err("refused");
    assert_eq!(err.kind, YamlErrorKind::Shape);
    assert_eq!((err.line, err.column), (1, column));
    let cut = format!("{}…", path.chars().take(200).collect::<String>());
    assert_eq!(err.path.as_deref(), Some(cut.as_str()));
    assert_eq!(err.message.as_str(), cut);
    assert_eq!(
        err.fault.map(|fault| *fault),
        Some(Fault::Custom("schema nests deeper than 64 levels".into()))
    );
}

#[test]
fn items_are_read_from_yaml_down_to_64_levels() {
    on_a_deep_document_stack(|| {
        let read = |of| yaml::from_str::<Definitions>(&definitions(&schema(of, 0)));
        assert_eq!(levels(&read(64).expect("64 levels")), 64);
        let path = format!("properties.a{}", ".items".repeat(64));
        assert_refused(&definitions(&schema(65, 0)), 1768, &path);
    });
}

/// A document holds at most 59 levels of `properties`, so `items` make up the rest.
#[test]
fn properties_and_items_count_together() {
    on_a_deep_document_stack(|| {
        let read = |of| yaml::from_str::<Definitions>(&definitions(&schema(of, 50)));
        assert_eq!(levels(&read(64).expect("64 levels")), 64);
        let path = format!(
            "properties.a{}{}",
            ".properties.a".repeat(50),
            ".items".repeat(14)
        );
        assert_refused(&definitions(&schema(65, 50)), 2368, &path);
    });
}

/// The tree of definitions of `levels` levels of `properties`, which no document
/// is deep enough to hold.
fn tree(levels: usize) -> Value {
    let object = |schema: Value| {
        Value::Mapping(vec![
            ("type".into(), Value::String("object".into())),
            (
                "properties".into(),
                Value::Mapping(vec![("a".into(), schema)]),
            ),
        ])
    };
    let string = Value::Mapping(vec![("type".into(), Value::String("string".into()))]);
    (0..levels).fold(string, |schema, _| object(schema))
}

#[test]
fn properties_are_read_from_a_tree_down_to_64_levels() {
    on_a_deep_document_stack(|| {
        let read = |of| yaml::from_value::<Definitions>(&tree(of));
        assert_eq!(levels(&read(64).expect("64 levels")), 64);
        let err = read(65).expect_err("refused");
        assert_eq!(
            (err.kind, err.message.as_str()),
            (YamlErrorKind::Shape, "schema nests deeper than 64 levels")
        );
        let traced = crate::internal::trace::<Definitions>(&tree(65)).map(|_| ());
        assert_eq!(
            traced.err().map(|traced| traced.fault),
            Some(Fault::Custom("schema nests deeper than 64 levels".into()))
        );
    });
}

#[test]
fn another_reader_refuses_the_65th_level_too() {
    on_a_deep_document_stack(|| {
        let items = |of| serde_json::from_str::<Definitions>(&definitions(&schema(of, 0)));
        assert_eq!(levels(&items(64).expect("64 levels")), 64);
        assert_eq!(
            items(65).expect_err("refused").to_string(),
            "schema nests deeper than 64 levels at line 1 column 1767"
        );
        // From a value: the text would be over the depth `serde_json` reads.
        let properties = |of| {
            let string = json!({"type": "string"});
            let value = (0..of).fold(
                string,
                |schema, _| json!({"type": "object", "properties": {"a": schema}}),
            );
            serde_json::from_value::<Definitions>(value)
        };
        assert_eq!(levels(&properties(64).expect("64 levels")), 64);
        assert_eq!(
            properties(65).expect_err("refused").to_string(),
            "schema nests deeper than 64 levels"
        );
    });
}

/// A schema read alone is a level itself, as it is under definitions.
#[test]
fn a_schema_alone_is_read_down_to_64_levels() {
    on_a_deep_document_stack(|| {
        let read = |of| serde_json::from_str::<Schema>(&schema(of, 0));
        assert!(read(64).is_ok());
        assert_eq!(
            read(65).expect_err("refused").to_string(),
            "schema nests deeper than 64 levels at line 1 column 1728"
        );
        let through_yaml = |of| yaml::from_str::<Schema>(&schema(of, 0));
        assert!(through_yaml(64).is_ok());
        let err = through_yaml(65).expect_err("refused");
        assert_eq!(
            err.fault.map(|fault| *fault),
            Some(Fault::Custom("schema nests deeper than 64 levels".into()))
        );
    });
}

/// A document read first and typed after is refused in the same way.
#[test]
fn a_document_typed_after_its_read_refuses_the_65th_level() {
    on_a_deep_document_stack(|| {
        let typed = |of| {
            let text = definitions(&schema(of, 0));
            yaml::parse(&text).and_then(|document| document.typed::<Definitions>())
        };
        assert_eq!(levels(&typed(64).expect("64 levels")), 64);
        let err = typed(65).expect_err("refused");
        assert_eq!(
            err.fault.map(|fault| *fault),
            Some(Fault::Custom("schema nests deeper than 64 levels".into()))
        );
    });
}

/// An innermost schema may still write its `properties`, with nothing in them.
#[test]
fn empty_properties_are_no_level() {
    on_a_deep_document_stack(|| {
        let text =
            definitions(&schema(64, 0)).replace(STRING, r#"{"type": "object", "properties": {}}"#);
        let defs = yaml::from_str::<Definitions>(&text).expect("64 levels");
        assert_eq!(levels(&defs), 64);
    });
}

#[test]
fn schemas_side_by_side_are_on_one_level() {
    let of = |entry: &str| {
        (0..100)
            .map(|n| format!(r#""{n}": {entry}"#))
            .collect::<Vec<_>>()
    };
    let inner = format!(
        r#"{{"type": "object", "properties": {{{}}}}}"#,
        of(r#"{"type": "array", "items": {"type": "string"}}"#).join(", ")
    );
    let defs = serde_json::from_str::<Definitions>(&definitions(&inner)).expect("three levels");
    assert_eq!(defs.properties["a"].properties.len(), 100);
}

/// Each refused read is followed, on the same thread, by one that has no level to
/// spare.
#[test]
fn a_refused_read_leaves_the_next_one_all_its_levels() {
    on_a_deep_document_stack(|| {
        let read = |text: &str| yaml::from_str::<Definitions>(&definitions(text));
        assert!(read(&schema(65, 0)).is_err());
        assert!(read(&schema(64, 0)).is_ok());
        assert!(read(&schema(64, 0).replace(STRING, "{}")).is_err());
        assert!(read(&schema(64, 0)).is_ok());
    });
}

/// A reader that panics where a value is read.
struct Panics;

impl<'de> Deserializer<'de> for Panics {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
        panic!("the reader's own")
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

impl serde::de::IntoDeserializer<'_> for Panics {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

#[test]
fn a_reader_that_panics_leaves_the_next_read_all_its_levels() {
    on_a_deep_document_stack(|| {
        let read = std::panic::catch_unwind(|| {
            Schema::deserialize(MapDeserializer::new([("items", Panics)].into_iter()))
        });
        assert!(read.is_err());
        let text = definitions(&schema(64, 0));
        assert!(yaml::from_str::<Definitions>(&text).is_ok());
    });
}
