//! `yaml`: a document read into a tree, written out and read back, which gives
//! the same tree or is over a limit; and the tree read as a JSON value.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Shared with the replay of the corpus.
#[path = "../../tests/fuzz_corpus/yaml.rs"]
mod yaml;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        yaml::round_trip(text);
    }
});
