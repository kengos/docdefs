# Changelog

## 0.2.0

The limits a document is read under can be set. Breaking: an error now says by
type whether a document is not well-formed, over a limit, or breaks a rule at one
place, the checks return what they find, and the types of `definitions.yml` are
built with `new`.

### Limits

- `yaml::Limits` holds the limits of a document: `with_input_bytes`,
  `with_depth`, `with_nodes` and `with_alias_events` set them.
- `SchemaLimits` holds the limits of definitions: `with_depth`, `with_nodes`,
  `with_enum_values`, `with_display_formats` and `with_key_path` set them.
- `parse_params_with`, `parse_definitions_with`, `read_definitions_with`,
  `yaml::parse_with` and `yaml::from_str_with` read under them.
  `yaml::Document::typed` reads under the limits its document was read with.
- Every limit can be lowered, and every limit can be raised but two: the depth of
  a document (at most 120) and the depth of a schema (at most 64), because deeper
  ones can overflow the stack rather than give an error. A depth over the most is a
  `LimitError`, a type of its own. `yaml::Limits::MOST_DEPTH` (120) and
  `SchemaLimits::MOST_DEPTH` (64) are these numbers.
- The functions without `_with` read under the defaults, which are what they
  were: they read and refuse the same documents. `yaml::MAX_INPUT_BYTES`, `MAX_SCHEMA_DEPTH`
  and the other constants keep their values and are the defaults.
- Changed: a typed read of `Definitions` or `Schema` that does not go through
  `parse_definitions` (`yaml::from_str`, `yaml::from_value`, `serde_json`) refuses
  a schema nested deeper than 64 levels (`SchemaLimits::MOST_DEPTH`), as an error
  of that reader: `YamlErrorKind::Shape` from `docdefs::yaml`.
- The JSON Schema of the `schema` feature describes `enum` and `displayFormats` in
  other words: the number of entries each may have is a default, not a fixed cap.

### Errors

`Error` has three variants, and `Limit` and `Reason` name what is wrong. A
`match` over `Error` changes like this:

| 0.1 | 0.2.0 |
| --- | --- |
| `Error::Parse(message)`, not well-formed | `Error::Syntax { what, line, column, message }` |
| `Error::Parse(message)`, too many values, aliases or bytes of text | `Error::OverLimit { what, limit, most, line, column, message, .. }` |
| `Error::TooLarge { what, bytes, limit }` | `Error::OverLimit { what, limit: Limit::InputBytes, most, given: Some(bytes), .. }`; the former `limit` is `most` |
| `Error::Located { .. }`, nested too deep or over a limit of definitions (levels, schema nodes, `enum`, `displayFormats`, key path) | `Error::OverLimit { what, limit, most, given, path: Some(path), line, column, message }` |
| `Error::Located { what, path, line, column, message }`, anything else | `Error::Located { what, path, line, column, reason, message }` |
| `Error::NonFinite(what)` | `Error::Located { what, path, line, column, reason: Reason::NonFinite, message }` |
| `Error::Json(message)` | removed: no read of a document made it |
| `Error::from(serde_json_error)` | removed: wrap a `serde_json::Error` in an error of your own |

`limit` and `reason` have a fixed name for a log or another language:
`Limit::KeyPath.as_str()` is `"key_path"` and `Reason::DuplicateKey.as_str()` is
`"duplicate_key"`. `limit.setting()` is the limit to raise for it:
`Limit::InputBytes` for `Limit::TextBytes`. Both types may gain names in a minor version.

The `Error` of a typed read stopped by a limit the parser counts itself has
`path: None`, and the message still starts with the path of the field it was
reading. No read of definitions or params is stopped by one there.

`docdefs::internal::error_from_yaml(what, err)` no longer takes the size of the
input; the refusal has it.

In `docdefs::yaml`:

| 0.1 | 0.2.0 |
| --- | --- |
| `YamlErrorKind::TooLarge` | `YamlErrorKind::OverLimit`, with `over` of `Limit::InputBytes` |
| `YamlErrorKind::TooDeep` | `YamlErrorKind::OverLimit`, with `over` of `Limit::Depth` |
| `YamlErrorKind::Syntax`, too many values, aliases or bytes of text | `YamlErrorKind::OverLimit`, with `over` of that limit |
| `YamlErrorKind::Shape`, a type of nested newtype structs deeper than the limit | `YamlErrorKind::OverLimit`, with `over` of `Limit::Depth`; `path` is `None`, and the message still starts with it |

`YamlError::over` is new: `Some(Over { limit, most, given, .. })` when `kind` is
`OverLimit`. `YamlError::located_message` returns what it did.

The one-line text (`Display`) of some errors changes:

| 0.1 | 0.2.0 |
| --- | --- |
| `params is 16777217 bytes, over the 16777216-byte input cap` | `params is over a limit: the input is 16777217 bytes, over the 16777216-byte input cap` |
| ``failed to parse definitions at `properties.c`: definitions declare more than 4096 schema nodes`` | ``definitions is over a limit at `properties.c`: definitions declare more than 4096 schema nodes`` |
| ``failed to parse params at `a.b`: the document nests deeper than 120 levels`` | ``params is over a limit at `a.b`: the document nests deeper than 120 levels`` |
| `failed to parse YAML/JSON: the document holds more than 4000000 keys, …` | `params is over a limit: the document holds more than 4000000 keys, …` |
| `params contains non-finite numbers (NaN/Infinity), which are not allowed` | ``failed to parse params at `a`: the number `NaN` is not finite; NaN and infinity are not allowed`` |

