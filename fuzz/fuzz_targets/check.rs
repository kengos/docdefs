//! `check`: a schema checked on its own, and params checked against it, both
//! from the input: the schema, a line `---`, and the params. The findings within
//! a limit are the first of all of them, and the rest are counted.
#![no_main]

use libfuzzer_sys::fuzz_target;

/// Shared with the replay of the corpus.
#[path = "../../tests/fuzz_corpus/checks.rs"]
mod checks;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        // From none to one more than there are.
        checks::check(text, |count| data.len() % (count + 2));
    }
});
