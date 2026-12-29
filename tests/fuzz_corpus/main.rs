//! The fuzz corpus, replayed through the same public entry points the fuzz
//! targets call.
//!
//! CI compiles `fuzz/` but does not run it (that needs nightly), so this suite
//! is where a crash the fuzzer finds becomes a regression test: put the input
//! into `fuzz/corpus/<target>/` and it is replayed from then on.
//!
//! The bar is "does not panic"; for definitions that are read, that no key
//! path is over its length and no `displayFormats` over its number; and for the
//! checks, that the findings within a limit are the first of all of them, with
//! the rest counted; and for the YAML reader and writer, that a tree written out
//! reads back as itself or is over a limit (`yaml.rs`). A reader returns a
//! `Result`, so a seed being REFUSED is a pass.

#[allow(deprecated)] // `check_params`, which reports every finding.
use docdefs::check_params;
use docdefs::{
    Limit, Schema, check_definitions, check_params_within, parse_definitions, parse_params,
    resolve_path,
};
use std::collections::BTreeMap;
use yaml::{Trip, limit_of, round_trip};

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

// Each test counts the seeds that parse: over an empty directory, or one of
// nothing but garbage, it would otherwise pass without running anything.

#[test]
fn every_params_seed_parses_or_is_refused() {
    let read: Vec<_> = corpus("params")
        .iter()
        .filter_map(|text| parse_params(text).ok())
        .collect();
    for value in &read {
        let _ = resolve_path(value, "a.b.c");
    }
    assert!(read.len() >= 5, "{} params seeds parse", read.len());
}

#[test]
fn every_definitions_seed_parses_or_is_refused() {
    let read: Vec<_> = corpus("definitions")
        .iter()
        .filter_map(|text| parse_definitions(text).ok())
        .collect();
    for defs in &read {
        limits_hold(&defs.properties, None);
        check_definitions(defs, &mut |_| ());
        let _ = check_params_within(defs, &serde_json::json!({}), 10, &mut |_| ());
    }
    assert!(read.len() >= 2, "{} definitions seeds parse", read.len());
}

/// Every key path of definitions that were read holds at most 1,000
/// characters, spelled as a finding's key: names joined with `.`, `items`
/// left out. Every field lists at most 256 `displayFormats`.
fn limits_hold(properties: &BTreeMap<String, Schema>, above: Option<usize>) {
    for (name, mut schema) in properties {
        let length = above.map_or(0, |length| length + 1) + name.chars().count();
        assert!(length <= 1000, "a key path of {length} characters");
        loop {
            let formats = schema.display_formats.len();
            assert!(formats <= 256, "{formats} display formats");
            limits_hold(&schema.properties, Some(length));
            let Some(items) = &schema.items else { break };
            schema = items;
        }
    }
}

/// A seed is a schema, a line `---`, and the params to check against it.
#[test]
#[allow(deprecated)]
fn every_check_seed_is_checked_or_refused() {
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
