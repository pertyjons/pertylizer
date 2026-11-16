# V1 conversion diagnostic export, version 3

Status: Qualified capture/report component under the independent implementation
reads and [quality receipt](reviews/phase-10d-report-v3-quality-results.json). The
[decoded-sample extension](phase-10d-decoded-sample-report.md) also received
focused design acceptance. Blob mapping statements below include that accepted
contract; its focused implementation read and final gate/rechecks pass. This additional
format supports bundle metadata/WAV sources and sparse Script parameters.
Existing report versions 1 and 2 keep their constructors, output shapes and
meanings. Native project format version 2 is unchanged. The complete 10D scope
remains required; this framework does not itself qualify archive I/O or conversion.

## Source admission boundary

The input is either one plain V1 project or a complete V1 bundle inventory, never
an arbitrary set of sidecars. The archive host must enumerate every central
entry by index, preserve its exact name and ordinal, and finish every admitted
read with CRC/I/O success. It must not use name lookup to hide duplicate entries.
Read, CRC, enumeration and decompression errors fail the import; they never
become missing-member observations. A missing member means that a successfully
completed inventory contains no such entry. The model cannot prove that a host
supplied actual file bytes: this is an explicit trusted ingress obligation,
qualified by the eventual archive consumer's injected-error and duplicate tests.

The host enforces compressed/container limits and remaining decompressed-byte
limits while reading, before growing its buffers. The pure capture builder
checks supplied byte lengths before copying or indexing. Its memory guarantee
starts at supplied slices, not at allocation by the caller or decompressor.
These are separate test boundaries. No filesystem path is opened by the builder.

All original byte claims refer to the exact decompressed member payload, or the
exact plain-file payload, before text interpretation. Compressed ZIP bytes and
container metadata are not source payloads. UTF-8 conversion is strict, without
BOM stripping, replacement characters or newline rewriting. Primary admission
starts from bytes under the capture's remaining budget; a prebuilt SourceDocument
cannot establish version 3 provenance. SHA-256 covers these exact payload bytes.

Plain input has one logical member, `project`. A bundle has exactly one
`project.json`, mapped to logical `project`; optional `metadata.json`; and any
number of exact `samples/<positive-u64>.wav` members. Names are case sensitive.
Safe but unrecognized entries (including directory entries) remain inventory
observations, with ordinal, exact name, byte length and digest, and require an
explicit unsupported-member disposition. They cannot be interpreted as extra
JSON, samples or external sidecars. Directory payloads must be empty. Unsafe
names, repeated exact names (even equal bytes) and a missing primary refuse the
container. The logical reserved key rejects exactly `project`; `Project` and
`project/x` are distinct but unrecognized bundle names, not primary aliases.

A safe name has no absolute prefix, empty internal component, dot/dot-dot
component, backslash, colon, NUL or control character. A single final slash is
allowed only for a directory inventory entry. Names are labels and never I/O
authority. Export exposes exact source-relative names deliberately, as it already
exposes authored JSON; it never includes the host path or user-selected filename.
The host may not register external paths as bundle entries. Inventory uses the
same effective decoded name, including Unicode Path overrides, as the pinned
V1 root selector; it cannot use one name for dispatch and another for capture.
Unsafe names, a literal bundle entry `project`, and nonempty directory payloads
refuse as malformed containers. This importer deliberately requires safe
relative labels even when a V1 loader would ignore a stray entry.

Sample spelling is not identity. A later sample converter censuses every name
with the frozen positive-u64 parser, preserving exact spellings and ordinals.
If multiple spellings denote one SampleId, all candidates for that ID are
ambiguous: classify the conflicting blobs as InvalidAsset, omit that asset-dependent owner and each dependent reference under
ADR-0102, reporting every conflicting member. Do not choose by archive order,
lexicographic order, name similarity or V1's overwrite behavior. A successful sample mapping must witness the parsed source SampleId, unique
chosen member, original digest and resulting native Sample/PCM through the
checked decoded_sample action in the extension. The filename itself declares
the resource; JSON references receive separate mappings only when present.
A source hash alone is not this witness.

