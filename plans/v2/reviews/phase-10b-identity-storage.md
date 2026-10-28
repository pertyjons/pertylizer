# Phase 10B fresh identity-construction storage

Status: checked constructor component under fresh-reader waiver, 2026-10-28.
No phase exit.

Fresh IdentityTable and LiveNotes construction now reserves exact fallible slot
and producer-span arrays. Checked Layouts, granted capacities and insertions
refuse storage failure through typed IdentityStorageError instead of relying on
infallible allocation or vector growth. Later failures destroy earlier arrays.
The original semantic checks and their first-error order remain unchanged:
IdentityTable checks the producer limit while LiveNotes retains its original
asymmetry and accepts arbitrarily many zero-width producer spans if storage fits.
Both retain their saturating extent calculation and index-space refusal.
IdentityTable still issues its unique ID after semantic checks and before
conversion/allocation; storage refusal consumes that ID permanently. LiveNotes
uses the supplied ID. Initial spans, slots, counters and generation ceiling,
and all mint/release/resolve/retirement algorithms remain unchanged.

IdentityConstructionStorageQuote counts actual Slot, Option<LiveNote> and Range
Layouts from borrowed ranges without allocating, issuing an ID or validating
constructor semantics. Private-field slot and producer counts preserve units.
Distinct table and registry backing bounds use PreparedBytes; checked count,
layout or byte overflow is a storage refusal. Actual retained-backing accessors
count both arrays' capacities. These bounds cover fresh constructor array
backing, excluding allocator overhead and inline headers. Working copies, minter
splits, lifecycle lists and exact-event admission's other owners are outside this
component and remain necessary for the full native compiler/preparation grant.
No complete grant or performance claim is made.

Three new library tests compare initial state and semantic acceptance/errors
with frozen 9280d809 constructors over empty/zero-width ranges, index and producer
boundaries, generation ceilings and 400 deterministic generated range families.
Every positive reservation position is faulted; the existing safe library
allocation-event guard verifies cleanup. A failed table construction consumes
its ID. Actual helpers receive layout, allocator, over-grant, nonempty and full
insertion faults. Two new integration tests use the existing allocation-counter
dependency to independently measure allocation-free quotation, public constructor
peak/retained bytes and semantic refusals without partial allocation. No new
unsafe code, dependency, persisted/wire contract or hot-path behavior is added.

The frozen constructors and span helper match their parent exactly after
canonical rustfmt with only declared import/caller/type/visibility adapters.
Literal contents and original infallible allocations remain in the oracle;
complete initial slots/spans/counters are compared separately. Existing identity
lifecycle tests also pass under the final core gate.

The [quality receipt](phase-10b-identity-storage-quality-results.json) retains all
19 successful final core commands, six Rust hashes, per-command log hashes,
qualified library results, oracle audit and review provenance. The default
synth_engine_v2 library run has 1137 passing tests and one pre-existing ignored
test; both new public storage integration tests pass. There are no warnings or
errors. The gate includes deterministic simulator evidence. The
[document gate](phase-10b-identity-storage-document-gate.json) checks the final
three Markdown documents. This component changes no feature, dependency, build
configuration or phase exit requiring the additional complete-gate matrix.

The [design consultation](phase-10b-identity-storage-design-review.txt) and
[code review](phase-10b-identity-storage-code-review.txt) found no concrete defects.
No post-code-review Rust repair was needed. Both readers used configured
gpt-6.1-terra with fresh context, without edits, tests, delegation or synth MCP;
no independently attested provider metadata is claimed. Completed tool
FINAL_ANSWERs have no numeric CLI exit status. These are same-family waiver
reads under AGENTS.md, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-identity-storage-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The
user selected Terra fallback and prohibited Gemini/agy. No merge or release.

The remaining exact-admission/native compiler/preparation inventory and full
runtime grant, actual native combined-host/private PCM qualification, recording
replace/recovery, job consumers, adapters and all 10C–10E obligations remain open
under the full Phase 10 objective.
