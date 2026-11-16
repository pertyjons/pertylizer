# Phase 10A legacy sample metadata and byte provenance

Status: implemented and verified for this bounded asset boundary; full 10A Work
and P07 remain open.

The admission API qualified here is a strict source-conformance adapter. It is
not the ordinary best-effort importer selected by ADR-0102. For that importer,
[STATE-0056](inventories/state-ownership.md) and the
[10D library frame](phase-10d-sample-library-work.md) use the actual WAV shape and
report V1's unused metadata shape fields without rejecting playable audio. The
strict API and evidence recorded below retain their original refusal behavior.

## Falsifier and measured source contract

The [module/graph boundary](phase-10a-sampler-module-graph-conversion.md) still
accepts trusted library-to-canonical declarations. Its selected-ID agreement is
not PCM provenance. This continuation establishes the missing in-memory asset
boundary, before whole library/root orchestration. ZIP/archive I/O remains 10D.

`bundle.rs` loads float32, PCM16 and PCM24 WAV through Hound. It takes rate,
channels and frame count from WAV, not the manifest claims, and performs no
resampling (`_target_rate` is unused). PCM16 divides by 32767 and PCM24 by 8388607;
negative minimum values can therefore lie below -1 and must not be clamped.
Metadata name/root/crop/loop override the defaults when a matching ID exists;
missing metadata gives `imported`, empty description, no optional defaults and
Imported/no-path source. Metadata duplicate IDs use the last entry. These claims
must receive actual V1 loader controls before acceptance.

Wrong decoded bits/shape, caller substitution of unrelated PCM, altered original
bytes, rounded source ID, a silently authoritative conflicting manifest shape,
unreported default/duplicate selection, or a failed preparation mutating the
document/asset store falsifies this boundary. An unresolved contradiction blocks
acceptance; optional implementation detail does not.

## Sealed in-memory wave capture

Add the existing workspace `hound` version as a normal dependency of the
provisional project authoring package. It is a pure in-memory asset codec here,
with no normal legacy module/engine dependency, no device/filesystem operation
and no Sound Core dependency change. Preserve the independent engine/GUI-free
serialization closure and update both normal-consumer lockfiles. This is a
dependency/capability change requiring the complete gate and final review.

A new nonserializable capture validates a typed V1 bundle entry key
`samples/<positive u64>.wav` and owns its exact original bytes. Legacy numeric
spelling is source context only; never reinterpret it as a canonical SampleId.
Check source-byte and decoded canonical-PCM byte limits before decoder/PCM
allocation, with checked arithmetic and fallible payload reservation. Use the
same Hound formats and V1 arithmetic, preserve finite float bits and signed zero,
and refuse empty/ragged/nonfinite/unsupported data. An exact int24-to-f32
decomposition can avoid an unjustified cast allowance while preserving V1's
rounding. No total-heap, physical OOM or archive decompression bound is claimed.

Only this decoder constructs the capture, from one immutable input. It produces
both SourceBytesV1 original WAV and PcmF32LeV1 canonical decoded content. Neither
constructor accepts caller-supplied decoded PCM or an independent claimed shape.
Hound itself may parse header metadata under the already checked input bound;
the payload byte limit is not a certificate for every decoder container.

## Bounded raw manifest and sample preparation

Parse the actual unversioned BundleMetadata fragment under byte/entry limits.
Require its closed object/array and required entry fields; retain each exact raw
entry, typed legacy ID and source order. Preserve optional missing/null semantics
through retained text and actual effective optional values. Reject duplicate
literal/escaped-equivalent object keys, unknown fields and positional objects.
Retain duplicate ID entries, select the last one as V1 does, and expose the
entire entry ledger so unused/shadowed entries cannot silently disappear from a
future whole-library converter. An explicit absent-manifest constructor differs
from a present empty manifest in its report.

Prepare a sample from this manifest and the sealed wave capture, with a fresh
canonical SampleId supplied by the central allocation caller. Construct the
sample using actual WAV shape/PCM, retained name/defaults and empty description;
preserve original WAV bytes through SampleSource.original_bytes and Imported
with no external path hint. Validate root/crop/loop domains and bounds, retaining
authored crossfade without newly enabling its playback effect. Compare manifest
rate/channels/frame claims to actual WAV shape and retain all conflicts in the
draft. Ordinary admission refuses those conflicts rather than silently dropping
or reinterpreting a persisted claim. This is an explicit unqualified-input
boundary, not completion of all bundles V1's permissive loader might accept.

Return assets and definition together only after admission. Whole sampling/root
identity/asset/revision validation remains required before publication. This
step does not allocate library/map/zone identities or solve staging multiple
module/library allocation plans atomically; those remain the next orchestration
work. It must not publish a library first and then claim a failed module import
was atomic. Zero/unassigned library mapping and full playback-rate/crop/loop
fidelity still use the existing explicit boundaries.

## Evidence and stopping rule

Use actual `bundle::load_bundle` in the existing application conformance file,
with temporary test archives and unchanged production loader. Compare float32,
PCM16 and PCM24 decoded bits, all source rates/channels/shapes, negative minima,
metadata/default/last-duplicate behavior and ignored shape mismatch. Assert the
new draft refuses conflicting claims. Cover closed metadata, exact/one-over
bounds, large source IDs and filename aliases, malformed/truncated/unsupported
WAV, nonfinite/ragged/empty data and no partially admitted assets. Validate a
prepared sample under real canonical publication, strict reload and central
sample/asset copy, including original-byte identity. No test may confuse a
module selected-ID snapshot with evidence that the original WAV was decoded.

Consult this design for the manifest/header asymmetry and dependency placement
before implementation. Then perform a bounded final uncommitted review and the
complete repository/evidence/configuration/MSRV gate, normal-consumer checks and
pending-proposal application/regressions. The established fresh same-family
branch-only waiver remains available if the qualifying reader is unavailable;
it cannot qualify a merge or release. All six pending contract scopes stay open.


## Recorded result

The [quality record](reviews/phase-10a-legacy-sample-assets-quality-results.json)
records the complete 32-command gate, fresh design/code branch-waiver reads and
14 pending-proposal regression commands. Eight new application tests bring the
suite to 70. Actual V1 bundle loads match decoded bits and WAV shape in 36
format/rate/channel combinations; a further 393,216 PCM24 values cover every
signed high word with six low-byte boundaries. Original WAV bytes survive
canonical publication, strict reload and central sample copy with the PCM.

Manifest/header disagreements remain visible and refuse ordinary admission.
This does not qualify all permissive V1 inputs, whole-library/module atomic
orchestration, source-rate/crop/loop playback fidelity or full performance/P07.
No master exit checkbox changes. All six persisted-contract proposals remain
pending and byte-identical; their private regression copies confer no approval.
