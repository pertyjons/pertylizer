# Phase 10B native effect and modulation preparation storage

Status: checked auxiliary component under fresh-reader waiver, 2026-10-29.
No phase exit.

Effect preparation now validates topology and the exact order set through borrowed
scans, then reserves exact fallible ReadyEffect and Disposition arrays for the
ordered count. Duplicate order IDs, missing/extra membership and topology retain
their original first diagnostics. Last-node lookup preserves the old BTreeMap's
replacement behavior in malformed direct probes. Effect mapping returns a zero/one
dormant-field Option, eliminating its temporary Vec. All qualified effect kinds,
fields, identities, reports and output order remain unchanged. Borrowed membership
validation may scan pairs of bounded nodes; this is cold preparation and supplies
no CPU/latency improvement claim.

Modulation preparation borrows the current typed Native parameter key and rejects
Script selectors with the same diagnostic, removing serde_json::Value and String
inspection. Route output and stable merge scratch use exact fixed capacity equal
to all matrix slot counts, including inactive slots. The merge chooses the left
record on equality without allocating, preserving even equal-key direct probes.
Slot traversal, first semantic errors, active-node insertion and the late combined
edge refusal remain unchanged. The separately owned audible-component set copy
is charged at its actual capacity rather than its shorter current length.

GraphAuxiliaryStorageQuote counts both effect chains' output/report arrays,
route output/sort arrays and the audible set copy using actual Layouts and checked
byte sums. Pre-plan quotation derives active capacity from active_nodes' original
graph-node grant; lower_graph refuses a mismatching actual grant. Quotes allocate
nothing, execute no sources, serialize no selectors and issue no identities.
The prepared-owner bound removes dropped set/sort scratch. These are temporary
graph inputs; the bound does not describe final NativeProgram retained storage.

IR builder output, Core compilation, sampler preparation, shared source preparation,
nested graph/source/snapshot/assets and selector text, existing formatted error
strings, later copies, external destructors, allocator overhead and inline headers
remain separate. No whole-compiler allocation measurement is compared with this
partial component bound. Full compiler/native runtime grant and actual native
combined-host/PCM qualification remain mandatory. No persisted or wire meaning,
shipping dependency, feature, build configuration or unsafe code changes.

Seven new tests cover both effect scopes, all six distortion laws, mono delay,
both compressor detectors and dormant metadata. Readonly quotes, exact actual
backing peak/retention, layout overflow, malformed topology/order/missing/extra/
duplicate IDs and last-node replacement are checked. Routes exercise disabled
and absent inputs, typed selectors and first-error cases, exact/one-short edge
caps, spare audible capacity and wrong active grants. Generated equal-key merge
families fit their fixed scratch without allocation; short scratch refuses before
mutation. Native key inspection allocates nothing.

Every new effect/route array reservation is faulted through the actual checked
helper, and a separate test-only hook faults the actual binding reservation used
by audible-set copying. Existing typed binding errors and normal behavior stay
unchanged. Failures release all newly allocated backing. A full compiler fixture
with nonempty channel/master effects and four reordered matrices also faults each
of the first six actual auxiliary reservations with zero net new bytes. Its actual
auxiliary constructor peak and prepared retention fit the composed quote while
inherited graph, snapshot and original active-set owners are outside the counter.

Frozen 3ece7c2d effect mapper/preparer, selector/routes, graph construction and
source assembly match their parent exactly after canonical rustfmt and declared
import/caller/visibility adapters. The graph oracle calls the old effect and route
constructors, and source compilation calls that graph oracle. Original map/set,
JSON/String inspection, growing arrays and stable sort remain in the reference.
Shared field conversion helpers and immutable domain types are unchanged.
Prepared effects, reports, routes and active sets are compared directly; actual
channel/master chains and the multi-matrix graph also compare complete source,
projection, context, event, origin, work and report records and rendered audio
under both output policies. Only freshly issued global labels are normalized.

The [quality receipt](phase-10b-native-aux-storage-quality-results.json) retains
all 19 successful core commands, seventeen Rust hashes, log hashes, qualified
results, exact oracle audit and review provenance. The default engine library
has 1156 passing tests and one pre-existing ignored test. Native source integration
has 115 passing tests by default and 120 in mixed mode. All 18 crate boundary
tests pass; its exact conformance list adds only the two new frozen test-support
files naming Core and the frozen modulation file to the separate V1-value source
list. Resolved shipping/default/all-feature dependency checks remain unchanged. The gate has no warnings/errors and includes simulator evidence. The
final [document gate](phase-10b-native-aux-storage-document-gate.json) checks the
three Markdown documents and runs the documentation-checker tests. No feature,
dependency, build configuration or phase-exit change needs the additional complete
repository matrix.

The [design consultation](phase-10b-native-aux-storage-design-review.txt) and
[code review](phase-10b-native-aux-storage-code-review.txt) found no concrete
blocker or defect. Initial test compilation needed a boxed ModMatrix fixture and
a nonshadowing helper name; its rename also required restoring validate_active's
call spelling. These fixture repairs preceded code review. No post-code-review
production repair or Clippy allowance was needed. The initial core run exposed
a missing explicit V1-value oracle path; the focused boundary reread found no
defects. The final core run repeats all commands with that repaired list, and the
superseded failure is retained in the quality receipt. Existing source comparison and fault
helpers are shared with narrowly widened test-only visibility, with unchanged
comparison/fixture bodies.

Readers used configured gpt-6.1-terra with fresh context, without edits, tests,
delegation or synth MCP. No independently attested provider metadata is claimed;
tool FINAL_ANSWERs have no numeric CLI status. These are same-family waiver reads
under AGENTS.md, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-native-aux-storage-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The user
selected Terra fallback and prohibited Gemini/agy. No merge or release.

Remaining IR/graph output, Core/sampler/shared-source owners, complete native grant,
actual native combined-host/private PCM qualification, recording replace/recovery,
concrete job consumers, adapters and every 10C–10E obligation remain required under
the full Phase 10 goal.
