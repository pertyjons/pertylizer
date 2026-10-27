# Phase 10A strict saved Note Grid joins and source limits

Status: bounded implementation and code review complete; full Work/S007/P07 remains required.

## Scope and falsifier

Continue the [saved resource corpus](phase-10a-saved-resource-corpus.md) through
actual ProjectFile1.1 parsing, original-owner planning/preparation and owned DSP.
The [S007 consultation](phase-10a-work.md#s007-design-consultation-and-carried-consumer-boundaries)
requires explicit handling of dangling graph fallback, last-file Value writers,
cycles and V1's rack migration truncation beyond 32 stages. Standalone fragment
errors do not prove the complete ProjectFile parser's diagnostic contract.

Make Project mode construct the whole raw source before parsing its timeline or
pool fragments; other fixture modes retain their own parsers. Failures must come
from the actual Project parser/plan/prepare layer with typed errors and original
owner revision/allocation/document unchanged. Keep the same valid-source route
and every previous source/clock/audio control. Correct a missing pattern graph's
diagnostic field to note_graph rather than processors; no error variant, stored
meaning, API contract or production dependency is changed.

Use V1's actual Song load preparation for legacy observations: deserialize the
same pattern/pool/rack, call rebuild_note_graphs (including sanitize_connections)
and choose graph-versus-rack playback by the owning lookup law. For rack migration,
call the real migrate_processor_racks_to_graphs and inspect retained nodes and
cleared rack. Do not imitate last-writer selection or the 32-stage truncation in
the oracle. The existing strict zero-drop oracle remains unchanged for qualified
cases. Count actual legacy output drops in the new loaded observations and require
zero before comparing complete tick/pitch/velocity/duration streams.

Cover both scopes where applicable. A drawn cycle remains V1 pass-through after
load but native Project parsing refuses it. Opposite duplicate-Value file orders
must expose actual V1 last-writer behavior; strict native parsing refuses both,
while their unambiguous single-writer controls compile and render. Dangling
pattern/note bindings must refuse, with exact source paths; explicit absence and
a resolvable empty graph are positive controls, including empty-graph precedence
over a nonempty rack. No native fallback is inferred.

Use explicit typed fixture input budgets large enough to retain 32/33 nodes or
rack stages, without raising the native graph-analysis or host limits. A 32-node
spine and a 32-stage rack must preserve their last meaningful stage and render;
33 must refuse before publication rather than truncate. V1's real rack migration
must demonstrate that its 33rd meaningful stage disappears. Retain complete
native receipt counts/ownership for accepted racks. Also exercise the named
maximum delay fields (7680 ticks, 16 repeats) with a sufficiently long saved
pattern, independent explicit native goldens and actual V1 contrast, using the
existing resource oracle/audio path.

A pre-parser failure mislabeled as Project parsing, wrong source field, guessed
legacy fallback, silent native truncation/defaulting, missing final-stage effect,
wrong receipt ownership, accepted one-over capacity, nonzero oracle drops or a
mutated owner after refusal falsifies the relevant claim. Accepted audio cases
use separate plain-note references with the same imported DSP/tuning/PCM; the
actual capture is never post-edited. This does not assert full V1 playback parity.

## Verification and remaining scope

Frame legacy/native differences before depending on them, review the final code
and evidence, and run the complete repository gate plus private pending-proposal
checks. The established fresh-context same-family branch-only waiver applies
while qualifying readers are unavailable; it cannot qualify merge or release.
A false claim, contradiction or contract/oracle hole blocks acceptance; optional
implementation detail does not.

Complete Work/S007/P07, live source publication/coexistence/seek, unsupported
StreamOnset execution, retained DSP/logical identity, multi-instrument routing,
voice/expression/stealing and remaining source/schema/fresh-opening joins still
bind. Keep every unsupported-field refusal and all six pending serialized
approval scopes. No unsafe, format/API break, new shipping edge, stage, commit,
merge or push.


## Recorded integration result

The [quality record](reviews/phase-10a-saved-join-quality-results.json) retains
six new test functions and all 47 bridge tests passing, preserving the earlier
41. Twenty-four source configurations provide twelve accepted audio references,
six actual Project-parse refusals, three planning refusals and three native
analysis-capacity refusals. The max-delay cases add two audible V1 contrasts and
eight exact-budget/one-less pairs through the existing resource helper.

The two initial regression tests fail before repair: fragment pre-parsing masks
the actual Project error context, and the missing pattern graph points at the
processors field. Project mode now parses the whole raw root first; shared
caller limits and the older fragment modes remain. The production diagnostic
names note_graph without changing a stored meaning or error variant.

Actual V1 load sanitation exposes opposite last-writer outcomes; its cyclic
fallback and rack migration are observed through the owning Song APIs. Strict
native source errors retain the original owner. Null/empty-graph controls,
meaningful stage 32, complete receipt ownership and explicit 33 refusals prevent
silent fallback or truncation claims. The named 7680-by-16 delay fields also reach
owned audio with all configured native repeats in both contexts.

All 39 complete-plus-conformance commands and sixteen private-proposal checks
pass without warnings. Each private tree proves exact patch application,
reversal and reapplication. Fresh design/code reads find no consequential defect
in this bounded final scope under the established same-family branch-only waiver;
final evidence review is recorded separately. All pending proposals remain
unapplied. No stage, commit, merge or push.

These are selected source joins and boundaries, not full P07, V1 conversion,
retained DSP/voice/routing, live source/seek or source/schema acceptance. Keep
the complete Work and supplemental frames, all unsupported-field refusals and
the whole-performance marker. Master five checked/three open and all six pending
serialized approval scopes remain unchanged.
