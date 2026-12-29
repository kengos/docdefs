# docdefs

Reads and checks two files that travel together:

- `definitions.yml`, a data dictionary written as an OpenAPI-style schema
  (field types, titles, allowed values, display formats), and
- `params.json`, the data that fills it.

Both can be YAML or JSON, and the file names are only defaults: the crate
takes text, so the caller chooses which files to read.

It is the reader behind [Shojiku](https://github.com/kengos/shojiku), a PDF
document engine, as a crate of its own so that other tools can use the same
definitions. It does no drawing, no I/O and no network access.

## Use

```toml
[dependencies]
docdefs = "0.2.0"
```

```rust
use docdefs::{check_params, parse_definitions, parse_params};

fn main() -> Result<(), docdefs::Error> {
    let definitions = parse_definitions(
        r#"
type: object
required: [order]
properties:
  order:
    type: object
    required: [code]
    properties:
      code: { type: string, maxLength: 10 }
      total: { type: number, format: currency, minimum: 0 }
"#,
    )?;

    let params = parse_params(r#"{ "order": { "total": -1 } }"#)?;
    // At most 100 findings; the rest are counted.
    let findings = check_params(&definitions, &params, 100);

    // `order.code` is missing, and `order.total` is below its minimum.
    assert!(!findings.is_empty());
    assert_eq!(findings.reported.len(), 2);
    assert_eq!(findings.unreported, 0);
    Ok(())
}
```

- A document that cannot be read is an `Error`, with the field path and the
  line and column where they are known: `Syntax` when it is not well-formed,
  `OverLimit` when it is over a limit (`limit` names it), and `Located` when
  something in it breaks a rule (`reason` names the rule).
- A document that can be read but does not fit is reported as `Finding`s,
  which are data: your program decides which are errors and how to word them.
- `check_params` and `check_definitions` return `Findings`: the first ones, up to
  the number you give, in `reported`, and the count of the others in
  `unreported`. `is_empty` says whether there is no problem at all. The number is
  the most findings the result holds, each with a key of up to 1,000 characters:
  for params you do not trust, give the number you would show, not `usize::MAX`.
- Params whose outermost value is not an object (a list, a string, a number or a boolean) are one
  finding, `RootNotObject`. The `null` of an empty document is checked as an empty
  object, so each required key is missing.
- `code()` is the fixed name of a finding (`missing_required`) and `key()` is where
  it is, for a log, another language, or a finding your program does not know.
- The `key` of a `Finding` is built from the input's own keys, unsanitized.
  Sanitize it before you show or log it, for example with `Echo`. A key of more
  than 1,000 characters is cut to its first 1,000, followed by `…`.
- A key with no value where a list or a mapping belongs is an error; an
  empty one is `[]` or `{}`.

`docdefs::yaml` reads and writes any other type through the same reader.

Definitions can also be built in a program, and written out:

```rust
use docdefs::{Definitions, Schema, SchemaType, yaml};

fn main() -> Result<(), yaml::YamlError> {
    let mut code = Schema::new(SchemaType::String);
    code.max_length = Some(10);
    let mut definitions = Definitions::new();
    definitions.properties.insert("code".into(), code);

    let written = yaml::to_string(&definitions)?;
    assert!(written.contains("maxLength: 10"));
    Ok(())
}
```

## Untrusted input

Both files may come from someone you do not trust. Before a document is
turned into a type, the reader refuses:

- a document over one of the [limits](#limits): its size, its depth, its aliases
  and what it holds in all,
- a key that appears twice, or that is not a string,
- NaN, infinite numbers and numbers too large for a 64-bit float,
- local YAML tags (`!name`).

A quotation of the input inside an error is cut to a fixed length and holds no
control or bidirectional characters.

## Limits

`parse_params` and `parse_definitions` read under the default limits.
`parse_params_with` and `parse_definitions_with` read under the ones you set, and
so do `yaml::parse_with` and `yaml::from_str_with`.

| Limit on a document (`yaml::Limits`) | Default | Can be |
| --- | --- | --- |
| `input_bytes`: the size of the input | 16 MiB | any number |
| `depth`: how many lists and mappings deep it nests | 120 | up to 120 (`yaml::Limits::MOST_DEPTH`) |
| `nodes`: its keys, values, lists and mappings, aliases expanded | 4,000,000 | any number |
| `alias_events`: what its aliases (`*name`) repeat, a value, a key, and the start and the end of a list or a mapping being one each | 100,000 | any number |

| Limit on definitions (`SchemaLimits`) | Default | Can be |
| --- | --- | --- |
| `depth`: how many `properties` and `items` deep a schema nests | 16 | up to 64 (`SchemaLimits::MOST_DEPTH`) |
| `nodes`: its fields and `items` in all | 4,096 | any number |
| `enum_values`: the values of one `enum` | 256 | any number |
| `display_formats`: the formats of one `displayFormats` | 256 | any number |
| `key_path`: the characters of a key path (`order.lines.name`: the names joined with `.`; the `items` of an array adds nothing) | 1,000 | any number |

One key written as `key: value` is at most 1,024 characters whatever the limits,
its quotes included: the YAML reader refuses a longer one as not well-formed
(`Error::Syntax`). A longer key path is made of several keys.

Build the limits once, when the program starts, and read every document with
them. Every limit can be raised but two, the depth of a document (at most 120) and
the depth of a schema (at most 64), because deeper ones can overflow the stack
rather than give an error. Setting one past that is a `LimitError`, not the `Error`
of a document:

```rust
use docdefs::{Error, Limit, SchemaLimits, parse_definitions_with, parse_params_with, yaml};

struct Reader {
    document: yaml::Limits,
    schema: SchemaLimits,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // When the program starts, from its own configuration.
    let reader = Reader {
        document: yaml::Limits::default()
            .with_input_bytes(1024 * 1024)
            .with_depth(32)?,
        schema: SchemaLimits::default().with_enum_values(1_000),
    };

    // For each document.
    let definitions = "type: object\nproperties:\n  code: { type: string }\n";
    parse_definitions_with(definitions, &reader.document, &reader.schema)?;
    let long = format!("code: {}", "x".repeat(1024 * 1024));
    match parse_params_with(&long, &reader.document) {
        Err(Error::OverLimit { limit, most, .. }) => {
            assert_eq!(limit.setting(), Limit::InputBytes);
            assert_eq!(most, 1024 * 1024);
        }
        other => panic!("{other:?}"),
    }
    Ok(())
}
```

The crate reads no environment variable and holds no setting for the whole
program: a limit is what you pass.

Three more limits follow from these. The text of a document and the text copied
for its anchors (`&name`) may each be as many bytes as `input_bytes`, and the
values under its anchors, used or not, twice as many as `alias_events`.

- Text is the keys and the values, and some of it counts for more bytes than are
  written: an alias for the text it stands for, a standard tag for its full name
  (`!!int` is `tag:yaml.org,2002:int`, 21 bytes), and the escapes `\L` and `\P`
  for three bytes each. So a document inside `input_bytes` can still be refused,
  for its text.
- The error of a document over a limit names it (`limit`), and `limit.setting()`
  is the one to raise for it: `Limit::InputBytes` for `Limit::TextBytes`.

Reading takes many times the input's size in memory. The defaults bound that and
the time a read takes. Above them, bounding both is up to you: raise a limit only
for documents you trust, or where the time and the memory of a read are limited
in another way.

The reader keeps every value under an anchor, used or not, up to twice
`alias_events` of them, whatever the size of the input and whatever `nodes` is. So
`alias_events` bounds memory as well as time: if memory is tight, lower
`input_bytes`, `nodes` and `alias_events`. Raising `enum_values` makes a check of
params take longer: as many comparisons as the params have values, times the
entries of an `enum`.

A document near the depth limit needs up to 4 MiB of stack in a debug build
(`yaml::DEEP_DOCUMENT_STACK`), and so does a schema near the most its depth can
be. On a smaller stack lower the `depth` of both.

## Features

- `schema` (off by default): derives `schemars::JsonSchema` for the types of
  `definitions.yml`.

## Versions

Before 1.0, a minor version (0.3.0) may hold breaking changes and a patch
version does not. A new `Error` variant counts as breaking, and so does a new
field of an `Error` or `Finding` variant, so a `match` over every variant of
`Error` is safe. `SchemaType`, `EnumEntry`, `Bound`, `Counted` and `yaml::Value`
are closed in the same way. A new `Finding`, `Limit` or `Reason` comes only in a
minor version and is not listed as breaking, nor is a more exact `Reason` for
what was `Reason::Shape`, nor a new `FieldType` or `yaml::YamlErrorKind`: a
`match` over one of these five needs a `_` arm. A new field of `Definitions`,
`Schema`, `FormatVariant` or `LabeledEnumValue` is not either: build one with its
`new`, then set its public fields. `Findings`, `LimitError`, `yaml::YamlError` and
`yaml::Over` may gain a field too: read their fields, and take one apart with
`..`. `docdefs::internal` is not part of the API: it may change in any minor
version without a note. See [CHANGELOG.md](CHANGELOG.md).

## Releasing

Set up once, in this order:

1. In the repository's settings, create the environment `release`: add a
   required reviewer, set "Deployment branches and tags" to "Selected branches
   and tags" with the branch `main` only, and turn off "Allow administrators to
   bypass configured protection rules".
2. On crates.io, add a trusted publisher: owner `kengos`, repository
   `docdefs`, workflow `publish.yml`, environment `release`.

Create the environment before the first run of the Publish workflow: if it
does not exist, GitHub creates it with no protection.

For each release:

1. In a pull request, raise `version` in `Cargo.toml`, run `make lock`, and
   head the changelog's entry with the version.
2. After the merge, wait until CI passes on `main`, then start the Publish
   workflow on `main`. Approve it when its `package` job has passed.
3. Tag the published commit `v<version>`.

## Development

You need Docker and GNU Make. `make verify` runs everything CI does;
`make help` lists the rest.

The first version of this code was moved from
[kengos/shojiku@e8d59aa](https://github.com/kengos/shojiku/commit/e8d59aa3e6fa260c16ca7f97f1c0a6707c631f6d),
where its earlier history is.

## License

MIT, Apache-2.0 or BSD-3-Clause, at your choice
([MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE), [BSD-3-Clause](LICENSE-BSD)).
