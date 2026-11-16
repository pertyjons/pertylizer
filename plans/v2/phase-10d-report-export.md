# V1 conversion diagnostic export, version 1

Status: Qualified bounded implementation contract for Phase 10D. This is an explicit
inspection/export artifact, not a native project member, an importable report,
a publication capability or an audio-equivalence certificate. ADR-0102 owns the
conversion policy. The producer still owns complete source coverage, truthful
classification, named native default policy and atomic project/report publication.

## Closed output shape

The UTF-8 JSON object has exactly `header` and `entries`, in that order. The
header has exactly these fields, in declaration order:

| Field | Value |
|---|---|
| `format` | `"pertylizer.v1_conversion_report"` |
| `version` | Integer `1` |
| `source_version` | `"1.0"` or `"1.1"` |
| `source_sha256` | SHA-256 of the entire retained UTF-8 source, 64 lowercase hex digits |
| `catalogue_revision` | The frozen source catalogue's content-addressed revision |
| `native_namespace` | The candidate's canonical project namespace |
| `native_semantic_digest` | The candidate's semantic digest, 64 lowercase hex digits |

A producer must verify the candidate digest before pairing a report with a
published candidate. Later edits do not rewrite this historical report. Namespace
alone is not a snapshot witness. The report retains no native snapshot or runtime
asset handles after construction.

Each ordered entry has exactly `source_path`, `source`, `action` and
`native_json`. `source_path` is an RFC 6901 pointer into the retained source,
not an entity identity. `source` is either `{"kind":"missing"}` or
`{"kind":"present","json":"<exact JSON value text>"}`. A present JSON null
therefore has `json` equal to the string `"null"`; it is never confused with a
missing field. Outer whitespace around the complete source is retained by the
source object and its digest, not included in the root value's lexical slice.

`native_json` is a string containing the final candidate field's exact compact
JSON, or JSON null when no field value is asserted. Strings deliberately carry
raw JSON values: numeric precision, negative zero, arbitrary-size unknown values
and synthetic private Number objects must not be reinterpreted through a JSON
Value buffer. Native values are captured from the validated candidate, not from
source requests or diagnostic evidence.

## Actions and destinations

| `action.kind` | Other required fields |
|---|---|
| `exact` | `destination` |
| `normalized` | `destination`, `reason`, `policy`, `evidence` |
| `omitted` | `reason` |
| `unqualified` | `owner`, `capability` |

An exact action is the producer's declared authored-value/identity mapping. It is
not a generic JSON-equality test or an execution claim. A normalized action needs
a concrete field value. Its reason is `source_numeric`, `source_type`,
`source_setter`, `source_default`, `native_default` or `native_absence`.
`policy` names the producer's declared rule; the report layer does not invent or
register defaults. A missing member is allowed only for source/native defaults
or declared native absence under an existing source object. Native absence must
resolve to the candidate field's JSON null.

Omission reasons are `unknown_field`, `unsupported_kind`, `invalid_value`,
`invalid_identity`, `invalid_topology`, `missing_asset`, `invalid_asset` and
`dependent_omission`. No omitted row asserts a native field value. An unqualified
row names a native entity or document owner and a capability. A builder emits at most one
row per native owner/capability, retaining the first source coordinate supplied
by the producer's deterministic traversal.

A destination is one of the following forms. An unqualified owner uses the
entity form or `{"kind":"document"}` for document-wide behavior:

- `{"kind":"entity","entity_kind":"<kind>","id":"<ordinal>"}`. Entity kinds
  use the canonical identity vocabulary's snake_case names; ordinals are canonical
  positive decimal strings scoped by the header's namespace.
- `{"kind":"node_field","graph":"<ordinal>","node":"<ordinal>","field":"<pointer>"}`.
  The pointer is relative to the externally tagged NodeDefinition, for example
  `/amplifier/level`. The graph must own that node. Neither the empty pointer nor
  the tag object itself names a field. A field may be a scalar or a composite
  schema field. Unqualified entity owners use the entity form.

- `{"kind":"snapshot_field","field":"<pointer>"}` names a field in the complete
  candidate snapshot. It is a structural coordinate, not a native identity or a
  live-document navigation authority. The candidate digest makes array positions
  unambiguous for that immutable snapshot. Producers must report stable entity
  mappings separately where applicable and prefer the owner-checked node form
  for DSP node fields. The root itself is not a field.

Policy and capability names contain 1-128 ASCII alphanumeric/underscore bytes,
preserve case, and have no filesystem meaning.

## Numerical evidence

`evidence` is null or an object with `before` and `after` diagnostic numbers.
These interpretation steps are separate from the final field value, which can
reflect subsequent source assignments. Producers must also report overwrites
when needed to explain the final mapping.

Finite binary32 evidence is `{"kind":"finite","bits":<u32>,"decimal":"<text>"}`;
`bits` is authoritative and preserves negative zero. Infinity is represented by
`{"kind":"positive_infinity"}` or `{"kind":"negative_infinity"}`. NaN evidence
is `{"kind":"not_a_number","bits":<u32>}` and preserves sign/payload. Nonfinite
evidence is never emitted as a floating JSON number or silently replaced by null.

## Resource and evolution rules

Source bytes, depth, indexed value count and total retained pointer bytes have
independent limits. Envelope entry/decoded-byte limits are checked before index
construction. Duplicate decoded source keys fail. Source indexing precedes
version-specific decoding: when malformed/over-budget input is also an
unsupported version, the first lexical/resource failure may take precedence.

Report entry count, exact encoded export bytes, total cached native JSON bytes,
indexed native values and total native pointer bytes have distinct limits. The
cache can hold both referenced node definitions and the complete candidate JSON
when snapshot coordinates are requested; both are charged to the capture limit. The byte budget includes escaped text,
UTF-8, punctuation and metadata. A failed record prevents that builder from
finishing. The producer must not restart with fewer diagnostics to evade a
budget; whole-import failure is required by ADR-0102. Each referenced node and the
complete snapshot are serialized/indexed at most once during construction. Field lookup uses the cached bounded index instead of
reparsing large JSON per row. Cached native text/indexes are dropped on completion.
The candidate witness itself uses direct streaming hashing and retains no JSON. Report construction order
must follow the producer's deterministic conversion policy.

Version 1 has no reader. A future reader must reject unknown, missing and invalid
fields instead of guessing meanings. An incompatible wire meaning/shape needs a
new export version. This does not change native project format version 2.
