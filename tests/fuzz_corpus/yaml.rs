//! The property of the `yaml` fuzz target, which includes this file: a document
//! that is read, written out and read again is the same tree.

use docdefs::Limit;
use docdefs::yaml::{self, YamlError};

/// How far a text went through the read, the write and the read back.
#[derive(Debug, PartialEq, Eq)]
pub enum Trip {
    /// The first read refused it.
    Refused,
    /// The text written is over a limit of the reader that the text it came
    /// from is not. See [`limit_of`].
    Outgrown(Limit),
    /// The text written reads as the same tree.
    Whole,
}

/// Reads `text`, writes its tree and reads that back, and reads the tree as a
/// JSON value. Panics when the tree cannot be written or read as a JSON value,
/// when the tree read back is another one (the sign of a zero counts), or when
/// it is refused for anything but a limit it can be over.
pub fn round_trip(text: &str) -> Trip {
    let Ok(document) = yaml::parse(text) else {
        return Trip::Refused;
    };
    let tree = document.into_tree();
    if let Err(error) = yaml::from_value::<serde_json::Value>(&tree) {
        panic!("{error:?}, reading the tree as a JSON value: {tree:?}");
    }
    let written = match yaml::to_string(&tree) {
        Ok(written) => written,
        Err(error) => panic!("{error:?}, writing {tree:?}"),
    };
    match yaml::parse(&written) {
        Ok(back) => {
            assert_eq!(back.tree(), &tree, "written as:\n{written}");
            // `-0.0 == 0.0`, so the trees are also compared as they print.
            assert_eq!(
                format!("{:?}", back.tree()),
                format!("{tree:?}"),
                "written as:\n{written}"
            );
            Trip::Whole
        }
        Err(refusal) => match limit_of(&refusal, &written) {
            Some(limit) => Trip::Outgrown(limit),
            None => panic!("{refusal:?}, for what was written:\n{written}"),
        },
    }
}

/// The limit `written` was refused for, when it is one of the two it can be
/// over:
///
/// - the size of the input. Writing expands the aliases, indents and spells a
///   scalar in another way (`~` as `null`, a character as an escape);
/// - the text of all scalars. Writing spells a number or a null longer (`1e9`
///   as `1000000000.0`).
///
/// It cannot be over any other. Its nodes and its depth are those of the tree,
/// which the first read counted with the aliases expanded, and it has no
/// anchor, alias or tag.
///
/// The size is known here, so `written` must be over it and not only be refused
/// for it. The text of the scalars is not, so the refusal is taken at its word.
pub fn limit_of(refusal: &YamlError, written: &str) -> Option<Limit> {
    const MOST: usize = 16 * 1024 * 1024;
    let over = refusal.over?;
    let can_be = match over.limit {
        Limit::InputBytes => written.len() > MOST && over.given == Some(written.len()),
        Limit::TextBytes => over.given.is_none(),
        _ => false,
    };
    (can_be && over.most == MOST).then_some(over.limit)
}
