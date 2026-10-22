# SPEC: Project Format V2 Envelope and Assets

| Field | Value |
|---|---|
| Status | Current |
| Phase | 0B/10D |
| Created | 2026-10-21 |
| Last reviewed | 2026-10-21 |
| Based on | ADR-0016, ADR-0017, ADR-0014, ADR-0035 |
| Invariant prefix | FORMAT |
| Supersedes | — |
| Superseded by | — |

## Scope

Native V2 container, strict envelope dispatch, canonical asset bytes, bounded decoding and whole-input V1 conversion.

## Non-goals

No complete canonical document field schema or production reader/writer implementation. 10A owns the closed
document schema; 10D must implement it before a V2 file can be accepted.

## Terminology and accepted decisions

A native project is a ZIP archive, including an asset-free project. Native file extension is `.ptz.zip`; its
internal envelope, not the extension, chooses the decoder. V1 archives with that extension remain converter
input with their own original meanings.

The accepted ADRs in Based on own rationale; this specification owns the current
contract. Acceptance of a specification is not implementation qualification.

## Invariants

1. **FORMAT-INV-001** — Every native project is ZIP with DEFLATE method 8 for
   every file entry. It contains exactly one `project.json` plus the referenced
   asset closure, sorted by canonical path on write. No encryption, multipart
   archive, symlinks, directory entries, duplicate names, absolute/backslash paths,
   traversal segments or undeclared files. ZIP64 is allowed within trusted read
   limits; no automatic extraction into arbitrary filesystem paths. Write fixed
   DOS timestamp 1980-01-01 00:00:00 and no comments/platform metadata. Semantic
   determinism requires identical decoded content/canonical asset bytes, not
   identical compressed bytes across DEFLATE-library versions.
2. **FORMAT-INV-002** — `project.json` is UTF-8 JSON with exactly required root
   fields `format`, `version`, `document`, `assets`. Format is
   `pertylizer-project`; version is integer 2. Document is the closed canonical
   10A schema, not an arbitrary object bag. Assets is an array sorted by ID.
   Reject duplicate keys, missing/unknown fields, null where not explicitly
   optional, non-finite/out-of-domain numbers and unknown versions before document
   decode. Optional fields are explicit in their owning schema, never implicit
   defaults for required fields. Before V2-only archive member checks, inspect
   bounded `project.json` dispatch fields: the V2 format tag/version selects this
   decoder, a declared V1 envelope selects the separate converter, and ambiguous
   or unknown envelopes refuse. Never feed V1 members through V2's exact-entry
   check first. For non-ZIP input, a bounded UTF-8/JSON dispatch read selects only
   the explicitly declared V1 project, patch, group-template or recovery input
   contract requested by that import/open operation. Unknown or ambiguous JSON
   refuses; it never becomes native V2. An extension is only a picker hint.
   Writers sort unordered keys/maps; authored arrays
   retain order. Native readers do not accept V1 as V2 or guess from extension.
3. **FORMAT-INV-003** — Asset records have exactly required fields `id`, `path`,
   `byte_length`, `encoding`. ID is `sha256:` followed by 64 lowercase hex digits
   of the exact uncompressed canonical bytes. Length is a checked nonnegative
   64-bit byte count at the serialization boundary. Path is
   `assets/<digest>.pcm` for `pcm-f32le-v1` or `assets/<digest>.bin` for
   `source-bytes-v1`. These are the only initial encodings. IDs/paths are unique;
   mismatched length/digest, unsupported encoding or equal digest with unequal
   bytes refuses. Every referenced asset exists, every packaged asset is declared
   and referenced, and canonical bytes never depend on a host path.
4. **FORMAT-INV-004** — Canonical PCM bytes are: eight magic bytes `PTYPCM2\0`,
   little-endian unsigned 32-bit sample rate, unsigned 32-bit channel count,
   unsigned 64-bit frame count, then frame-major interleaved IEEE-754 binary32
   little-endian samples. Header length is 24 bytes; checked total length is
   24 + frames * channels * 4. Rate/channels/frames are positive and satisfy
   the canonical schema plus trusted limits. Reject non-finite samples; preserve
   finite sample bits including signed zero. Header metadata is part of the
   digest. Document sample entities own name, description, root/crop/loop and
   source provenance; shared bytes do not merge those entities. Optional original
   source bytes are inert separately referenced assets, never substitutes for
   missing canonical PCM or automatic relinking/execution authority.
5. **FORMAT-INV-005** — A trusted FormatReadLimits profile is required before
   reading. Initial defaults: 100,000 entries, 64 MiB JSON, 8 GiB per asset,
   32 GiB total decoded bytes, 128 JSON nesting levels, 64 channels and 768,000 Hz
   PCM rate. These are admission limits, not sample resampling/clamping rules.
   Validate checked size products, entry metadata and remaining decoded budgets
   before allocation; enforce limits while streaming even if archive headers lie.
   Reject trailing PCM bytes/invalid header, nested archive interpretation and
   excessive JSON structure before publishing. User-supplied files cannot raise
   their own limits. Platform address-space/allocation failure is also refusal.
