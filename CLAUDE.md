# docdefs

> For coding agents; humans start at [README.md](README.md).

One crate that reads and checks `definitions.yml` and `params.json`. Every
`.rs` file opens with a `//!` header, so `head -1` says what it is.

| Where | What |
| --- | --- |
| `src/yaml.rs`, `src/yaml/` | the YAML/JSON reader and writer; the only code that calls serde-saphyr (clippy.toml enforces it) |
| `src/yaml/parser/refusal.rs`, `refusal/breach.rs` | what the parser's error says, and which limit it is about |
| `src/yaml/limits.rs` | `Limits`: the limits a caller sets for a document, their default, and the values that follow from them; `parser.rs` sets the parser to them |
| `src/limit.rs` | `Limit`: the name of every limit, whichever module holds its number; `LimitError`: one set past the most it can be |
| `src/error.rs` | `Error` and its `Reason`, and how a refusal of the reader becomes one |
| `src/read.rs` | the two steps every read takes: `document`, `typed` |
| `src/definitions.rs`, `src/definitions/` | the wire types, `parse_definitions`, the depth, node, key-path, `enum` and `displayFormats` caps |
| `src/definitions/limits.rs` | `SchemaLimits`: the limits a caller sets for a schema, which `shape.rs` checks, and the constants that are their default |
| `src/params.rs` | `parse_params`, `resolve_path`, `is_blank` |
| `src/checks.rs`, `src/checks/` | `check_definitions`, `check_params`, `Finding`; `tally.rs` holds `Findings` and which ones are kept, `key.rs` is how a finding's key is written, `params.rs` walks the params and `params/constraints.rs` checks one value |
| `src/echo.rs` | `Echo`: bounded, sanitized quotation of input |
| `src/internal.rs` | what `shojiku-core` uses, with no stability promise |
| `src/schema.rs` | the hand-written `JsonSchema` of `EnumEntry` (`schema` feature) |
| `tests/parse_positions/` | a golden record of every parse error: limit or reason, path, line, column, text |
| `tests/definitions_schema/` | the whole JSON Schema of `definitions.yml`, recorded (`schema` feature) |
| `tests/findings/` | what the checks return, through the public functions alone |
| `tests/built_definitions/` | definitions built with `new`, compared with what is read; `src/definitions/outside.rs` holds what another crate cannot write |
| `fuzz/` | libFuzzer targets; `tests/fuzz_corpus` replays their corpus and holds the properties they share with it |

## Rules

- No local cargo: every check is a `make` target that runs in a container
  (`make help`). Say something works only from a target's PASS line, and
  never wrap a gate in a pipe or `; echo $?`. `make verify` is what CI runs.
- Tests cover 100% of lines (`make coverage`). Unit tests go in sibling files
  (`<mod>/tests.rs`), not inline.
- Every input is untrusted: a bad document is an `Err` or a `Finding`, never
  a panic. Text of the document reaches `Error`, `YamlError` and what `TreeError`
  displays only through `Echo`.
- The error texts and positions are part of what callers see. A change to
  one shows in `tests/parse_positions/expected.txt` and in CHANGELOG.md.
- Doc comments on the types of `definitions.yml` become JSON Schema
  descriptions, which Shojiku publishes; write them for its readers.
- Dependencies: permissive licenses only, no advisory ignored (`deny.toml`),
  no version younger than 7 days (`.cargo/config.toml`).
