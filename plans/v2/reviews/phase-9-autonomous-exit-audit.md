# Phase 9 autonomous software exit audit

Status: Accepted for autonomous software completion at the stated boundaries.
The assessment below is bound to committed source and has passed independent
full-scope semantic review. The live-event and macro boundaries below are
resolved by existing authority. This is not REV-P09, a full Phase 9 exit acceptance or
production qualification. The rejected 2026-10-20 assessment remains in repository
history; its passing observations alone never proved completion.

## Completion rule and source

The original [fourteen exit requirements and twenty-three Work clauses](../master-plan.md#phase-9-live-integration-and-immutable-plan-swapping)
remain authoritative. The [five-row register, six original follow-ups and newly identified MIDI
evidence preparation](phase-9-autonomous-completion.md)
and [earlier six outcomes](phase-9-six-point-software-completion.md) are also in
scope. A missing actual consumer, false claim, missing discriminating control or
unowned obligation blocks completion. Optional detail does not. An accepted
bounded slice alone does not establish that every autonomous part of a wider
requirement is done. No prerequisite is relocated to obtain acceptance.

Audited implementation: `cf196faf498bb47bf8a02c9c2f20698ead349035`.
At that commit, all 25 delivery paths match the staged index: 21 implementation,
control and configuration paths plus four normative documents. The MIDI document
differs from its reviewed snapshot only by the reader-permitted wording
self-audit. The gate's committed-source check also verifies the 35 Rust paths from the preceding CC
delivery. Comparing all Rust paths against `2143bf09` finds only the twelve new
MIDI-example paths; existing application and engine Rust sources are unchanged.
Each named executable control below was found
in current source and its passing output inspected in the new 28-command run. Core
allocation and purity links name suites rather than individual functions.
The software evidence does not accept the remaining physical or canonical parts.
The earlier accepted REV-P09A remains historical evidence at its written scope;
its twelve engine-gate items are covered by the current exit and Work rows and their
accepted successors. Obsolete application behavior or historical test names are
not used as current passing evidence.

## Original exit requirements

These rows preserve the original requirement scope. “Software evidence” never
means the complete physical or canonical-project requirement has been accepted.

| # | Requirement | Current direct evidence | Full-gate limitation |
|---|---|---|---|
| 1 | Select V2 live without changing project-save semantics | [mixed_application_uses_real_saved_lowering_and_owns_software_keys_until_release](../../../crates/pertylizer/src/lowering/tests/app.rs), the ordinary V2 switch and native GUI use immutable lowering inputs; no project-save code or schema changes | The selected default-off experimental routes are implemented; production profile admission stays gated |
| 2 | Structural project edits absent or present as one active plan | ADR-0099 controls use real EngineHandle master-chain reorders, preserve actual held-note epoch/capture and compare neutral audio exactly; a wet reorder changes sound and matches a reordered reference after the fixture transient. Missing/revoked lineage and real add/remove controls reset or refuse | Final structural review/gate passed. This is the admitted native scope; arbitrary voice-program migration is not admitted |
| 3 | Failed compile leaves the previous active plan sounding | [running_compile_refusal_keeps_old_audio_and_metadata_without_recompiling](../../../crates/pertylizer/src/lowering/tests/app_edit.rs), core [failed_compile_and_refused_candidate_keep_the_active_plan_sounding](../../../crates/synth_engine_v2/tests/simulated_ingress/continuous.rs), and [mixed_compile_refusal_preserves_confirmed_audio_capture_and_monitoring](../../../crates/pertylizer/src/lowering/tests/mixed_recording_monitoring.rs) compare sound/metadata and prohibit polling retries | Running compile refusal is distinct from terminal callback faults; faults retain their declared silence/reprepare law |
| 4 | Plan swap/event/parameter paths allocate nothing and take no locks | Actual mixed CC controls measure callback allocations/frees alongside compiled/live notes; core [live_allocation](../../../crates/synth_engine_v2/src/tests/live_allocation.rs), [render_loop_purity](../../../crates/synth_engine_v2/tests/render_loop_purity.rs); the application callback helpers used by these controls measure allocations AND frees. Structural transfer/bridge tests guard actual installation, refusal and recovery | V2-owned paths only; upstream CPAL callback allocation/native qualification is not inferred |
| 5 | Device disconnect/reconfigure recovers or fails visibly, preserving project/last valid plan | [device_reconfiguration_quiesces_visibly_and_recovers_through_reprepare](../../../crates/synth_engine_v2/tests/host_lifecycle.rs) checks no old plan under new geometry, explicit permitted negotiation and old-plan retention on refusal. Native tests cover actual-thread source loss, build/play/ring failure, owned stop, destroyed processor and retained token | Physical disconnect/reconnect, ADC continuity and native teardown timing remain unqualified |
| 6 | Independent clocks remain bounded with drift/drop counters | [slow_input_clock_with_stalled_worker_keeps_monitoring_in_window_and_capture_exact](../../../crates/synth_engine_v2/tests/audio_input.rs), beyond-bound drift refusal, all sixteen nominal PCM pairs and independent PCM thread controls | Bounded deterministic/synthetic clock workloads; no physical ADC clock/drift qualification |
| 7 | Timestamped live events/monitoring/note and audio recording have measured bounds and simulated controls | Simulated ingress equal-sample control, note/loop capture suites, immutable PCM exact-prefix tests and actual mixed raw/monitor/recovery controls | Physical event origins, arrival uncertainty, timestamp bridges and measured physical latency/error bounds are still missing |
| 8 | ADR-0022 Accepted against every supported release-platform/adapter population | ADR-0022 remains Deferred; its simulator/analyzer/report controls execute in evidence/CI gates. The pinned unsafe backend proposal is complete | No acceptance is fabricated from software. The macOS/Windows scheduling deferral is recorded in active status; the existing three-platform evidence method and final acceptance gate remain unchanged |
| 9 | Retained paired physical references match predicted SampleTime and equal-sample offsets | [a_simulated_ingress_note_reaches_the_same_samples_as_the_compiled_one](../../../crates/synth_engine_v2/tests/simulated_ingress/offers.rs) proves engine-domain scheduling only; retained Linux evidence remains explicitly unsupported/inconclusive for its named physical falsifiers | Actual paired references, per-connection bridges and untimestamped arrival uncertainty require physical artifacts; enumeration alone proves none |
| 10 | Count-in/metronome/loop/replace-overdub/sustain/stop/panic ordering | Current workspace gate runs [count_in_metronome_keeps_its_beat_across_a_loop_wrap_and_stop_at_the_wrap_wins](../../../crates/pertylizer/examples/support/v2_input_host/tests.rs); ordered loop tests cover exact-boundary panic/sustain; projection tests preserve occurrence/pass and Replace/Overdub intent without changing raw takes | V2-side take and intent only. Persistent assets, target conflicts and insertion transactions remain Phase 10 |
| 11 | Observers cannot alter audio/block/core-depend on GUI | [live_observation_subscribers_change_no_sample_and_never_block_the_renderer](../../../crates/synth_engine_v2/src/tests/live_observation.rs), actual threaded application observer controls, and four-rate mixed master taps compare sample bits against unobserved references; headless builds pass | Generic V2 taps/subscription ownership and implemented consumers, not a claim that every future OSC/visualizer protocol has been integrated |
| 12 | Retirement reclaims off-thread under saturation | [saturated_reclamation_across_threads_never_moves_destruction_onto_the_callback](../../../crates/synth_engine_v2/src/host/session/transfer/replacement/tests.rs), switch-ring pressure, four retained recording/PCM owners, stalled observation returns and no-final-poll retirement controls | Processor field destruction and logical native custody are distinct from unmeasured native-device quiescence |
| 13 | GUI/MCP active revision matches audible plan | [mixed_gui_and_mcp_share_actual_callback_confirmations_across_a_plan_edit](../../../crates/pertylizer/src/gui/egui_backend/v2_flow.rs), callback/install acknowledgement and publication refusal controls bind the same owned view and project-only input digest | Canonical atomic ProjectRevision is still Phase 0B/10A; the session token must not be renamed or reinterpreted as it |
| 14 | Compiled notes/activation/live ingress coexist under accepted ownership | ADR-0081 accepts ADR-0075's bounded software subset and the relevant release/minter/shared-gate law. Actual transfer, bridge and application tests cover source handles, sustain, loops, transport and pressure; ADR-0093 exercises all six real producer classes | ADR-0048 now explicitly settles the implemented identity-table/old-owner law; ADR-0075 remains Deferred for complete production qualification. Representative six-share selection, CPU costs and long-lived width qualification remain production gates |

## Original work-clause coverage

The numbering below follows every top-level bullet in the original Work list;
it does not replace that list. Exit-table rows supply the linked executable
controls where the same requirement occurs twice.

| Work # | Original obligation | Evidence and remaining boundary |
|---|---|---|
| 1 | V2 AudioProcessor/thin host adapter | Application `EngineSwitch` and saved-lowering control in exit row 1; no Sound Core device ownership |
| 2 | Outside-core device enumeration/configuration/start/stop/recovery | Native audio GUI/custodian and lifecycle controls in rows 1/5. No native MIDI endpoint is attached in ADR-0092/current software-source construction; live native event admission is blocked by the existing timing/provenance law; isolated MIDI observation preparation is delivered below. Physical hotplug/native fences remain unqualified |
| 3 | Hardware mapping and measured untimestamped fallback | Rows 7–9 remain physically open under Deferred ADR-0022; Arrival reports unmeasured, never an invented clock mapping |
| 4 | Independent clocks, bounded buffering/resampling/backlog/drop counters | Audio-input controls in row 6 and the sixteen-pair PCM/recovery controls; physical ADC clock mapping remains open |
| 5 | Separate input/output/round-trip latency and explicit compensation | Host latency contributors and unmeasured physical terms remain distinct under ADR-0022; software PCM preserves original input independently of monitor resampling. Physical alignment/compensation is not claimed |
| 6 | Explicit reprepare on format change | The lifecycle control in row 5 refuses old geometry and checks new coefficients/plan preparation |
| 7 | Six lanes: structural, performance, session, parameter, telemetry and result | Current host lifecycle/recording specifications define the distinct lanes; ADR-0100 adds the actual software CC parameter consumer. Real transfer, session, parameter/allocation and observer/result saturation controls exercise them. No universal V1 command enters Sound Core |
| 8 | Per-lane overflow and protected release/Panic/Stop/finalization | Release-hold/ingress controls and `source_queue_and_receipt_saturation_cannot_spend_the_stop_slot`; raw-take/result reservations remain separate from lossy observations |
| 9 | Note capture, count-in/loop/intent/quantization/partial quality | Row 10's host controls and note recording/projection suites preserve arm context, pass/occurrence and bounded partial diagnostics; project mutation remains off-thread/later phase |
| 10 | Explicit monitor source and immutable captured PCM | Rows 6/7 and actual mixed PCM custody/recovery controls retain original samples and valid prefix; canonical asset commit remains Phase 10 |
| 11 | Tap subscriptions; analysis/encoding/cleanup off-thread | Row 11's bit-identical observed/unobserved controls and threaded subscription removal; no promise that every future protocol adapter exists |
| 12 | No monolithic EngineCommand in Sound Core | Manifest/dependency allowlist in `crate_boundary` plus the separate owned host lanes; the application's existing V1 publisher is only a cold lowering/lineage source |
| 13 | Latest-wins complete plans | Both new actual mixed switch regressions and existing isolated publication controls; failed-before/passed-after evidence in the [structural delivery](phase-9-structural-mixed-continuation.md#evidence) |
| 14 | Revisions and atomic active acknowledgement | Row 13 proves the callback-confirmed session publication; canonical atomic ProjectRevision remains Phase 0B/10A |
| 15 | Quantum-boundary swap | Real switch, activation and structural continuation controls cover installation/refusal; callback confirmation is withheld after a failed render |
| 16 | Bounded off-thread reclamation; no final callback drop | Row 12's saturation and processor retirement controls; native device quiescence is a separate physical claim |
| 17 | Stopped swap, reset/crossfade, compatible migration | ADR-0077/0080, ADR-0082 and ADR-0083/0085/0087/0091/0099 consumers implement all three stages in their stated scopes |
| 18 | Stable-ID/layout matching, no position identity | Structural engine counterfactual retag and app lineage/delete-recreate controls in row 2; incompatible voice meaning resets |
| 19 | Underrun/overflow/rejection/retirement diagnostics without callback logging | Lifecycle, queue pressure, native and GUI diagnostics plus purity checks; counters do not imply measured physical bounds |
| 20 | Full simultaneous producer reselection before production | ADR-0093 supplies all six real producer classes; combined admission reports exclusions. ADR-0054 representative production selection remains deferred by the maintainer |
| 21 | Representative identity widths before production | Finite identity/credit exhaustion and retained 65,540-cycle control; P03-R004 production lifetime/width selection remains open |
| 22 | Resolve unsupported-loop law before V2 loops | ADR-0065/0067/0068 and ADR-0081 implement sample-exact loops; row 10 exercises count-in, wrap, sustain, Stop and Panic. Unsupported-loop refusal is not used as the product behavior |
| 23 | Live release redemption and activation minter ownership | ADR-0081's accepted mixed subset retains actual authorities through transfer/activation; two-source sustain/loop/transport controls in row 14 and ADR-0099. ADR-0048 explicitly settles the implemented identity-table/old-owner law; ADR-0075 production qualification remains Deferred |

The communication and capture contracts are current in
[host lifecycle](../specs/spec-host-io-lifecycle.md) and
[recording takes](../specs/spec-recording-takes-and-commit.md).
The [crate-boundary controls](../../../crates/synth_engine_v2/tests/crate_boundary.rs)
verify the Sound Core dependency boundary. The protected Stop control is in
[session capture tests](../../../crates/synth_engine_v2/src/host/session/capture/tests.rs).
The final workspace run reports it passing. Parameter ingress and callback swaps
are exercised by the three measured controls in
[live allocation](../../../crates/synth_engine_v2/src/tests/live_allocation.rs).

## Register and follow-up coverage

| Register item | Current evidence | Assessment |
|---|---|---|
| Native input GUI | ADR-0098, [native I24 delivery](phase-9-native-signed24-input.md), actual handle-selection/stop/custody controls and 25 native PCM controls passing in the final mixed-app run | Implemented for the declared experimental audio-input boundary; physical continuity/quiescence remain unqualified |
| Structural mixed/live continuation | ADR-0099, [structural delivery](phase-9-structural-mixed-continuation.md), actual lineage/edit/held-note controls and final transfer/library/application selections | Implemented in the admitted native/lineage scope; arbitrary incompatible voice programs reset/refuse |
| Combined resource admission | [Assessment](phase-9-combined-resource-admission.md), actual mixed load/capture/PCM/transition controls and explicit unmodelled costs/exclusions | Implemented provisional assessment; no production partition/cost qualification |
| Qualification tools | [Four-control bundle](phase-9-software-qualification-bundle.md), pinned source/raw hashes and all 17 collector controls passing | Reproducible software preparation; the bundle remains pinned to `b2c81e61`, not a benchmark of current CC code |
| Exit audit/current status | All original requirements and follow-ups retained here; current committed source, raw runs and review records inspected; active status retains external owners | Accepted for autonomous software completion at the stated boundaries after independent full-scope review |
| Same-key overlaps | [Arrangement delivery](phase-9-arrangement-lowering.md), actual V1 pitch-wide release/tie oracle and final placement-order control | Implemented and verified; not a sample-level V1 release-tail claim |
| Placement length override | The same delivery's actual Clip/Repeat window/pass controls, checked expansion and gate endings | Implemented and verified against actual V1 onset/release behavior |
| Mod Grid MIDI CC | Accepted ADR-0100, [actual mixed/GUI delivery](phase-9-mod-grid-midi-cc.md), source-order/refusal/reset/cell-isolation controls | Implemented and verified; separate Mod Matrix macros and native MIDI are not supplied by this cell router |
| Signed-24 default input | Safe I24 conversion, all rates/layouts and exact finite capture controls | Implemented and verified; no physical ADC continuity claim |
| Explicit identity/residual closure | Accepted ADR-0048, current P06-R002/P03-R001, ADR-0081's scoped ADR-0050/0051 ownership | Implemented bounded law; ADR-0075 production remainder remains Deferred |
| Isolated MIDI evidence preparation | [Acquisition frame and implementation](phase-9-midi-evidence-preparation.md), existing ADR-0022 permission for isolated probes | Implemented and verified; 52 Rust and 52 analyzer controls, independent source/focused reads and all 28 integrated checks pass; physical capture remains refused |
| Repeated final audit | This assessment is bound to `cf196faf`, its full gate, unchanged-consumer proof and committed-source virtual run | Accepted by fresh independent full-scope Claude review; status promotion uses the reader's explicit author self-audit permission |

The earlier six outcomes remain separately traceable: application mixed
integration (ADR-0092), fixed mixed/live continuation (ADR-0090), authored note
mapping and explicit changed-program reset (ADR-0091), threaded observers
(ADR-0089), actual six-producer tools (ADR-0093), and the exact backend
instrumentation proposal. Their current consumers and controls run in the
workspace/mixed selections. The proposal is a completed approval artifact;
its new unsafe getters have not been implemented. Later native/PCM/CC additions
do not expand the historical evidence scope of those records.

## Native MIDI and macro boundaries

Native MIDI events cannot lawfully enter V2 today. [ADR-0032 clause 19](../decisions/ADR-0032-sample-time-and-event-timestamps.md#the-live-event-envelope)
permits Arrival only for a source that genuinely has no timestamp; midir supplies
one. Hardware requires a bridged clock, and [EVD-0016 F11](../evidence/phase-03/EVD-0016-host-time-mapping.md#question-and-falsifier)
rejects an unbridged clock labelled Hardware. No live adapter may stamp Simulated.
[ADR-0022 constraint 2](../decisions/ADR-0022-hardware-time-mapping.md#decision)
bars a new GUI, recording or event-mapping consumer of host timestamps before
acceptance. IO-INV-001 also requires the input connection's own clock bridge.
These are existing prerequisites, not a new software deferral. ADR-0022 owns the
bridge, paired-reference observations and acceptance. Reusing the software
Arrival constructor for a native timestamped source would violate that law.

A separate Mod Matrix macro consumer is not owed by Phase 9's Work/exit list or
Phase 7's owed-onward list. The lowering specification's absent-controller zero
and ADR-0100's explicit ModWheel exclusion and general other-controller-source
revisit rule remain truthful. CAP-0304/0306/0307 await Phase 0B classification. This creates no new
deferral and does not claim universal MIDI parity.

## Delivered isolated MIDI evidence preparation

The live-consumer restriction does not bar an isolated observation probe:
ADR-0022 constraint 2 explicitly permits EVD-0016 probes. The master plan has
Phase 9 build and measure candidate mappings in isolated evidence paths. Safe
midir and alsa APIs now support the [implemented preparation](phase-9-midi-evidence-preparation.md)
without new unsafe code: an executable collector, strict analyzer and three
Rust-produced fixtures under the reviewed implementation/synthetic/virtual
boundary. Source and focused reads plus all 28 integrated commands pass.
This supplies observation preparation, not a selected mapping estimator. Physical capture
needs a separate independently reviewed collection method. No production mapper or
native MIDI application route is authorized by that work.

Endpoint availability is time-dependent. The historical EVD-0016 observation
had only Midi Through; the 2026-10-12 checkpoint later enumerated an Akai MPK
mini. A 2026-10-21 read of this host's ALSA sequencer clients again shows no
MPK client. Enumeration is neither a clock bridge nor a physical paired
reference. It does not block preparing the tool. Actual physical collection
still requires its own independently reviewed method with predeclared parameters,
an available selected endpoint and an operator/reference rig.

## Independent review and repair coverage

Fresh Codex read Claude's runtime and focused repairs. Fresh Claude read Codex's
GUI/contracts, focused refusal-comment repair, direct-dependency repair and final
verification/status conclusions. The final delivery read checked the actual raw
logs and confirmed readiness for ADR-0100 acceptance. Mechanical status promotion
and final documentation/hash checks followed its explicit permission. No reader
authored the reviewed artifact or delegated its read.

The final author source matched the 31-file frozen P2 snapshot. Integration
preserved previously accepted arrangement tests and independently reviewed
Codex comments. The first integrated gate correctly rejected a direct GUI import
of the experimental crate; the GUI now uses `synth_core::MidiCcNumber` and the
existing lowerer selector, without weakening the scanner. All twelve dependency
boundary controls pass. The author's earlier before-copy binary reuse is retained
as a failed attempt, separately from the rebuilt final executable and successful
independent integrated run. The CC delivery record identifies that evidence.

The fresh full-scope Claude read confirmed all requirement counts and raw gate
results, resolved the native-event/macro authorities, and found the missing
isolated MIDI probe. Its conclusion-changing audit repairs passed the focused
reread. The implemented probe then received fresh Codex source review and two
focused rereads. These closed retained-prefix, sequence, bracket, query, delivery
and pre-binding-failure defects. The final source read reports no actionable
defect in its focused scope. A separate fresh Claude full-scope semantic read
accepts the current committed-source autonomous software assessment. Component
delivery reviews alone do not supply that acceptance.

## Verification

All 28 final commands pass without warnings: the complete AGENTS.md repository
gate plus collector controls, GUI-enabled mixed Clippy, feature-specific
mixed application Rustdoc and the headless MIDI example. Raw commands/exits/results
are retained in `/tmp/phase9-midi-final2-integrated-gate/results.json`.
The source comparison matches all 21 MIDI implementation/control/configuration
paths to the frozen reviewed candidate and all 35 preceding CC Rust paths to
their previous verified content. The same comparison passes against committed
blobs; all 25 delivery paths also match the staged index at `cf196faf`. Direct proof is
retained in `/tmp/phase9-autonomous-final-source-proof.json` and the gate's
`committed-verification.json`.
The mixed engine library passes 1,161 controls with two ignored; source bridge
passes 120 with two ignored; transfer integration passes 14. Mixed application
lowering passes 402 with three ignored, including all 25 native PCM controls and
all 21 MIDI CC controls. GUI selections pass three and six. Documentation-checker
and collector suites pass 48 and 17. The MIDI example passes 52 in both workspace
and headless runs, and the analyzer passes 52, with none skipped.
Ignored controls are not passing evidence.
All sixteen exact named original/follow-up controls appear as passing output,
including compiled/live sample alignment, count-in/loop ordering, refusal,
reclamation, GUI/MCP acknowledgement and the new CC/placement-order controls.

These results prove their actual software observations and reviewed MIDI
preparation. Physical qualifications remain open. No finite timing fixture selects
a representative production workload. The observed transport/edit delay uses
the existing two-maximum-block safety horizon and owning-operation settlement;
these controls do not establish an immediate edit-response or physical latency
bound.

The private virtual diagnostic then ran from clean committed source `cf196faf`.
It reports `clean-committed`, a valid artifact, 513 retained callbacks, one
explicit payload truncation and 142 observed independent queue queries out of
142 attempts. The declared fixture reports 513 sends and zero send failures.
The before-close binding recheck is unchanged and close returns. Both collection
and analysis exit zero. Native delivery and cleanup remain unobserved, native
quiescence unproven and timing Inconclusive. Raw results and source identity are
retained in `/tmp/phase9-midi-committed-cf196faf/`; no physical input was opened.

## External and later-phase obligations

| Obligation | Existing owner/trigger |
|---|---|
| Physical timing, paired references, per-connection clock bridges and measured arrival uncertainty | ADR-0022 remains Deferred until actual release-platform/adapter evidence; software arrival estimates cannot qualify it |
| New backend timestamp/position getter implementations | The bounded instrumentation proposal requires explicit approval before new unsafe code |
| Native input continuity, recovery and device quiescence | Actual device/backend qualification; logical processor/capture custody is insufficient |
| Representative capacities, CPU costs, simultaneous shares and identity widths | ADR-0054/P03-R004; maintainer deferred selection on 2026-10-17 until production enablement |
| Q-frame fade's rate-dependent duration | Product policy before production enablement or an earlier ADR-0009 successor; no constant-time behavior selected |
| Canonical revisions, durable assets and atomic take insertion | Phase 0B/10A/10B/10D; Phase 0B still gates Phase 10 |
| macOS/Windows physical qualification | Maintainer scheduling deferral of 2026-10-12; the three-platform method still gates final acceptance, without Linux-only exit approval |

The delivered MIDI observation tool supplies no native V2 event route or physical
qualification. The two V1 stored-state defects also retain their current
later-consumer owners: saturated bus-ID allocation before accepting those IDs,
and atomic Song/engine replacement before claiming mutation fidelity. V2 lineage
fences do not repair those V1 stored-state defects.

## Accepted autonomous conclusion

Independent full-scope semantic review accepts the assessment: the autonomous
software portion of the complete original scope is delivered at the boundaries
in the tables above. A missing consumer, unverified original obligation or
software work hidden behind an external gate would block that conclusion.
The initial five rows, six original follow-ups, six earlier outcomes and added
MIDI preparation are included alongside all fourteen exit requirements and
twenty-three Work clauses. No new deferral is created to obtain acceptance.
Full Phase 9 exit, physical timing,
production qualification, main merge, push and release are not claimed.
