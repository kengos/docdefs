//! The fuzz corpus, replayed through the same public entry points the fuzz
//! targets call.
//!
//! CI compiles `fuzz/` but does not run it (that needs nightly), so this suite
//! is where a crash the fuzzer finds becomes a regression test: put the input
//! into `fuzz/corpus/<target>/` and it is replayed from then on.
//!
//! The bar is "does not panic". Every entry point returns a `Result`, so a
//! seed being REFUSED is a pass.

use docdefs::{check_definitions, check_params, parse_definitions, parse_params, resolve_path};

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
        check_definitions(defs, &mut |_| ());
        check_params(defs, &serde_json::json!({}), &mut |_| ());
    }
    assert!(read.len() >= 2, "{} definitions seeds parse", read.len());
}

/// A seed is a schema, a line `---`, and the params to check against it.
#[test]
fn every_check_seed_is_checked_or_refused() {
    let mut read = 0;
    let mut kinds = std::collections::HashSet::new();
    for text in corpus("check") {
        if let Some((defs, params)) = text.split_once("\n---\n")
            && let Ok(defs) = parse_definitions(defs)
            && let Ok(params) = parse_params(params)
        {
            read += 1;
            check_params(&defs, &params, &mut |finding| {
                kinds.insert(std::mem::discriminant(&finding));
            });
        }
    }
    assert!(read >= 3, "{read} check seeds parse");
    // Every kind of finding `check_params` makes.
    assert_eq!(kinds.len(), 6);
}