6. **FORMAT-INV-006** — Decode/convert/validate/open are separate phases over
   immutable input. V1 converter retains original files, qualifies old IDs by
   owner, remaps complete reference closures and reports every field/capability
   disposition, including octave, solo and canvas size. Unsupported catalog,
   seed, reference, asset or musical behavior refuses the whole ordinary import;
   no successful partial conversion or unevidenced parity verdict.
   This converter gate precedes opening: merely storing all source values is not
   a qualified musical conversion. Unqualified V1 shared-track controls/sends or
   layering refuse ordinary conversion even if a V2 document could store them.
   A native V2 document with such valid authored values may open editing-only.
   A V1 conversion that has passed every source-behavior/fidelity requirement
   may also open editing-only if later compilation or host admission fails;
   host capacity alone is not an unsupported conversion. No editing-only open
   bypasses the earlier source-conversion gate. Validate the
   complete authored candidate and assets before atomic open. Malformed/invalid
   content and missing/corrupt assets preserve the old document. Compilation or
   host-admission failure instead permits an editing-only open with explicit
   diagnostics, playback disabled and repair/save available. End the previous
   runtime lifetime before publishing a new document instance; never play its
   old audio under the new document. Host transition failure preserves the old
   authored document and reports interruption under APP-INV-005/I/O lifecycle.
   An explicit salvage workflow may
   create a separate validated untitled dirty candidate with a retained loss report;
   it does not count as faithful ordinary conversion.
7. **FORMAT-INV-007** — Save captures one immutable revision and asset closure,
   writes a temporary sibling file, verifies completion and atomically replaces
   the destination before updating the saved marker. Surface I/O, sync and rename
   failures; preserve the previous valid file on pre-replacement failure. If a
   post-replacement durability step fails, report the replacement/durability
   outcome explicitly and keep the saved marker unchanged; never claim the old
   bytes survived a completed replacement. Recovery uses the same canonical
   container/assets with a separate versioned recovery association sidecar outside
   the native archive, never an undeclared ZIP member.
   GC cannot release assets retained by current/history/recovery/job snapshots.

## Types and ownership

Project Core supplies the closed document and typed asset references. Project I/O owns FormatVersion, AssetId,
CanonicalAssetPath, ByteLength and FormatReadLimits validation. Host paths remain service configuration;
provenance is inert authored text. Assets are immutable; jobs/history/recovery hold leases. Exact
recovery-record fields are a 10C/10D consumer obligation.

## Lifecycle and timing

Bounded container dispatch, strict decode and complete authored-reference/asset
validation precede one Application Core open commit. Attempt audio compilation
and admission separately; their failure selects editing-only mode with playback
disabled under APP-INV-005. File identity is distinct from runtime revision.
V1 patch/group-template import is separate content conversion using the same
owner-qualified rules; new standalone export schemas remain gated before use.

## Failure and diagnostics

UnknownVersion, UnknownField, DuplicateKey, ArchivePathInvalid, ReadLimitExceeded, AssetMissing, AssetCorrupt,
UnsupportedConversion refuse publication with typed target/field diagnostics. Resource
or I/O failures cannot become empty samples/default projects. Input and prior project remain untouched until
the declared publication step.

## Real-time and resource constraints

All archive/codec/hash/file operations run off audio. Limits apply before and during decode and use checked
arithmetic. No absolute path is extracted from a project. Platform-safe atomic replacement/durability is
tested per supported OS before cutover; Linux is prioritized, not proof for other platforms.

## Conformance tests

| Invariant | Named test obligation and first consumer |
|---|---|
| FORMAT-INV-001 | asset_free_project_is_deflated_zip_and_paths_are_closed; required before 10D; specified conformance, not an executed V2 claim |
| FORMAT-INV-002 | strict_envelope_unknown_duplicate_missing_old_version_rejection; required before 10D; specified conformance, not an executed V2 claim |
| FORMAT-INV-003 | asset_digest_length_path_and_closure_rejection; required before 10D; specified conformance, not an executed V2 claim |
| FORMAT-INV-004 | canonical_pcm_header_and_finite_bit_round_trip; required before 10D; specified conformance, not an executed V2 claim |
| FORMAT-INV-005 | lying_archive_sizes_and_decode_budget_refusal; required before 10D; specified conformance, not an executed V2 claim |
| FORMAT-INV-006 | invalid_open_preserves_old_project_valid_unrenderable_opens_editable; required before 10D; specified conformance, not an executed V2 claim |
| FORMAT-INV-007 | atomic_save_failure_replacement_and_asset_lease_retention; required before 10C/10D; specified conformance, not an executed V2 claim |

## Unresolved questions

No unresolved choice blocks this envelope contract. 10A supplies the complete document schema and valid
examples. 10C/10D implement history/GC/recovery records and platform replacement tests before enabling those
consumers. New standalone patch/template exports require their own closed versioned schemas; V1 export API
changes outside recorded approvals remain gated.
