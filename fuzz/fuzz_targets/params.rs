//! `params`: the one input that is attacker-controlled in ordinary use,
//! since it comes from whatever the calling application received. It is read
//! under the default limits, and under others drawn from it.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Shared with the replay of the corpus.
#[path = "../../tests/fuzz_corpus/limits.rs"]
mod limits;
/// Shared with the replay of the corpus.
#[path = "../../tests/fuzz_corpus/params.rs"]
mod params;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        params::check(text, 0);
    }
});
