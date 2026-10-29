# Phase 10B modulation work storage

Status: final core/release/MSRV gates and fresh design/code/evidence reads pass
under the documented same-family waivers, 2026-10-29. No phase exit.

The lowerer now reserves two fixed scratch arrays before walking: deferred
PlanOps and borrowed modulation landing references. The reference bound includes
every IR modulation, even when a particular control selects only a subset. The
deferred bound counts every matching writable descriptor control occurrence,
multiplied by its target's runtime instances, for targets outside the modulation
source dependency closure. Count conversions, sums, products, layouts and byte
sums are checked. Quote construction reads metadata without allocation or DSP.

Both full capacities overlap the node walk and are charged together. Landing
selection clears and fills its existing backing once per control, preserving
IR order and multiplicity without repeated whole-IR scans per instance. The
landing array is explicitly dropped after the node walk, before note binding.
Deferred operations keep their existing late prepass splice and representation;
their backing is released when its consuming iterator ends. Neither scratch
array is retained in the plan. Borrowed IR, inline headers/cursors, allocator
overhead/RSS and all other compiler owners remain separate.

The old own-modulations Vec is eliminated. An inline cursor starts at the old
computed splice point, operations length minus instances with its existing
saturation policy, immediately before the control loop. Each own modulation is
inserted directly into the already bounded schedule array at that point plus
the number inserted. Intervening control/parameter/address/routing bookkeeping
did not mutate operations, so this produces the same successful order and
prepass boundary as the old late splice. The cursor preserves the old position
even where an informal comment about the last instance steps would be too
strong. Its additions are checked and it advances only after successful guarded
insertion. The schedule owns and separately prices those records; no second
work-array or step-input charge is introduced. Private candidate mutation timing
before a later failure may differ, but no partial candidate is published.

The final-composition flag still compares the original landing position with
the complete landing length before unavailable source buffers are skipped.
It does not designate the last emitted contribution. A direct unit driver
positively retains a missing final source's position; full valid graph controls
exercise multiple global/voice own and deferred compositions.

A distinct LoweringModulation stage preserves earlier fault controls. Its two
positive prefix roles are deferred modulations, then landing references. Zero
capacities allocate nothing and consume no refusal rank. Typed failures use the
existing estimated lower-error fallback and earlier-preflight precedence. They
prove pre-walk absence, not post-conversion cleanup or precedence past an already
recorded node error. Cold failure destruction retains no partial bytes.

The complete frozen 896a10d7 lowerer remains unchanged, including its old landing
collect, own/deferred Vecs and splice loops. It still uses the complete frozen
old Lowering helpers. No new algorithm is shared with that reference. Successful
helper insertion is separately compared with the original late-Vec splice.

Five controls cover:

- allocation-free graph quotes, exact two-array physical capacities/peak,
  conservative reference spare capacity, allocation-free repeated selection and
  deferred pushes, preserved order, clearing and the skipped-final-source flag;
- inline own insertion versus the old late splice without allocation;
- full old/new plan, warning, first-fault and prepass parity for three/one voices,
  stealing, reversed authored order, Script metadata and an oversized envelope;
  every modulation is positively inside the prepass, both rendered vectors must
  be finite and bit-equal, and a separate Global monitor emits nonzero samples;
- both positive prefix reservation ranks in sticky/one-shot modes through first
  success, factory and real compiler typed refusal, estimated report and zero
  retained partial ownership;
- empty storage, both count-field layout overflows, checked sum/product overflow,
  undersized selection/deferred capacity, selection recovery, invalid own
  insertion indices and cursor arithmetic failure without counter advancement.

All 19 core commands and three release/MSRV controls pass on the same four Rust
source hashes without warnings or errors. Default engine tests have 1249 passed/
1 ignored; the mixed library has 1394 passed/2 ignored. Complete ignored rows and
reasons match the preceding committed schedule component. Release and MSRV
filters each run all five new controls.

Artifacts: [quality results](phase-10b-modulation-work-quality-results.json),
[design read](phase-10b-modulation-work-design-review.txt) and
[code read](phase-10b-modulation-work-code-review.txt),
[final evidence read](phase-10b-modulation-work-evidence-review.txt) and
[document gate](phase-10b-modulation-work-document-gate.json).

The author framed the method and falsifiers before implementation. Fresh Terra
design review found no blocking contradiction and required duplicate-control
multiplicity and the original pre-skip landing length; both are preserved.
Claude's recorded October29 weekly quota remains unavailable before November2;
the user authorized fresh GPT-6.1 Terra fallback and prohibited Gemini/agy. These
reads use same-family waivers, not qualifying different-family independence,
and cannot qualify a merge or release. The code/semantic read found no concrete
blocking defect. Final evidence review found no concrete blocking defect after
checking source/log hashes, distinct prior ignored-test logs and frozen oracle
bytes. The reader did not rerun gates or independently reproduce their exit
codes. No whole-phase or native acceptance is claimed.

Nested voice/aligned/port arrays, warnings, renderer/shared/nested custody and
the whole compiler/native grant remain open, along with every other unfinished
10B obligation. Finish all 10B, then stop before 10C-E.
