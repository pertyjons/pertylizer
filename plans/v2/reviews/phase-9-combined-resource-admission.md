# Combined mixed resource admission

Status: Implemented and independently reviewed within the experimental boundary. This record is not a Phase 9 exit review and
does not accept production capacity, physical timing or native quiescence.

## Question and scope

The experimental `v2-mixed-app` route already enforces several separate
mechanisms: the sound profile's compiler limits for one plan, the 40-MiB
capture/monitor supplement, the 16-MiB PCM grant (which also carries the native
lease overhead), the 4-MiB continuation metadata allowance and the switch's
four-owner registry. None of them states what one application holds at once.
This slice adds one application-level assessment that enumerates every owner
reachable while new bounded work is admitted, charges each owner once, and
refuses before that work is prepared or published.

In scope:

- owner preparation (`enable_mixed`, `enable_mixed_from`, `enable_mixed_with_pcm`
  and the Linux native-PCM entry point, which share one preparation path);
- running replacements: continuation and whole-owner reset successors;
- retained and retiring owners held by the switch;
- an advisory CPU assessment that keeps unmodelled work explicit;
- a read-only report through `SongSwitch::mixed_resources`.

Not in scope: production capacity selection (deferred by the maintainer on
2026-10-17), new limits, persisted, wire or MCP schema, `unsafe` code, physical
timing, native-device fences or measurement of resident memory.

## Ownership inventory

The assessment is built from the actual owners, not a proposed formula.

| Owner | Coexists with | Charge and basis |
|---|---|---|
| Active sound renderer | always | sum of the compiler's three memory rows for its plan (compiler-reported) |
| Active transfer and operation credit | always | layout of both source transfer rings at the profile's ingress capacity, the two one-place operation rings and one boxed request |
| Continuation successor | active owner, until its owning return | candidate's compiler memory rows plus the 4-MiB metadata grant |
| Reset successor | active owner, through the fade and discarded quantum | candidate's compiler memory rows plus its own transfer-ring layout |
| Capture/monitor supplement | live owner | `CaptureMonitorAdmission`'s reservation: active tap store, two owning credits, three mirrors, the master reader buffer, the 8-MiB raw recorder and fixed descriptors |
| PCM capture/monitor | live owner when requested | the 16-MiB PCM grant, which bounds the transfer storage, take and native lease overhead |
| Retiring owner | until its callback return is joined | the live charge admitted at its latest assessment |
| Retained result | until taken or discarded | measured recorder reservation, retired observation stores under the owner grant `(1 + credits) × 4 MiB`, and the PCM's measured prepared charge |
| Transport activation candidate | active owner, while its one operation is in flight | excluded: its boxed candidate event list has no public byte accounting |

Continuation and reset successors never coexist, because one owning operation
is pending at a time; a transition is charged for the successor it actually
prepares. A continuation is assessed before its observation mirror or renderer
is prepared. Resource, allocation and binding failures decline the edit while
the previous sound remains. Unsupported plan/program or producer partition
may select a reset, whose resources are assessed before that owner is armed.
The fixed-geometry entry requests only the exact proof. ADR-0099 adds a separate
lineage-authorized structural entry with the same refusal policy and resource
assessment; its prospective maps and pre-owned recovery metadata fit under the
same continuation grant. Neither entry lets a structural proof's byte, binding
or record failures authorize reset.
A lineage already known to differ before preparation also selects a fresh reset
owner; a lineage revoked during preparation instead refuses the stale snapshot
with an identity-specific diagnostic. Busy/faulted custody, renderer preparation,
record limits and other resource or binding refusals keep the previous owner.

