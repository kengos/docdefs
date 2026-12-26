# Changelog

## 0.1.1

- What a document holds in all has limits: 4,000,000 keys, values, lists and
  mappings and 16 MiB of text, both with its aliases expanded, and 200,000
  values and 16 MiB of copied text under its anchors (`&name`). A document over
  one is a parse error that names it.
- Checking a large document is faster.
- The JSON Schema of the `schema` feature no longer allows `null` for `enum` and
  `items`, which `parse_definitions` refuses.
- The documentation says what `check_params` does with params that are not an
  object, that the `key` of a `Finding` is not sanitized, what a direct `serde`
  read of `Definitions` does not check, and where `yaml::from_value` differs
  from `yaml::from_str`.

## 0.1.0

The first version, moved out of `shojiku-core`:

- Reads `definitions.yml` and `params.json` from YAML or JSON.
- Checks a schema, and params against it, and reports typed findings.
- A bounded YAML reader and writer for untrusted input (`docdefs::yaml`).
- `Echo`, a bounded quotation of untrusted text for error messages.
- `schema` feature: `schemars::JsonSchema` for the definitions types.

What differs from `shojiku-core` 0.3:

- The YAML parser is serde-saphyr. An unquoted number is a number however it
  is written: `0123` and `1_000` are. An integer past 64 bits is rounded (a
  text field such as `title` keeps its digits), but `example`, `enum` and
  `recommendedStyle` of definitions refuse one of 65 to 128 bits. Quote a value
  to keep its text.
- A key with no value where a list or a mapping belongs is an error that names
  `[]` or `{}`. It was read as an empty one, and `enum:` or `items:` with no
  value as a key that is not there.
- The retired `groups:` form of Shojiku's definitions is an unknown key,
  without the migration hint that `shojiku-core` gives.
