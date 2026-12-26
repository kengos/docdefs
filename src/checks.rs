//! The checks of a definitions schema and of params against it.
//!
//! Each check reports what it found as a [`Finding`], and the caller decides
//! how to say it. A finding goes to the caller as it is made rather than into
//! a list, so a hostile params document that breaks the schema at every key is
//! not held in memory twice.

mod definitions;
mod finding;
mod params;
#[cfg(test)]
mod tests;

pub use crate::yaml::trail::MAX_FINDING_KEY;
pub use definitions::check_definitions;
pub use finding::{Bound, Counted, Finding};
pub use params::check_params;

/// Receives each finding, in the order the checks make them.
pub type Report<'a> = &'a mut dyn FnMut(Finding);
