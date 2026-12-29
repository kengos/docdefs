//! The path spelling: the one every pass-1 walk reported before it kept a
//! trail, for a root key, an empty key, a root index and an ancestor's mark; and
//! the spelling with a limit and a rule for the `.` that the caller gives.

use super::Trail;

#[test]
fn a_trail_spells_the_dotted_and_indexed_path() {
    let mut trail = Trail::default();
    assert_eq!(trail.spell(), "");
    trail.push_index(2);
    trail.push_key("a");
    let mark = trail.depth();
    trail.push_key("");
    trail.push_key("b");
    trail.push_index(0);
    assert_eq!(trail.spell(), "[2].a..b[0]");
    assert_eq!(trail.spell_to(mark), "[2].a");
    trail.pop();
    trail.pop();
    assert_eq!(trail.spell(), "[2].a.");
}

#[test]
fn a_root_key_is_spelled_without_a_leading_dot() {
    let mut trail = Trail::default();
    trail.push_key("");
    trail.push_key("x");
    assert_eq!(trail.spell(), "x");
}

#[test]
fn a_caller_gives_the_limit_and_the_rule_for_the_dot() {
    let mut trail = Trail::default();
    trail.push_key("ab");
    trail.push_index(3);
    trail.push_key("c");
    let everywhere = |limit| trail.spell_with(limit, |_, _| true);
    assert_eq!(everywhere(0), "…");
    assert_eq!(everywhere(2), ".a…");
    assert_eq!(everywhere(3), ".ab…");
    assert_eq!(everywhere(7), ".ab[3].…");
    assert_eq!(everywhere(8), ".ab[3].c");
    assert_eq!(trail.spell_with(8, |_, _| false), "ab[3]c");
}

#[test]
fn the_rule_for_the_dot_sees_the_position_and_what_is_spelled() {
    let mut trail = Trail::default();
    trail.push_key("");
    trail.push_index(0);
    trail.push_key("a");
    trail.push_key("b");
    let seen = std::cell::RefCell::new(Vec::new());
    let spelled = trail.spell_with(usize::MAX, |position, so_far| {
        seen.borrow_mut().push((position, so_far.to_owned()));
        position == 3
    });
    assert_eq!(spelled, "[0]a.b");
    assert_eq!(
        seen.into_inner(),
        [
            (0, String::new()),
            (2, "[0]".to_owned()),
            (3, "[0]a".to_owned()),
        ]
    );
}
