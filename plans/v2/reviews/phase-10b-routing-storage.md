# Phase 10B routing storage

Status: core/release/MSRV gates and fresh design/code/evidence reads pass under
the documented same-family waivers, 2026-10-29. No phase exit.

The lowerer now prepares channels, bus strips and send nodes through one Pending
owner with exact fallible capacities. Counts come from borrowed authored IR:
Channel kinds in Channel scope, Channel kinds in Bus scope, either send kind,
and Mix kinds in Bus scope. Pushes occur once per authored node outside runtime
instance loops. Finalization uses five further bounded arrays: bus entries,
bus records, channel-tag index, bus-tag index and send records. All eight owners
use Routing, preserving the older preparation stages' fault counters. No Vec
grows or shrinks; successful handoff moves the three output Vecs into the plan.

Channels, strips and sends retain ascending authored NodeId order through
nonallocating unstable sorts. Their keys are unique under GraphIr validation.
ChannelId and BusId retain their existing plan-local minting law. A missing bus
entry still consumes the strip's enumerated ID, so a later emitted bus can have
an ID gap; physical output position never replaces that ID. The three former
HashMaps now use fixed LastIndex rows containing typed key/value and a private
SourceOrder tie. Full (key, original collection order) sorting plus last-equal
binary lookup preserves last-wins semantics even for duplicate tags/entry scopes.
Stored values remain original IDs, not sorted positions. Build is O(n log n),
lookup O(log n), without a linear replacement search per query.

Collection order is unchanged: IR order for bus entries, sorted channel records
for channel tags and successfully emitted bus records for bus tags. A send still
selects its first authored outgoing cable before resolving that target's bus tag;
it never searches for the first resolvable cable. Bus sends remain PostFader
regardless of the input flag; channel sends retain their pre/post kind flag.
Finalization retains the first local semantic fault, folds it behind the
lowerer's earlier fault, and keeps the old partial output. A new storage failure
instead aborts lowering immediately with its typed cause and estimated report,
including when a node already failed. No partial candidate is published.

RoutingShape and RoutingStorageQuote price checked layouts/sums without allocation
or musical execution. Construction conservatively sums all eight capacities;
they need not all coexist at observed peak. Retained backing covers channel,
bus and send record capacities alone. Index quotes include SourceOrder and
padding. Bus/send capacities may exceed emitted lengths after semantic failures;
measurements charge that spare storage. This is requested Rust backing, excluding
allocator overhead/RSS, inline headers, source IR, analysis, other lowerer arrays,
renderer/shared custody or a complete compiler/native grant. Existing report,
serialized, protocol, feature and dependency meanings are unchanged.

The complete 96642481 parent routing block is frozen separately with its old
HashMaps, stable sorts, Vec growth and error paths. An owned-input carrier, local
aliases/prior fault and output tuple enclose it. AST extraction plus mechanical
comparison checks the full block. Besides whitespace, normalization reverses one
exact rustfmt-added brace/comma form around the single-expression bus-entry
None arm at deeper indentation. It calls no new routing factory or index. The
existing 896a10d7 whole lowerer independently retains all old routing/binder/maps
for complete plan/fault/warning parity.

Five controls cover:

- complete cold plan/first-fault/warning parity on sparse/reordered rich routing,
  no-routing and too-long-envelope cases; positive pre/post channel sends and
  chained bus sends assert their expected record counts;
- finite offline audio bits against the old plan on valid fixtures, including
  positive nonzero routed output; faulted cold plans are never rendered;
- allocation-free quote/query, actual construction peak/net retained capacity,
  all eight positive reservation roles in sticky/one-shot modes through first
  success, zero retained partial bytes and real compiler refusal/first success;
- direct malformed finalization with duplicate scopes/tags, ID gaps, missing
  entry/source/target, unknown scope, first-cable selection, first ordinary fault
  and partial/spare output parity with and without an earlier fault;
- explicit index under/overfill capacity errors, zero/overflow layouts and a
  completely empty nonallocating factory/finalizer.

The first three Routing reservations precede scheduling; their missing conversion
warnings are pre-walk absence. The five suffix reservations occur after the
scheduling walk. Their forced failures rebuild a matching estimated preflight
without the positively witnessed baseline conversion warnings. On the separate
too-long-envelope fixture, suffix storage errors retain their typed cause despite
the already recorded NodeNotPreparable error. Each array reserves before its own appends. Suffix tag/send reservations occur
after bus records have been appended, so those ranks also witness partial bus
output cleanup. No hidden output-array growth or reallocation is involved.

All 19 core commands and three release/MSRV controls pass on the same five frozen
Rust source hashes. The default engine library has 1234 passed/1 ignored; the
mixed library has 1379 passed/2 ignored. Ignored names/reasons match the preceding
committed component. Release and MSRV filters each execute all five new controls.

The first extra-control runner lost its execution handle and disappeared while
Cargo/rustc continued under systemd. Both child PIDs were observed working and
then absent; their log reports five passed tests, but no exit status was captured.
That run remains a separate interrupted observation, with unknown terminal codes.
After the children finished, the complete three-control runner passed with
captured zero exit codes using the finished build cache. Sources never changed.

Artifacts: [quality results](phase-10b-routing-quality-results.json),
[design read](phase-10b-routing-design-review.txt),
[code read](phase-10b-routing-code-review.txt),
[final evidence read](phase-10b-routing-evidence-review.txt) and
[document gate](phase-10b-routing-document-gate.json).

The initial Clippy run found two test-only clone-on-Copy calls; both were removed.
An initial oracle audit needed the exact rustfmt None-arm normalization above;
it did not reveal an algorithm difference. The author framed bounds, identity,
error precedence and falsifiers before implementation. Fresh design/code reads
report no concrete blockers/defects. Claude's recorded October29 weekly quota
failure remains current before its November2 reset; the user authorized fresh
GPT-6.1 Terra fallback and prohibited Gemini/agy. These reads use AGENTS.md's
same-family waivers, not qualifying different-family independence. The final semantic/evidence
read is complete and reports no concrete defects. The waivers cannot qualify a
merge or release.

This qualifies the stated component and finite fixtures, not native application
fidelity. Remaining voice/aligned maps, other lowerer arrays, warnings, renderer/
shared/nested custody and whole compiler/native grants plus every other 10B
obligation stay open. Finish all 10B, then stop before 10C-E.
