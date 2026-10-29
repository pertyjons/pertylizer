# Phase 10B latency and arena backing

Status: checked latency/arena component with independent code and repair reads,
2026-10-29. No phase exit.

Latency analysis now uses a sorted identity/original-position index, flat incoming
cables ordered by target and original cable position, and node-position optional
path slots. Result feedback/path/edge arrays reserve bounded metadata counts.
Event and feedback-write input exclusions, supplied unique topological order,
unknown-order skips, skew/earliest/latest arithmetic, voice compensation/history,
modulation refusal, output plus quantum overflow and history range checks retain
their original meanings. Final identities sort without allocation. No shrinking
copies remain in latency. Its actual-capacity backing accessor and quote are
separate from the unchanged historical length-based prepared_bytes attribution.
Later report/plan copies and input graph/program owners remain separate charges.

Arena access reads use inline MAX_INPUTS records and preserve the first connected
input after flattening holes. Exact arrays cover ranges, parent links, chain
indexes/counts/headers/order, holes, heap, regions and mapping. Count members in
the original virtual-buffer chain pass, reserve each chain's member Vec exactly,
then fill in original member order. Total member entries equal virtual count.
Chain header Layouts include their inline Vec fields. The explicit chain-index
tie key reproduces the original stable first/last order without sort backing.
In-place width/tap/inclusive-range rules, first-fit splitting/coalescing, heap
end/offset/length order and physical region identity remain unchanged.

The private NoReuse control stays private. Only the arithmetic ArenaStorageQuote
is re-exported through common preparation storage. Actual assignment and its
backing accessor remain internal and are measured directly inside the library's
test binary. Debug overlap ordering/live sets are bounded, with borrowed chain
results instead of member clones. The production debug assertion remains active;
release tests and a non-test release library check cover the separate cfg paths.

The maximum region scratch grant does not become a long-lived plan grant. Where
scratch capacity exceeds used region count, assignment reserves an exact retained
copy fallibly while the original buffer coexists, then drops the original cold.
The quote includes both buffers. Returned region capacity equals used length,
including NoReuse's already exact table. Temporary mapping/chains/members remain
distinct from the regions handed through Lowered into the plan. Other compiler
owners still require their own complete quote and reservation.

Both passes share checked preparation Layout/allocation/capacity errors carrying
a typed stage. Fallible lowering stops before rewriting an incomplete assignment.
The compiler returns its estimated preflight report and reconstructs warnings for
that same report: immutable Script/validation findings and matching advisory rows,
excluding conversion findings from incomplete lowering. Actual-capacity retained
accessors reconcile buffers; construction quotes conservatively sum phases and
debug workspace where assignment runs it. Ops, widths, taps, graph/programs,
inline headers, allocator overhead, future clones and remaining compiler storage
are separate. No whole-compiler/native grant, RSS or CPU timing claim.

The unit harness removes its custom unsafe global allocator and uses the existing
allocation-counter 0.8.1 development dependency through a safe measurement wrapper.
No new unsafe or shipping allocator/dependency edge is introduced. Its per-thread
requested-byte peaks/net retention permit independent measurements of private
production operations. Allocation plus free events are 2*total-net, preserving
inherited free detection and the render zero-event law. Default reallocation now
counts an allocation/free pair rather than the former one event. Catching a panic
inside measure lets the dependency pop its stack before resuming; the guard also
restores nesting state. Controls verify allocation/free, inherited frees, resize
peak/net bytes, panic cleanup and nesting refusal. First render is still measured
before any render warmup. Earlier fixed-reserve event witnesses pass unchanged.

Latency witnesses compare complete original records and errors across rates,
compensation policies, identity/edge reversal, feedback, overflow, unknown-order
skips and voice compensation. Repeated private orders instead have a separate
control for the deliberate new Capacity refusal; they are not a parity claim
against the original growing implementation. A valid voice graph exercises nontrivial
instance/history multipliers. Explicit private metadata controls isolate Event
filtering and modulation-latency refusal; these controls are not admitted graphs.
Every positive latency reservation is faulted and the run after the final one
must succeed. Actual peak and retained byte observations fit the component quote.

