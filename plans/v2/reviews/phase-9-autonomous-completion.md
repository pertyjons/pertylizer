# Phase 9 autonomous software completion

The maintainer requested all remaining Phase 9 work that Codex and Claude can
complete without further maintainer participation on 2026-10-20. This register
tracks that complete scope; it does not replace the phase exit gate or narrow
the request to the first delivery. Earlier completed software is recorded in
[the six-point register](phase-9-six-point-software-completion.md) and ADR-0094
through ADR-0098.

## Completion requirements

| Work | Observable completion requirement | State |
|---|---|---|
| Native input GUI | Select actual process-local ALSA handles, start through the existing native custodian, stop input independently, expose retained PCM and monitor/fault/shutdown diagnostics; refusal cannot publish a new plan | Complete within ADR-0098's experimental Linux/default-format boundary; verification below |
| Structural mixed/live continuation | Admitted structural edits preserve actual live authorities, sounding compatible state and future ingress; incompatible edits explicitly reset or refuse, with audible and custody controls | [Implemented and verified](phase-9-structural-mixed-continuation.md) within ADR-0099's native/lineage boundary; all six obligations, independent engine/application reviews and the complete repository gate passed |
| Combined resource admission | Recording, monitoring, rendering and plan transitions receive one auditable capacity/cost assessment, including overlapping owners and refusal under pressure | [Implementation](phase-9-combined-resource-admission.md) complete within its explicit provisional/exclusion boundary; complete repository gate and independent original/repair reviews passed |
| Qualification tools | Reproducible workload and CPU reports, long-lived identity controls and recovery controls prepare production qualification without asserting hardware timing or selecting the production partition | [Collector and retained four-control run](phase-9-software-qualification-bundle.md) complete within the synthetic software scope; source identity, exact selections and raw hashes verified; independent Claude artifact review confirmed the bounded conclusion |
| Exit audit and current status | Each exit requirement links current implementation and verification, distinguishes software completion from external dependencies, and removes superseded next actions from active status | [Accepted for autonomous software completion](phase-9-autonomous-exit-audit.md) against committed source `cf196faf` after independent full-scope semantic review; external gates remain open |

## Follow-ups found by the independent exit audit

The first audit checked all fourteen exit requirements and twenty-three Work
clauses but missed explicit Phase 9 consumers outside the initial five-row
register. The independent reader rejected that narrower completion conclusion.
The original request includes these obligations; they are not new optional work.

| Work | Discriminating completion check | State |
|---|---|---|
| Same-key overlap | Lowered onsets, velocities and gate endings match the actual V1 sequencer/voice allocator, including its pitch-wide note-off and same-key tie behavior; V2's newest-first cold pairing cannot redirect or strand a release | [Implemented and verified](phase-9-arrangement-lowering.md) against actual V1 pitch-wide release/tie behavior; independent source/document reviews, full repository gate and placement-order repair controls passed |
| Placement length override | Shorter placements clip onsets, Repeat placements emit each valid pass and boundary releases preserve actual V1 semantics, with checked bounded expansion | [Implemented and verified](phase-9-arrangement-lowering.md) for Clip/Repeat windows with bounded expansion and actual V1 gate endings |
| Mod Grid MIDI CC | Actual saved lowering and live CC input change the intended instrument's audio with V1 scaling/defaults and no other-controller/channel leakage | [Implemented and integrated](phase-9-mod-grid-midi-cc.md); all 27 final checks, independent source/GUI reviews and final semantic delivery confirmation pass under accepted ADR-0100 |
| Native signed-24 default input | Correct safe I24 conversion reaches the actual callback and finite raw capture at all supported rates/layouts without allocator or custody regressions | [Implemented and verified](phase-9-native-signed24-input.md); independent code/document reviews, 25 integrated native controls and the complete repository gate passed |
| Explicit identity/residual closure | ADR-0048 states the implemented table-retention/old-owner-ending law; P06-R002/P03-R001 and bounded ADR-0050/0051 ownership are coherent, with ADR-0075 production remainder still open | Accepted ADR-0048 after independent semantic review/focused reread; current status and supported loop consumers reconciled; production remainder still open |
| Isolated MIDI evidence preparation | Retain callback timestamps and independent clock observations with bounded callback-side loss, pre-callback loss explicitly unobserved and strict identity/artifact validation; physical collection needs a separate reviewed method | [Implemented and verified](phase-9-midi-evidence-preparation.md): independent source/focused reads, 28 integrated checks, 52 Rust controls and 52 analyzer controls; physical capture remains refused |
| Repeated full audit | Integrate and verify every follow-up, review by nonauthors from the other model family, then audit the actual final source and status again | [Accepted](phase-9-autonomous-exit-audit.md); all original requirements and follow-ups are included, with full Phase 9 exit and external qualification still open |