## Capture and source coordinates

One trusted profile bounds inventory members, total name bytes, captured payload
bytes, indexed JSON values and JSON pointer bytes, including the primary.
Supporting JSON has a trusted depth limit. Check cumulative limits before an
owned copy/index grows; reject overflow. Every failed builder operation poisons
completion. Completion requires the declared inventory count and all member
read completions; an incomplete inventory cannot produce a report. The archive
host's failure must abort the job, even if a capture was provisionally built.

Kind is determined by the admitted V1 layout, not chosen by the caller:
`project` and present `metadata.json` are JSON; WAVs and unrecognized entries are
opaque blobs. Malformed UTF-8/JSON or duplicate decoded keys in either JSON
member refuse the import, as ADR-0102's malformed-JSON policy requires; V1's
silent metadata parser fallback is not reproduced. Invalid metadata leaves are
handled later by source/native defaults or owner omission, with diagnostics.
A valid JSON metadata root of the wrong type remains capturable for that policy.

Each JSON coordinate has an exact member and RFC 6901 pointer, preserving raw
lexemes. Missing JSON fields require an existing parent object, as in version 2.
An entirely absent optional metadata member instead has an explicit
`missing_member` source at its root, justified by the complete inventory. This
is also usable for a missing WAV required by a JSON sample declaration; the
converter must additionally report the declaration and its dependency loss.
Missing WAV coordinates use canonical `samples/N.wav`, with ordinary unsigned
decimal N and no leading zero. Plain input cannot name absent layout members;
its missing-asset losses are recorded on existing JSON declarations.
Only recognized layout members can be named as missing; an arbitrary sidecar
cannot be invented. Present blob coordinates use only the root pointer.

The immutable capture owns bytes, indexes and complete inventory. A completed
report retains that capture independently of native assets and snapshots.
Dropping source handles or native documents cannot change its diagnostics.
A coordinate from another capture instance is refused even if labels/bytes are
equal. Public record APIs take a capture-issued coordinate, not a caller-supplied
member-name/pointer pair; primary convenience records create such coordinates
from the report's own capture. This defines source/capture mismatch precisely.

## Additional wire contract

Version 3 retains version 2's header fields in their existing order, then appends
`source_members`. This array includes `project` and every inventory entry, sorted
by exact logical member key. Each entry has fields in this order: `name`,
`ordinal`, `kind`, `bytes`, `sha256`. Ordinal is a nonnegative JSON integer in
original archive order; plain `project` uses zero. Kind is `json`, `blob`, or
`directory`; bytes is the exact payload length as a nonnegative JSON integer;
sha256 is 64 lowercase hex characters. `source_sha256` still describes primary
JSON only. Absent members do not appear in this array. Directory entries have
the empty payload digest. The catalogue revision and candidate witness retain
their current meanings.

Each version 3 row adds `source_document`, a logical member key string, before
`source_path`. The following presence shapes are values of the existing `source`
field, not of `source_document`. JSON source
presence keeps the version 2 shape; missing whole members use exactly
`{"kind":"missing_member"}`. Blob/directory sources use exactly
`{"kind":"blob","bytes":N,"sha256":"HEX"}`. Directory rows deliberately use the same blob presence shape as files; the
header distinguishes their kind. Payloads are never embedded in export; original
bytes remain inspectable through the capture.

