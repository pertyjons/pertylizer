# V1 decoded-sample report witness

Status: Qualified witness component under the
[implementation read](reviews/phase-10d-decoded-sample-uncommitted-review.txt)
and [quality receipt](reviews/phase-10d-report-v3-quality-results.json). Design
acceptance was recorded by the
[focused independent reread](reviews/phase-10d-decoded-sample-design-focused.txt),
following the
[initial design rejection](reviews/phase-10d-decoded-sample-design-review.txt).
It fills the sample consumer's missing JSON declaration case. It does not qualify
the complete sample converter or change native format 2 or report versions 1/2.

## Consumer evidence and falsifier

V1 bundle loading adds every accepted samples/<positive-u64>.wav to the library,
including unreferenced files. metadata.json is optional (bundle.rs:200), and
ProjectFile has no separate library listing. An asset therefore need not have
any JSON reference. Its filename is its library identity declaration; inventing
a JSON declaration, dropping a valid unreferenced asset, or reporting WAV bytes
as an exact native scalar transfer would violate ADR-0102.

A decoded_sample action must bind a unique captured member, the frozen checked
WAV decoder law, an explicit one-to-one source/native identity map and the final
Sample's PCM. It never claims execution equivalence and retains no native asset,
decoder, project or allocation authority after report completion. A mismatched
capture, decoded bytes, mapping, candidate or full-blob disposition must refuse.

## Explicit identity map

SampleMappings::new(capture, namespace, typed source/native pairs) creates an
immutable intended map. Source IDs are positive synth_core SampleIds; native
IDs are independently allocated canonical SampleIds. Native IDs are opaque: the
explicit pairs define which new native identity represents each legacy resource;
byte equality alone never chooses that relationship. Require all of:

- Each source ID appears once, has exactly one positive-u64 WAV spelling in the
  complete inventory, and names that unique member. Check every member through
  the shared LegacyWaveKey parser; aliases including 01/+1 are ambiguous even
  when their bytes are equal. Reject ambiguous source IDs before mapping or
  decoded evidence. Do not reuse the existing strict library planner's last-wins
  alias selection for this best-effort consumer.
- Every native ID appears once: no many-to-one entity merge, even for identical
  WAV/PCM bytes. Canonical PCM assets may deduplicate while Sample entities stay
  distinct. Missing/zero source IDs, duplicate pairs, source aliases and reused
  native IDs refuse map construction.
- The namespace is the central fresh candidate's intended namespace, not a file
  path or runtime capability. The map contains no allocation authority. The
  converter obtains native IDs from its central checked AllocationBatch, and all
  Sampler/metadata/reference traces must consume this same map. Arbitrary opaque
  ID numbers carry no independent source meaning before that map is declared.

The map lists retained source resources only; corrupt/omitted resources must not
be registered. After candidate validation, bind_sample_mappings consumes it into
a live V3 report builder exactly once. It must match the capture Arc instance
and native namespace, and every target must be an owned Sample in the candidate.
A second binding (even equal), an old report version or a mismatched target
refuses and poisons the builder. Decoded rows cannot be recorded without a bound
map. A cloned row cannot choose another same-PCM Sample: every record path checks
the action's sample against this map. Complete import coverage of all source
members remains the full converter's separate obligation.

## Frozen v1_wav_decode_v1 law

The policy is a fixed law, not an alias for whatever decoder happens to be current:

- RIFF/WAVE parsing under the pinned hound 3.5.1 reader, restricted to IEEE Float32,
  signed PCM16 and signed PCM24. Other sample encodings cannot produce this proof.
- Float32 retains its binary32 bits, including signed zero, and must be finite.
  PCM16 converts its exact signed integer to f32 and divides by 32767 as binary32.
  PCM24 converts the signed 24-bit integer exactly to binary32 and divides by
  8388607 as binary32. No normalization, clipping, dither or resampling is applied.
- Retain decoded sample order, interleave, source sample rate and channel count.
  Require nonzero rate, channels and frames, an integral number of frames, representable
  checked PCM shape/counts and exactly the declared decoded sample count. Reject
  non-finite PCM, empty/partial frames, unsupported encodings or trusted-budget
  exhaustion. Preserve exact original decompressed member bytes separately.
- PCM bytes use the existing PcmF32LeV1 encoding: PTYPCM2-NUL magic, little-endian
  u32 rate, u32 channels, u64 frame count, then interleaved f32 little-endian bits.
  AssetId is SHA-256 of these exact bytes and serializes as sha256:<lowercase hex>.
  Original-bytes AssetId hashes the raw WAV payload, so its hex equals the source
  member digest; it has no encoding tag in its hash.

Changes to parsing, accepted formats, numeric conversion, shape/ordering or
canonical PCM meaning require a new policy ID, never reinterpret this one.
The current LegacyWaveCapture is the checked constructor implementing this law;
final controls must pin its numeric edge vectors and the source parser version.
Actual V1 decoder controls and source freezing still belong to qualification of
the later sample converter; typed evidence alone does not prove execution parity.

## Preparation, wire shape and final candidate

