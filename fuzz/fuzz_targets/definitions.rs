//! `definitions`: the YAML reader, the limits of a schema, and the checks that
//! walk the schema, under the default limits and under others drawn from the
//! input.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Shared with the replay of the corpus.
#[path = "../../tests/fuzz_corpus/definitions.rs"]
mod definitions;
/// Shared with the replay of the corpus.
#[path = "../../tests/fuzz_corpus/limits.rs"]
mod limits;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        definitions::check(text, 0);
    }
});