Ordinary blob rows allow Omitted and Unqualified, with existing typed reasons
and capability IDs. The checked decoded_sample extension additionally
allows a prepared unique-WAV-to-native-Sample/PCM witness; directories never allow
it. No blob permits scalar Exact, ValueChange or default normalization. Missing
members allow only default/absence normalizations and omissions. The extension's
explicit bijective identity map, decoder/source/candidate checks, immutable scalar
evidence, contradictory-disposition refusal and required same-source Sample-owned
pcm_decoding disclaimer govern decoded rows. JSON declarations are not fabricated
for metadata-free or unreferenced WAVs. Present metadata/Sampler foreign references
receive their separate correct native Sample/SampleMap mappings in the converter.
A blob hash alone never proves PCM equivalence. In version 3 a repeated
owner/capability at a different coordinate refuses; same-coordinate repeats stay
idempotent. The extension specifies idempotent decoded rows and finish checks.
The converter must account for every inventory member before publishing a full
project conversion; capture completeness alone does not mean report coverage.

## Logical Script destinations

Version 3 adds destination fields exactly `kind`, `node`, `parameter`, where
kind is `script_parameter`, node uses the existing NodeId wire format, and
parameter is the canonical decimal-string ScriptParameterId (including `"0"`).
The node must resolve to a Script definition, including ModMatrix children and
Mod Grid modules, and the ID must be reserved in its retained history. A stored
value resolves to its direct binary32 JSON spelling, preserving signed zero.
An unreserved ID or non-Script node refuses, rather than resembling absence.

A reserved ID with no stored value resolves to JSON null only for a
`Normalized{NativeAbsence}` action. All other actions targeting that logical
absence refuse. Null means absence of an authored knob value, not zero or a
known compiled source default. A stored value refuses NativeAbsence. Evidence
of source defaults requires actual source interpretation, not that null.

Version 3 refuses NodeField and SnapshotField destinations whose selected JSON
subtree is at, below, or contains a Script's parameter_state. This includes
history, values, their containers and positional leaves, whether Scripts are
in DSP graphs, ModMatrix children or Mod Grid modules. Structural paths to
unrelated fields remain available. Logical parameter IDs own scalar value
reporting; history retention needs a future typed mapping if used by conversion,
not an exception permitting positional attribution. Container intersection must
be checked against the actual serialized Script coordinates, not a substring
match on `values`. Versions 1 and 2 keep their existing path behavior and refuse
all new destinations and source kinds.

## Failure and evidence rules

Existing action meanings are unchanged. Exact authored-value mapping never
claims execution fidelity. Complete output, escaping and member-header bytes
count toward the exact encoded budget; logical Script captures count against
the native capture budget once per node/parameter pair, including null captures.
No native snapshot or asset is retained by the completed report.

Every fallible operation on a live version 3 report builder, including evidence
construction and source coordinate validation, poisons it on error. No later
finish may succeed. Input/capture failure prevents builder construction;
subsequent host failure prevents job completion/publication. Existing version
1/2 behavior remains unchanged, including producer reject obligations.
Final encoding failure and candidate mismatch also refuse completion.

Falsifiers include wrong member attribution; changed bytes; fabricated missing
members after I/O failure; hidden duplicate entries; an ambiguous sample winner;
cumulative budget overflow; invalid metadata silently treated as absent; blob
exactness; positional Script state attribution; absent knob values claimed as
stored defaults; signed-zero changes; old-version wire changes; or completion
after a failed operation. Exact-byte goldens, byte ingress/lifetime and budget
edges, missing metadata, unsafe/duplicate/unknown inventory members, real Script
histories in every ownership location, poisoned-evidence controls and all JSON
feature unions exercise the model boundaries. Actual bounded archive reads,
CRC/error handling, declaration-to-asset witnesses and full member accounting
also require tests at their future consumers before 10D acceptance.

A false claim or implementer-unfillable contract hole blocks acceptance.
Optional detail does not. The [focused independent design reread](reviews/phase-10d-report-v3-design-focused.txt)
accepted this frame before capture implementation. Final semantic review and
risk-selected gates precede commit.

Version 3 has no reader. Any future reader must reject unknown, missing and
invalid fields. `missing` denotes an absent JSON field; `missing_member` denotes
an absent archive member, never an I/O failure.
