//! What another crate cannot write about the types that may gain a key or a
//! name in a minor version. Each block that does not compile stands after one
//! that does and differs only in what is refused, since a doctest does not say
//! why it failed to compile.
//!
//! None of the four structs can be built from its fields:
//!
//! ```
//! use docdefs::{Definitions, FormatVariant, LabeledEnumValue, Schema, SchemaType};
//!
//! let _ = Definitions::new();
//! let _ = Schema::new(SchemaType::String);
//! let _ = FormatVariant::new("short");
//! let _ = LabeledEnumValue::new("sent".into(), "Sent");
//! ```
//!
//! ```compile_fail,E0639
//! let _ = docdefs::Definitions { ..docdefs::Definitions::new() };
//! ```
//!
//! ```compile_fail,E0639
//! let _ = docdefs::Schema { ..docdefs::Schema::new(docdefs::SchemaType::String) };
//! ```
//!
//! ```compile_fail,E0639
//! let _ = docdefs::FormatVariant { ..docdefs::FormatVariant::new("short") };
//! ```
//!
//! ```compile_fail,E0639
//! let _ = docdefs::LabeledEnumValue { ..docdefs::LabeledEnumValue::new("sent".into(), "Sent") };
//! ```
//!
//! A `match` over a field type needs an arm for the ones added later:
//!
//! ```
//! use docdefs::FieldType::{self, *};
//!
//! fn known(field_type: FieldType) -> bool {
//!     match field_type {
//!         String | Number | Currency | Datetime | Date | Quantity | Percentage | Boolean
//!         | Image => true,
//!         _ => false,
//!     }
//! }
//! assert!(known(Date));
//! ```
//!
//! ```compile_fail,E0004
//! use docdefs::FieldType::{self, *};
//!
//! fn known(field_type: FieldType) -> bool {
//!     match field_type {
//!         String | Number | Currency | Datetime | Date | Quantity | Percentage | Boolean
//!         | Image => true,
//!     }
//! }
//! assert!(known(Date));
//! ```
