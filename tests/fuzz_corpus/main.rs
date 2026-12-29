//! The fuzz corpus, replayed through the same public entry points the fuzz
//! targets call.
//!
//! CI compiles `fuzz/` but does not run it (that needs nightly), so this suite
//! is where a crash the fuzzer finds becomes a regression test: put the input
//! into `fuzz/corpus/<target>/` and it is replayed from then on.
//!
//! The bar is "does not panic", and what each target checks: for params and
//! definitions, that a limit below its default one only refuses, that what is read
//! lies inside the limits and what is refused does not, where that can be counted
//! (`params.rs`, `definitions.rs`); for the checks, that the findings within a
//! limit are the first of all of them, with the rest counted; and for the YAML reader and writer, that a tree written out reads
//! back as itself or is over a limit (`yaml.rs`). A reader returns a `Result`, so
//! a seed being REFUSED is a pass.

#[allow(deprecated)] // `check_params`, which reports every finding.
use docdefs::check_params;
use docdefs::yaml::Limits;
use docdefs::{Error, Limit, SchemaLimits, check_params_within, parse_definitions, parse_params};
use limits::{Held, Outcome, is_over};
use yaml::{Trip, limit_of, round_trip};

mod definitions;
mod limits;
mod params;
mod yaml;

/// Every seed committed for one fuzz target, as text. The targets skip a
/// non-UTF-8 input, so this does too.
fn corpus(target: &str) -> Vec<String> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fuzz/corpus")
        .join(target);
    std::fs::read_dir(&dir)
        .expect("the corpus directory")
        .map(|entry| entry.expect("a corpus entry").path())
        .filter_map(|path| String::from_utf8(std::fs::read(&path).expect("a corpus file")).ok())
        .collect()
}

/// Runs `replay` on a stack for documents that nest as deep as the reader allows.
fn on_a_deep_document_stack<T: Send + 'static>(replay: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(docdefs::yaml::DEEP_DOCUMENT_STACK)
        .spawn(replay)
        .expect("spawn")
        .join()
        .expect("no panic")
}

// Each test counts the seeds that parse: over an empty directory, or one of
// nothing but garbage, it would otherwise pass without running anything.

/// Checks every seed of `target` under many sets of limits, a target under one.
/// Panics unless each of `limits` refused a seed and some were read under limits
/// drawn for them.
fn under_drawn_limits(target: &'static str, check: fn(&str, u64) -> Outcome, limits: &[Limit]) {
    let outcomes = on_a_deep_document_stack(move || {
        corpus(target)
            .iter()
            // Such a seed takes long to read, and has a test of its own below.
            .filter(|text| !replays_too_much(text))
            .flat_map(|text| (0..200).map(|round| check(text, round)))
            .collect::<Vec<Outcome>>()
    });
    assert!(outcomes.contains(&Outcome::Read), "{target}");
    for limit in limits {
        assert!(
            outcomes.contains(&Outcome::Over(*limit)),
            "{target}: {limit:?}"
        );
    }
}

#[test]
fn every_params_seed_parses_or_is_refused() {
    let read = corpus("params")
        .iter()
        .filter(|text| parse_params(text).is_ok())
        .count();
    assert!(read >= 5, "{read} params seeds parse");
    under_drawn_limits(
        "params",
        params::check,
        &[
            Limit::InputBytes,
            Limit::Depth,
            Limit::Nodes,
            Limit::AliasEvents,
            Limit::TextBytes,
            Limit::AnchoredValues,
        ],
    );
}

#[test]
fn every_definitions_seed_parses_or_is_refused() {
    let read = corpus("definitions")
        .iter()
        .filter(|text| parse_definitions(text).is_ok())
        .count();
    assert!(read >= 2, "{read} definitions seeds parse");
    under_drawn_limits(
        "definitions",
        definitions::check,
        &[
            Limit::InputBytes,
            Limit::Depth,
            Limit::Nodes,
            Limit::SchemaDepth,
            Limit::SchemaNodes,
            Limit::EnumValues,
            Limit::DisplayFormats,
            Limit::KeyPath,
        ],
    );
}

/// Whether a seed of `target` that `is_over` a default limit is read under limits
/// drawn for it: those go above the default ones too.
fn read_when_raised(
    target: &'static str,
    is_over: fn(&str) -> bool,
    check: fn(&str, u64) -> Outcome,
) -> bool {
    on_a_deep_document_stack(move || {
        corpus(target)
            .iter()
            .filter(|text| is_over(text))
            .any(|text| (0..200).any(|round| check(text, round) == Outcome::Read))
    })
}

#[test]
fn a_definitions_seed_past_a_default_limit_is_read_under_a_raised_one() {
    let is_over = |text: &str| {
        matches!(
            parse_definitions(text),
            Err(Error::OverLimit {
                limit: Limit::SchemaDepth,
                ..
            })
        )
    };
    assert!(read_when_raised("definitions", is_over, definitions::check));
}

#[test]
fn a_params_seed_past_the_default_alias_events_is_read_under_a_raised_limit() {
    assert!(read_when_raised("params", replays_too_much, params::check));
}

/// Whether the aliases of `text` replay more events than the default limit.
fn replays_too_much(text: &str) -> bool {
    matches!(
        parse_params(text),
        Err(Error::OverLimit {
            limit: Limit::AliasEvents,
            ..
        })
    )
}

// A refusal of a document that is inside the limit it names breaks the property.

