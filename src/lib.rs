//! Reads and checks `definitions.yml`, a data dictionary written as an
//! OpenAPI-style schema, and `params.json`, the data that fills it.
//!
//! - [`parse_definitions`] and [`parse_params`] read the two documents, from
//!   YAML or JSON.
//! - [`check_definitions`] and [`check_params_within`] report what is wrong with a
//!   schema, or with params against it, as typed [`Finding`]s. They word
//!   nothing: how a finding is shown is the caller's.
//! - [`yaml`] is the reader underneath: YAML (and JSON) from an untrusted
//!   source, bounded in size, depth, alias expansion and what it holds in
//!   all.
//! - [`yaml::Limits`] and [`SchemaLimits`] set those bounds and the ones of a
//!   schema, for the functions whose names end in `_with`. A document over one
//!   is an [`Error::OverLimit`], and [`Limit`] names it.
//! - [`Echo`] is a bounded quotation of untrusted text, free of control and
//!   bidirectional characters. [`Error`] and [`yaml::YamlError`] quote only
//!   through it.
//!
//! ```
//! use docdefs::{Finding, check_params_within, parse_definitions, parse_params};
//!
//! let defs = parse_definitions(
//!     "type: object\nrequired: [code]\nproperties:\n  code: { type: string }\n",
//! )?;
//! let params = parse_params(r#"{ "cod": "A-1" }"#)?;
//!
//! let mut found = Vec::new();
//! // At most 100 findings; the rest are counted.
//! let checked = check_params_within(&defs, &params, 100, &mut |finding| found.push(finding));
//! assert_eq!(checked.unreported, 0);
//! assert_eq!(
//!     found,
//!     [
//!         Finding::MissingRequired { key: "code".into() },
//!         Finding::UnknownKey { key: "cod".into() },
//!     ]
//! );
//! # Ok::<(), docdefs::Error>(())
//! ```
//!
//! The `schema` feature derives `schemars::JsonSchema` for the types of
//! `definitions.yml`. Its schemars version is part of this crate's API.

mod checks;
mod definitions;
mod echo;
mod error;
#[doc(hidden)]
pub mod internal;
mod limit;
mod params;
mod read;
#[cfg(feature = "schema")]
mod schema;
pub mod yaml;

#[allow(deprecated)]
pub use checks::check_params;
pub use checks::{
    Bound, Checked, Counted, Finding, MAX_FINDING_KEY, Report, check_definitions,
    check_params_within,
};
pub use definitions::{
    Definitions, EnumEntry, FieldType, FormatVariant, LabeledEnumValue, MAX_DISPLAY_FORMATS,
    MAX_ENUM_VALUES, MAX_KEY_PATH, MAX_SCHEMA_DEPTH, MAX_SCHEMA_NODES, Schema, SchemaLimits,
    SchemaType, parse_definitions, parse_definitions_with, read_definitions, read_definitions_with,
};
pub use echo::{Echo, MAX_ECHO, MAX_INLINE_ECHO, MAX_MESSAGE, sanitize, sanitize_marked};
pub use error::{Error, Reason};
pub use limit::{Limit, LimitError};
pub use params::{is_blank, parse_params, parse_params_with, resolve_path};

/// The README's example, compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
