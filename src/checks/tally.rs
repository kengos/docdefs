//! Which findings the caller gets: the first ones, up to a number, and the
//! count of the others.

use super::Finding;

/// What a check found.
///
/// A problem in the document is not a failure of the check, so this is a value
/// and not an `Err`: the caller decides which findings are errors.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct Findings {
    /// The first problems, in the order the check finds them, up to the number
    /// the caller asked for.
    pub reported: Vec<Finding>,
    /// How many problems were found and not reported: 0 when `reported` holds
    /// every one.
    pub unreported: u64,
}

impl Findings {
    /// Whether there is no problem at all, reported or not.
    pub fn is_empty(&self) -> bool {
        self.reported.is_empty() && self.unreported == 0
    }
}

/// Keeps findings while there is room for them, and counts the others.
pub(super) struct Tally {
    room: usize,
    findings: Findings,
}

impl Tally {
    /// Nothing is set aside for `keep` findings: it may be any number.
    pub fn new(keep: usize) -> Self {
        Self {
            room: keep,
            findings: Findings {
                reported: Vec::new(),
                unreported: 0,
            },
        }
    }

    /// How many more findings are reported.
    pub fn room(&self) -> usize {
        self.room
    }

    /// Counts one problem. `finding` is called only when it is reported.
    pub fn add(&mut self, finding: impl FnOnce() -> Finding) {
        if self.room > 0 {
            self.room -= 1;
            self.findings.reported.push(finding());
        } else {
            self.leave_out(1);
        }
    }

    /// Counts `problems` that are not reported.
    pub fn leave_out(&mut self, problems: u64) {
        self.findings.unreported = self.findings.unreported.saturating_add(problems);
    }

    pub fn finish(self) -> Findings {
        self.findings
    }
}
