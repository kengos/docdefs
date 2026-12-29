//! Where the `.` goes in a finding's key. What it is cut to is tested through
//! the checks, in `checks/tests/key_length.rs`.

use super::finding_key;
use crate::yaml::trail::Trail;

#[test]
fn a_finding_s_spelling_puts_a_dot_before_every_key_but_the_first() {
    let mut trail = Trail::default();
    assert_eq!(finding_key(&trail), "");
    trail.push_key("");
    assert_eq!(finding_key(&trail), "");
    trail.push_key("a");
    trail.push_index(3);
    trail.push_key("");
    trail.push_key("b");
    assert_eq!(finding_key(&trail), ".a[3]..b");
}
