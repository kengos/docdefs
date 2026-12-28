//! Which findings the caller gets: the first ones, up to a number, and the
//! count of the others.

use super::{Finding, Report};

/// What a check left out.
#[must_use]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    /// How many problems were found and not reported: 0 when every one was
    /// reported.
    pub unreported: u64,
}

/// Reports findings while there is room for them, and counts the others.
pub(super) struct Tally<'r> {
    room: usize,
    unreported: u64,
    report: Report<'r>,
}

impl<'r> Tally<'r> {
    pub fn new(keep: usize, report: Report<'r>) -> Self {
        Self {
            room: keep,
            unreported: 0,
            report,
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
            (self.report)(finding());
        } else {
            self.leave_out(1);
        }
    }

    /// Counts `problems` that are not reported.
    pub fn leave_out(&mut self, problems: u64) {
        self.unreported = self.unreported.saturating_add(problems);
    }

    pub fn finish(self) -> Checked {
        Checked {
            unreported: self.unreported,
        }
    }
}