#[test]
fn a_document_is_over_a_limit_only_past_its_number() {
    // Two keys, two collections and three numbers, on two levels.
    let text = "{\"a\": [1, 2], \"b\": 3}";
    let held = Held::of(&parse_params(text).expect("params"));
    let over = |limit, most| {
        let limits = Limits::default()
            .with_input_bytes(most)
            .with_nodes(most)
            .with_depth(most.min(120))
            .expect("at most 120");
        is_over(&limits, limit, text, &held)
    };
    for (limit, holds) in [
        (Limit::InputBytes, text.len()),
        (Limit::Nodes, 7),
        (Limit::Depth, 2),
    ] {
        assert_eq!(over(limit, holds - 1), Some(true), "{limit:?}");
        assert_eq!(over(limit, holds), Some(false), "{limit:?}");
    }
    assert_eq!(over(Limit::TextBytes, 0), None);
}

#[test]
fn a_schema_is_over_a_limit_only_past_its_number() {
    let text = "type: object\nproperties:\n  ab:\n    type: array\n    items: { type: string, \
                enum: [a, b, c], displayFormats: [{ id: a }, { id: b }, { id: c }, { id: d }] }\n  \
                cdefg: { type: string }\n";
    let over = |limit, most| {
        let limits = SchemaLimits::default()
            .with_depth(most)
            .expect("at most 64")
            .with_nodes(most)
            .with_enum_values(most)
            .with_display_formats(most)
            .with_key_path(most);
        definitions::is_over_schema(&limits, limit, text)
    };
    for (limit, holds) in [
        (Limit::SchemaDepth, 2),
        (Limit::SchemaNodes, 3),
        (Limit::EnumValues, 3),
        (Limit::DisplayFormats, 4),
        (Limit::KeyPath, 5),
    ] {
        assert_eq!(over(limit, holds - 1), Some(true), "{limit:?}");
        assert_eq!(over(limit, holds), Some(false), "{limit:?}");
    }
    assert_eq!(over(Limit::Nodes, 0), None);
}

/// A seed is a schema, a line `---`, and the params to check against it.
#[test]
#[allow(deprecated)]
fn every_check_seed_is_checked_or_refused() {
    on_a_deep_document_stack(check_seeds);
}

#[allow(deprecated)]
fn check_seeds() {
    let mut read = 0;
    let mut kinds = std::collections::HashSet::new();
    for text in corpus("check") {
        if let Some((defs, params)) = text.split_once("\n---\n")
            && let Ok(defs) = parse_definitions(defs)
            && let Ok(params) = parse_params(params)
        {
            read += 1;
            let mut all = Vec::new();
            check_params(&defs, &params, &mut |finding| all.push(finding));
            kinds.extend(all.iter().map(std::mem::discriminant));
            for keep in 0..=all.len() + 1 {
                let mut first = Vec::new();
                let checked = check_params_within(&defs, &params, keep, &mut |finding| {
                    first.push(finding);
                });
                let reported = keep.min(all.len());
                assert_eq!(first, all[..reported], "keep {keep}");
                assert_eq!(checked.unreported, (all.len() - reported) as u64);
            }
        }
    }
    assert!(read >= 3, "{read} check seeds parse");
    // Every kind of finding the check of params makes.
    assert_eq!(kinds.len(), 6);
}

#[test]
fn every_yaml_seed_comes_back_whole_or_is_refused() {
    on_a_deep_document_stack(yaml_seeds);
}

fn yaml_seeds() {
    let mut whole = 0;
    let mut refused = 0;
    for text in corpus("yaml") {
        match round_trip(&text) {
            Trip::Whole => whole += 1,
            Trip::Refused => refused += 1,
            // It does not break the property, and it is not counted.
            Trip::Outgrown(_) => (),
        }
    }
    assert!(whole >= 4, "{whole} yaml seeds come back whole");
    assert!(refused >= 1, "{refused} yaml seeds are refused");
}

// The two limits a text written can be over, each with a document that is read.

#[test]
fn what_is_written_can_be_over_the_size_of_an_input() {
    // The alias stands for its text, so 8 MiB twice are written.
    let text = format!("[&a {}, *a]", "x".repeat(8 * 1024 * 1024));
    assert_eq!(round_trip(&text), Trip::Outgrown(Limit::InputBytes));
}

#[test]
fn a_refusal_for_its_size_of_a_text_that_is_not_over_it_breaks_the_property() {
    let over = " ".repeat(16_777_217);
    let mut refusal = docdefs::yaml::parse(&over)
        .map(|_| ())
        .expect_err("over the size");
    assert_eq!(limit_of(&refusal, &over), Some(Limit::InputBytes));
    // The refusal gives another size than the text has.
    assert_eq!(limit_of(&refusal, &format!("{over} ")), None);
    // It gives the text's own size, which is the limit and not over it.
    refusal.over.as_mut().expect("a limit").given = Some(16_777_216);
    assert_eq!(limit_of(&refusal, &over[1..]), None);
}

#[test]
fn what_is_written_can_be_over_the_text_of_a_document() {
    // U+2028 is three bytes of text and written as two (`\L`), which leaves
    // room for numbers that are written longer than they were.
    let text = format!(
        "[\"{}\"{}]",
        "\u{2028}".repeat(5 * 1024 * 1024),
        ",1e15".repeat(100_000)
    );
    assert_eq!(round_trip(&text), Trip::Outgrown(Limit::TextBytes));
}
