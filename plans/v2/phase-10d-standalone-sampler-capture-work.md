# Standalone Sampler source capture

Status: independently reviewed capture stage with scoped controls passing. Full standalone Sampler
node/resource/report/runtime conversion remains required by Phase 10D.
Current constructors still return MissingSamplerResources; standalone reports
still reject project-backed sample evidence with StandaloneCaptureRequired.

## Source authority and declared binding

A V1 standalone Patch/GroupTemplate is JSON only. Its sample IDs refer to the
library in the session where it is applied; the file contains no sample bundle.
A caller must therefore explicitly choose a resource scope. This method chooses
one supplied **V1 project-bundle library export**, interpreted as an export and
never asserted to be the standalone file's original/live session. The source
SampleId namespace is exactly that declared export. A missing resource means
absent from that export, not absent from V1 standalone semantics or every session.
This is an explicit best-effort binding input. Future reports must expose that
qualification; no hydration/audio-parity claim is established here.

Capture two separate immutable sources: (1) the actual standalone JSON as an
explicitly typed primary under logical key `source`; (2) the supplied actual V1
bundle capture, including its own original project.json, metadata and wave
payloads under the existing project-bundle layout. Do not wrap standalone modules
in a ProjectFile, manufacture a project.json, copy defaults from the export's
project into the standalone source/package, or invent inherited tuning/glide.
The project document in the export is actual input bytes, not a substitute for
the standalone primary. Neither source authenticates host I/O or original
session provenance. The host owns honest resource-export selection and bounded
reads/CRC/enumeration before capture.

The new StandaloneSamplerCapture pairs those sources without merging their
member namespaces or coordinates. Its constructor requires a supplied completed
project-bundle SourceCapture; plain-project or standalone primary cannot serve
as the export. Re-admit the supplied export's exact members in original ordinal
order, using its original project.json dispatch, into a fresh capture whose
allowances are the remaining cumulative CaptureLimits after the standalone
primary. The existing immutable bundle capture guarantees that logical
`project` came from physical project.json, so replaying that known layout is
not synthesizing project content. Preserve all metadata/waves/unknown members,
including aliases; no winner is selected and no payload is rewritten.

Both primaries are decoded from their actual bytes with their actual kind.
SourceDocument.decode_standalone_bytes checks primary byte/manifest limits
before allocating text, analogous to project decode_bytes. Depth/value/pointer
limits apply during JSON/index admission. Patch.version remains author data, not a project-version selector.
GroupTemplate has no version field; unknown source fields stay inert. The re-admitted export retains its actual V1
project version independently of the standalone current-module profile.

## Bounds, coordinates and consumers

Charge primary plus all export members against one cumulative member/name/
payload/value/pointer budget. Preserve old project-bundle name accounting,
including physical project.json plus logical project. Enforce primary byte/depth
bounds independently for both primaries. Check the remaining member allowance
before allocating the replay inventory. During replay, charge each member's name
and payload before copying, and apply remaining JSON value/pointer/depth limits
while admitting its index. Earlier bounded members may have been staged before
a later member fails; no whole-inventory allocation preflight is claimed.
Return the pair only when both captures complete; failure returns neither source
pair nor native data. These
bounds are cold data/work limits, not retained/transient heap grants. Caller
must admit its already held input capture and construction peak independently.

The standalone capture has only its real primary: is_bundle is false and it
justifies no missing metadata/wave coordinates. Missing-resource coordinates
exist only on the separate actual project-bundle export, under its already
qualified layout law. Equal-byte captures remain different coordinate scopes.
The existing SourceMemberName.primary() still means project; the new accessor
returns the actual capture's primary. Existing project constructors/ordinals,
aliases, poisoning, incomplete inventory, dispatch and wire observations remain
unchanged.

The shared library/map producers consume ONLY the pair's actual project-bundle
export. They must reject the standalone capture as a library source rather than
emit bundle-import constructor/default rows against it. Existing metadata
fallback/root-60 and map laws then describe the declared export's bundle-import
interpretation, never a guessed live standalone library. Their resulting traces
and bindings retain the export capture's identity, separate from standalone node
coordinates. Future node conversion must deliberately join both scopes.

This stage does not join them or serialize new standalone report evidence.
Existing standalone conversion/report/census guards remain. Report V1 currently
has no source_members; a future captured-report contract needs its own concrete
frame and any required serialized-contract approval. No native/report version,
shipping dependency, runtime activation or file/publication authority changes.

## Falsifiers, review and verification

Any of these blocks acceptance: wrapping standalone data in a project; adopting
export project defaults; treating an arbitrary loose inventory as a V1 source
library; describing export absence as inherent standalone absence; missing
source/export separation; changed bytes/ordinals or lost aliases on replay;
shared-budget bypass; accepting a plain/foreign source as a bundle export;
using foreign coordinates/bindings; bundle-default evidence minted from the
standalone primary; old project behavior/wire regression; or claiming node/
report/runtime completion from this stage. Optional detail does not block.

The first independent consultation found the unsupported loose-inventory
absence law and an early-byte-limit ordering defect. Findings were read and
reported before replacing that frame. A focused consultation must verify the
new explicit actual export authority, two-capture separation and cumulative
re-admission method before acceptance. Final uncommitted review covers this
bounded source/capture/library scope; it must not delegate.

Controls use both actual standalone root kinds plus a separately captured V1
project-bundle export with real WAV/metadata. Cover exact bytes/lexemes/ordinals,
actual independent versions, source/export coordinate custody, missing/aliased
export resources, cumulative exact/one-below limits, invalid source/export and
failed construction, source-to-library refusal, and real library/map preparation
against the export. Rerun existing project capture/library/report controls and
the evidence/affected Rust gates. Full Phase 10D scope remains active.

The focused design consultation resolves the source-authority and byte-ordering
issues. Its remaining factual correction (Patch.version, not Metadata.version;
GroupTemplate has no version) is applied above. The implementation's byte entry
point checks before text allocation, and library staging refuses standalone
capture explicitly. All six new controls and the existing source-capture/library
controls pass. Independent final uncommitted review remains required.


The independent uncommitted review finds no source-authority or budget safety
hole. It finds one false method claim: the code pre-checks member count and
charges other dimensions per member, rather than rejecting every insufficient
export before any staging. The bounded per-member behavior is now described
accurately above, without changing the implementation, limits or source law.
That repair uses author self-audit and the fast documentation gate; it changes
no reviewed source-authority conclusion, code or acceptance threshold. The
review's optional exact-error/double-blank suggestions are not acceptance gaps.


An isolated mutation replaces the remaining-limit calculation with the original
full limits. The real cumulative test fails at dimension 0 (shared member count),
proving that the pair cannot silently receive two full allowances. The isolated
file is restored byte-for-byte; primary is untouched. The final source passes
all 1,900 mixed-source model tests across 105 suites (four ignored), the evidence
gate, 52 documentation-checker tests and all-target model Clippy. Existing
source-capture/library controls (19), the six new controls and 31 standalone
source/report controls also pass. The corrected method and diff checks pass.
These are capture-stage controls, not full repository or Phase 10D acceptance.

The final eight application builtin/receipt controls also pass, including both
actual corpus runtime probes. The old eight-way Serde receipt predates this
production capture/library change and cannot qualify its changed closure; the
full required gate is still pending before commit or phase exit.
