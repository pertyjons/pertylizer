# Phase 10A compiled sampler preparation failures

Status: bounded compiled controls verified; no phase acceptance.

## Scope and falsifiers

Continue the [runtime admission witnesses](phase-10a-sampler-runtime-integration.md)
and [map-bank controls](phase-10a-sampler-bank-failures.md) through the actual
compiler's resolved-zone and selector preparation. Keep the full Work and P07
obligations; this does not accept the sampler master criterion.

For each resolved-zone, selector-zone, selector-run and selector-boundary
reservation, induce a real `TryReserveError` and a successful surplus-capacity
reservation. Exercise both samplers in a two-sampler FirstMatch graph under its
exact aggregate limits. When the second fails, the first must already have
completed map preparation. Compilation must refuse without a partial plan,
attribute the failing node and allocation stage or retained/scratch capacity
field, retain its resource report, leave
the borrowed graph unchanged and permit a normal retry. A failed reservation
must stop later reservations in that selector; a failed resolved-zone admission
must not enter its selector. Compilation may continue preparing other nodes for
its diagnostic report, but none may escape in a published candidate.

The selector controls must share its complete production constructor and actual
returned-capacity checks. Cold compiler preparation receives a private borrowed
strategy; there are no global, public, environment or callback-time fault
switches. Production still uses `Vec::try_reserve_exact` and the same selector.
The singleton must retain its already reserved one-zone payload instead of
allocating another boxed zone. Preserve its renderer/storage behavior and keep
legacy multizone refusal before storage preparation. A wrong node/stage,
continued failed-selector stage, source mutation, changed report, failed retry,
or surviving partial plan falsifies this witness.

These controls qualify deterministic reservation-error propagation and logical
capacity, not OS OOM or every compiler allocation. In particular, standard
infallible shared-owner construction, allocator bookkeeping and unrelated tables
are not made fallible here. Remaining owner combinations, saved-performance,
P07 and the rest of Phase 10A remain required. No unsafe, persisted/wire,
public API, manifest, feature, dependency or shipping boundary change is needed.

## Verification and review

Run the core Rust gate, direct compiled preparation controls and existing
selector/bank/storage/audio controls. Review the complete bounded delta in fresh
read-only context. Claude remains quota-limited until October 26 and Gemini
client/auth is unavailable, so the established same-family branch-only waiver
applies and cannot qualify merge or release. A false claim, contradiction or
contract hole blocks this bounded acceptance; optional detail does not.


## Recorded result

The real compiler now passes a borrowed private cold preparation strategy
through node preparation. Production uses native exact vector reservation and
the same complete selector constructor as before. Shared constructor controls
are crate-private; none enters a compiled plan, public API or render-time path.
Allocation diagnostics distinguish resolved zones and selector zones/runs/
boundaries; returned-capacity refusals distinguish resolved zones and selector
retained/scratch storage. Singleton preparation retains its already reserved
one-zone payload instead of allocating a second boxed copy. Its renderer and
map storage representation are unchanged.

Three new tests qualify eighteen actual compiled fault cases: four reservation
stages times allocation-error/successful-surplus times two FirstMatch samplers,
plus both faults for the singleton's resolved storage. The two-sampler fixture
uses two reachable key ranges and distinct PCM under exact aggregate limits.
Each case retains the normal exact resource report, refuses the plan with the
correct owner and diagnostic, preserves the graph and succeeds on an ordinary
retry. A reservation error stops later reservations in that selector; surplus
capacity refuses after reservation and before building selection rows. Second-node cases
prove the first map constructor already succeeded. The third test keeps legacy
unselected multizone refusal before any zone or selector reservation.

All nineteen core-plus-explicit-unit/direct-compiler commands pass without
warnings on frozen inputs. Existing selector, map-bank, storage, singleton audio,
two-node audio and mixed controls also pass in the workspace and feature gates.
The initial unused test import failed the preliminary warning-denied build;
it was removed before the clean targeted tests and final gate. It is excluded
from final evidence, not counted as a passing run.

A fresh read-only code review found no consequential defects under the
established same-family branch-only waiver. The [verification record](reviews/phase-10a-sampler-preparation-quality-results.json)
retains the complete commands, frozen inputs, preliminary failure and review
logs. It does not qualify total compiler allocation or OS OOM, standard
infallible shared-owner allocation, all owner combinations, saved-performance,
P07, merge/release or phase acceptance. The final evidence text received a
separate bounded semantic read with no consequential defects under the same
branch-only waiver. All pending proposals remain unchanged and
unapplied; the master remains five checked and three open, with no commit.
