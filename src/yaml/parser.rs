//! The parser crate, configured once: every read of the door (the tree and
//! the typed read) goes through [`read`], so both see the same YAML.
//!
//! What the settings decide, beside the door's own refusals:
//!
//! - an alias replays at most [`MAX_ALIAS_EVENTS`] events in the whole
//!   document, however large the document is;
//! - only `true` and `false` (also `True`, `TRUE`, …) are booleans: `yes` and
//!   `on` stay strings;
//! - `<<` is an ordinary key, not a merge;
//! - a tag the parser does not know (a local `!name`) is refused;
//! - a NaN or an infinity reaches the tree's visitor, which refuses it with
//!   its path. The typed read refuses one itself, because a few spellings
//!   (`+.nan`) are a string in the tree and a NaN only for a number field;
//! - a duplicate key reaches the visitor too, which refuses it with its path;
//! - what the document holds in all is bounded: the content under its anchors
//!   ([`MAX_ANCHORED_EVENTS`], [`MAX_ANCHORED_TEXT_BYTES`]), its text
//!   ([`MAX_TEXT_BYTES`]) and its nodes ([`MAX_NODES`]). [`limit_reason`]
//!   words the refusal;
//! - the parser's other budgets sit at or above what a document inside
//!   [`MAX_INPUT_BYTES`] can hold, so they never refuse a document the door's
//!   checks would read. One exception: in a typed read the parser counts a
//!   newtype struct as a level of nesting.

use super::{MAX_ALIAS_EVENTS, MAX_DEPTH, MAX_INPUT_BYTES};
use serde_saphyr::budget::BudgetBreach;
use serde_saphyr::{DuplicateKeyPolicy, MergeKeyPolicy, NonFiniteFloatPolicy, Options};

/// A few levels more than the door allows, so the door's refusal, with its
/// path, is the one that fires.
const PARSER_DEPTH: usize = MAX_DEPTH + 8;

/// How many events the parser may copy to keep the content of anchors: a
/// value, a key, and the start and the end of a list or a mapping are one
/// each, for every anchor they are under. Twice [`MAX_ALIAS_EVENTS`]: a
/// document that uses every anchor it has and is over this is over that limit
/// too, so only one with unused anchors is refused for this alone.
const MAX_ANCHORED_EVENTS: usize = 200_000;

/// How many bytes of text a document may hold: keys and values with its
/// aliases expanded, and expanded standard tags once where they are written.
const MAX_TEXT_BYTES: usize = MAX_INPUT_BYTES;

/// How many bytes of text the parser may copy to keep the content of anchors:
/// text it built anew (an escape, a folded line, a block scalar) and expanded
/// tags, for every anchor they are under.
const MAX_ANCHORED_TEXT_BYTES: usize = MAX_INPUT_BYTES;

/// How many keys, values, lists and mappings a document may hold, with its
/// aliases expanded.
const MAX_NODES: usize = 4_000_000;

/// Why the parser refused a document over one of the limits above; `None` for
/// any other error.
#[expect(
    clippy::disallowed_types,
    reason = "the door itself: the parser's error is read for the limit it names"
)]
pub(super) fn limit_reason(err: &serde_saphyr::Error) -> Option<String> {
    match err.budget_breach() {
        Some(BudgetBreach::RecordedAnchorEvents { .. }) => Some(format!(
            "the anchors (&name) of the document hold more than {MAX_ANCHORED_EVENTS} values in \
             all; anchor less content, or remove the anchors that no alias uses"
        )),
        Some(BudgetBreach::ScalarBytes { .. }) => Some(format!(
            "the text of the document, aliases expanded, is over {MAX_TEXT_BYTES} bytes in all"
        )),
        Some(BudgetBreach::RecordedAnchorBytes { .. }) => Some(format!(
            "the text under the anchors (&name) of the document is over \
             {MAX_ANCHORED_TEXT_BYTES} bytes in all"
        )),
        Some(BudgetBreach::Nodes { .. }) => Some(format!(
            "the document holds more than {MAX_NODES} keys, values, lists and mappings in all, \
             aliases expanded"
        )),
        _ => None,
    }
}

/// The parser's configuration.
fn options(which: Read) -> Options {
    let non_finite = match which {
        Read::Tree => NonFiniteFloatPolicy::PassThrough,
        Read::Typed => NonFiniteFloatPolicy::RejectAlways,
    };
    serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_depth: PARSER_DEPTH,
            max_events: MAX_INPUT_BYTES,
            max_nodes: MAX_NODES,
            max_aliases: MAX_INPUT_BYTES,
            max_anchors: MAX_INPUT_BYTES,
            max_recorded_anchor_events: MAX_ANCHORED_EVENTS,
            max_recorded_anchor_bytes: MAX_ANCHORED_TEXT_BYTES,
            max_total_scalar_bytes: MAX_TEXT_BYTES,
            // One anchor referenced many times is how one style is shared;
            // the total below is the bound.
            enforce_alias_anchor_ratio: false,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: MAX_ALIAS_EVENTS,
            max_replay_stack_depth: PARSER_DEPTH,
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
pub(super) enum Read {
    Tree,
    Typed,
}

/// Runs `f` against a deserializer over `input`.
#[expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the door itself: the one place the parser reads a document"
)]
pub(super) fn read<'de, R>(
    input: &'de str,
    which: Read,
    f: impl for<'e> FnOnce(serde_saphyr::Deserializer<'de, 'e>) -> Result<R, serde_saphyr::Error>,
) -> Result<R, serde_saphyr::Error> {
    serde_saphyr::with_deserializer_from_str_with_options(input, options(which), f)
}
