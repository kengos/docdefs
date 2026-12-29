//! The checks of a definitions schema and of params against it.
//!
//! Each check returns [`Findings`], and the caller decides how to say them. It
//! reports up to a number of findings and counts the rest, so a hostile params
//! document that breaks the schema at every key is not held in memory twice.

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
