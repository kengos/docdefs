//! How a finding's key is written: with a `.` before every key but the first,
//! and up to [`MAX_FINDING_KEY`] characters.

use crate::yaml::trail::Trail;

/// The most characters of a key a [`Finding`](crate::Finding) spells. A longer
/// key is cut there and followed by `…`, which is not counted.
pub const MAX_FINDING_KEY: usize = 1000;

/// The key of a finding at `trail`, with a `.` before every key but the first
/// segment's: `.a` is the key `a` inside an empty key.
pub(super) fn finding_key(trail: &Trail<'_>) -> String {
    trail.spell_with(MAX_FINDING_KEY, |position, _| position > 0)
}

#[cfg(test)]
mod tests;
