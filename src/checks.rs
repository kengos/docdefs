//! The checks of a definitions schema and of params against it.
//!
//! Each check returns [`Findings`], and the caller decides how to say them. It
//! reports up to the number of findings the caller gives and only counts the
//! rest, so what a check holds in memory is set by that number and not by a
//! hostile params document that breaks the schema at every key.

mod definitions;
mod finding;
mod key;
mod params;
mod tally;
#[cfg(test)]
mod tests;

pub use definitions::check_definitions;
pub use finding::{Bound, Counted, Finding};
pub use key::MAX_FINDING_KEY;
pub use params::check_params;
pub use tally::Findings;
