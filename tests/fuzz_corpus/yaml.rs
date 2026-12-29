//! The property of the `yaml` fuzz target, which includes this file: a document
//! that is read, written out and read again is the same tree.

use docdefs::yaml::{self, YamlError, YamlErrorKind};

/// How far a text went through the read, the write and the read back.
#[derive(Debug, PartialEq, Eq)]
pub enum Trip {
    /// The first read refused it.
    Refused,
    /// The text written is over a limit of the reader.
    Outgrown(Limit),
    /// The text written reads as the same tree.
    Whole,
}

/// A limit the text written can be over when the text it came from is not.
#[derive(Debug, PartialEq, Eq)]
pub enum Limit {
    /// The size of the input. Writing expands the aliases, indents and spells a
    /// scalar in another way (`~` as `null`, a character as an escape).
    InputBytes,
    /// The text of all scalars. Writing spells a number or a null longer (`1e9`
    /// as `1000000000.0`).
    TextBytes,
}

/// Reads `text`, writes its tree and reads that back, and reads the tree as a
/// JSON value. Panics when the tree cannot be written or read as a JSON value,
/// when the tree read back is another one (the sign of a zero counts), or when
/// it is refused for anything but a [`Limit`].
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

/// The limit `written` was refused for, when it is one it can be over.
///
/// It cannot be over any other. Its nodes and its depth are those of the tree,
/// which the first read counted with the aliases expanded, and it has no
/// anchor, alias or tag.
fn limit_of(refusal: &YamlError, written: &str) -> Option<Limit> {
    let text_bytes = "the text of the document, aliases expanded, is over 16777216 bytes in all ";
    match refusal.kind {
        YamlErrorKind::TooLarge if written.len() > 16 * 1024 * 1024 => Some(Limit::InputBytes),
        YamlErrorKind::Syntax if refusal.message.starts_with(text_bytes) => Some(Limit::TextBytes),
        _ => None,
    }
}
