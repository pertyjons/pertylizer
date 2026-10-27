# REV-P10A: Phase 10A Exit Review

| Field | Value |
|---|---|
| ID | REV-P10A |
| Status | Accepted |
| Phase | 10A |
| Created | 2026-10-26 |
| Last reviewed | 2026-10-27 |
| Reviewed source revision | Uncommitted Phase 10A work after 4b108a94; full independent Claude read and focused boundary reread completed |
| Roadmap outcome | [Canonical project model](../ROADMAP.md#phase-10a--canonical-project-model) |

## Review scope

The entire [Phase 10A work and eight exits](../master-plan.md#phase-10a-canonical-project-model-and-stable-identity),
interpreted through current PID/STATE/APP/FORMAT/LOWER contracts and the user's
accepted [best-effort import decision](../decisions/ADR-0102-best-effort-v1-project-import.md).
This review evaluates the native authoring model, not just its current import
subset or its serialized field counts. It does not accept Phase 9 hardware,
10B operations/jobs, 10C history/recovery, 10D file packaging/product conversion,
10E services, GUI migration or production V2 cutover.

The native crate remains experimental and has no shipping consumer. The old
strict source adapters and audio witnesses are development controls. Native
V2 authoring needs no V1 runtime compatibility mode. Unsupported execution
consumers still refuse explicitly; a stored setting is not a DSP certificate.

## Required decisions

| Decision | Required/actual status | Result |
|---|---|---|
| ADR-0013/0014/0018 | Accepted state, identity and retained-editor boundaries | Pass |
| ADR-0024/0025/0026/0027 | Accepted sampler trigger, authored tuning, zone model and observation ownership | Pass |
| ADR-0034/0035 and ADR-0101 | Accepted owned patch/instance/channel, lifecycle and initial capability scope | Pass |
| ADR-0102 | Accepted best-effort V1 project import, separate native/legacy-parity scope | Pass; product converter is 10D |
| Nine model/component breaks | Explicit user approvals in [model](../phase-10a-approved-model-breaks.md), [request](../phase-10a-approved-request-formats.md) and [order](../phase-10a-mod-grid-order-integration.md) records | Pass; no approval remains pending |
| Runtime job, durable history, file codec and remote-service decisions | Their first consumers remain 10B/10C/10D/10E | Outside 10A acceptance, not an implicit enabling |

## Inventory closure and value ownership

The [65-entry ownership ledger](../inventories/state-ownership.md) supplies the
source partition. Its current native-routing table is reviewed against the
nineteen actual ProjectCandidate fields, not inferred from an old count or the
2026-10-23 historical gap list. The three source registers provide exhaustive
addresses/dispositions within their stated generated-schema scope; their source
conversion gaps remain visibly distinct from native model coverage.

| Partition | Native representation or explicit external/removal owner | Evidence boundary |
|---|---|---|
| Format markers, STATE-0001/0002 | Native envelope outside the authoring root | FORMAT; 10D does not reinterpret V1 as V2 |
| Metadata/focus, STATE-0003/0004/0013/0014/0024/0028/0036 | Project/Patch/Track metadata, optional stable focused instrument, free authored text and checked RGBA/category values | Root/metadata tests and complete normal-consumer roots; invalid source text/spelling/default interpretation belongs to reported 10D conversion |
| Containers, instances and graphs, STATE-0005/0006/0012/0025/0027/0030/0031/0033 | Owned instruments, distinct patch/channel graphs, stable graph/node/edge/layout/group IDs and explicit effect order | Identity census, central copy, [editor-group evidence](phase-10a-editor-groups-quality-results.json), instrument-scoped normal consumer |
| Performance and mix, STATE-0007/0009/0010/0011/0015–0023/0043/0062 | Distinct track mix/sends, instance settings/tuning, channel mix/inserts, master/return routing and typed sidechain owner/position | Actual root fields, strict checked values, instrument/shared-track and sampler/tuning controls; source timing and unqualified execution are diagnosed rather than emulated |
| Module/Script/observation, STATE-0026/0029 | Twenty-five NodeDefinition variants for 22 musical kinds plus four observation replacements; Script domains share one variant | All 559 type-qualified keys have retained/observation/deferred dispositions; 20 reference-free shapes, ten observation addresses and 25-kind normal consumer; source decoding is not inferred from addresses |
| Timeline/notes/control, STATE-0037–0042/0044/0045 | Authored transport/grid, neutral patterns/notes, explicit placement bindings, relative clip and concrete-owner automation, Note/Mod graphs, optional loop | Complete copy/root corpus and native note-source controls; per-note legacy track is not a native owner and source constant TrackMode never replaces instance allocation policy |
| Allocation, STATE-0046 | One namespace/global high-water plus typed owned/reference traversal | Fresh allocation/remapping consumes scoped V1 IDs/cursors; old counters are not copied into native authority |
| Sampling, STATE-0047/0056 | Canonical sample assets/defaults/provenance, maps/zones, checked PCM asset references | Sampling/asset unit boundaries and actual same-model zone growth through normal widget/projection and owned rendering |
| Settings/library, STATE-0008/0048–0052/0055/0065 | Explicit user settings/framework/library owners outside ProjectDocument | Existing ledger dispositions; template instances use native graph/copy types without persisting settings services |
| Removed hints/constants, STATE-0032/0034/0035 | Accepted derived canvas-size and project-path patch-constant removals | ADR-0018 and original source ledger; source converter reports them |
| Runtime, STATE-0053/0054/0057–0061/0063/0064 | Session/service/history state, not authored root fields | Runtime owner classes and immutable snapshot payloads remain separate; no solo, recovery scheduler, undo stack or engine mirror is serialized |

The final independent Claude read found contradictory pending dispositions for
TrackMode, dormant NoteStream input ordinals and vestigial per-note track, plus
a stale MIDI selector gap. The ledger now explicitly states the native constant
representation, the approved best-effort dormant-ordinal omission and the
existing per-note-track removal authority. The MIDI selector register now
addresses both approved native alternatives: 90 addresses/14 conversion gaps.
The focused independent reread accepted all three dispositions and the MIDI
promotion. It requested mechanical reconciliation of stale ledger sections;
those sections are now updated or explicitly historical and author-audited.

A source `gap` in the project/component registers is not automatically a missing
native field. Their remaining dispatch/default/color/cursor/tap/automation rules
are converter work under ADR-0102. Conversely, a source loss report cannot excuse
a missing field for a retained native capability. The four genuinely missing
observation configurations and cross-graph group import were implemented before
this draft, with explicit numeric/field semantics and independent code reads.

Native value completeness is assessed from actual checked field types and their
exhaustive serialized/copy consumers: required options reject omission, finite
quantities reject invalid values, fixed role arrays validate/sort their declared
roles, and typed references resolve against exact owners. Source aliases and
invalid/raw requests have explicit conversion dispositions; the model does not
embed a V1 raw-object mirror to preserve meaningless write-only syntax.

## Exit gates

| Gate | Current evidence | Author assessment |
|---|---|---|
| Every persisted V1 value has a unique native destination or explicit removal/external disposition | All 65 ledger classes and source partitions above; module/component/root field oracles; all native value/configuration tests; observer/group additions close the remaining identified native shapes | Pass; independent ownership read and focused repair reread completed |
| No primitive/prefix/name/position-derived native domain references | `identity`, `identity_table`, current reference/copy census and logical Core tests; joined current fixture has 334 declarations and 315 reference paths, each with missing/wrong-kind rejection before publication | Pass; old 318/303 figures are historical |
| Automation-only tracks need no dummy instrument/channel/meter | Standalone `automation_only` round-trip, rejection and publication controls; unchanged five-field AutomationTrack with native observer shapes available | Pass |
| Independent duplicates own remapped patches/channels; shared tracks preserve distinct controls/sends | Normal-consumer `actual_copy_owns_remapped_patch_channel_and_layouts` and `shared_track_controls_and_automation_survive_copy_edit_and_reload` | Pass; unavailable execution is not silently collapsed |
| One-sample and multisample use one zone model without replacing voice/project/GUI model | [Joined growth proof](../phase-10a-exit-evidence-trace.md#sampler-growth-proof), normal sample-map editor and actual key/velocity-zone rendering | Pass |
| Project/default and instance tuning round-trip without prepared tables as truth | `tuning` authored ratio/non-octave/mapping/override tests, complete copy and normal asset-boundary consumer | Pass |
| Reusable patterns/clips do not acquire concrete track/instrument dependencies | Normal `reusable_sources` context removal/rebinding/rejection controls and joined per-placement/copy tests | Pass |
| Serializing ProjectDocument needs no GUI or engine snapshot | Standalone normal-dependency 25-kind root, unsyntaxed Script sources, asset bank dropped before serialization, strict native reload, both normal-closure dependency guards | Pass |

## Entire Work-list checks beyond the eight summaries

- Plain canonical ownership: all nineteen root fields contain authored data and
  typed identities. Runtime allocation/revision capabilities, assets bank handles,
  VMs, devices, subscriptions and GUI objects are outside ProjectDocument.
- Native Note Grid/rack schemas and enabled saved-input consumers have ordering,
  timing, logical occurrence identity and bounded admission controls. The twelve
  source kinds run in both pattern/note contexts through actual captured owned
  audio; exact activation, loops and mixed-source controls exercise finite seek,
  release/identity gates and coexistence. These do not claim universal V1 parity.
  Unsupported continuation/consumer modes stay refused before enabling.
- Central owned/reference/copy/import traversal covers scripts/local parameter
  histories, nested Matrix scripts, Note/Mod graphs, sample/tuning assets,
  relative node slots, editor layouts/groups and project/transport roots. The
  current joined reference fixture rejects 630 missing/wrong-kind mutations.
- Revisions are instance-qualified and never persisted as project identity.
  Stale/foreign snapshots, no-op races and allocation/Script-history restoration
  retain authoritative floors; tests include every new plain native kind.
- Source seeds/logical identities remain explicit. Native reordering and retained
  names do not depend on physical slot indices; independent copy remaps namespace
  and IDs. V1 random-stream equality is not an import obligation under ADR-0102.
- Editor/analyzer settings are authored only. Initial pause/trigger/window/gain
  semantics are explicit; buffers, FFT frames, current pause state, peaks and
  subscriptions are rejected by the closed native configurations.

## Quality gates and reviews

The [final exit quality record](phase-10a-exit-quality-results.json) records
all 49 successful complete-repository/conformance commands with log hashes and
source/build/control hashes. The final documentation/evidence check, 145 Python
checker controls and ten Rust field-address controls pass after the disposition
repair. The observation and editor-group records retain their earlier baselines.

A fresh independent Claude read reviewed the entire uncommitted change and this
full Work/eight-gate audit. Its consequential findings were the unresolved or
contradictory field dispositions and stale MIDI record. The focused reread
verified actual source behavior, accepted the repairs under existing user
approval, and found only stale ledger prose. It explicitly assigned that final
mechanical repair to author self-audit and the fast documentation gate, without
another independent reread. That repair and the final acceptance/status/link
updates pass the documented checks. No qualifying-reader waiver is used for
this final delivery; the earlier same-family fallback remains historical.

## Later consumers and residual boundaries

| Item | Owner/first consumer | Fail-closed boundary |
|---|---|---|
| Full V1 source catalogue, defaults/omissions and packaged conversion | 10D, ADR-0102/FORMAT-INV-006 | Strict development adapters remain truthful; no product best-effort implementation is claimed |
| Atomic operation vocabulary, compile coordinator, recording transactions and pinned jobs | 10B | Existing model/prepare APIs do not claim the whole Application service |
| Undo/dirty/save/recovery/asset retention | 10C/10D | No runtime history/lease object becomes authored state |
| Dynamic Mod Grid and otherwise unqualified native execution/continuation | First compiler/application consumer in 10B or later | Named refusal until its identity, admission, runtime and RT law is qualified; stored content is retained |
| Observation runtime/subscriptions and GUI/service consumers | 10E/11 under ADR-0027 and existing Core tap contracts | Authored settings never enable an unqualified worker/audio path or serialized capture state |
| Semantic digest observer residual P05-R002 | 10D before digest use | No digest/parity claim exists here |
| Physical host timing/capacity and production cutover | 9/12 | No hardware or production enablement follows from model acceptance |

## Outcome

Outcome: Accepted. All eight exits and the complete native Work scope pass at
the boundaries above. The first ownership checkbox may close and Phase 10A is
complete. This accepts native authoring/identity and every enabled consumer's
qualified scope; it does not claim the 10D product converter, observation runtime,
whole V1 audio parity, physical qualification or production cutover.

The stopping rule remains: a missing retained native field, unsafe enabled
consumer, false evidence claim, unknown ownership/reference or consequential
review defect blocks acceptance. No such defect remains after the recorded
repair, independent reread and final checks.
