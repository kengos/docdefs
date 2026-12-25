//! `params`: the one input that is attacker-controlled in ordinary use,
//! since it comes from whatever the calling application received.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok(value) = docdefs::parse_params(text)
    {
        // Resolution walks the parsed tree; parsing alone would leave that
        // unfuzzed.
        let _ = docdefs::resolve_path(&value, "a.b.c");
    }
});
