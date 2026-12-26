//! `check`: params checked against a schema, both from the input: the schema, a
//! line `---`, and the params. The findings within a limit are the first of all
//! of them, and the rest are counted.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data)
        && let Some((defs, params)) = text.split_once("\n---\n")
        && let Ok(defs) = docdefs::parse_definitions(defs)
        && let Ok(params) = docdefs::parse_params(params)
    {
        let mut all = Vec::new();
        #[allow(deprecated)]
        docdefs::check_params(&defs, &params, &mut |finding| all.push(finding));

        // From none to one more than there are.
        let keep = data.len() % (all.len() + 2);
        let mut first = Vec::new();
        let checked = docdefs::check_params_within(&defs, &params, keep, &mut |finding| {
            first.push(finding);
        });
        let reported = keep.min(all.len());
        assert_eq!(first, all[..reported]);
        assert_eq!(checked.unreported, (all.len() - reported) as u64);
    }
});
