# Phase 10B sample-selection storage

Status: core/release/MSRV controls and fresh code/evidence reads pass under the
documented same-family waiver, 2026-10-29. No phase exit.

Artifact records: [quality results](phase-10b-sample-selection-quality-results.json),
[code read](phase-10b-sample-selection-code-review.txt),
[final evidence read](phase-10b-sample-selection-evidence-review.txt) and
[document gate](phase-10b-sample-selection-document-gate.json).

The compiler's reached-sample flags, reference-slot resolutions and retained
sample-record array now use exact fallible reservations at SampleSelection.
Flags and resolutions reserve the IR sample-reference count. Records reserve the
reached-reference count, a conservative upper bound on distinct sample contents.
Duplicate spare capacity remains charged; the array is neither shrunk nor boxed.
The unchanged lowering/finalization handoff moves its Vec into the plan.

The old node/map/zone walk decides reachability. Unreached references resolve to
None even when equal to a reached reference. Reached references are visited in
IR reference order and deduplicated by complete PreparedSample equality, including
PCM bits; a digest or Arc pointer alone never decides identity. Each distinct
content receives its first reached representative's plan-local slot. Map/zone
order cannot replace that ordering. Clones share the representative's existing
immutable PCM Arc; they do not copy PCM.

SampleSelectionStorageQuote prices all references as reached and distinct using
checked layouts and sums, without allocation or PCM inspection. Its construction
bound includes flags, resolutions and record capacity together; its retained
bound covers the record array alone. Flags are dropped before scheduling,
resolutions remain lowering scratch, and records pass to CompiledPlan. Actual
component measurements count Vec capacities, including duplicate spare capacity.
This is requested Rust backing, not allocator overhead/RSS, a PCM/source lease,
other compiler/renderer storage or a complete native grant. Existing persisted
and report/payload meanings are unchanged.

Every reservation or capacity failure propagates through lower's existing
analysed-preflight refusal path, with its typed stage/cause and no partial plan.
Reservations occur before record cloning and the node walk. Factory refusal
controls therefore prove array cleanup at those ranks, not an exercised failure
after a sample clone or conversion warning. Ordinary successful destruction and
Arc sharing are checked separately. No runtime rendering code changes.

The test original copies the complete parent 65f6397d selection block, adding
only an argument/return wrapper. A whitespace-normalized mechanical comparison
against git show checks that frozen block. It calls neither the replacement
factory nor its quote/reservation helpers. The existing lookup_original retains
the 896a10d7 lowerer and unchanged sample block for cold plan/fault/warning parity;
it is not a render oracle or proof of complete native audio fidelity.
These admitted fixtures compare absent fault fields; they do not provide a new
positive semantic-error witness. Allocation refusals have their separate controls.

Three controls cover:

- empty, unused, reached and equal-but-separately-prepared samples; repeated zones,
  map order differing from reference order, unreached equal contents and first
  reached representative sharing;
- allocation-free quote, zero/overflow, actual peak/net capacities, retained spare
  capacity, every positive reservation role in sticky and one-shot modes through
  first success, array cleanup and restored PCM Arc counts;
- admitted singleton-sampler graphs, complete lowered plan/first-fault/warning
  parity and the real compiler's report-bearing refusal/first-success equality.

The initial full-lowering fixture used FirstMatch in a Global scope without the
required playable voice allocator and tuning. Replacing it with ordinary singleton
samplers then exposed its Mono profile against a Stereo Mix; the final fixture
uses a Stereo profile. Both were test-setup errors; no production behavior was
changed to admit them. Direct helper tests still exercise reachability through
FirstMatch maps; they do not claim those Global graphs compile successfully.

The author framed falsifiers before final verification: changed reachability,
representative/order/slot identity, deep PCM copying, allocating quote,
underquoted backing, swallowed storage failure or retained partial owner. No new
safety boundary or unresolved measurement asymmetry requires a design consultation.
All 19 core commands and the three release/MSRV controls pass on the same four
frozen Rust source hashes. The default engine library has 1224 passed/1 ignored;
the mixed library has 1369 passed/2 ignored. Ignored names/reasons match the
preceding committed component. The release and MSRV filters each run all three
new controls. The fresh code read reports no concrete defects. Claude's recorded weekly quota
failure from the preceding component remains current; the user authorized a fresh
GPT-6.1 Terra fallback and prohibited Gemini/agy. Code review uses the AGENTS.md
same-family waiver, not a qualifying different-family independent review. The final
evidence read also reports no concrete defects. This waiver cannot qualify a merge or release.

Whole compiler/native grants, remaining lowerer arrays and nested/binder/routing
maps, warnings, renderer/shared/nested custody and every other 10B obligation
remain open. Finish all 10B, then stop before 10C-E.
