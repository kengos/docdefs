//! The input-size bound at the `definitions` door.
//! These cases need a `MAX_INPUT_BYTES`-sized fixture.

use super::*;

#[test]
fn a_definitions_document_at_the_cap_is_still_parsed() {
    // The other half of the boundary pair, per door: the admitted maximum
    // must WORK, not merely avoid the refusal. Without it, a cap that is
    // one byte too tight rejects a legal document and every "is it
    // refused?" test still passes.
    let doc = "version: 0.2.0\ntype: object\nproperties:\n  a: { type: string }\n";
    let defs = format!(
        "{doc}{}",
        "#".repeat(crate::yaml::MAX_INPUT_BYTES - doc.len())
    );
    assert_eq!(defs.len(), crate::yaml::MAX_INPUT_BYTES);
    parse_definitions(&defs).expect("the admitted maximum must parse");
}

#[test]
fn an_oversize_definitions_document_is_refused_before_the_parse() {
    let oversize = format!(
        "fields: [unterminated\n{}",
        "#".repeat(crate::yaml::MAX_INPUT_BYTES)
    );
    let err = parse_definitions(&oversize).expect_err("must refuse");
    assert!(
        matches!(
            err,
            Error::TooLarge {
                what: "definitions",
                ..
            }
        ),
        "got: {err:?}"
    );
}
