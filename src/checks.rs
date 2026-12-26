//! The checks of a definitions schema and of params against it.
//!
//! Each check reports what it found as a [`Finding`], and the caller decides
//! how to say it. A finding goes to the caller as it is made rather than into
//! a list, so a hostile params document that breaks the schema at every key is
//! not held in memory twice. The check of params reports up to a number of
//! findings and counts the rest.

mod definitions;
mod finding;
mod params;
mod tally;
#[cfg(test)]
mod tests;

pub use crate::yaml::trail::MAX_FINDING_KEY;
pub use definitions::check_definitions;
pub use finding::{Bound, Counted, Finding};
#[allow(deprecated)]
pub use params::check_params;
pub use params::check_params_within;
pub use tally::Checked;

/// Receives each finding, in the order the checks make them.
pub type Report<'a> = &'a mut dyn FnMut(Finding);
