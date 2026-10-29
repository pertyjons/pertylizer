# Phase 10B scheduled input-binding storage

Status: core/release/MSRV gates and independent design/code/evidence reads pass,
2026-10-29. No phase exit.

NodeStep::new now returns a typed Lowering-stage preparation error. Both existing
local consumers use the fallible constructor directly; there is no compatibility shim.
The private owner is Box<[StepInputs; 1]>, built from one checked exact Vec reserve,
one checked fill and the stable boxed-slice-to-boxed-array conversion. Successful
handoff has no shrink or second allocation. An allocation-free NodeStepStorageQuote
prices the requested single-record backing for a typed step count, and actual
inspection reads the retained array's layout. Input payload size/alignment,
NodeStep header size/alignment, thin-pointer size and its Option niche match the
old owner in the controls. Historical input_bytes/report attribution is unchanged.
This is requested Rust backing, not allocator overhead/RSS or a native grant.

The fixed length proves literal zero indexing in const inputs/bindings/order
accessors in bounds. Resolve, remap, alias/mirror/in-place classification and
ascending slot/region read order keep the parent's complete algorithms, with
only the private field-access adapter. Manual Debug preserves the original logical
field names/order and unwrapped StepInputs record. Clone remains a separate
caller-owned copy. No execution body moves out of the real-time region and the
static scanner/allowlist is unchanged.

All scheduling, widening, summed-port/voice-sum accumulation and output-lowering
calls propagate failure through lower into the existing analysed-preflight error
path. Both unused accumulate slots apply ? before discarding only the successful
NodeSlot. No Result is swallowed and no partial/silence plan is returned. A
failure before arena assignment returns its estimated report and rebuilds warnings,
dropping partial ConversionInserted findings. Like the existing arena error path,
a storage refusal may supersede a node-preparation semantic fault recorded earlier
inside lower. Ordinary successful preparation keeps scheduling/refusal semantics.
The other lowerer arrays and warning owners remain unbounded by this component.

The frozen parent 7bb21a56 oracle has the original Box<StepInputs> record and
complete constructor, resolve, remap, same-kernel and equality algorithms. Only
the original type name, test visibility and enclosing wrappers are adapted;
there is no boxed-array adapter inside the oracle. A mechanical author comparison
checks that record and all five bodies against the parent, and checks that current
resolve/remap/equality differ only in .io[0] access. Full-field controls include
the prepared identity even though the existing equality implementation omits it.
They compare compact Debug after the declared oracle-type-name normalization.

Constructor/remap controls exercise five full-width input patterns, both layouts,
both in-place flags, all role classes and reversed region order. They cover
unpatched, all-in-place, mirrored, partially patched and all-distinct inputs.
The direct counter sees exactly one allocation and exact retained/peak payload;
its only positive reserve refuses without allocation or retained bytes, and then
succeeds. Impossible count layouts and quotes allocate nothing.

A test-only one-shot mode disarms immediately after its selected positive reserve.
It complements the unchanged sticky mode: a swallowed accumulate failure cannot
hide behind a later sticky refusal. Nested scopes restore the outer mode/counter.
The real compiler sweeps both modes through every scheduled Node step and the
first success on Script/conversion, summed-port and three-voice boundary-sum
fixtures. Positive baseline assertions require the Scripts and a conversion, a
Global port-sum accumulate and a SharedSum voice accumulate before faulting.
Every failure carries the exact stage/role, returns no plan, marks the
arena estimated, removes partial conversion warnings and frees all new owners
when the outcome is dropped cold. Internal-clear warnings cannot arise before
post-lowering, so their absence is not a cleanup witness. First success equals the uninjected
current compiler with the same fixed plan identity. Parent parity is at the
constructor/resolve/remap/equality level; this is not a frozen whole-lowerer oracle
or rendered qualification of the synthetic boundary-sum fixture. Existing core
render/allocation and static real-time controls supply their separately recorded
coverage.

The [design read](phase-10b-step-input-design-review.txt) found no blockers. It
called out the two unused accumulate slots, sticky-fault masking, logical Debug
and existing semantic-fault precedence on storage refusal; each is handled as
above. The author compiled the boxed-array/const-access approach on Rust 1.98,
then checked the actual crate at that MSRV. Fresh restricted Claude CLI
[code](phase-10b-step-input-code-review.txt) and
[evidence](phase-10b-step-input-evidence-review.txt) reads inspect the declared scope.
The code read found no blocking defect. Its two nonblocking fixture-coverage
observations led to positive baseline assertions before the final gates; the
initial run was deliberately interrupted for that test-only strengthening and
is not claimed as a successful gate. The initial
[evidence read](phase-10b-step-input-evidence-initial-review.txt) confirms the new
assertions and found one unsupported wording claim: an internal-clear warning
cannot exist before post-lowering, so its absence proves no cleanup. The report
now says only partial conversion warnings are removed; the final focused evidence
read checks that repair. No production changes follow the code read. Readers have
Read/Grep/Glob only, no edits, tests, Bash, MCP, synth or delegation.
No provider/model-version attestation is inferred; mechanical cryptographic
recomputation is supplied by the author because restricted readers cannot run
hash tools.

The [quality receipt](phase-10b-step-input-quality-results.json) records
all 19 core commands plus three release/MSRV controls on eight frozen Rust
sources, terminal status, source/log/review hashes, test summaries and oracle
comparisons. Four new
controls are included in the 1216 passing default library tests (one pre-existing
ignored) and 1361 passing mixed-library tests (two pre-existing ignored). The
[document gate](phase-10b-step-input-document-gate.json) binds final NOW/frame/
report bytes and the 52 checker tests. Remaining lowerer/warning/renderer/shared/
nested storage, caller clones, complete native grant, actual combined-host/private
PCM qualification, recording replace/recovery and concrete jobs/adapters remain
required 10B work. Complete all 10B then stop before 10C-E. No persisted/wire
meaning, shipping dependency, manifest, unsafe, feature/build configuration,
merge, release or phase-exit change.
