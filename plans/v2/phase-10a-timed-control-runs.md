# Phase 10A timed control run boundaries

Status: implemented and verified repair of the existing renderer. It is a prerequisite to safe
typed sampler context insertion, not activation of multizone selection or phase
acceptance. No persisted/wire format, public Rust signature, profile capacity,
ownership eligibility, unsafe code or shipping dependency changes.

## Counterexample and falsifier

The count pass reserves an upper bound per node. A sampler range miss omits its
trigger write but still reserves room for that magnitude. render_quantum passes
the whole reserved slice to the kernel, including unwritten values left by the
previous quantum. A public compiled stream can arrange a prior keyless on/off
and two pitch writes so that the unused tail contains a positive trigger at a
later offset. The next quantum's out-of-range note then replays that trigger,
restarting the preceding sample instead of leaving its release tail fading.
The old player fails the executable witness's held-state assertion; the probe
restores its temporary parent module exactly before the permanent test is added.

A second boundary is missing in push_node_control: a globally valid vector
index can lie in the following node's reserved run. The documented full-run
refusal must check the node's capacity as well as backing storage.

The repair is wrong if an unwritten/stale control reaches a kernel, if a full
node run writes into another run, if admitted internal/external/adoption controls
are dropped, if required/written/rejected rehearsal counters lose failures,
or if the ordinary fully written render paths change bits.

## Required invariant

control_starts reserves disjoint node capacities; control_fill is the number of
actual records written in the current quantum. A regular kernel borrows
start .. min(start + filled, reserved_end), using bounded/saturating arithmetic
and checked slice access. The prepass's separately bounded reset slice keeps
its existing path. No scratch clearing, sorting, allocation or extra buffer is
needed. Keeping old bytes in unused capacity is safe only because they are never
borrowed as controls.

Before a node append, require filled < reserved_end - start, with subtraction
saturating to zero on an invalid span. Then check the backing vector before
writing. A refused append changes neither fill nor a neighboring slot. Under
the rehearsal feature it still increments required and rejected, not written.
This implements the existing full-run refusal rather than widening a capacity.

Count/write symmetry means the reserved bound covers every actual write; it
does not mean a range miss must fabricate a scalar trigger. Later typed contexts
must preserve this actual-length boundary and charge their additional records.

## Verification and stopping rule

Retain the public compiled range-miss counterexample as a regression with a real
audible old tail, exact out-of-zone count, fading/unheld final state, and an
allocation-guarded render. Add an isolated node-capacity fault with usable global
storage and a sentinel in the following node's run; the second append must refuse
without changing the sentinel. Keep the global undersized-scratch witness by
explicitly reserving two node entries before truncating backing storage to one,
so that test still isolates a global storage failure. Both faults retain exact
rehearsal counters. Run producer merge, sampler/pitch/loop, full default/mixed
tests, purity/resource checks and the core repository gate.

An unfilled ownership/capacity contract or changed valid-control timing blocks
acceptance of this repair. The larger selection/cut/trigger-policy/profile and
Project-to-Core work remains unaccepted and the full Phase 10A objective remains
binding.

## Qualification record

The old renderer fails the public stale-trigger witness; its temporary probe
restores the parent source exactly. The permanent regression passes with zero
render allocation and the old tail still fading. The separate node-boundary
fault preserves a neighboring sentinel and exact rehearsal counters; the global
storage fault still fails for its original isolated reason. Producer merge,
prepass/adoption, pitch/loop/sampler and all default/mixed suites pass.
All 31 Main checks and eleven focused checks per four model compositions pass;
both patch orders agree and exact standalone sources restore. The final source
read finds no defect under the named same-family waiver, which cannot qualify
main merge or release. See the
[verification record](reviews/phase-10a-control-run-quality-results.json).
The larger runtime proposal is reviewed but unimplemented. Master status stays
five checked/three open; all other Phase 10A Work requirements remain binding.
