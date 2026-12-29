//! The property of the `definitions` fuzz target, which includes this file: under
//! any limits, definitions are what they are under the default ones or are over
//! a limit, what is read lies inside the limits, what is refused over one does not
//! where that can be counted, and the checks walk what is read. A typed read of
//! its own reads whatever `parse_definitions` reads, and nothing of more than 64
//! levels.

use crate::limits::{self, Draw, Outcome, assert_same, document, is_over, is_raised, most};
use docdefs::yaml::Limits;
use docdefs::{
    Definitions, Error, Limit, Schema, SchemaLimits, check_definitions, check_params,
    parse_definitions, parse_definitions_with, parse_params, yaml,
};
use std::collections::BTreeMap;

/// Reads `text` under the default limits, and under the limits drawn from it for
/// `round`, and panics when the property does not hold.
pub fn check(text: &str, round: u64) -> Outcome {
    let expected = parse_definitions(text);
    assert_same(
        &parse_definitions_with(text, &Limits::default(), &SchemaLimits::default()),
        &expected,
        "the default limits",
    );
    if let Ok(defs) = &expected {
        // The default limits, by number.
        let held = Held::of(defs);
        assert!(held.depth <= 16, "{held:?}");
        assert!(held.nodes <= 4_096, "{held:?}");
        assert!(held.enum_values <= 256, "{held:?}");
        assert!(held.display_formats <= 256, "{held:?}");
        assert!(held.key_path <= 1_000, "{held:?}");
        walk(defs);
    }
    // No limit is drawn for this one, so once is enough.
    if round == 0 {
        read_by_type(text, expected.is_ok());
    }

    let mut draw = Draw::new(text, round);
    let (limits, schema) = (document(&mut draw, text), schema(&mut draw));
    let under = format!("{limits:?}, {schema:?}");
    let read = parse_definitions_with(text, &limits, &schema);
    if let Err(Error::OverLimit {
        limit, most: given, ..
    }) = &read
    {
        let most = most(&limits, *limit).or(most_of_schema(&schema, *limit));
        assert_eq!(Some(*given), most, "{read:?}, {under}");
        let over = if most_of_schema(&schema, *limit).is_some() {
            is_over_schema(&schema, *limit, text)
        } else {
            // Any document reads as params, which hold all of it.
            let document = parse_params(text).ok();
            document.and_then(|value| is_over(&limits, *limit, text, &limits::Held::of(&value)))
        };
        assert_ne!(over, Some(false), "{read:?}, {under}");
        return Outcome::Over(*limit);
    }
    // A limit may be above the default, and only then does a document read that
    // the default refuses, or is refused for something else.
    match &expected {
        Err(refusal) if is_raised(&limits, refusal) => {}
        Err(Error::OverLimit { limit, most, .. })
            if most_of_schema(&schema, *limit).is_some_and(|raised| raised > *most) => {}
        _ => assert_same(&read, &expected, &under),
    }
    let Ok(defs) = read else {
        return Outcome::Refused;
    };
    assert!(text.len() <= limits.input_bytes(), "{under}");
    let held = Held::of(&defs);
    assert!(held.depth <= schema.depth(), "{held:?}, {under}");
    assert!(held.nodes <= schema.nodes(), "{held:?}, {under}");
    assert!(
        held.enum_values <= schema.enum_values(),
        "{held:?}, {under}"
    );
    assert!(
        held.display_formats <= schema.display_formats(),
        "{held:?}, {under}"
    );
    assert!(held.key_path <= schema.key_path(), "{held:?}, {under}");
    walk(&defs);
    Outcome::Read
}

/// Reads `text` as the type alone, which checks nothing of a schema but how deep
/// it nests. `parses` is whether `parse_definitions` reads it.
fn read_by_type(text: &str, parses: bool) {
    match yaml::from_str::<Definitions>(text) {
        Ok(defs) => assert!(Held::of(&defs).depth <= 64),
        Err(err) => assert!(!parses, "{err:?}"),
    }
}

