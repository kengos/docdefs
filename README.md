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
docdefs = "0.1.2"
```

```rust
use docdefs::{check_params_within, parse_definitions, parse_params};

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
    let mut findings = Vec::new();
    // At most 100 findings; the rest are counted.
    let checked =
        check_params_within(&definitions, &params, 100, &mut |finding| findings.push(finding));

    // `order.code` is missing, and `order.total` is below its minimum.
    assert_eq!(findings.len(), 2);
    assert_eq!(checked.unreported, 0);
    Ok(())
}
```

- A document that cannot be read is an `Error`, with the field path and the
  line and column where they are known: `Syntax` when it is not well-formed,
  `OverLimit` when it is over a limit (`limit` names it), and `Located` when
  something in it breaks a rule (`reason` names the rule).
- A document that can be read but does not fit is reported as `Finding`s,
  which are data: your program decides which are errors and how to word them.
- `check_params_within` reports the first findings, up to the number you give,
  and counts the others in `Checked::unreported`.
- It reports nothing, and counts nothing, when the outermost value of the params
  is not an object (a list, a string, or the `null` of an empty document). Check
  for one if you need it.
- The `key` of a `Finding` is built from the input's own keys, unsanitized.
  Sanitize it before you show or log it, for example with `Echo`. A key of more
  than 1,000 characters is cut to its first 1,000, followed by `…`.
- A key with no value where a list or a mapping belongs is an error; an
  empty one is `[]` or `{}`.

`docdefs::yaml` reads and writes any other type through the same reader.

## Untrusted input

Both files may come from someone you do not trust. Before a document is
turned into a type, the reader refuses:

- more than 16 MiB of input,
- nesting deeper than 120 levels, and aliases that expand past fixed limits,
- more than 4,000,000 keys, values, lists and mappings, aliases expanded,
- more than 200,000 values under anchors (`&name`), used or not,
- more than 16 MiB of text in all, aliases expanded, and more than 16 MiB
  of it copied for the anchors,
- a key that appears twice, or that is not a string,
- NaN, infinite numbers and numbers too large for a 64-bit float,
- local YAML tags (`!name`).

Definitions have limits of their own: 16 levels, 4,096 schema nodes, 256
values in one `enum`, 256 formats in one `displayFormats` and 1,000 characters in
a key path (`order.lines.name`: the names joined with `.`; the `items` of an
array adds nothing). A quotation of the input inside an error is cut to a fixed
length and holds no control or bidirectional characters.

Reading takes many times the input's size in memory. If memory is tight,
refuse input well below 16 MiB before calling this crate.

A document near the depth limit needs up to 4 MiB of stack in a debug build
(`yaml::DEEP_DOCUMENT_STACK`).

## Features

- `schema` (off by default): derives `schemars::JsonSchema` for the types of
  `definitions.yml`.

## Versions

Before 1.0, a minor version (0.2.0) may hold breaking changes and a patch
version does not. A new `Error` or `Finding` variant counts as breaking, so a
`match` over every variant is safe. A new `Limit` or `Reason` does not, nor does
a more exact `Reason` for what was `Reason::Shape`. `docdefs::internal` is not part of the API:
it may change in any minor version without a note. See [CHANGELOG.md](CHANGELOG.md).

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
