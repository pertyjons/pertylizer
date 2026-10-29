# Phase 10B structural validation storage

Status: checked structural-validation component under fresh-reader waiver, 2026-10-29.
No phase exit.

The standalone cold structural validator now checks a typed storage quote and
reserves exact fallible arrays throughout its own dependency closure. Its public
entry returns the same Validated record or typed CompileError. Compile's existing
validation refusal path preserves the Copy layout/allocation/capacity cause and
returns its preflight resource report. It does not reinterpret a profile limit or
admit a plan through the structural API.

Authored hold aggregation uses a producer-count array after the original producer
rules and per-source reference/compiled checks. The identity index is sorted by
NodeId and retains original positions for borrowed metadata views and walk marks.
Flat outgoing cables sort by source identity, target node/port and original edge
position; modulation dependencies sort separately by source/target identity and
original input position. Incoming cable records retain target and original edge
position. Allocation-free unstable sorting with explicit ties preserves the old
stable successor order without hidden sort backing. No view owns program data.

Mixer strips/entries sort by scope and original node position; sends retain input
order. Checks preserve duplicate-strip scope order, then each entry's duplicate/
missing-strip refusal, then missing bus entries, then send validation. Original
first cable selects the source behind an input. Mixer send cable counts and
fan-in reuse the same indexes. Fan-in still chooses the first original edge's
conflicting destination, names that destination's first two edges, saturates its
count and exempts summed ports. Existing cable, node/scope, modulation and
feedback rules retain their ordered passes.

The iterative walk reuses sorted identity roots and exact node-count marks,
order and stack. At most one frame per active node is retained. Cables precede
modulations; delayed-feedback write edges remain exempt. Script graphs reserve
node-count cycle records and preserve the exact active-stack segment supplied to
the unchanged cycle diagnostic. Without Scripts that diagnostic has no possible
match, so no cycle-record buffer is allocated. Required-output checks count
borrowed nodes, preserve the original first output and allocate at most one
warning at its original warning point. Returned conversions reserve edge count.

ValidationStorageQuote prices every actual index, hold, mixer, traversal, cycle,
conversion, order and warning buffer using checked Layouts. Its construction
bound conservatively sums phases that may not overlap. Its retained bound covers
returned arrays; the accessor reconciles actual capacities. Input graph/program/
snapshot/assets, inline headers, surrounding compiler reports, latency, lowering,
arena, prepared kernels, producer programs and later clones remain separate
owners. This is not a full compiler/native runtime grant or RSS bound. Every
reservation checks actual granted capacity and empty output; insertion cannot
grow. Semantic parity uses adequate allocation; new resource failures can precede
later semantic diagnostics without rewriting invalid input.

Six new unit tests compare full results/errors against the complete frozen parent
validator: 600 generated port/domain/fan-in graphs in two layouts, 156 chain/cycle
identity and edge-order variants, 20 mixer/send variants, 120 producer/source
conflicts, competing modulation cycles, explicit stereo feedback and actual
compiled Script binding cycles with original spans/stack segments. The rich
acyclic fixture exercises all 15 positive reservations, including producer,
modulation, Script-cycle workspace and output warning. Fault rank k produces
exactly 2k safe allocator events from the k preceding fixed allocations and their
deallocations; successful construction plus destruction produces 30 events.
No reallocating/sorting backing is left in that path. Layout/excess/nonempty/full
helper refusal and allocation-free quotation are separately checked. A real Core
compile with injected validation failure retains the typed cause and estimated
preflight report.

Two public integration tests independently measure actual validator peak and
returned backing for empty/short/long chains through 1024 gains, both layouts and
a graph with producer declarations, modulation, Script and output warning. The
input graph stays borrowed, so no inherited input deallocation is subtracted.
Measured peak/retention fit the component quote and actual-capacity accessor;
semantic refusal leaves zero new backing and overflowing quotation allocates
nothing. Existing compiler/graph/mixer/Script tests continue to cover rendered
behavior; this oracle duplicates structural validation, not the whole compiler.

The frozen 2459ac82 production body retains its original maps, nested adjacency,
stable sorts, walk and output allocations. Only imports, the entry's name and
visibility and one relative module path are adapted; the unchanged three-Vec
Validated record and immutable graph/metadata/Script binding/cycle helpers remain
shared. Canonical rustfmt equality audits the complete oracle. Exact text audits
also preserve PortSpec/accessors, Validated fields and the free scope-depth,
modulation and feedback-rule bodies.

The [quality receipt](phase-10b-validation-storage-quality-results.json) retains
all 19 successful final core commands, six Rust source hashes, log hashes, the
frozen-parent audit and qualified runs. Default engine library: 1173 passing tests
and one pre-existing ignored test. Both public validation storage tests and all
18 boundary tests pass. Native source integration remains 121 passing by default
and 127 in mixed mode. Final commands have no warnings/errors and include
simulator evidence. Supplemental logs identify the earlier preflight and the
later rich public fixture explicitly; final core hashes cover all final source.
The [document gate](phase-10b-validation-storage-document-gate.json) checks the
three final Markdown documents and documentation-checker tests. This component
does not trigger the additional complete configuration/MSRV matrix.

The [design read](phase-10b-validation-storage-design-review.txt) and
[code read](phase-10b-validation-storage-code-review.txt) found no concrete
blockers/defects. Both used fresh configured gpt-6.1-terra without authoring the
frame, edits, tests, delegation or synth. Restricted Claude
[design](phase-10b-validation-storage-claude-design-unavailable.txt) and
[code](phase-10b-validation-storage-claude-code-unavailable.txt) attempts each
terminated with exit 1 at the five-hour usage limit before the announced reset.
Under AGENTS.md these are user-authorized same-family review waivers, not
qualifying different-family independent reviews. No independently attested
provider metadata is claimed. An overbroad initial text edit was repaired by
restoring the untouched prefix from the parent; the exact PortSpec audit guards
that restoration. Fixture repairs excluded illegal Output sources and used an
explicit output with stereo feedback interfaces. All preceded code review.
No Clippy allowance or post-code-review source repair.

Complete remaining Core compiler ownership/counting/reservation, native grant and
combined-host/private PCM qualification, recording replace/recovery, jobs/adapters
and every other 10B obligation before stopping. The user put 10C–10E outside this
session. No feature, dependency, build configuration, persisted/wire meaning,
unsafe code, merge or release change.