/// Limits of a schema, each small, the default one, or the most it can be. For all
/// but the depth, which is at most 64, that is none at all: the size of the
/// document bounds what one without a limit takes.
fn schema(draw: &mut Draw) -> SchemaLimits {
    let default = SchemaLimits::default();
    let mut one = |small, default| {
        let otherwise = if draw.below(2) == 0 {
            default
        } else {
            usize::MAX
        };
        draw.small(small, otherwise)
    };
    default
        .with_depth(one(6, default.depth()).min(64))
        .expect("at most 64")
        .with_nodes(one(16, default.nodes()))
        .with_enum_values(one(6, default.enum_values()))
        .with_display_formats(one(6, default.display_formats()))
        .with_key_path(one(24, default.key_path()))
}

/// The number a refusal for `limit` gives when a schema is read under `limits`;
/// `None` for a limit of the document.
fn most_of_schema(limits: &SchemaLimits, limit: Limit) -> Option<usize> {
    match limit {
        Limit::SchemaDepth => Some(limits.depth()),
        Limit::SchemaNodes => Some(limits.nodes()),
        Limit::EnumValues => Some(limits.enum_values()),
        Limit::DisplayFormats => Some(limits.display_formats()),
        Limit::KeyPath => Some(limits.key_path()),
        _ => None,
    }
}

/// Whether the schema of `text` is over `limit` as `limits` have it, counted in
/// what a read under the most permissive limits of a schema holds; `None` when
/// that refuses it too, or for a limit of the document.
pub fn is_over_schema(limits: &SchemaLimits, limit: Limit, text: &str) -> Option<bool> {
    let permissive = SchemaLimits::default()
        .with_depth(64)
        .expect("at most 64")
        .with_nodes(usize::MAX)
        .with_enum_values(usize::MAX)
        .with_display_formats(usize::MAX)
        .with_key_path(usize::MAX);
    let defs = parse_definitions_with(text, &Limits::default(), &permissive).ok()?;
    let held = Held::of(&defs);
    let holds = match limit {
        Limit::SchemaDepth => held.depth,
        Limit::SchemaNodes => held.nodes,
        Limit::EnumValues => held.enum_values,
        Limit::DisplayFormats => held.display_formats,
        Limit::KeyPath => held.key_path,
        _ => return None,
    };
    Some(holds > most_of_schema(limits, limit)?)
}

/// The checks that walk a schema.
fn walk(defs: &Definitions) {
    let _ = check_definitions(defs, 10);
    let _ = check_params(defs, &serde_json::json!({}), 10);
}

/// What definitions hold, as the limits count it: the whole number of levels and
/// of nodes, and the largest of each of the others.
#[derive(Debug, Default)]
struct Held {
    depth: usize,
    nodes: usize,
    enum_values: usize,
    display_formats: usize,
    /// In characters, spelled as a finding's key: names joined with `.`,
    /// `items` left out.
    key_path: usize,
}

impl Held {
    fn of(defs: &Definitions) -> Self {
        let mut held = Held::default();
        held.add_properties(&defs.properties, 1, None);
        held
    }

    /// Adds the schemas under one `properties`, at `depth`, below the key path
    /// of `above` characters.
    fn add_properties(
        &mut self,
        properties: &BTreeMap<String, Schema>,
        depth: usize,
        above: Option<usize>,
    ) {
        for (name, schema) in properties {
            let length = above.map_or(0, |length| length + 1) + name.chars().count();
            self.key_path = self.key_path.max(length);
            let (mut schema, mut depth) = (schema, depth);
            loop {
                self.nodes += 1;
                self.depth = self.depth.max(depth);
                let values = schema.enum_values.as_ref().map_or(0, Vec::len);
                self.enum_values = self.enum_values.max(values);
                self.display_formats = self.display_formats.max(schema.display_formats.len());
                self.add_properties(&schema.properties, depth + 1, Some(length));
                let Some(items) = &schema.items else { break };
                (schema, depth) = (items, depth + 1);
            }
        }
    }
}
