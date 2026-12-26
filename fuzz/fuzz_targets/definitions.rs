//! `definitions`: the YAML reader, the schema's own depth and node caps, and
//! the checks that walk the schema.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok(defs) = docdefs::parse_definitions(text)
    {
        docdefs::check_definitions(&defs, &mut |_| ());
        let _ = docdefs::check_params_within(&defs, &serde_json::json!({}), 10, &mut |_| ());
    }
});
