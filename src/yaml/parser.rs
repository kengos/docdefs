//! The parser crate, configured once: every read of the door (the tree and
//! the typed read) goes through [`read`], so both see the same YAML.
//!
//! A read that stops comes back as a [`Refusal`]: the parser's own error type
//! does not leave this module.
//!
//! What the settings decide, beside the door's own refusals:
//!
//! - an alias replays at most [`Limits::alias_events`] events in the whole
//!   document, however large the document is;
//! - only `true` and `false` (also `True`, `TRUE`, …) are booleans: `yes` and
//!   `on` stay strings;
//! - `<<` is an ordinary key, not a merge;
//! - a tag the parser does not know (a local `!name`) is refused;
//! - a NaN or an infinity reaches the tree's visitor, which refuses it with
//!   its path. The typed read refuses one itself, because a few spellings
//!   (`+.nan`) are a string in the tree and a NaN only for a number field;
//! - a duplicate key reaches the visitor too, which refuses it with its path;
//! - what the document holds in all is bounded by the [`Limits`] of the read:
//!   the content under its anchors ([`Limits::anchored_values`],
//!   [`Limits::anchored_text_bytes`]), its text ([`Limits::text_bytes`]) and
//!   its nodes ([`Limits::nodes`]). `refusal/breach.rs` names and words the
//!   limit;
//! - the parser's counts of events, aliases and anchors have no limit: the size
//!   of the input, the nodes and the replayed events bound them. A limit that
//!   followed the size of the input would refuse a small document, which can
//!   have more events than bytes;
//! - in a typed read the parser counts a newtype struct as a level of nesting,
//!   so its depth can refuse a document the door's own would read.

use super::limits::Limits;
use serde_saphyr::{DuplicateKeyPolicy, MergeKeyPolicy, NonFiniteFloatPolicy, Options};

pub(super) use refusal::{Place, Refusal, RefusalKind};

/// The parser's configuration for the read `which` under `limits`.
pub(super) fn options(which: Read, limits: &Limits) -> Options {
    let non_finite = match which {
        Read::Tree => NonFiniteFloatPolicy::PassThrough,
        Read::Typed => NonFiniteFloatPolicy::RejectAlways,
    };
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_depth: limits.parser_depth(),
            max_events: usize::MAX,
            max_nodes: limits.nodes(),
            max_aliases: usize::MAX,
            max_anchors: usize::MAX,
            max_recorded_anchor_events: limits.anchored_values(),
            max_recorded_anchor_bytes: limits.anchored_text_bytes(),
            max_total_scalar_bytes: limits.text_bytes(),
            // One anchor referenced many times is how one style is shared;
            // the total below is the bound.
            enforce_alias_anchor_ratio: false,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: limits.alias_events(),
            max_replay_stack_depth: limits.parser_depth(),
        },
        strict_booleans: true,
        merge_keys: MergeKeyPolicy::AsOrdinary,
        reject_unsupported_tags: true,
        non_finite_float_policy: non_finite,
        duplicate_keys: DuplicateKeyPolicy::LastWins,
        with_snippet: false,
    }
}

/// Which read of the door is running.
#[derive(Clone, Copy)]
pub(super) enum Read {
    Tree,
    Typed,
}

/// Runs `f` against a deserializer over `input`, under `limits`.
#[expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the door itself: the one place the parser reads a document"
)]
pub(super) fn read<'de, R>(
    input: &'de str,
    which: Read,
    limits: &Limits,
    f: impl for<'e> FnOnce(serde_saphyr::Deserializer<'de, 'e>) -> Result<R, serde_saphyr::Error>,
) -> Result<R, Refusal> {
    serde_saphyr::with_deserializer_from_str_with_options(input, options(which, limits), f)
        .map_err(|err| Refusal::new(&err, which, limits))
}

mod refusal;
