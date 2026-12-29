//! Where today's parse doors place an error on a broken document, recorded
//! as one golden file so a change of YAML parser shows up as a diff of it.
//!
//! Every `.yml` file under `cases/` is a definitions or params document (the
//! file-name prefix picks the door), broken or at an edge a parser could read differently. `expected.txt` holds what its public entry
//! point reports: `ok` for a document it accepts (with the JSON a params
//! document was read as), and otherwise the error variant with every field it
//! has: the limit or the reason by name, the path, the line and column, and the
//! message. The record is of what the doors DO, not of what they should do: a case whose
//! position is poor today is still recorded as it is.
//!
//! A deliberate change to a parse error rewrites `expected.txt`. On a
//! mismatch the test prints the whole actual record, which replaces the file
//! as it stands, and the review reads the file's diff.

use docdefs::{
    Error, SchemaLimits, parse_definitions, parse_definitions_with, parse_params,
    parse_params_with, yaml,
};
use std::path::{Path, PathBuf};

fn suite_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/parse_positions")
}

/// Every case as `(file name, text)`, in file-name order.
fn cases() -> Vec<(String, String)> {
    // Only `.yml` files are cases, so a file a tool drops beside them (an
    // editor's swap file, `.DS_Store`) is not read as one.
    let mut cases: Vec<(String, String)> = std::fs::read_dir(suite_dir().join("cases"))
        .expect("the cases directory")
        .map(|entry| entry.expect("a case entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a UTF-8 case");
            (file_name(&path), text)
        })
        .collect();
    cases.sort();
    cases
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .expect("a file name")
        .to_string_lossy()
        .into_owned()
}

/// The door a case goes through, by its file-name prefix. Params accepted
/// are recorded as the JSON they were read as, since how a scalar is read
/// (`yes`, `017`, `<<`) is exactly what a different parser could change.
fn parse(name: &str, text: &str) -> Result<Option<String>, Error> {
    match name.split('-').next() {
        Some("definitions") => parse_definitions(text).map(|_| None),
        Some("params") => parse_params(text).map(|json| Some(json.to_string())),
        _ => panic!("{name}: a case is named after its door (definitions-, params-)"),
    }
}

/// A path as the record holds it. An empty one would end the line in a space,
/// which an editor trims and the comparison then reads as a change.
fn shown(path: &str) -> &str {
    if path.is_empty() { "(empty)" } else { path }
}

/// One case's record: `ok` (with what params were read as), or the error's
/// variant and every field it carries.
fn record(name: &str, result: &Result<Option<String>, Error>) -> String {
    let err = match result {
        Ok(None) => return format!("## {name}\nok\n"),
        Ok(Some(read_as)) => return format!("## {name}\nok {read_as}\n"),
        Err(err) => err,
    };
    let body = match err {
        Error::Syntax {
            what,
            line,
            column,
            message,
        } => format!("syntax {what}\nline: {line}\ncolumn: {column}\nmessage: {message}"),
        Error::OverLimit {
            what,
            limit,
            most,
            given,
            path,
            line,
            column,
            message,
        } => format!(
            "over-limit {what}\nlimit: {limit}\nmost: {most}\ngiven: {given}\npath: {path}\n\
             line: {line}\ncolumn: {column}\nmessage: {message}",
            limit = limit.as_str(),
            given = given.map_or_else(|| "(unknown)".to_owned(), |given| given.to_string()),
            path = path.as_deref().map_or("(none)", shown),
        ),
        Error::Located {
            what,
            path,
            line,
            column,
            reason,
            message,
        } => format!(
            "located {what}\nreason: {reason}\npath: {path}\nline: {line}\ncolumn: {column}\n\
             message: {message}",
            reason = reason.as_str(),
            path = shown(path),
        ),
    };
    format!("## {name}\n{body}\n")
}

/// Runs `read` on every case, on a stack for the ones that nest as deep as the
/// YAML door allows.
fn over_the_cases<T: Send + 'static>(read: impl Fn(&str, &str) -> T + Send + 'static) -> Vec<T> {
    let cases = cases();
    // An empty directory would compare an empty record against an empty
    // file and pass; the committed set is larger than this.
    assert!(cases.len() >= 18, "the committed cases are missing");
    std::thread::Builder::new()
        .stack_size(yaml::DEEP_DOCUMENT_STACK)
        .spawn(move || cases.iter().map(|(name, text)| read(name, text)).collect())
        .expect("spawn")
        .join()
        .expect("no panic")
}

/// Whether the functions that take limits give, under the default ones, what the
/// ones without give: the whole of what was read, or the whole error.
#[test]
fn the_default_limits_read_every_case_as_no_limits_given_do() {
    over_the_cases(|name, text| {
        let (document, schema) = (yaml::Limits::default(), SchemaLimits::default());
        let (with, without) = if name.starts_with("definitions-") {
            (
                format!("{:?}", parse_definitions_with(text, &document, &schema)),
                format!("{:?}", parse_definitions(text)),
            )
        } else {
            (
                format!("{:?}", parse_params_with(text, &document)),
                format!("{:?}", parse_params(text)),
            )
        };
        assert_eq!(with, without, "{name}");
    });
}

#[test]
fn every_case_reports_the_recorded_position() {
    let actual = over_the_cases(|name, text| record(name, &parse(name, text))).join("\n");
    let expected =
        std::fs::read_to_string(suite_dir().join("expected.txt")).expect("the expected record");
    assert!(
        actual == expected,
        "the parse-error record changed; the actual record follows, and it \
         replaces expected.txt if the change is deliberate:\n{actual}"
    );
}