Each implementation receives the risk-selected repository checks and independent
review from the other model family under AGENTS.md. A false behavioral claim, broken custody, audio-thread allocation
or blocking, silent partial admission, or unsupported acceptance claim blocks
completion. Optional detail does not. Reviews inspect the final artifact without
authoring its requirements or delegating.

## External boundaries

Physical paired references, loopback, MIDI hardware, ADC continuity, measured
native shutdown and platform timing require their actual hardware/environment.
The backend instrumentation proposal still requires explicit approval for new
unsafe implementations. Representative production capacity/endurance and final
simultaneous partition selection retain ADR-0054 and P03-R004; preparing tools
does not satisfy those gates. Canonical project revisions, durable take assets
and insertion transactions remain with Phase 0B/10A/10B/10D. No persisted,
protocol or delivered API break is authorized by this register.

## Native input GUI frame

The GUI uses ADR-0098's existing controller API and lifetime. Endpoint labels are
display text; selection retains the enumerated device object and passes a clone
of that same handle to installation. Refusal preserves the selection for retry.
Refresh invalidates the old selection. Configuration
validation happens before stopping V1; build/play/publication failure restores
MIDI availability and reports the refusal. Input stop uses the existing cold
join/token-return path and leaves mixed playback running. Another input session
requires returning to V1, preserving the existing single-endpoint rule.
The start gate also requires no native owner or unmatched return token, and a
processor whose fields have not been destroyed and space in the retained-session
registry. This is not a physical device-liveness check. Native project construction uses the same before/after
lineage snapshot as the software mixed entry; a later native build cannot relabel
that snapshot with a newer lineage. Diagnostics identify current versus previous
input, and closed session results remain inspectable after returning to V1.

The finite capture limit is explicitly one second at the queried default rate.
One backend query supplies both rate and configuration. The GUI does not promise continuous
recording, physical frame continuity, latency compensation or project insertion.
Unsupported default formats are reported through the existing refusal rather
than silently replaced. Native and capture diagnostics remain separately visible.

## Native input GUI verification

The complete repository gate passed, including mixed headless/GUI configurations
and Rust 1.98, followed by the affected documentation, build and Clippy checks
and explicit GUI-enabled mixed Clippy. No compiler warning remains. The native
custody suite originally passed 21 controls; the
[signed-24 extension](phase-9-native-signed24-input.md) now passes 25 integrated
controls. The mixed V2 GUI suite passes six controls.
New controls cover lineage changes during snapshot/native construction, pending
return custody, four retained native sessions and processor destruction, actual
one-second automatic capture closure at all four rates for signed-16 and f32,
duplicate-label handle selection, refresh invalidation and MIDI restoration after
failed entry. Existing native controls cover build/play/queue refusal without
plan publication and independent source stop.

Independent Claude uncommitted review and focused rereads found and verified the
identity, custody and retained-result repairs. Remaining diagnostic wording and
the upper-bound capture test were repaired through author self-audit and affected
checks without changing the reviewed admission policy. Physical device success,
hardware continuity, latency and native teardown qualification remain unclaimed.
