//! The check of a definitions schema on its own: declarations that have no
//! effect.

use super::Finding;
use super::key::finding_key;
use super::tally::{Findings, Tally};
use crate::definitions::{Definitions, FieldType, Schema};
use crate::yaml::trail::Trail;

/// Checks what a definitions schema declares, on its own: one finding per
/// leaf whose KNOWN semantic `format` sits on a base type it does not apply
/// to (`format: currency` on a string, …), and one per leaf whose `enum`
/// labels its field type cannot show. Unknown format values are generation
/// hints and stay silent.
///
/// The first `keep` problems are in [`Findings::reported`], and the rest are
/// counted in [`Findings::unreported`].
///
/// ```
/// use docdefs::{check_definitions, parse_definitions};
///
/// let defs = parse_definitions(
///     "type: object\nproperties:\n  total: { type: string, format: currency }\n",
/// )?;
/// let findings = check_definitions(&defs, 100);
/// assert_eq!(findings.reported.len(), 1);
/// assert_eq!(findings.unreported, 0);
/// # Ok::<(), docdefs::Error>(())
/// ```
pub fn check_definitions(defs: &Definitions, keep: usize) -> Findings {
    let mut trail = Trail::default();
    let mut tally = Tally::new(keep);
    for (name, schema) in &defs.properties {
        trail.push_key(name);
        definitions_node(&mut trail, schema, &mut tally);
        trail.pop();
    }
    tally.finish()
}

fn definitions_node<'a>(trail: &mut Trail<'a>, schema: &'a Schema, tally: &mut Tally) {
    let (field_type, ignored) = schema.mapped();
    if ignored {
        tally.add(|| Finding::FormatIgnored {
            key: finding_key(trail),
            format: schema.format.clone().unwrap_or_default(),
            schema_type: schema.schema_type,
        });
    }
    // Labels are display words for a plain text value; every other field
    // type is shown through a format of its own (a date pattern, a currency
    // variant), which has no place to put them. Report rather than drop
    // silently — an authored label that never appears is a standing lie.
    let labeled = schema
        .enum_values
        .as_deref()
        .unwrap_or_default()
        .iter()
        .any(|entry| entry.label().is_some());
    if labeled && field_type != FieldType::String {
        tally.add(|| Finding::EnumLabelsIgnored {
            key: finding_key(trail),
            field_type,
        });
    }
    for (name, child) in &schema.properties {
        trail.push_key(name);
        definitions_node(trail, child, tally);
        trail.pop();
    }
    if let Some(items) = &schema.items {
        definitions_node(trail, items, tally);
    }
}
