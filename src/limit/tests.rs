//! The name of every limit, and the limit whose number decides it. What a
//! document over each one is refused with, when a caller sets it, is in
//! `settable.rs`.

mod settable;

use super::Limit;

#[test]
fn every_limit_has_its_name_and_the_limit_that_decides_it() {
    for (limit, name, setting) in [
        (Limit::InputBytes, "input_bytes", Limit::InputBytes),
        (Limit::Depth, "depth", Limit::Depth),
        (Limit::Nodes, "nodes", Limit::Nodes),
        (Limit::AliasEvents, "alias_events", Limit::AliasEvents),
        (Limit::TextBytes, "text_bytes", Limit::InputBytes),
        (
            Limit::AnchoredTextBytes,
            "anchored_text_bytes",
            Limit::InputBytes,
        ),
        (Limit::AnchoredValues, "anchored_values", Limit::AliasEvents),
        (Limit::SchemaDepth, "schema_depth", Limit::SchemaDepth),
        (Limit::SchemaNodes, "schema_nodes", Limit::SchemaNodes),
        (Limit::EnumValues, "enum_values", Limit::EnumValues),
        (
            Limit::DisplayFormats,
            "display_formats",
            Limit::DisplayFormats,
        ),
        (Limit::KeyPath, "key_path", Limit::KeyPath),
    ] {
        assert_eq!(limit.as_str(), name);
        assert_eq!(limit.setting(), setting, "{name}");
    }
}
