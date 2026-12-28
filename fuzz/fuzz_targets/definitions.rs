//! `definitions`: the YAML reader, the schema's own depth and node caps, and
//! the checks that walk the schema.
#![no_main]

use docdefs::Schema;
use libfuzzer_sys::fuzz_target;
use std::collections::BTreeMap;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok(defs) = docdefs::parse_definitions(text)
    {
        limits_hold(&defs.properties, None);
        docdefs::check_definitions(&defs, &mut |_| ());
        let _ = docdefs::check_params_within(&defs, &serde_json::json!({}), 10, &mut |_| ());
    }
});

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
