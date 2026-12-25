//! `check`: params checked against a schema, both from the input: the schema, a
//! line `---`, and the params.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Some((defs, params)) = text.split_once("\n---\n")
        && let Ok(defs) = docdefs::parse_definitions(defs)
        && let Ok(params) = docdefs::parse_params(params)
    {
        docdefs::check_params(&defs, &params, &mut |_| ());
    }
});
