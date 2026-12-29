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

/// What a check found.
#[must_use]
#[derive(Debug, Default)]
pub struct Findings {
    /// The first ones, up to the number the caller keeps.
    pub reported: Vec<Finding>,
    /// How many more there are.
    pub unreported: u64,
}

impl Findings {
    /// Passes the reported findings to `report`, in order.
    pub fn pass_to(self, report: Report<'_>) -> Checked {
        self.reported.into_iter().for_each(report);
        Checked {
            unreported: self.unreported,
        }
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
            findings: Findings::default(),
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