Arena witnesses use real compiled virtual schedules, both policies, taps and
mixed-width tables. Stereo output does not make every port stereo: explicit
assertions confirm 64/128-sample regions in those compiled schedules. Compiled
feedback/modulation plans supply actual FeedbackWrite/Modulate operations.
Additional inert operation controls force splitting a wider hole, coalescing
neighbours, width-blocked in-place reuse and a filled input after an empty first
input. Full mappings/chains/members/regions and rewritten operations match the
frozen algorithm. Positive overlap control compares the original conflicting
chains while observing only two scratch allocations and zero retained backing.
Every actual arena reservation is faulted to the first succeeding rank; failures
retain no new allocations/bytes. Typed Core refusal and low-budget warning/report
consistency have explicit controls. The quote and helpers test overflow/excess/
nonempty/full refusal. Existing audio tests retain bit-identical Reuse/NoReuse.

Frozen ee5eab7a latency and arena algorithms match their parent after canonical
rustfmt with only import/caller/visibility adapters. Original maps, shrinking,
access Vecs, member growth, heaps, stable sorts and clone-returning overlap sweep
remain in the oracle. PathLatencies, Chain and Assignment fields are unchanged;
latency prepared_bytes, free-list take, in-place safety, root following and arena
rewrite bodies match exact parent text. Successful lower code matches after only
Result/Ok and arena ? adapters; the new outer refusal branch is reviewed separately.

The [quality receipt](phase-10b-latency-arena-storage-quality-results.json)
retains all 19 successful final core commands, thirteen Rust hashes, log hashes,
parent/counter audits and final repair/release probes. Default engine library:
1184 passing tests and one pre-existing ignored test. All 18 boundary tests pass;
native integration remains 121 default and 127 mixed tests. Supplemental final
checks pass all six arena storage controls in release, all nine release arena
controls including bit-identical audio, and the non-test Core release library.
No final command has warnings/errors. The
[document gate](phase-10b-latency-arena-storage-document-gate.json) checks the three
final Markdown documents and documentation-checker tests. No feature, manifest/
dependency edge or build configuration change triggers the complete repository
configuration/MSRV matrix.

The [design consultation](phase-10b-latency-arena-storage-design-review.txt) used
fresh configured gpt-6.1-terra after the restricted Claude
[attempt](phase-10b-latency-arena-storage-claude-design-unavailable.txt) terminated
with exit 1 at its usage limit before reset. That read found no blockers and is
the same-family design waiver, not a different-family independent review. After
reset, restricted Claude completed the independent
[code review](phase-10b-latency-arena-storage-code-review.txt) with exit 0. It found
mismatching refusal warnings, an oversized region grant persisting into the plan,
coverage gaps and a missing terminal latency fault control. Its inference that
all Stereo schedules had uniform widths was incorrect; the explicit port-width
checks establish their existing mixed widths. The remaining findings were repaired
as described above. The restricted Claude
[focused reread](phase-10b-latency-arena-storage-repair-review.txt) completed with
exit 0 and found no blocking or new defects; all four findings were resolved. Readers did not edit,
test, delegate, use synth or author frame constraints. No model version or
independently attested provider metadata is guessed. No Clippy allowance.

The initial [evidence read](phase-10b-latency-arena-storage-evidence-initial-review.txt)
found a false claim grouping repeated private orders with original-result parity.
That claim is corrected above: repeated orders have their own new-refusal control.
It also noted that supplemental source hashes/timestamps were not captured; fresh
supplemental runs now check the same frozen source hashes before and after each
command and scan their logs for warnings/errors. The reader cannot independently
recompute SHA-256 with its Read/Grep/Glob allowlist; mechanical author checks
supply those comparisons. A minor existing compile comment about "both refusal
paths" is stale; this has no behavioral effect and awaits the next compiler edit.
The final [focused evidence read](phase-10b-latency-arena-storage-evidence-review.txt)
completed with observed terminal exit 0 and found no blocking defects. Its recorded
hash inspection is supplemented by mechanical author SHA-256 comparisons of all
thirteen sources and final core/supplemental logs.

Remaining Core report/lowering/prepared-kernel/producer storage, complete native
grant, combined-host/private PCM qualification, recording replace/recovery,
jobs/adapters and all other 10B obligations remain required. The user directed
completion of 10B and then stopping; 10C–10E are outside this session. No feature,
build configuration, persisted/wire meaning, merge or release change.
