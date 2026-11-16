# V1 conversion diagnostic export, version 2

Status: Candidate additional report format for Phase 10D parameter-object
production. The [version 1 contract](phase-10d-report-export.md), its default
builder and its exact-byte golden remain unchanged. `ReportBuilder::new_v2`
selects version 2 explicitly. Version 1 refuses the additional action and poisons
completion; it never silently serializes that action under version 1.

## Closed output shape

The header and entry structure are exactly those of version 1, with header
`version` equal to integer `2`. The format discriminator remains
`pertylizer.v1_conversion_report`: V1 names the source project family, while
`version` identifies the report schema. Source/candidate digest binding, source
presence, native destinations, original lexical values, execution qualification,
privacy/lifetime and exact resource-budget rules remain those of version 1.

All four version 1 action shapes retain their meanings. Version 2 additionally
supports `value_change`, with exactly these fields in declaration order:

| Field | Meaning |
|---|---|
| `kind` | String `value_change` |
| `destination` | An existing concrete native field destination |
| `reason` | `native_default` or `source_key_order` |
| `policy` | A checked named policy identifier |
| `before_json` | JSON null or a string containing exact intermediate native JSON |
| `after_json` | A string containing exact replacement native JSON |

Each evidence string contains one validated JSON value. It represents booleans,
choices, numbers and composites without numeric reinterpretation through a JSON
Value buffer. Evidence is separate from the entry's `native_json`, which always
comes from the final validated candidate. An intermediate replacement can be
subsequently overwritten; the later change records that explicitly.

A `native_default` change reports a declared replacement after an invalid source
leaf. Its `before_json` is null when no valid native input value existed; the
entry's original source value still records that invalid input. `after_json`
records the actual constructor-native replacement even when a later key changes
it. For example, an invalid StereoOutput limiter value can receive `true` before
a later key writes `false`; its default row retains `after_json` equal to `true`
while `native_json` is `false`.

A `source_key_order` change reports replacement by a later decoded V1 parameter
key under BTreeMap order. Both evidence strings are present. It is distinct from
`normalized` / `source_setter`, which continues to identify the individual V1
setter law. Numeric setters retain the version 1 binary32 evidence representation.

## Production and verification

The parameter-object producer emits unknown and ignored values, source defaults,
source numeric/type/setter and native canonicalization changes, native defaults,
key-order replacements and one `v1_execution` unqualified row per native node.
It emits no exact-final-value row for any source assignment superseded by a
later key, including equal writes. Each key-order row records the immediate
successor value, preserving A-to-B-to-A histories. Additional fields in a recognized sample-id value receive
separate unknown-field rows. Whole-project completeness remains due.

Evidence creation checks JSON syntax and the trusted report byte limit before
copying text. Exact encoded bytes, including evidence escaping, are charged to
the same report budget. Every failed emission poisons completion. The producer
owns the truth of intermediate history; the generic builder independently binds
the destination and final value to the candidate and enforces budgets.

Version 2 has no reader. Any future reader must reject unknown, missing and
invalid fields. This adds an independently selected report format; it does not
change version 1 or native project format version 2.
