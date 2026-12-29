//! The property of the `params` fuzz target, which includes this file: under any
//! limits, params are what they are under the default ones or are over a limit,
//! what is read lies inside the limits, and what is refused over one does not where
//! that can be counted.

use crate::limits::{Draw, Held, Outcome, assert_same, document, is_over, is_raised, most};
use docdefs::yaml::Limits;
use docdefs::{Error, parse_params, parse_params_with, resolve_path};

/// Reads `text` under the default limits, and under the limits drawn from it for
/// `round`, and panics when the property does not hold.
pub fn check(text: &str, round: u64) -> Outcome {
    let expected = parse_params(text);
    assert_same(
        &parse_params_with(text, &Limits::default()),
        &expected,
        "the default limits",
    );
    if let Ok(value) = &expected {
        // Resolution walks the parsed tree; parsing alone would leave that
        // unfuzzed.
        let _ = resolve_path(value, "a.b.c");
    }

    let limits = document(&mut Draw::new(text, round), text);
    let read = parse_params_with(text, &limits);
    if let Err(Error::OverLimit {
        limit, most: given, ..
    }) = &read
    {
        assert_eq!(Some(*given), most(&limits, *limit), "{read:?}, {limits:?}");
        if let Ok(value) = &expected {
            let held = Held::of(value);
            let over = is_over(&limits, *limit, text, &held);
            assert_ne!(over, Some(false), "{read:?}, {held:?}, {limits:?}");
        }
        return Outcome::Over(*limit);
    }
    match &expected {
        Err(refusal) if is_raised(&limits, refusal) => {}
        _ => assert_same(&read, &expected, &format!("{limits:?}")),
    }
    let Ok(value) = read else {
        return Outcome::Refused;
    };
    assert!(text.len() <= limits.input_bytes(), "{limits:?}");
    let held = Held::of(&value);
    // An input with no document in it reads as null and holds no node.
    if !value.is_null() {
        assert!(held.nodes <= limits.nodes(), "{held:?}, {limits:?}");
    }
    assert!(held.depth <= limits.depth(), "{held:?}, {limits:?}");
    assert!(held.text <= limits.input_bytes(), "{held:?}, {limits:?}");
    Outcome::Read
}
