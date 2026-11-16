# Phase 10D requirement and delivery audit

Status: Open working-tree audit; approval and V3 implementation status updated on 2026-11-12.
Phase exit is not achieved. The 2026-11-13 recovery continuation and
[catalogue refresh](phase-10d-work.md#recovery-continuation-provenance-refresh--2026-11-13)
postdate earlier receipts. The repaired complete gate was intentionally interrupted
during command 7 at the maintainer's
[stop before native-format app integration](phase-10d-recovery-work.md#stop-before-native-format-app-integration--2026-11-13).
Commands 1–6 passed; no complete pass or phase exit follows. Native-format app
integration requires a separate explicit maintainer decision.
The [master plan](master-plan.md#phase-10d-project-format-v2-assets-and-conversion)
defines the full scope. The local W/E/G labels below index its work bullets,
exit bullets and repository commands; they do not replace requirement IDs.

## Historical checkpoint — 2026-11-09

The approval and implementation status in this checkpoint is superseded by
[Decisions and next actions](#decisions-and-next-actions) below. Its evidence
remains a historical snapshot, not qualification of later source changes.

The active objective is to implement all of Phase 10D. Its goal status is
**blocked awaiting specific maintainer approval**, not complete. The branch is
`phase-10d-project-format`. No staging, commit, merge, push or release has been
performed. Preserve unrelated worktree changes and leave `.codex/` untouched.

The latest promoted change is the shared occurrence-window repair: arrangement
and extracted automation use the same explicit start/length repairs. Its
[main core receipt](reviews/phase-10d-automation-windows-core-result.txt) records
all 19 commands passing without warnings or errors, with all seven promoted
source hashes unchanged. The preceding component checkpoint has 1969 Model
passes across 106 suites, five ignored, both Clippy modes and all six corpus
controls covering 28 projects. Documentation checks and all 52 checker tests
pass. The verification processes have finished; do not restart their old handles.
The earlier 32-command result predates subsequent repairs and is not a final
complete-repository qualification for the current tree.

Three specific approvals remain unanswered; automatic goal continuations and a
question tool's acceptance response are not approval:

1. [Application-to-model normal dependency](phase-10d-application-model-dependency-proposal.md):
   move the existing dev edge to an unconditional normal edge.
2. [Production archive dependencies](phase-10d-archive-dependency-proposal.md):
   model normal edges to zip 8.6.0, flate2 1.1.9 and crc32fast 1.5.0 with the
   proposed features.
3. [Native publication and recovery format](phase-10d-recovery-publication-proposal.md):
   native version 3 with required random 256-bit publication identity; reject
   native version 2 clearly and retain separate best-effort V1 import.

The manifest patches remain unapplied and pass applicability checks. Native
version 2 retains its existing meaning. After the applicable explicit approval,
continue the production codec, canonical application owner/open/save integration
and durable recovery implementation under the proposals and repository workflow.
Bundled example/schema regeneration, production asset/privacy/retention
integration, full source-law qualification and the final complete repository
gate remain due. Keep the full W/E/G audit below authoritative; component
verification does not close Phase 10D.

## Evidence boundary

Scoped evidence proves the named component and host, not a shipping file handler.
Open means required work is known to remain. Unverified means the available
evidence cannot establish the whole requirement. No exit checkbox is closed by
this audit. The latest
[complete 32-command run](reviews/phase-10d-resampled-reference-complete-result.txt)
passes for all promoted source/report/resource/PCM witness repairs, including
workspace, configuration, mixed application, MSRV and standalone consumers.
The subsequent reviewed [placement-loop unit repair](phase-10d-source-law-work.md#placement-loop-mode-unit-payloads)
is promoted and excluded from that earlier checkpoint; its separate
[19-command main core gate](reviews/phase-10d-placement-unit-core-result.txt) passes.
The subsequent [discriminator-family repair](phase-10d-source-law-work.md#wider-semantic-read-additional-unit-discriminator-sites)
is promoted and excluded from both earlier checkpoints; its separate
[19-command main core gate](reviews/phase-10d-unit-discriminators-core-result.txt)
passes. Subsequent foreign SampleId and cable-type controls reproduce both
findings. Their [eleven-path repairs](reviews/phase-10d-remaining-losses-promotion.txt)
are now independently reviewed and promoted. Their separate
[19-command main core gate](reviews/phase-10d-remaining-losses-core-result.txt)
passes cleanly and excludes the later
[occurrence-window repair](phase-10d-automation-window-work.md), which is now
reviewed and promoted. Its separate
[19-command main core gate](reviews/phase-10d-automation-windows-core-result.txt)
passes without warnings or errors.
The [value/resource semantic read](reviews/phase-10d-remaining-value-resource-review.txt)
has no blocker and retains its uninspected scope explicitly.
Original phase exit and the three pending approval requests remain open.

The audit exposed two stale feature-matrix inventories as well as the missing
captured-builtin source registration. The sample-library and source-capture
registrations now name their actual 14 and seven controls. The first refreshed
boundary suite passed 20 controls and stopped at the stale source-capture count;
the repaired full suite then completed with
[all 21 controls passing](reviews/phase-10d-boundary-matrix-result.txt), including
the eight JSON-feature combinations. This is not a passing G07.

Earlier component receipts are recorded in [the work log](phase-10d-work.md):
1,947 model tests across 106 suites (four ignored), 25 native ZIP development-host
tests and nine application builtin controls. The new
[corpus construction control](phase-10d-corpus-audit-work.md) converts all 28
inventory entries and reconstructs native assets. Its separate inventory control
pins file bytes, both roots, container kinds and V1 source versions. Full source-law/capability
completeness remains unverified; report verification alone does not prove it.
The [complete-project coverage frame](phase-10d-project-coverage-work.md) and
reviewed producer/emitter repairs are now promoted. All 28 frozen corpus projects
passed actual-leaf coverage and native envelope/asset round trips in the isolated
checkpoint. Those checks establish source disposition coverage, not complete
source-law or capability preservation. The sampler probe source
registration and sole caller pin are repaired and independently reviewed. The
subsequent main core gate passed all 19 commands. The initial eleven-path
[source-law slice](phase-10d-source-law-work.md) is reviewed and promoted; the
track-mode and return/unknown-field repairs are also reviewed and promoted.
The corrected exact whole-value source registry and full isolated Model run
pass: 1923 tests across 106 result suites, five ignored, zero failed. An earlier
core attempt was stopped after a separately verified missing registration; the
corrected promoted snapshot now passes all 19 core commands. The later unit-enum repair is also reviewed and promoted, with a full isolated
Model result of 1926 tests across 106 suites (five ignored). Its subsequent 19-command core gate now passes. The later resampled reference harness is now reviewed/promoted; complete
verification and the remaining source-law/capability audit remain open.
No phase exit follows.

## Master-plan work

| Index | Requirement and authoritative evidence | Current assessment and remaining proof |
|---|---|---|
| W01 | P10C-R003: durable versioned recovery, head/order/capture metadata, asset ownership, crash/reopen, failed cleanup, repeated states and stale deletion. [Publication proposal](phase-10d-recovery-publication-proposal.md), [save recovery coordinator](../../crates/synth_project_v2/src/authoring/save/recovery.rs). | Open. The proposal is approved; concrete durable recovery remains unimplemented. The coordinator and test backend are not the concrete native durable codec. Verify actual persisted heads and asset custody without timestamp authority, an ID log or hidden checkpoints before activation. |
| W02 | Non-undoable native/import handlers, APP-INV-005 and ADR-0102 fresh untitled unsaved imports. [Protected root](../../crates/synth_project_v2/src/authoring/save/root.rs), [managed import/native controls](../../crates/synth_project_v2/tests/support/owned_patch_runtime_import_tests.rs), [runtime refusal repair](phase-10d-runtime-reservation-work.md). | Scoped model/native runtime evidence; production open remains open. The controls use virtual validated file payloads. The application still owns V1 ProjectFile state; bare constructors and the playback switch are not the product handler. |
| W03 | Exact discriminator/version before body decode. [Envelope](../../crates/synth_project_v2/src/format.rs), [format controls](../../crates/synth_project_v2/tests/format.rs), [standalone controls](../../crates/synth_project_v2/tests/standalone_format.rs). | Current project envelope is version 3 with required publication identity and explicit version 2 refusal; standalone version 1 is unchanged. Targeted tests, independent V3 review and the complete V3 gate pass. Shipping handlers remain open. |
| W04a-d | Separate container/envelope decode, version conversion, domain/reference validation, and open/compile results. [ZIP host](../../crates/synth_project_v2/src/archive/codec.rs), [complete converter](../../crates/synth_project_v2/src/conversion/project/complete.rs), [native replacement](../../crates/synth_project_v2/src/authoring/save/root/native.rs). | Scoped types and composition exist. Production archive/backend/application composition must join these actual stages without handing decoded data saved-file authority. |
| W05 | Reject or explicitly report unknown/removed fields. [Closed native tests](../../crates/synth_project_v2/tests/format.rs), [source records](../../crates/synth_project_v2/src/conversion/project/records.rs), [report](../../crates/synth_project_v2/src/conversion/report.rs). | Scoped native rejection and conversion controls exist. The isolated [source-coverage checkpoint](phase-10d-project-coverage-work.md) passes the actual leaf gate for all 28 frozen corpus projects; the reviewed implementation is now promoted and its scoped main core gate passed all 19 commands. The full source-law/capability audit is still open. Source compatibility policy must not become silent native loss. |
| W06 | Inspectable JSON document encoding. [Typed envelope writer](../../crates/synth_project_v2/src/format.rs), [standalone writer](../../crates/synth_project_v2/src/format/package.rs). | Implemented as component APIs. ZIP is the container, not an opaque replacement for the JSON document. Final delivery gate remains due. |
| W07 | Exact embedded manifest: document entry, asset entries, encoding, length, digest and ID. [FORMAT](specs/spec-project-format-envelope.md), [manifest admission](../../crates/synth_project_v2/src/format/manifest.rs), [named asset controls](phase-10d-asset-diagnostics-work.md). | Scoped fixed project.json/asset-path and exact-closure evidence. Shipping codec placement and final publication-format qualification remain open. |
| W08 | One asset-reference model for current and future source assets. [AssetId/encodings/store](../../crates/synth_project_v2/src/assets.rs), [ADR-0017](decisions/ADR-0017-canonical-embedded-assets.md). | Scoped PCM/source-byte foundation. Do not infer a qualified new wavetable/IR/AudioTrack consumer from a generic blob type. Future consumers must preserve the existing source/prepared boundary and asset taxonomy. |
| W09a-c | Preserve source shape/digest/crop/loop/zone; derive runtime images; key caches by source plus profile. [Preparation](../../crates/synth_project_v2/src/assets/preparation.rs), [derived PCM](../../crates/synth_project_v2/tests/derived_pcm.rs), [rate-bank controls](../../crates/synth_project_v2/tests/support/sampler_bank_rate_tests.rs). | Scoped preparation and actual Core render evidence. Source/native identity and digest are checked at 44.1/48 kHz; the bank also distinguishes profiles/regions. Production host integration remains open. |
| W10 | Explicit provenance/privacy persist/package/redact policy. [Portable projects](../../crates/synth_project_v2/tests/portable_project.rs), [portable packages](../../crates/synth_project_v2/tests/portable_package.rs). | Scoped explicit Preserve/Redact preparation, with original blobs and path hints treated deliberately. Product export/report UI remains open; author text is not heuristically scrubbed. |
| W11 | GC across snapshots, history, autosave/recovery, plans and jobs. [Collection controls](../../crates/synth_project_v2/src/authoring/operations/asset_collection/tests.rs), [jobs](../../crates/synth_project_v2/tests/jobs.rs), [native runtime controls](../../crates/synth_project_v2/tests/sampler_runtime_bridge.rs). | Scoped in-memory owners/leases and actual native runtime custody. Durable recovery-file ownership/cleanup is not qualified and remains W01. |
| W12a-d | Explicit embedded/external choice; portable packages; named missing/mismatched assets; no same-name substitution. [ADR-0017](decisions/ADR-0017-canonical-embedded-assets.md), [named diagnostics](phase-10d-asset-diagnostics-work.md). | Embedded canonical assets are selected. External source paths are inert provenance, not a file lookup/relink feature. Component diagnostics name IDs/paths; shipping load/render policy still needs product composition. |
| W13 | Immutable/shareable canonical blobs; separately keyed preparation. [CanonicalAssets/leases](../../crates/synth_project_v2/src/assets.rs), [retention controls](../../crates/synth_project_v2/tests/history_retention.rs), [collection controls](../../crates/synth_project_v2/src/authoring/operations/asset_collection/tests.rs). | Scoped snapshot/history/job and rendering ownership evidence. A retained in-memory lease cannot establish durable sidecar asset ownership. |
| W14 | Standalone patches/templates share canonical graph, parameter, identity and asset types. [Standalone bodies](../../crates/synth_project_v2/src/standalone.rs), [package validation](../../crates/synth_project_v2/src/standalone/validation.rs), [snapshot exports](../../crates/synth_project_v2/tests/snapshot_package_export.rs). | Scoped actual canonical-body construction, JSON round trips, import/export and host controls. Product standalone file service remains unqualified. |
| W15 | Sample maps/zones and tuning share canonical reference/conversion machinery; deferred streaming/slicing/AudioTrack do not redefine source identity. [Sampling](../../crates/synth_project_v2/src/sampling.rs), [tuning](../../crates/synth_project_v2/src/tuning.rs), [sampler playback](phase-10d-sampler-playback-work.md), [builtin tuning](phase-10d-builtin-tuning-work.md). | Scoped typed model, conversion, round-trip and named runtime-refusal evidence. Do not turn deferred features into new completion prerequisites or treat their absence as a new execution capability. |
| W16 | Best-effort V1 1.0/1.1 converter with pinned catalogue and no shipping V1 engine/module edge. [Complete producer](../../crates/synth_project_v2/src/conversion/project/complete.rs), [catalogue](../../crates/synth_project_v2/tests/legacy_catalogue.rs), [corpus construction](phase-10d-corpus-audit-work.md). | Producer/validation exist. All 28 inventory inputs pass the private complete-source gate and exact native data/asset round trips in the isolated [checkpoint](phase-10d-project-coverage-work.md). The reviewed implementation is promoted with its scoped main core gate passing all 19 commands; broader source-law/capability qualification and application publication remain open. |
| W16a-c | Instruments own patch/channel; tracks retain optional binding, separate performance mix/sends and shared instances. [Instrument set](../../crates/synth_project_v2/tests/project_owners.rs), [track controls](../../crates/synth_project_v2/tests/project_track_controls.rs), [track set](../../crates/synth_project_v2/tests/project_track_set.rs). | Scoped source/domain controls exist. The complete corpus requirement cannot be closed by structural conversion success alone. |
| W16d-e | Relative clip automation from host-track automation; pinned track/project automation. [Automation join](../../crates/synth_project_v2/tests/support/project_automation_join.rs), [automation targets](../../crates/synth_project_v2/tests/support/project_automation_targets.rs). | Scoped ownership/placement/source-law controls exist. Point/target origin and actual-leaf corpus controls pass in the reviewed, promoted implementation; its [19-command main core gate](reviews/phase-10d-automation-windows-core-result.txt) passes. The full source-law audit and actual product import remain open. |
| W16f-g | Stable module/effect/send/bus/sample/graph/layout references; report every default, repair, ambiguity, omission and unsupported object. [Root composition](../../crates/synth_project_v2/tests/project_root_composition.rs), [report controls](../../crates/synth_project_v2/tests/conversion_report.rs). | Scoped reference validation and report-binding controls. Empty unexplained-loss sets for the full inventory are not yet established. |
| W17 | Resave bundled examples and regenerate schema fixtures after format selection. [Corpus inventory](inventories/project-conversion-corpus.json), [current schema generator](../../crates/pertylizer/src/bin/gen_schemas.rs). | Open. Current examples/inventory remain V1 inputs; the generator targets V1 ProjectFile/Patch/bundle metadata. Native format selection, fixture destinations and regeneration need actual delivery. Preserve frozen V1 conversion inputs when examples change. |
| W18 | Compile/round-trip every programmatic builtin patch/group template. [Actual registry corpus](../../crates/pertylizer/tests/native_builtin_projects.rs), [preset method](phase-10d-preset-runtime-method.md), [template method](phase-10d-template-runtime-method.md). | Nine refreshed controls cover 68 patches and 12 templates through actual native package probes, with explicit host exclusions. This qualifies those declared registries/hosts, not arbitrary future constructors or the app renderer. |
| W19 | Formatting/key-order-independent semantic project digest, used in native/migration tests rather than as audio digest. [Format controls](../../crates/synth_project_v2/tests/format.rs), [observation guard](../../crates/synth_project_v2/tests/observation_digest.rs). | Scoped digest/round-trip controls exist. P05-R002 was discharged by its earlier structural/lifecycle guard and independent review; production use still obeys that invariant. |

## Original exit bullets

| Index | Required proof | Assessment |
|---|---|---|
| E01 | Actual native durable recovery plus protected explicit opens, no premature recovery support. | Open: W01/W02. In-memory captures and virtual files are insufficient. |
| E02 | Every bundled example converts with no unexplained loss; every prescribed source-field report/refusal; native reread needs no V1 runtime/parity. | Partial: all 28 pass isolated actual-leaf source coverage and exact native envelope/asset round trips. The [frozen receipt](reviews/phase-10d-project-coverage-corpus-checkpoint-tests.txt) is component evidence; the reviewed implementation has been promoted with its scoped main core gate passing all 19 commands, and the full field/capability/source-law audit remains open. No universal unexplained-loss or runtime-equivalence conclusion follows from the corpus pass. |
| E03 | Load/save/load preserves digest, assets, identities, editor metadata and absences; references refuse before open; editing-only diagnostics persist. | Scoped JSON/ZIP/kernel evidence exists; actual production filesystem handlers and final format remain open. |
| E04 | Wrong/new/old/malformed discriminators never become current native data. | Scoped version-2/project and version-1/standalone controls; qualify the final selected native format as well. |
| E05 | Missing/corrupt/mismatched assets are named before playback/render and never appear clean. | Scoped named model/archive errors and protected runtime handling; actual product load/render composition remains open. |
| E06 | One canonical graph/parameter serialization model across projects and standalone packages. | Scoped shared types and actual round trips; final shipping consumers remain unqualified. |
| E07 | All builtin patches/templates/sample maps/zones/tunings validate, round-trip and compile or have intentional named exclusions. | Registry probes cover 68/12 and tuning controls cover five presets/128 keys. The reviewed [resource census](phase-10d-sample-map-inventory-work.md) covers 37 native maps/9 zones across all 28 projects, exact zero-Sampler patch/template/file registries, two-rate compilation and separate bound/unbound empty refusals. Its four test files are promoted; the scoped 19-command core gate passed, while final exit qualification remains open. |
| E08 | Source/native identity and digest survive preparation at two renderer rates. | Scoped actual Core render and bank controls in derived_pcm.rs/sampler_bank_rate_tests.rs. The [resampled reference method](phase-10d-resampled-pcm-reference-method.md) now checks all 18 corpus prepared images (9/9 source-rate/resampled) against canonical PCM in the actual compiled host. Final production preparation still needs integration. |
| E09 | GC preserves undo/recovery/plans/jobs; portable redaction follows policy. | Scoped memory/runtime/portable-image evidence; durable recovery ownership/collection remains open. |
| E10 | Newly saved native projects do not need LegacyProjectLowerer. | Open: application project_flow/project_apply/v2_flow still use V1 state and lowering. A development native compiler is not the production native save/open route. |

## Final delivery commands

All commands below are due for the final stable implementation under
[AGENTS.md](../../AGENTS.md). This is a final-delivery checklist, not a claim
that no component command has passed. A current component run or the boundary
feature matrix cannot substitute for cargo test --workspace or the complete
configuration/MSRV gate. Record each command's successful exit and absence of
warnings/errors; repairs invalidate every affected result.

| Index | Required command |
|---|---|
| G01 | `python3 -B scripts/check_v2_docs.py --evidence` |
| G02 | `python3 -B -m unittest scripts/test_check_v2_docs.py` |
| G03 | `cargo fmt --check` |
| G04 | `cargo build --workspace` |
| G05 | `cargo clippy --workspace --all-targets` |
| G06 | `cargo clippy -p pertylizer --all-targets --features v2-lowering` |
| G07 | `cargo test --workspace` |
| G08 | `cargo test -p pertylizer --no-default-features --features v2-lowering --lib audio::backends::retirement::tests::` |
| G09 | `cargo test -p pertylizer --features v2-lowering --lib gui::egui_backend::v2_flow::` |
| G10 | `cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --test mixed_transfer_rehearsal` |
| G11 | `cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --test mixed_source_bridge` |
| G12 | `cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --lib` |
| G13 | `cargo test -p synth_engine_v2 --no-default-features --features mixed-transfer-rehearsal --doc` |
| G14 | `cargo clippy -p synth_engine_v2 --all-targets --no-default-features --features mixed-transfer-rehearsal` |
| G15 | `cargo clippy -p synth_project_v2 --all-targets --features mixed-source-rehearsal` |
| G16 | `cargo test -p synth_project_v2 --features mixed-source-rehearsal --test sampler_runtime_bridge` |
| G17 | `cargo test -p synth_project_v2 --features mixed-source-rehearsal --test recording_exact` |
| G18 | `cargo test -p synth_engine --release resource_limit_probe_oversized_callback_exposes_build_mode_failure` |
| G19 | `cargo doc --workspace --no-deps` |
| G20 | `cargo check --workspace --all-targets --no-default-features` |
| G21 | `cargo check --workspace --all-targets --all-features` |
| G22 | `cargo check -p pertylizer --no-default-features --features v2-lowering` |
| G23 | `cargo check -p pertylizer --no-default-features --features v2-mixed-app` |
| G24 | `cargo clippy -p pertylizer --all-targets --no-default-features --features v2-mixed-app` |
| G25 | `cargo test -p pertylizer --no-default-features --features v2-mixed-app --lib lowering::` |
| G26 | `cargo test -p pertylizer --features v2-mixed-app --lib gui::egui_backend::v2_flow::` |
| G27 | `cargo +1.98.0 check --workspace` |
| G28 | `cargo +1.98.0 check -p synth_project_v2 --all-targets --features mixed-source-rehearsal` |
| G29 | `cargo clippy --locked --manifest-path crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml --all-targets -- -D warnings` |
| G30 | `cargo +1.98.0 check --locked --manifest-path crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml --all-targets` |
| G31 | `cargo clippy --locked --manifest-path crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml --all-targets -- -D warnings` |
| G32 | `cargo +1.98.0 check --locked --manifest-path crates/synth_project_v2/tests/fixtures/sample_map_editor_probe/Cargo.toml --all-targets` |

## Decisions and next actions

The concrete [archive dependency request](phase-10d-archive-dependency-proposal.md),
[native recovery publication/format request](phase-10d-recovery-publication-proposal.md)
and [application-to-model dependency request](phase-10d-application-model-dependency-proposal.md)
were explicitly approved by the maintainer on 2026-11-11. The archive dependency
edges and codec promotion are qualified in the worktree by the
[complete receipt](reviews/phase-10d-production-archive-quality-result.txt).
The application dependency and cold file service are implemented. The
[native V3 publication slice](phase-10d-v3-publication-work.md) implements the
required publication witness and explicitly refuses native version 2; its
[complete repository gate](reviews/phase-10d-v3-publication-quality-result.txt) passes. Concrete native recovery storage and
product GUI ownership integration remain due. The version 2 and unanswered-
approval statements in the historical checkpoint above describe that older
snapshot only.

Before claiming exit: establish source-field/disposition coverage for all 28
inputs; finish the actual feature-matrix checks for this independently reviewed
checkpoint; implement approved production archive/recovery/application paths;
resave examples and regenerate the selected format's fixtures; then run the
complete delivery gate and verify every work/exit row against actual artifacts.
