# Phase 10A sampler service failure and retirement witnesses

Status: bounded witnesses implemented and verified; no phase acceptance.

## Scope and falsifiers

This continuation closes two bounded witness gaps from
[the runtime integration frame](phase-10a-sampler-runtime-integration.md).
It does not replace the full saved-performance, aggregate admission, ownership,
or P07 fidelity obligations, and does not change a persisted or wire contract.

The selector's production constructor must propagate a real reservation error
from each of its three storage stages, stop before later stages, leave its
borrowed input intact, and permit a normal retry. Its returned-capacity check
must reject an actual successful reservation exceeding the exact per-map byte
budget, before constructing selection rows. A private generic reservation
strategy shares the complete constructor between production and tests.
Production delegates to `Vec::try_reserve_exact`; tests invoke that same helper
with an impossible count or an intentionally larger count. There are no public,
global, environment, or real-time fault switches. A wrong storage diagnostic,
later reservation after failure, successful over-budget return, changed map,
or failed healthy retry falsifies this claim. These controls qualify constructor
failure handling, not operating-system OOM behavior or allocator RSS.

A real live plan must play the second zone's distinct PCM before replacement.
With both input graphs dropped and no extra strong PCM handles, weak handles
to the original PCM must remain live through installation and the moved retired
owner. The prepared candidate moves into the live stream before installation. They must expire only when the final retired owner is dropped off the
callback. Rendering, prepared-plan acceptance, and moving retirement must count
zero allocations and deallocations using the existing allocation harness.
Premature expiry, a last drop on the callback, retained PCM after final cold
disposal, or failure to sound the nonzero zone falsifies this witness. The
replacement must have independent PCM owners so it cannot mask a leak or early
release of the outgoing map.

## Review and stopping rule

Review the final bounded change against the existing public admission and
retirement contracts. False claims, contradictions, or missing ownership and
error propagation block acceptance; optional implementation detail does not.
No unresolved design asymmetry is introduced: limits remain the existing
logical capacity limits, and retirement remains the existing control-thread
disposal contract. Any discovered asymmetry requires design consultation before
changing that boundary.

Run the core Rust gate, including the evidence simulator, and the relevant
default-feature live witness. Retain exact source hashes and terminal results.
A fresh read-only review is required for the reservation constructor and
retirement boundary. If a qualifying different-family reader remains
unavailable, record the permitted branch-only same-family review waiver; it
cannot authorize a merge or release. Preserve all pending proposal artifacts.


## Verification evidence

The [quality record](reviews/phase-10a-sampler-service-quality-results.json)
retains all 17 terminal core-gate/diff results, 129 Rust source hashes and 67
other frozen input hashes. All commands passed without warnings or errors.
The three new tests passed in the workspace and mixed-transfer library runs;
the live witness is deliberately gated by `simulated-ingress` like its host API.

The two constructor tests exercise three failing reservation stages and three
successful surplus-capacity reservations. The failures are actual
`TryReserveError` capacity overflows from `try_reserve_exact(usize::MAX)`, not
physical allocator exhaustion. The surplus controls exceed exact local map
budgets and verify the capacity-derived diagnostics. Normal retries select both
zones after failures and the second zone after surplus-capacity refusals.

The retirement test sounds the second zone at exactly `-0.5`, then swaps to an
independently prepared map with distinct PCM allocations. Every input graph is
dropped before guarded playback. Rendering, accepting the prepared candidate,
collecting the onset result and moving the retired owner count zero allocations
and deallocations. Both original PCM allocations remain live after the active
replacement is destroyed and expire after final cold disposal of the retired
owner. This is the existing exclusive simulated live-swap path; it does not
qualify physical device concurrency or every host replacement path.

A fresh read-only bounded code review found no defects, under the documented
same-family branch-only waiver: Claude remained quota-limited until October 26,
and the Gemini client/auth path was unavailable. This is not qualifying review
for a merge or release. The final evidence text receives a separate bounded
semantic read after the fast documentation gate.

The six earlier proposal patch artifacts remain byte-identical and all six
approval scopes remain pending. The master sampler criterion remains open:
complete saved performance/P07 fidelity, remaining owner combinations and full
aggregate/compiler allocation-failure obligations are still required. No
persisted contract, feature, dependency, shipping edge or real-time API changed.
The cumulative worktree is preserved with an empty index and no commit.


The subsequent [compiler map-bank witness](phase-10a-sampler-bank-failures.md)
qualifies fallible shared header-table reservation and successful surplus
refusal through actual compilation. This does not close the remaining complete
aggregate/compiler allocation-failure, owner or saved-performance obligations.


The subsequent [compiled preparation controls](phase-10a-sampler-preparation-failures.md)
exercise resolved-zone and all three selector vector reservations through real
compilation at either of two samplers, including earlier-map success and
successful surplus-capacity refusals. Total compiler allocation, remaining
owner combinations, saved-performance and P07 are still not qualified.
