//! `definitions`: the YAML reader, the schema's own depth and node caps, and
//! the checks that walk the schema.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok((defs, _nulls)) = docdefs::parse_definitions(text)
    {
        docdefs::check_definitions(&defs, &mut |_| ());
        docdefs::check_params(&defs, &serde_json::json!({}), &mut |_| ());
    }
});
