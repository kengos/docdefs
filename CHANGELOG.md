# Changelog

## 0.1.0

The first version, moved out of `shojiku-core` 0.3 with the same behaviour:

- Reads `definitions.yml` and `params.json` from YAML or JSON.
- Checks a schema, and params against it, and reports typed findings.
- A bounded YAML reader and writer for untrusted input (`docdefs::yaml`).
- `Echo`, a bounded quotation of untrusted text for error messages.
- `schema` feature: `schemars::JsonSchema` for the definitions types.

One difference: the retired `groups:` form of Shojiku's definitions is an
unknown key here, without the migration hint that `shojiku-core` gives.
