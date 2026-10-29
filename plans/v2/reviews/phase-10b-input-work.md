# Phase 10B flat lowerer input/output work

Status: final core/release/MSRV gates and fresh design/code/evidence reads pass
under the documented same-family waivers, 2026-10-30. No phase exit.

All remaining nested input/output work in the lowerer now uses eight fixed
arrays: voice identity rows and buffer payload, compensated-edge rows and buffer
payload, compensation source pairs, bound input rows, additional input buffers
and authored output buffers. This removes both nested HashMaps, their child
Vecs, per-edge source/buffer allocation, per-port resolved Vecs, per-instance
summed Vecs, nested bound rows and the separate sums Vec. Authored outputs now
reuse fixed backing. Unbounded warnings
and the other compiler/renderer/shared/native owners remain separate.

Seven typed count bounds price eight capacities because bound rows and outputs
share the maximum runtime instance count. Voice payload counts descriptor-bearing
voice nodes times voices. Each known nonzero compensation edge gets a fixed
segment sized by its target's instances. Source-pair scratch uses the maximum
instance count when compensation exists. The additional-input bound sums all
matching input declaration occurrences times target instances over IR edges,
conservatively including first cables, One ports and FeedbackDelay arrivals that
will not be used. Declarations beyond MAX_INPUTS still count. All physical count
conversions, sums, products, layouts and byte sums are checked without allocating
or executing DSP. The quote covers all eight simultaneous full capacities,
including initialized but unpublished payload and unused spare capacity.

The metadata walk requires strict latency EdgeId order and rejects unknown
nonzero compensation entries. Its contract takes the same immutable IR and path
analysis; it does not separately qualify missing/unknown zero latency rows.
The preceding LoweringSchedule pass already checks complete eligible coverage.
No sorted index position supplies an authored identity or virtual buffer value.

Voice rows associate stable NodeId with a fixed physical segment and optional
published length. Insert supports the old last-value behavior, including shorter
and present-empty values; unused cells stay masked. Aligned rows use the pair
of target NodeId and EdgeId. Activation clears only that target's group and
lookup can only see the active target. Different keys own distinct segments.
A writer publishes its compacted length only on finish; unfinished writers
remain absent. Repeated visits to the same edge replace its segment. Surviving
source pairs retain their original instance for scheduling but their buffers
remain compacted, preserving the old later get(instance) behavior even in the
unit missing-source driver. These drivers do not qualify invalid native graphs.

Per-port resolution now keeps the first buffer inline and appends later ones
to the instance's span. The split resets for every declaration, while each
bound row's span covers all its ports. The old aligned-hit continue still
precedes the One-port break; ordinary hits retain their old break. All instances'
inputs and widening still precede contiguous authored steps. Only then do the
checked bound/output pairs drive accumulates, in the old instance/cable order.
Output storage stays alive through voice sums, modulation and taps. All eight
arrays are explicitly dropped after the node walk, before note binding. Their
backing is not retained in the plan; operations and input boxes remain priced
by their existing owners. Headers, borrowed IR and allocator overhead/RSS are
excluded. This is not a whole compiler peak or native grant.

LoweringInputs reserves eight positive prefix roles before walking. Typed
allocation/capacity failures use the existing estimated lower-error fallback
and its earlier-preflight precedence. Prefix absence does not prove cleanup
after a conversion or precedence past an already recorded node fault. Cold
destruction retains no partial bytes. Initialized BufferSlot placeholders never
escape an unpublished row. Range, length and paired-row checks return typed
errors rather than panicking or silently truncating.

The complete frozen old lowerer and old Lowering helpers remain byte-for-byte
unchanged from a08068e0. Their old HashMaps/Vecs execute independently of the new
work helpers. The parent HashMap import is now test-only so those references
still compile. Reused fixture constructors have test-only visibility changes.
The outdated no-input prepass comment now describes the dependency closure that
the existing validator actually checks; no validation policy changed.

Eight controls cover physical eight-array peak/capacities and empty retention;
voice identity/replacement; compacted aligned holes and unfinished writers;
distinct known aligned targets and resets; per-port splitting beyond MAX_INPUTS
and the aligned One-port continue; full parent plan/fault/warning/prepass and
finite offline bit parity; all eight sticky/one-shot prefix refusal ranks through
first success in the factory and real compiler; and zero/overflow/range/capacity/
metadata rejection. Positive graphs cover compensation, voice groups, notes,
taps, summed routing, feedback, own/deferred modulation and Script metadata.
Faulted plans never render; a separate Global monitor emits nonzero samples.

All 19 core commands and three release/MSRV controls pass on the same eight
Rust source hashes without warnings or errors. Default engine tests have 1257
passed/1 ignored; the mixed library has 1402 passed/2 ignored. Complete ignored
rows/reasons match the preceding modulation-work component. Release and MSRV
filters each run all eight new controls.

Artifacts: [quality results](phase-10b-input-work-quality-results.json),
[design read](phase-10b-input-work-design-review.txt) and
[code read](phase-10b-input-work-code-review.txt),
[final evidence read](phase-10b-input-work-evidence-review.txt) and
[document gate](phase-10b-input-work-document-gate.json).

The author framed falsifiers before implementation. Fresh Terra design review
found no contradiction and identified the per-port reset, declarations beyond
MAX_INPUTS and output lifetime requirements above. Fresh code/semantic review
found no concrete defect, contradiction or contract hole. Final evidence review
found no concrete blocker after checking source/log hashes, recorded results,
unchanged oracle files and ignored-test rows against preceding-component logs.
The reader did not rerun the expensive gates. Claude's recorded October 29 weekly quota remains
unavailable before November 2; the user authorized fresh GPT-6.1 Terra fallback
and prohibited Gemini/agy. These reads use same-family waivers, not qualifying
different-family independence, and cannot qualify a merge or release.

Warnings, remaining compiler/renderer/shared/nested custody, whole native grant
and all other unfinished 10B obligations remain open. Finish all 10B, then stop
before 10C-E.
