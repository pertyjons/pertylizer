# Phase 10B tempo-map and interval-projection storage

Status: checked constructor component under fresh-reader waiver, 2026-10-28.
No phase exit.

TempoMap construction now reserves exact fallible TempoChange scratch and
Segment arrays with checked Layouts, requested/granted capacities and inserts.
The complete original tempo/order/range validation still precedes allocation.
TempoMapStorageQuote counts these backings from the borrowed change slice without
allocating or validating; a tick-zero baseline is counted only when needed.
The segment order, ramp selection, f64 prefix operations and query/rounding law
are unchanged. Typed TempoStorageError distinguishes layout, allocation and
capacity refusal from the existing semantic errors.

Interval projection retains its FP/input/work checks and their order. Its sparse
observed-endpoint BTreeMap is now a fixed sorted vector sized at two endpoints
per positive input; dispositions use a fixed exact input-count vector. A query
reuses a memoized tick. New observations compute the same forward law once,
check lower then upper neighbors and insert only after successful checks. The
upper check includes an existing equal tick, preserving the old direct-record
behavior: a downward replacement can succeed while an upward one is refused.
Failed order/storage insertion preserves existing contents. Work charges and
complete result/error ordering remain unchanged. All preparation is cold.

IntervalProjectionStorageQuote exposes readonly shape/input and conservative
capacity-only bounds in PreparedBytes. The construction bound covers only its
new observation/disposition arrays; retained projection backing covers its new
disposition array. The supplied TempoMap, input-vector capacity, nested payload
heaps and payload destructor behavior are inherited caller responsibility and
must be charged separately by the full compiler. Map and payloads move without
cloning. TempoMap and projection expose actual retained array backing accessors.
These are backing-layout bounds, excluding allocator overhead and inline headers;
no latency/performance result or complete native entitlement is claimed.

Seven new library tests compare exact segment/prefix bits and queries against the
frozen def62953 constructor over empty/zero-point, step/ramp, invalid-order/range,
extreme and 400 deterministic generated maps. Another 400 generated projection
batches compare complete dispositions, payload values, work and first errors with
the old projection. Three thousand point observations and explicit duplicate/
neighbor cases compare both verdicts and failed contents with the old BTreeMap.
The real array helpers receive allocator/layout/over-grant/full/index faults.
Private constructor fault budgets use the existing safe allocation-event guard,
checking allocation/deallocation counts and non-Clone payload drop counters.
No existing unsafe allocator implementation was changed.

Three new integration tests independently measure the actual public constructors
with the existing allocation-counter dependency: allocation-free quotation,
construction peaks and retained arrays; projection input overcapacity and its
separately accounted deallocation; moved map backing and non-Clone payloads;
and complete heap cleanup after a later semantic conversion error. The old seven
projection integration tests, including FP-mode refusal and a real ramp inversion,
also pass. Input and map allocations are deliberately accounted separately from
projection's new arrays. There is no new dependency, unsafe code, shipping edge,
persisted/wire meaning or timing-law change.

The frozen constructor and projection/BTreeMap bodies match their parent after
canonical rustfmt, preserving literal content. Only imports, caller/type and
visibility adapt the old bodies. Unchanged Segment/Ramp types and forward/query
math are shared; complete segment bits are compared separately from projection
results, so the new observation implementation is not its own oracle.

Initial byte-counter use in the library test binary conflicted with its existing
global allocator. Byte measurement was moved to a separate integration binary;
private fault tests reuse the existing allocation-event guard. Two targeted
Clippy warnings were fixed by naming the segment-bit comparison shape and moving
a test helper before the test module, without allowances. These were harness
repairs before code review. No post-code-review Rust repair was needed.

The [quality receipt](phase-10b-tempo-projection-quality-results.json) retains all
19 successful final core gate commands, nine Rust hashes, log hashes, qualified
library summaries, exact oracle audit and review provenance. synth_engine_v2's
default library run has 1134 passing tests and one pre-existing ignored test.
The seven existing and three new projection integration tests pass. The final
core gate has no warnings or errors; it includes deterministic simulator evidence.
The [document gate](phase-10b-tempo-projection-document-gate.json) checks the final
three Markdown documents. No feature, dependency, build configuration or phase
exit change calls for the additional complete-gate matrix.

The [design consultation](phase-10b-tempo-projection-design-review.txt) and
[code read](phase-10b-tempo-projection-code-review.txt) found no concrete blocking
defects. Readers used configured gpt-6.1-terra with fresh context; no independently
attested provider metadata is claimed. They read without edits, tests, delegation
or synth MCP. Completed tool FINAL_ANSWERs have no numeric CLI status. These are
same-family fallback reads under AGENTS.md's waiver, not different-family
independent reviews. The
[restricted Claude attempt](phase-10b-tempo-projection-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The user
selected Terra fallback and prohibited Gemini/agy. No merge or release.

Exact projected-note admission, caller source/input/payload owners, remaining
native lowering/compiler/preparation inventory and full runtime-byte grant remain
required. Actual native combined-host/private PCM qualification, recording
replace/recovery, job consumers, adapters and all 10C–10E obligations remain open
under the full Phase 10 objective.
