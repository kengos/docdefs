//! What a read the parser stopped comes back as: the whole [`Refusal`] of each
//! kind, from the read that makes it.

use super::{Place, Refusal, RefusalKind};
use crate::yaml::fault::Fault;
use crate::yaml::limits::Limits;
use crate::yaml::parser::{Read, read};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_saphyr::budget::BudgetBreach;
use std::collections::BTreeMap;

fn tree_refusal(input: &str) -> Refusal {
    read(input, Read::Tree, &Limits::default(), |de| {
        IgnoredAny::deserialize(de)
    })
    .map(|_| ())
    .expect_err("the parser stops the read")
}

fn typed_refusal<T: DeserializeOwned>(input: &str) -> Refusal {
    read(input, Read::Typed, &Limits::default(), |de| {
        T::deserialize(de)
    })
    .map(|_| ())
    .expect_err("the parser stops the read")
}

/// A refusal at `line` and `column` of the parser's own, with no fault.
fn refusal(kind: RefusalKind, line: usize, column: usize, message: &str) -> Refusal {
    Refusal {
        kind,
        fault: None,
        place: Some(Place { line, column }),
        message: message.to_owned(),
    }
}

#[test]
fn a_tree_read_tells_a_local_tag_from_what_cannot_be_read() {
    assert_eq!(
        tree_refusal("a: !x 1"),
        refusal(
            RefusalKind::LocalTag,
            1,
            7,
            "local YAML tags (`!name`) are not supported"
        )
    );
    assert_eq!(
        tree_refusal("a: [1\n"),
        refusal(
            RefusalKind::Unreadable,
            1,
            4,
            "unclosed bracket '[' at line 1, column 4"
        )
    );
}

#[test]
fn a_budget_no_limit_is_named_for_cannot_be_read() {
    // No document reaches one (`parser.rs`), so the read hands the error back.
    let refused = read("[1]", Read::Tree, &Limits::default(), |de| {
        let elsewhere = String::deserialize(de).expect_err("a list is no string");
        Err::<(), _>(serde_saphyr::Error::Budget {
            breach: BudgetBreach::Events { events: 9 },
            location: elsewhere.location().expect("a place"),
        })
    });
    let message = "budget breached: Events { events: 9 } at line 1, column 1";
    assert_eq!(
        refused,
        Err(refusal(RefusalKind::Unreadable, 1, 1, message))
    );
}

#[test]
fn a_typed_read_names_a_number_that_is_not_finite() {
    assert_eq!(
        typed_refusal::<Vec<f64>>("[1, .nan]"),
        refusal(
            RefusalKind::NonFinite,
            1,
            5,
            "the number `.nan` is not finite; NaN and infinity are not allowed"
        )
    );
}

#[test]
fn a_missing_list_or_mapping_says_what_to_write_only_at_a_null() {
    assert_eq!(
        typed_refusal::<BTreeMap<String, Vec<u8>>>("a: ~"),
        refusal(
            RefusalKind::NotAList,
            1,
            4,
            "expected sequence start at line 1, column 4"
        )
    );
    assert_eq!(
        typed_refusal::<BTreeMap<String, Vec<u8>>>("a: ~").at_null(),
        refusal(
            RefusalKind::NotAList,
            1,
            4,
            "a list is needed here, but there is no value (an empty list is `[]`) at line 1, \
             column 4"
        )
    );
    assert_eq!(
        typed_refusal::<Vec<BTreeMap<String, u8>>>("[~]"),
        refusal(
            RefusalKind::NotAMapping,
            1,
            2,
            "expected mapping start at line 1, column 2"
        )
    );
    assert_eq!(
        typed_refusal::<Vec<BTreeMap<String, u8>>>("[~]").at_null(),
        refusal(
            RefusalKind::NotAMapping,
            1,
            2,
            "a mapping is needed here, but there is no value (an empty mapping is `{}`) at line \
             1, column 2"
        )
    );
}

#[test]
fn any_other_refusal_is_the_same_at_a_null() {
    let mismatch = || Refusal {
        fault: Some(Fault::InvalidLength {
            len: 1,
            expected: "an array of length 2".to_owned(),
        }),
        kind: RefusalKind::Mismatch,
        place: None,
        message: "invalid length 1, expected an array of length 2".to_owned(),
    };
    assert_eq!(typed_refusal::<[u8; 2]>("[1]"), mismatch());
    assert_eq!(typed_refusal::<[u8; 2]>("[1]").at_null(), mismatch());
}

#[test]
fn another_thing_the_parser_expected_is_a_mismatch() {
    assert_eq!(
        typed_refusal::<String>("[1]"),
        refusal(
            RefusalKind::Mismatch,
            1,
            1,
            "expected string scalar at line 1, column 1"
        )
    );
}

#[test]
fn a_refusal_with_no_place_is_worded_without_one() {
    let nowhere = Refusal {
        place: None,
        ..refusal(RefusalKind::NotAList, 1, 1, "the parser's own words")
    };
    assert_eq!(
        nowhere.at_null(),
        Refusal {
            kind: RefusalKind::NotAList,
            fault: None,
            place: None,
            message: "a list is needed here, but there is no value (an empty list is `[]`)"
                .to_owned(),
        }
    );
}

#[test]
fn a_typed_refusal_names_the_field_it_is_at_but_not_the_root() {
    let missing = || typed_refusal::<BTreeMap<String, Vec<u8>>>("a: ~");
    assert_eq!(
        missing().at_field("a").message,
        "a: expected sequence start at line 1, column 4"
    );
    assert_eq!(missing().at_field("."), missing());
    let nan = || typed_refusal::<Vec<f64>>("[.nan]");
    assert_eq!(nan().at_field("[0]"), nan());
}
