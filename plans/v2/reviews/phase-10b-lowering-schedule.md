# Phase 10B lowerer schedule storage

Status: final core/release/MSRV gates and fresh design/code/evidence reads pass
under the documented same-family waivers, 2026-10-29. No phase exit.

Four arrays now have checked metadata bounds and fallible exact backing:
operations, prepared records, per-authored-node timing rows and virtual-buffer
widths. The first three retain their capacities in the plan; widths are scratch.
The existing single-record input box of each NodeStep remains separately owned,
fallible and charged by NodeStepStorageQuote. The schedule quote exposes this
input term separately, and a typed step limit prevents constructing more boxes
than were priced. Other compiler owners and allocator overhead/RSS remain
outside these terms.

Descriptor-bearing authored nodes contribute one prepared and timing record
each; their runtime instances bound base steps and widths. Matching target input
port declarations and target instances bound widening and nonzero compensation.
Feedback input widening additionally pays for the tail write. Summed ports pay
one accumulate per cable and instance, conservatively including the first cable.
Voice-boundary sources pay one step per voice and one first-copy width when
multiple voices or stealing require the sum. Each inserted step contributes one
prepared record. Writable matching modulation controls pay per target instance;
feedback nodes and descriptorless outputs each contribute their own tail op.
Checked conversion, addition, multiplication, layout and byte sums reject
overflow rather than using saturated report arithmetic.

The count walk borrows graph/validation/latency metadata and allocates nothing.
Conversions must form the validator's IR-edge-order subsequence. Latency rows
must be strictly ordered by EdgeId and cover eligible edges. Event-domain edges
and edges targeting FeedbackDelay intentionally have no latency row; their
absence means zero compensation. Present ineligible rows, missing eligible rows,
extra/unknown rows and unconsumed conversions fail explicitly. Sorted positions
never replace domain identities.

LoweringSchedule reserves four positive prefix roles before the node walk:
operations, prepared records, timing rows and buffer widths. Guarded pushes and
inserts cannot grow their backing. Direct Node insertion is refused so it cannot
bypass the step limit or input allocation. The normal helper allocates its
fallible input box before publishing the next state counter. This differs from
the old private counter on a failed candidate only; published plans, reports
and successful slot numbering preserve their meanings. New failures use the
existing estimated lower-error fallback and its earlier-preflight precedence.
Prefix faults prove pre-walk absence, not post-conversion cleanup or precedence
past an already recorded node error. Existing Lowering-stage controls still
cover later input-box failure. Cold drop retains no partial bytes.

The complete e8dad765 parent Lowering state and four methods are frozen with
visibility adapters only. A single explicit shadow import makes the existing
896a10d7 full lowerer oracle use those old helpers; its lowering/output/binder
bodies are otherwise unchanged. The parent helper block also matches that older
oracle's original parent. Reused graph constructors have test-only visibility
changes; no new counting or scheduling algorithm is shared with the oracle.

Five controls cover:

- allocation-free graph quotes, checked bounds, four physical array capacities
  and separately priced input boxes; record replay measures those owners only,
  rather than complete compiler peak memory;
- complete old/new helper records, slots, warnings and counters on success;
- whole lowered plan, first-fault and warning parity across voices, compensation,
  sums, taps, Script metadata, routing, feedback and own/deferred modulation;
  valid offline vectors must both be finite and bit-equal, with a positive
  nonzero Global monitor; faulted plans never render;
- all four positive reservation ranks in sticky/one-shot modes through first
  success, including real compiler typed refusal, estimated report and zero
  retained partial ownership;
- zero backing, five count-field layout overflows, checked arithmetic overflow,
  latency omissions/mismatch/order, unmatched conversions, step limits, full
  operations, invalid insertion indices, forbidden direct Node insertion and
  later input-box failure. The feedback fixture positively verifies its omitted
  incoming latency row; a direct eligibility control covers the Event rule.

Initial fixture setup used incorrect LFO field/constant names and an unavailable
Kernel equality operator; the final fixtures use the existing typed APIs and
Kernel::is_same. The feedback fixture explicitly selects the existing Decline
compensation policy. An ignored prepared-slot result became an asserted minted
slot. No production validation policy or lint allowance changed.

All 19 core commands and three release/MSRV controls pass on the same ten Rust
source hashes, without warnings or errors. Default engine tests have 1244 passed/
1 ignored; the mixed library has 1389 passed/2 ignored. Ignored names/reasons
match the preceding committed component. Release and MSRV filters each run all
five new controls.

Artifacts: [quality results](phase-10b-lowering-schedule-quality-results.json),
[design read](phase-10b-lowering-schedule-design-review.txt) and
[code read](phase-10b-lowering-schedule-code-review.txt),
[final evidence read](phase-10b-lowering-schedule-evidence-review.txt) and
[document gate](phase-10b-lowering-schedule-document-gate.json).

The author framed falsifiers before implementation. Fresh Terra design review
identified the intentional latency omissions above; positive and negative
controls now enforce that distinction. Fresh code review reports no concrete
defect and limits its conclusion to the stated owners and fixtures. Claude's
recorded October29 weekly quota remains unavailable before November2; the user
authorized fresh GPT-6.1 Terra fallback and prohibited Gemini/agy. These are
same-family waivers, not qualifying different-family independence, and cannot
qualify a merge or release. Final evidence review reports no concrete defect;
source and retained log hashes match the receipt, and recorded commands exited
successfully. The reader ran no tests or gates and modified no files.

Remaining nested voice/aligned/port/modulation arrays, warnings, renderer/shared
custody and the whole compiler/native grant remain open, along with every other
unfinished 10B obligation. Finish all 10B, then stop before 10C-E.
