# Phase 10A sampler map-bank reservation failures

Status: bounded implementation verified; no phase acceptance.

## Scope and falsifiers

This bounded continuation of the [sampler service witnesses](phase-10a-sampler-service-failures.md)
qualifies the compiler's shared table of prepared sampler-map headers. The
existing compiler charges one header per sampler and resolved zones separately,
but reserves the table with an infallible constructor. Replace that reservation
with a fallible exact reservation after structural and early resource admission,
before issuing a plan identity or preparing any node. Reject a returned capacity
above the preflight header count. Preserve a resource report, the first sampler's
identity and a distinct allocation or capacity diagnostic on refusal.

A private reservation strategy must exercise the actual compiler path with an
impossible reservation and with a successful surplus reservation. Production
uses `Vec::try_reserve_exact`; tests introduce no global, public, environment or
render-time fault switch. A published plan, consumed identity, changed borrowed
IR, missing report, wrong sampler attribution or failed healthy retry falsifies
this witness. Early structural or resource refusal must not reach reservation.
No-sampler graphs must not require a table allocation. Valid two-sampler graphs
must retain exactly the charged headers. On later lowering refusal, drop the
incomplete table cold rather than shrinking it into a boxed partial table.

This is not an operating-system OOM, total compiler allocation, resolved-zone,
selector-owner, saved-performance or P07 fidelity qualification. Those existing
obligations remain open. No persisted, wire, dependency or public API change is
needed. A false claim, contradiction or missing error propagation blocks this
bounded acceptance; optional implementation detail does not.

## Verification and review

The final change requires the core Rust gate, direct failure controls and a
fresh read-only review. Claude remains quota-limited until October 26 and the
Gemini reader is unavailable, so a same-family branch-only review waiver is
required. That waiver does not qualify a merge or release. No commit, merge,
push or proposal approval is part of this continuation.


## Recorded result

The compiler now reserves the complete map-header table with a fallible exact
reservation before issuing its plan identity. An allocation error and a successful
surplus reservation produce distinct sampler-attributed refusals with an
estimated-arena resource report. A refused later lowering drops its incomplete
map table cold instead of converting it to a smaller boxed allocation.

Four new tests use the real compiler path. The allocation and surplus controls
run against both one-sampler and two-sampler graphs, prove no identity issuance,
unchanged borrowed IR, a retained resource report and healthy retry. Separate
controls prove structural, early memory and disabled-selection refusals precede
reservation, and a no-sampler graph never requests it. Existing two-scope map
storage controls continue to check charged headers and independently resolved
roots. These controls qualify error propagation and logical capacity, not OS OOM
or the rest of the compiler's allocations.

All eighteen core-plus-explicit-unit checks pass without warnings, including the
evidence simulator, workspace build/Clippy/tests, feature-specific retirement,
GUI and mixed-transfer checks, release probe and documentation. The final code
received a fresh read-only review with no consequential defects under the
same-family branch-only waiver. The [verification record](reviews/phase-10a-sampler-bank-quality-results.json)
retains commands, frozen inputs, preservation checks and review evidence.

The master sampler criterion remains open. The subsequent
[compiled preparation controls](phase-10a-sampler-preparation-failures.md)
qualify resolved-zone and selector reservations, including failure after an
earlier map succeeds. Total compiler allocation, remaining owner combinations,
saved-performance integration and P07 fidelity remain unqualified. No proposal is approved or applied, and no commit, merge
or push is made. The final evidence text received a fresh bounded semantic read with no consequential
defects under the same branch-only waiver.