The `message` of a key missing from a labeled `enum` entry changes when the entry is
inside a larger node that is used through an alias. It now has the line and column of
the start of the entry too:

| 0.1 | 0.2.0 |
| --- | --- |
| ``properties.status.enum[1]: missing field `label` (defined at line 6, column 7) (used at line 8, column 11)`` | ``properties.status.enum[1]: missing field `label` at line 7, column 9 (defined at line 6, column 7) (used at line 8, column 11)`` |

`yaml::TreeError` displays at most 200 characters, without control and
bidirectional characters, as every other error does.

### Checks

`check_params` and `check_definitions` take the number of findings to report and
return `Findings`, where they called a function with each one. `reported` holds the
first ones, `unreported` counts the others, and `is_empty` says whether there is no
problem at all.

`Findings` may gain a field in a minor version: read `reported` and `unreported`,
or take it apart with `let Findings { reported, unreported, .. } = findings;`. A
program outside the crate cannot build one.

| 0.1 | 0.2.0 |
| --- | --- |
| `let checked = check_params_within(&defs, &params, 100, &mut \|finding\| show(finding));` | `let findings = check_params(&defs, &params, 100);`, then `for finding in findings.reported { show(finding) }` |
| `checked.unreported` | `findings.unreported` |
| `check_params(&defs, &params, &mut \|finding\| show(finding));` | `check_params(&defs, &params, keep)`, with the most findings you will show as `keep`. The findings are now held in a list, so `usize::MAX` keeps every one in memory |
| `check_definitions(&defs, &mut \|finding\| show(finding));` | `check_definitions(&defs, keep)` in the same way; it had no limit |
| `Checked`, `Report` | removed |

`check_definitions` reported every finding; it now reports the first `keep` and
counts the others in `unreported`, as `check_params` does.

Params whose outermost value is not an object were not checked, and nothing said
so. Now:

| Params | 0.1 | 0.2.0 |
| --- | --- | --- |
| a list, a string (an empty one too), a number or a boolean | nothing | `Finding::RootNotObject { actual }`, where `actual` is the JSON type name, such as `"array"` |
| `null`, which an empty document reads as | nothing | checked as `{}`: a `MissingRequired` for each required key |

`Finding` may gain variants in a minor version, so a `match` over it needs a `_` arm.
`Finding::code()` is a fixed name (`"missing_required"`) and `Finding::key()` is
where the problem is, so that arm can still say both:

| 0.1 | 0.2.0 |
| --- | --- |
| `match finding { /* every variant */ }` | `match finding { /* the ones you word */ other => show(other.code(), other.key()) }` |

### Definitions

`Definitions`, `Schema`, `FormatVariant` and `LabeledEnumValue` may gain fields in a
minor version, so a program outside the crate cannot write one as a struct literal.
Each has a `new`, and the fields stay public. Reading them does not change.

| 0.1 | 0.2.0 |
| --- | --- |
| `Definitions { schema_type: SchemaType::Object, properties, /* every other field */ }` | `let mut defs = Definitions::new();`, then `defs.properties = properties;`. `Definitions::default()` is the same |
| `Schema { schema_type: SchemaType::String, max_length: Some(10), /* every other field */ }` | `let mut code = Schema::new(SchemaType::String);`, then `code.max_length = Some(10);` |
| `FormatVariant { id, label: None }` | `FormatVariant::new(id)` |
| `LabeledEnumValue { value, label }` | `LabeledEnumValue::new(value, label)` |
| `let FormatVariant { id, label } = variant;` | `let FormatVariant { id, label, .. } = variant;`, and the same for the other three |

`FieldType` may gain a name in a minor version, for a `format` that gains a meaning,
so a `match` over it needs a `_` arm. `FieldType::as_str()` is the name of one your
program does not know:

| 0.1 | 0.2.0 |
| --- | --- |
| `match field_type { /* every variant */ }` | `match field_type { /* the ones you handle */ other => show(other.as_str()) }` |

`SchemaType` stays closed: a `match` over it needs no `_` arm.

## 0.1.2

- `check_params_within` checks params and reports at most the number of findings
  you give. `Checked::unreported` is the count of the others.
- `check_params` is deprecated: use `check_params_within`.
- The `key` of a `Finding` of more than 1,000 characters (`MAX_FINDING_KEY`) is
  cut to its first 1,000, followed by `…`.
- A key that `required` lists twice is reported once when it is missing. It was
  reported twice.
- `parse_definitions` and `read_definitions` refuse definitions with a key path
  (`order.lines.name`) longer than 1,000 characters (`MAX_KEY_PATH`).
- `parse_definitions` and `read_definitions` refuse more than 256
  `displayFormats` in one field (`MAX_DISPLAY_FORMATS`).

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
