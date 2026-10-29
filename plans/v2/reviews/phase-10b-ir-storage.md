# Phase 10B IR assembly and native graph-array storage

Status: checked IR/graph-array component under fresh-reader waiver, 2026-10-29.
No phase exit.

GraphIr now has an explicit fixed-storage builder constructor with typed caps for
seven outer arrays and incoming declared Script-work rows. Actual Layouts and
all build-workspace bounds are checked before allocation. Fluent mutators never
grow fixed storage; the first resource failure stays sticky through later calls,
and build returns it before producing any graph. Other cold callers may retain
convenience Grow assembly; that path makes no fixed outer-capacity claim. All
builders now validate through the same fallible fixed workspace. IrError carries
a typed Copy storage cause, and the native caller preserves it without formatting.

Validation uses sorted kind, canonical Script, derived and logical indexes with
original input positions. Duplicate selection finds the earliest second input
within each original ordered pass; it does not reorder the passes. Node lookup
remains indexed. Script occupancy/work arithmetic, matching-ID replacement,
normalization order, resource/domain checks, cable/modulation checks, scope tuning
and sample/map checks retain their original laws. When Scripts exist, normalized
work rows move into exact P+S storage instead of growing inherited declarations.
Without Scripts, the incoming declaration Vec remains untouched. Its original
capacity and other inherited declarations are separate owners.

Incoming cable records sort by target and original edge position. The pending
walk seeds modulations in reverse order, pops LIFO and appends first-visited
incoming sources in original cable order. Each target expands once, so M+E slots
cover all seeds/expansions even with duplicate cables and cycles. Visited markers
use the kind index; final prepass records are sorted by NodeId and retain the
original first traversal's ModulationId. The private retained BTreeMap becomes
a fixed Vec with unchanged lookup meaning. No persisted representation changes.

IrStorageQuote counts outer arrays plus the complete build workspace. The latter
includes kind/identity indexes, incoming/pending/visited/prepass arrays and fresh
normalized work rows. Actual retained accessors reconcile capacities. Quotes use
checked Layout/byte/count arithmetic without allocation or identity issuance.
They exclude nested Script/map/sample resources, other incoming declarations,
allocator overhead, inline headers, external destructors and later clones. Input
declaration deallocation is accounted separately in byte-counter witnesses.

The native compiler selects fixed IR assembly from readonly snapshot metadata:
all voice/effect nodes and policy stages, original/effect/stage edges, matrix slot
capacity, sampler-map count and referenced map zone totals, one tuning and no
Core Script rows. The current kind mapper refuses active unsupported Script kinds.
Missing active maps retain their original refusal point. Producer count derives
from the same exclusive/mixed shape, without moving mixed-total validation.
Native node references, lowered node/edge/modulation copies, initial graph reports
and producer declarations now use checked fixed arrays. Canonical global node-ID
uniqueness permits allocation-free unstable reference sorting. Disposition header
clones contain only IDs/static text and allocate no heap.

NativeGraphArrayStorageQuote composes those arrays, retained bindings, fixed IR,
existing auxiliary preparation and bounded active/simple/matrix indexes. Its
returned bound describes graph-product arrays/bindings, excluding its Core plan;
the source assembly's later replacement report remains a separate coexisting
owner. Core plan compilation, sampler-bank and tuning preparation, nested input/
source/snapshot/assets, existing formatted diagnostics and full native runtime
grant remain open. No whole-compiler measurement is compared with this partial
scope, and no CPU/latency improvement is claimed. No shipping dependency, feature,
build configuration, persisted/wire meaning or unsafe code changes.

Six new library tests compare 1000 generated fixed/Grow construction families
against the frozen builder/build and 39 successful cyclic/duplicate-cable graphs
with competing modulation roots. Ordered identity/Script-work cases, sample/map/
tuning ownership and errors, sticky failure and real allocation/excess/nonempty/
full guards are checked. All seven outer constructor and nine workspace reserves
are faulted; nine actual build failures also release the preallocated builder.
The existing safe allocator-event guard verifies cleanup without a new allocator.
Two public integration tests independently measure fixed constructor/full-build
peak and retained backing, readonly/overflow/empty/all-outer shapes and normalized
Script work with inherited declaration capacity deallocation separately reconciled.

Native witnesses independently measure its own array/table constructor exactly,
reconcile actual returned graph-product capacities, and compare complete source,
projection, context, event, origin, work, report and rendered-audio records under
both policies and exclusive/mixed ownership. Invalid mixed totals retain their
original diagnostic. The typed storage bridge allocates nothing. The existing
source fault loop now checks nine reservations: five new graph arrays before its
four original tempo/source arrays, with no net new backing after refusal.

Frozen 3d56e121 Core builder methods/build and native graph/source construction
match their parent exactly after canonical rustfmt and declared import/caller/
visibility/private representation adapters. Original maps, declaration growth,
incoming lists and pending order remain in the Core oracle; its final BTreeMap
records convert to the current private Vec representation only after traversal.
The native oracle uses original Grow assembly with current Core validation,
which is independently checked against the frozen Core build. Shared immutable
types and unchanged conversion helpers remain common. Only newly issued global
labels are normalized in native comparisons.

The [quality receipt](phase-10b-ir-storage-quality-results.json) retains all 19
successful final core commands, thirteen Rust hashes, log hashes, qualified
results, oracle audit and review provenance. Default engine library: 1162 passing
tests and one pre-existing ignored test. Native source integration: 116 passing
by default and 122 in mixed mode. Both public IR storage tests and all 18 boundary
tests pass. The exact conformance list adds only three test-support paths;
dependency controls are unchanged. The gate has no warnings/errors and includes
simulator evidence. The final [document gate](phase-10b-ir-storage-document-gate.json)
checks the three Markdown documents and documentation-checker tests. No feature,
dependency, build configuration or phase-exit change requires the additional
complete repository matrix.

The [design consultation](phase-10b-ir-storage-design-review.txt) found no blocker,
provided duplicate choice stays within each existing pass; implementation keeps
that ordering. The [code review](phase-10b-ir-storage-code-review.txt) found no
concrete defects. The initial Script fixture needed valid out = 1 syntax.
Native report copying uses the existing Clone because Disposition is not Copy;
its ID/static fields add no allocation. Clippy's default-field reassignment was
repaired with a direct initializer. These repairs and final guard witnesses
preceded code review. No post-code-review Rust repair or Clippy allowance was needed.

Readers used configured gpt-6.1-terra with fresh context, without edits, tests,
delegation or synth MCP. No independently attested provider metadata is claimed;
tool FINAL_ANSWERs have no numeric CLI status. These are same-family waiver reads
under AGENTS.md, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-ir-storage-claude-unavailable.txt) terminated
with exit 1 because OAuth expired and could not be refreshed. The user selected
Terra fallback and prohibited Gemini/agy. No merge or release.

Remaining Core/sampler/shared-source owners, complete native grant, actual native
combined-host/private PCM qualification, recording replace/recovery, concrete jobs,
adapters and every 10C–10E obligation remain required under the full Phase 10 goal.