SampleDecodeEvidence::capture(coordinate, &LegacyWaveCapture) runs before the
wave is consumed into candidate assets. It checks a root file blob, a unique
source ID in the complete capture, exact key spelling and byte-for-byte equality
with wave.original().bytes(). JSON/directory/missing sources, aliases and different
bytes refuse. It cannot prove a host's origin for equal bytes: coordinates bind
the declared capture instance, while byte equality proves payload equality only.
The host-ingress obligation remains as in the main V3 design.

The public DecodedSample variant carries opaque SampleDecodeEvidence; its private
fields have no public or deserialization bypass. A caller must obtain that checked
evidence before it can construct or clone the action. Evidence retains only the source coordinate, typed source ID, original AssetId,
and PCM AssetId, with the fixed policy. It holds no CanonicalAsset, decoder or
native document. The converter can thus decode once under LegacyWaveLimits,
prepare evidence, consume the wave into candidate assets, and retain only this
bounded scalar evidence until final report emission. The complete converter
retains at most one prepared proof per member; generic callers own any additional
clones they create. Map rows cannot exceed captured unique members; cumulative decoded PCM/work budgets are
required in the full library converter. No second unbudgeted decode is required.

record_sample_decode(evidence) derives the target SampleId from the bound map and
emits a V3-only DecodedSample action. The serializer fields, in order, are:
kind: decoded_sample; sample: the canonical native SampleId string;
source_sample: the positive legacy SampleId as a JSON unsigned integer;
policy: v1_wav_decode_v1. native_json is the direct JSON spelling of that Sample's
PCM AssetId, including the sha256: prefix, inside the existing diagnostic string.
The existing root blob source carries original byte count and raw SHA-256;
source_document and the member header preserve the filename and original ordinal.
This is the member/declaration-to-Sample/PCM witness without a fake JSON field.

Every emission, including reuse of a cloned action through generic record_at,
rechecks the bound map, source coordinate/capture and native Sample. The actual
Sample's PCM ID must equal the prepared proof. Its source must be Imported with
no invented path hint; if original_bytes is retained, its ID must match the proof's
original ID. Optional original-byte absence is not a claim of native retention.
Validated ProjectDocument asset closure gives the PCM ID its canonical meaning.
Capture that actual PCM ID from the Sample entity, never from a vector index.

Charge the PCM field's JSON bytes once per SampleId to native-capture limits;
charge all wire bytes/escaping to the exact encoded budget. An identical repeated
decode row is idempotent: emit once and charge once. Any conflicting source,
mapping, IDs or candidate refuses. A full-blob Omitted row and DecodedSample for
the same member contradict each other, in either order; reject and poison.
Keep these source dispositions distinct from omissions of dependent JSON owners.

Every bound retained mapping must have one decoded row and a blob-sourced
Unqualified row owned by the same native Sample with capability pcm_decoding.
Both must use the same coordinate; check this in either record order and at
finish. Missing pairs prevent completion. Other generic unqualified rows retain
the existing V3 rules. The completed report still holds only source capture and
small diagnostic values, never native assets or state. Old profiles refuse builder bind/record operations before output; independent
map/evidence preparation has no report profile yet.

## Relationship to JSON references and V3 contract

The [main V3 design](phase-10d-report-export-v3.md) is updated alongside this frame:
its blanket blob-action restriction, JSON-only PCM mapping rule, mandatory JSON
declaration row and generic successful-mapping sentence are superseded by this
specific decoded_sample witness. All unrelated V3 action meanings stay unchanged.
Directories still allow only Omitted/Unqualified; ordinary blobs have no scalar
Exact/ValueChange/default-normalization action. Only the checked WAV witness adds
DecodedSample to unique valid WAV file blobs.

A metadata samples[i].id is a foreign reference to that filename-declared resource;
when present and retained, the converter separately reports its native Sample
entity mapping. A Sampler sample_select instead maps through an owned SampleMap
and zone; its trace must verify the zone's Sample against this same resource map,
not pretend that the SampleMap selector field directly stores a SampleId. Generic
Entity/SnapshotField rows do not independently check this converter obligation
against the resource map. No JSON
reference row is invented when neither reference exists. Metadata values/defaults,
shadowed foreign-reference rows and dependent omissions need their own complete
converter frame; this action chooses none of those policies.

## Required controls and stopping rule

Exercise a real decoded WAV with no metadata and no JSON reference, with exact
wire fields and PCM ID. Refuse ambiguous aliases (including equal-byte aliases),
duplicate/reused map IDs, different capture coordinates, exact-key/different-byte
mismatch, decoder-key mismatch, different candidate PCM/original ID, wrong native
origin, foreign namespace, missing Sample, directories, JSON and older profiles.
Test two distinct source IDs with identical WAV bytes: separate native Sample
entities are required, PCM deduplication is permitted, and a cloned action cannot
retarget or merge them. Test both omission/decode orders, both disclaimer/decode
orders, missing required pairs, idempotent repeats and map rebinding.

Check exact/one-short native and encoded budgets, numeric edge vectors, single-
decode preparation lifetimes, no native-asset pins and all eight JSON unions.
Existing goldens for reports without this action remain unchanged. A false source
claim, accepted mismatch/ambiguous winner, silent identity merge, native asset pin,
false execution-equivalence claim or unfillable contract hole blocks acceptance.
Optional presentation detail does not. The focused design reread preceded implementation; the stable implementation
received its independent read, complete gate and affected test-only rechecks as
recorded above.