The 4-MiB continuation grant includes the candidate compiled stream and target
metadata. A large candidate can therefore be deterministically unadmitted even
when its compiler sound rows fit. Pause, Stop and seek do not expand this grant
or prove the absence of sounding live authority, so they cannot implicitly turn
that refusal into permission to cut notes. The diagnostic identifies the
unchanged owner and the recovery: reduce the candidate's metadata, or explicitly
disable and re-enable the mixed route, which creates a fresh owner and ends the
old live performance. This is a bounded experimental admission policy; it does
not promise that every sound-profile-admitted edit can continue.
A retained result does not keep the mirrors or the master reader
buffer, so it is not charged the live supplement. A native lease always belongs
to a capture still held by a live, retiring or retained owner: the capture
cannot finish while the lease's source handle is shared. Its storage is
therefore already inside that capture's charge and is not counted again.

## Derived provisional budget

The budget partitions existing grants and the owner registry; it introduces no
new capacity number:

```text
P = profile prepared-immutable + mutable-state + buffer/scratch limits
L = P + active transfer + P + max(continuation grant, reset transfer)
    + capture/monitor limit + PCM grant
T = raw recorder grant + (1 + observation credits) × observation owner grant + PCM grant
B = L + (owner slots - 1) × T
```

Each owner line is checked against its own share (`P`, its layout, the
successor metadata share, the supplement limit, the PCM grant, `L` for a
retiring owner or `T` for a retained one); the owner count is checked against
the switch's four slots; the total is checked against `B`.

Under the current constants and the release rule that admits a new owner only
when no other owner is live or retiring, every reachable configuration fits `B`
by construction. The aggregate check therefore detects drift in grants,
ownership rules or retained growth and reports headroom. It does not select a
tighter production budget; that remains the deferred capacity reselection.

## CPU and qualification

The only CPU model is the advisory sound prediction (`HOST-INV-015`, V1
offline measurements). The assessment reports the active plan's prediction, a
reset's summed prediction for the crossfade and discarded quantum where both
owners render, and a continuation's larger prediction because it rebinds one
owner without rendering both. Source transfer, note capture, observer taps,
owning transport operations, PCM monitoring and PCM input have no model and are
reported as unmodelled. An advisory excess warns and never refuses.

The production standing always lists at least the provisional budget, the
advisory cost model and physical timing as unqualified reasons, plus declared
capabilities, every unmodelled cost and every memory exclusion. No constructor
produces a qualified standing.

Memory exclusions are explicit: renderer internals outside the three compiler
rows, bridge staging/tombstone metadata, compiled streams and target admission
metadata of active owners, an in-flight activation's candidate event list,
compiler and lowering heap, allocator overhead,
switch infrastructure allocated at wrap, diagnostic text and native device
buffers outside the PCM grant. The software CC expansion also keeps its
switch-owned retained input state under SwitchInfrastructure; it is not
charged as compiler sound memory. Controller command/result service remains
within unmodelled SourceTransfer CPU. These explicit exclusions do not turn
the historical measurements into controller qualification.

## Falsifiers

Each of these would make the result wrong:

1. A reachable owner from the inventory is absent from the assessment at its
   admission point, or an owner is charged twice for one allocation.
2. A line's charge one byte over its share, the total one byte over `B`, or one
   owner over the four slots is admitted; or a configuration exactly at a limit
   is refused.
3. Refusal changes the audible plan, the published plan metadata, the active
   owner's custody, retained results or the switch's pending-edit state beyond
   reporting the declined edit. Insufficient continuation resources cannot
   authorize a reset that cuts sounding notes. Unsupported plan/program,
   producer geometry, or identity lineage known to differ before preparation
   can select that alternative. A lineage revoked during preparation must
   refuse the stale snapshot rather than resetting it or claiming misalignment.
4. Successor resources are allocated or published before the transition
   assessment is admitted.
5. A continuation and a reset successor are charged together, or a retained
   result is charged the live supplement.
6. Unmodelled CPU work is omitted, reported as zero cost, or allows a qualified
   production standing; or an advisory cost excess refuses admission.
7. The report presents the compiler rows as total host memory, or drops the
   exclusion list.

## Controls

Unit controls in `mixed/resources/tests.rs`:

- `every_share_admits_its_exact_limit_and_refuses_one_byte_more` covers the
  active and successor sound, the supplement and retained recording and PCM;
- `owner_places_admit_four_owners_and_refuse_a_fifth`;
- `the_aggregate_refuses_retiring_pressure_that_every_share_and_place_admits`
  also covers the total at, and one byte below, its charge;
- `a_transition_charges_only_the_successor_it_prepares` and
  `retained_results_are_charged_what_they_keep_and_not_the_live_supplement`
  cover falsifiers 1 and 5;
- `unmodelled_work_keeps_production_unqualified_and_an_advisory_excess_only_warns`;
- `preparation_charges_each_live_owner_once_and_sums_every_line` and
  `the_sound_charge_requires_and_sums_the_compiler_rows`.

Application controls in `lowering/tests/mixed_resources.rs` use the real switch:

- `recording_monitoring_and_pcm_are_charged_together_and_stay_unqualified`;
- `preparation_admits_its_exact_budget_and_refuses_one_byte_less`;
- `four_retained_recording_and_pcm_owners_fill_the_places_and_a_fifth_refuses`,
  which also checks that the refusal leaves the retained takes intact;
- `a_continuation_is_admitted_at_its_exact_charge_and_budget_refusal_never_cuts_sound`;
- `a_refused_transition_keeps_the_audible_plan_capture_and_monitor_until_an_admitted_retry`;
- `engine_continuation_metadata_refusal_is_reported_without_reset_or_plan_publication`
  checks an admitted resource assessment followed by an engine byte refusal,
  unchanged rendered metadata, an admitted continuation retry without a reset
  successor, and audible held-note survival with compiled playback paused.

`app_edit.rs` also checks
`mixed_lineage_revoked_during_preparation_refuses_the_snapshot_without_resetting`:
lineage changes between the initial check and final boundary selection cannot
publish an edit, select a reset or report a quantum-alignment failure.

The exact-budget application controls replace only the derived total through a
scoped test-only override. Shares, owner places and every charge are the
production code's own. The separate engine-refusal control replaces the engine's
continuation allowance with one byte while the assessment still reserves the
production 4-MiB grant. This deliberately distinguishes resource assessment
admission from successful downstream preparation and publication.

## Residuals

- Under the current constants the derived budget is a closed bound. The
  aggregate refusal is reached only by ownership or grant drift; selecting a
  tighter production budget remains the deferred capacity reselection.
- The compiler substitutes its budget for a missing cost prediction, so a
  modelled line cannot distinguish a prediction equal to the budget from an
  absent one. The engine report needs a distinct state before the advisory
  line can be fully truthful in that case.
- Renderer, bridge, compiled-stream and activation-candidate heap stays
  excluded until the engine exposes byte accounting for it.
- An admitted transition can still be declined by later preparation, such as an
  active loop refusing a reset; the report then records an admitted assessment
  for a transition that was not published.

## Verification

The complete repository gate passed, including the deterministic evidence
simulator, 42 documentation-checker controls, workspace build/tests/Clippy,
mixed headless and GUI configurations, Rust 1.98 and the release-mode legacy
resource probe. Explicit GUI-enabled mixed Clippy also passed. The mixed
headless lowerer ran 343 passing tests with three opt-in calibrations ignored;
the mixed engine library ran 1,144 passing tests with two calibrations ignored.
The six switch-level resource controls, the late-lineage control and the
fixed-consumer structural-refusal control all passed. No warning remains.

Fresh read-only Codex independently reviewed Claude's original resource
implementation without actionable defects. Fresh read-only Claude reviewed
Codex's integration and refusal repairs, then reread the final exact-proof,
lineage and held-note controls. No blocking finding remains. The bounded
metadata refusal policy matches the existing continuation contracts; explicit
reset after a resource refusal remains unimplemented rather than implicit.
Production capacity, physical timing and total resident-memory qualification
remain unclaimed.
