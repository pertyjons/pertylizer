# Phase 0B: Decisions for the Maintainer

Date: 2026-10-21. Status: **All 26 main questions answered; initial contracts and dispositions reconciled;
Phase 0B exit Accepted**.

This is the single decision inbox for the autonomous Phase 0B pass requested on
2026-10-21. The maintainer explicitly welcomes API and capability breaks when
they improve or simplify Pertylizer; there is no existing customer compatibility
promise to preserve. That direction permits evaluating clean replacements. It
does not approve a particular data loss, API removal or protocol change.

No proposal below changes a delivered contract. Existing accepted ADRs and current
specifications continue to apply. Record an answer beside the numbered item;
translate approved durable choices into their owning ADR/specification before
implementation. A single approval of this file is meaningful only if it names
the selected recommendations and any exceptions.

The [roadmap](ROADMAP.md#phase-0b--migration-inventories-and-project-contracts)
still owns Phase 0B's exit. An unresolved decision below is not evidence that the
remaining source audit, tests or exit gate have passed.

## Decision summary

Recommendation columns preserve the original proposals; answer columns and
maintainer-answer paragraphs record the selected scope and remaining work.

| Item | Recommended choice | First dependent work | Answer |
|---|---|---|---|
| 0B-01 | One canonical authored document, including deliberate editor metadata; session state stays outside | 10A; ADR-0013/0018 | Direction approved 2026-10-21; initial contract/disposition reconciliation recorded below |
| 0B-02 | Reconsider the origin-history ID proposal against simpler document-local typed counters before accepting it | 10A; ADR-0014 | Simpler direction approved 2026-10-21; initial contract/disposition reconciliation recorded below |
| 0B-03 | One versioned V2 package with embedded canonical assets; a separate explicit V1 converter | Format-envelope acceptance, then 10D; ADR-0016/0017 | Approved 2026-10-21, including projects without samples; initial contract/disposition reconciliation recorded below |
| 0B-04 | Atomic canonical mutations and one revisioned operation result; explicitly non-atomic bulk work uses separate item results | Operation-result acceptance, then 10B; ADR-0035 | Direction approved 2026-10-21; initial contract/disposition reconciliation recorded below |
| 0B-05 | Preserve authored layout, groups, analyzer intent and focus; retain the approved keyboard-octave and solo classifications | State-contract acceptance, then 10A/11; ADR-0013/0018 | Approved 2026-10-21; initial contract/disposition reconciliation recorded below |
| 0B-06 | Keep source, instrument and channel distinct; do not use track order as their identity | 10A; ADR-0034 | Direction approved 2026-10-21; initial contract/disposition reconciliation recorded below |
| 0B-07 | Migrate musical capabilities deliberately; approve a named initial catalog instead of requiring every V1 implementation | Capability dispositions before 0B exit; then 10A/10D | 22/4/49 approved 2026-10-21; [Tilt EQ](#tilt-eq-scope-amendment), [Mid/Side](#midside-scope-amendment), [five stereo inserts](#five-stereo-insert-amendment), [nine stereo inserts](#nine-stereo-insert-amendment) and [ten voice modules](#ten-voice-module-amendment) preceded the [final module amendment](#final-module-amendment), which brings the selection to 71/4/0 |
| 0B-08 | One Note Grid model; legacy processor racks enter through explicit conversion only | 10A; P07-R001 | Approved 2026-10-21; model and conversion qualification pending |
| 0B-09 | Replace broad engine exports and command batches with a small Application facade; omit the unused multi-client engine hub | 10E; ADR-0030/0039 | Audited API replacement direction approved 2026-10-21; initial contract/disposition reconciliation recorded below |
| 0B-10 | Keep OSC/visualizer telemetry consumers behind one observation facade; decide retained control protocols explicitly | 10E; ADR-0027/0029/0030 | Shared observation direction approved 2026-10-21; exact OSC scope and protocol changes pending |
| 0B-11 | Local-only service defaults; explicit configuration and authorization before remote exposure | 10E; ADR-0029 | Approved 2026-10-21; detailed service policy pending |
| 0B-12 | Keep the current three-platform release goal until a separate scope change is approved | 12; ADR-0031 and full Phase 9 qualification | Approved with Linux priority 2026-10-21; only Linux hardware currently available to maintainer |
| 0B-13 | Build history/save/recovery from canonical revisions and immutable assets; no save-time GUI reconstruction | 10B/10C/10D; ADR-0015/0028 | Direction approved 2026-10-21; detailed history and persistence contracts pending |

## 0B-01 — Canonical ownership

**Maintainer answer (2026-10-21):** approved the shared project model direction
in response to the explanation of canonical authored content, shared application
access, and separate runtime state and user preferences. Reconcile the owning
ADRs/specifications before implementation. This answer does not approve the
separate format, protocol or capability-removal proposals below.

**Recommend:** Project Core owns the complete authored document. Application Core
owns mutations/history and Runtime Session owns transport, device connections,
monitoring, selection and compilation status. User preferences and service
configuration are separate stores. Persisted editor intent lives in a named
document section and participates in save/history; it never supplies a hidden
overlay at save time.

**Why:** the existing [state inventory](inventories/state-ownership.md) maps
multiple save suppliers. `build_project_from_engine` needs caller-supplied
author, glide, octave and selection; the GUI additionally overlays positions,
groups, canvas and visualizers. `AppSynthBridge::build_project_for_persistence`
can fall back to the engine builder after a GUI timeout. A canonical snapshot
removes this source-dependent persistence behavior.

**Consequence:** existing GUI/session/bridge APIs that mutate mirrors directly
will be replaced in their owning migration phases. This is an intended break
proposal, not authorization to alter V1 during this audit.

**Acceptance check:** GUI, headless and remote saves of one revision decode to
the same document and assets, including when no GUI is running.

## 0B-02 — Stable IDs without unnecessary merging machinery

**Maintainer answer (2026-10-21):** selected the simpler project-local ID
direction after comparing it with origin-history identities. Copy/import assigns
new identities and rewrites internal references; automatic identity-preserving
merging of independently edited project branches is outside this choice. Complete
the Save As, fork, undo/history, allocation exhaustion and Sound Core seed design
and reconcile ADR-0014 before implementation. This direction does not itself
approve a persisted format or protocol break; those remain separate decisions.

**Original comparison (simpler direction now selected):** two alternatives for
[ADR-0014](decisions/ADR-0014-persistent-id-generation-and-encoding.md).

- **Simpler alternative to evaluate first:** a project namespace plus typed
  document-local monotone IDs and retained high-water allocation. Copy/import
  allocates and remaps the complete owned closure; cross-document references
  require explicit binding. No identity-preserving merge/import product feature.
- **Existing proposal:** full origin/ordinal pairs, retained histories of every
  origin, fork identity preservation and disjoint-origin preserving import.

The simpler alternative avoids carrying multi-origin history for a product that
has not requested project merging. It still needs a complete design for Save As,
fork identity, history restoration, exhaustion and full Sound Core seed identity.
The direction approval does not establish that complete design or replace the
existing ADR; its reconciliation remains pending.

**Consequence:** both choices replace V1 type/instance module strings as entity
identity and require a versioned format change. Simplifying the allocator must
not silently change the accepted script seed law. Reordering must preserve
identity; undo restores an old entity rather than allocating a replacement.

**Acceptance check (current scope under PID-INV-002):** committed IDs are not
reissued within an open lifetime, and reload retains the saved file's recorded
allocation mark. Copy rewrites all internal references; same local IDs in
different owners never alias; changed compact execution order never changes
seed inputs. The maintainer's 2026-11-05 clarification scopes this historical
summary; it does not claim earlier 0B evidence executed the later 10C cases.

## 0B-03 — V2 package and explicit conversion

**Maintainer answer (2026-10-21):** approved the recommended single versioned
V2 package and separate V1 conversion, explicitly requiring ZIP compression for
all V2 project files, including projects without samples. No plain-JSON native
project save mode remains in V2. This approves replacing V1 JSON/bundle writing
as native V2 persistence; conversion leaves the original unchanged and reports
unsupported content. Reconcile the exact envelope/version and asset policy in
the owning contracts before implementation. Diagnostic exports and unrelated
application files are outside this project-format decision.

**Recommend:** one new, strictly versioned package is the canonical V2 project
format. Embed original/canonical assets with integrity metadata; prepared caches
are regenerable and never the only source. Keep decode, V1 conversion, validation
and open as separate operations. V2 decoding rejects V1 versions, unknown fields,
duplicate identities, dangling references and invalid numeric values. Conversion
reports every unsupported field/capability and leaves its input untouched.

**Alternative:** keep both plain JSON and asset bundles as native V2 save modes.
That preserves a convenient text-only workflow but creates two persistence paths
to maintain. A diagnostic/document export can provide text without becoming a
second canonical save format.

**Consequence:** approving the recommendation retires V1 JSON/bundle writing as
native V2 persistence. It does not authorize deleting V1 readers before cutover.
Choose the exact envelope/version and asset policy in the
[contract proposal](phase-00b-contract-proposals.md#format-envelope-proposal).
No existing serialized field or version gets a new meaning.

**Observed gap:** V1 `BundleSampleEntry` omits `SampleMeta.description` and
`SampleMeta.source`. Preserving authored descriptions in V2 is recommended;
source provenance/privacy requires a deliberate field policy. Current bundle
round-trip tests cannot establish preservation of fields the bundle never writes.

**Acceptance check:** wrong-version/unknown/missing/invalid fields fail clearly;
asset corruption or missing assets refuses open; deterministic semantic round
trips retain every supported document field and canonical asset.

## 0B-04 — Operations and concurrency

**Maintainer answer (2026-10-21):** approved the recommended V2 operation model:
ordinary coherent document changes are atomic, failed changes preserve document
and history, stale writes are rejected explicitly, and deliberately non-atomic
bulk jobs report exact per-item effects. Document commitment and audio activation
are separate outcomes; failed compilation retains the last valid running plan.
The explanation identified the need for new operation contracts and that existing
MCP batches cannot be assumed atomic. Reconcile the detailed result contract
before implementation; the exact MCP replacement/version and any particular
existing protocol break still require an explicit decision.

**Recommend:** serialize canonical mutations through Application Core. Validate
against an expected project revision, stage the whole change, then publish one
new revision with its history effect. Stale input, validation failure or capacity
failure publishes no partial document or allocator state. Engine activation is
reported separately from document commitment; enqueue success is not playback
confirmation.

Use the concrete [operation-result proposal](phase-00b-contract-proposals.md#operation-result-proposal).
Retain the ability to report `Complete`, `Partial` or `None`, orthogonal to
diagnostic severity. A separate explicitly non-atomic bulk coordinator may return
`Partial` with per-item effects and exact committed revisions; ordinary atomic
document operations return `Complete` or `None`.

**Consequence:** existing MCP best-effort batches and rollback-by-reconstruction
cannot be relabeled atomic. Decide whether to replace their external contract
with a new protocol version or expose a differently named operation.

**Acceptance check:** stale writes, invalid final items and allocation failures
leave content/history/IDs unchanged for an atomic operation; adapters report the
same effect and diagnostics; compile failure retains the last valid running plan.

## 0B-05 — What editor state belongs in a project?

**Maintainer answer (2026-10-21):** approved the proposed state allocation after
reviewing module positions, groups and exposed ports, collapsed-group intent,
analyzer configuration and focused instrument as project content. Temporary
dialogs, pointer state and in-progress drags are excluded. Keyboard octave remains
a user setting, solo remains session state, and authored glide/portamento remains
musical project content. Persisted editor content follows the project's declared
dirty/history rules. Reconcile the owning state contracts before implementation;
the separate canvas-size decision is recorded under 0B-19.

**Recommend:** persist module positions, group membership/exposed ports, collapsed
group intent and analyzer-node authored configuration. Preserve focus as deliberate
`EditorMetadata` with a validated instrument reference, following the maintainer's
2026-08-29 choice recorded in the state inventory. Keyboard octave remains user
settings and solo remains runtime session under the same standing decisions.
Exclude hover, scroll caches, open dialogs and temporary drag state. Keep authored
glide/portamento with its musical owner rather than the keyboard view. The separate
canvas-size decision is recorded under 0B-19.

**Consequence:** the approved octave/solo classifications change V1 reopen behavior
and conversion. The converter must report their disposition rather than silently
discarding them. This pass does not reopen those decisions or move focus out of
the document. The new omission fixtures preserve these fields under current
V1 semantics; they do not verify the now-approved V2 behavior.

**Acceptance check:** editor edits have the declared dirty/history effect; adding
or saturating an observation changes no authored document or semantic digest.

## 0B-06 — Tracks, instruments and channels

**Maintainer answer (2026-10-21):** approved separate track, instrument and mixer
channel concepts with explicit bindings and stable identities. Multiple tracks
may use one instrument; track reordering preserves note, automation and routing
targets. The UI may present these concepts together in a simple track strip.
Master and return effect chains have explicit owners. Reconcile the detailed
binding contract before conversion or implementation; this answer does not
approve silently rewriting existing content to a one-to-one binding.

**Recommend:** keep musical placement/routing, reusable instrument definitions,
their runtime instances and mixer channels as distinct typed concepts. Define
their bindings explicitly in the canonical model; permit the UI to present a
simple track strip without making its list position an identity. Master/return
chains need explicit owners and ordered stable node references.

**Consequence:** this can simplify the current distributed mirrors while still
supporting multi-track instrument use. Decide supported bindings before enabling
conversion; no implicit one-track/one-instrument assumption may rewrite content.

**Acceptance check:** reorder/duplicate/delete and cross-track automation retain
the declared targets; module names reused in patch/master/return owners do not
collapse during conversion. Existing return-ID exhaustion and stale engine-side
chains remain repairs for their first accepting consumer.

## 0B-07 — Initial capability/catalog scope

**Maintainer answer (2026-10-21):** approved starting with the exact 22/4/49
module scope at that date, with no named exceptions. The explanation named
all 22 retained module types and four observation functions, linked the complete
deferred list, and identified the initial functionality reduction, including
granular synthesis, convolution, vocoder, special oscillators, Phaser and Flanger.
The 49 excluded module types are deferred from the initial V2 product, not
permanently removed. Conversion must refuse projects requiring unsupported
capabilities explicitly rather than report success with missing sound content.
Preserve original examples as test inputs. Specific shipping patches/templates,
import/export lists, capability-ledger reconciliation and future reintroduction
owners remain to be determined; this answer does not declare implementation or
conversion qualification complete.

**Recommend:** make retention a product choice at the capability level. Keep
useful musical behavior, but allow V2 to replace implementations, remove unused
infrastructure and defer expensive catalog breadth. Do not make all 75 V1 module
implementations a compatibility obligation merely because they exist today.

**Concrete initial-release simplification candidate:** if the priority is a
smaller complete V2 product, the October proposal selected the musical
modules listed below except the sixteen stereo inserts approved in the amendments below. It is a product proposal, **not the current native lowerer support set**,
and includes work still needed before any supported cutover. The alternative is
to retain the full 75-type musical catalog and accept its larger implementation
and conformance surface. Both choices permit replacing the old internal APIs.

#### Tilt EQ scope amendment

On 2026-11-20 the maintainer selected Tilt EQ for the first deferred-module conversion and approved adding its node type to native V3. The selection then stood at 23/4/48.

#### Mid/Side scope amendment

On 2026-11-20 the maintainer selected Mid/Side as the second conversion and approved its new node type in native V3. This brought the selection to 24/4/47. This approves the module only. Content selection is unchanged.

#### Five stereo insert amendment

On 2026-11-20 the maintainer approved adding Waveshaper, Phaser, Univibe, Flanger and Ensemble Chorus as native V3 node types. All five are retained musical capabilities. Patch and bundled-content selection still require separate qualification.

#### Nine stereo insert amendment

The maintainer approved nine further musical capabilities and their additive V3 node variants on 2026-11-20.
The converted effects are Transient Shaper, Crossover Splitter, Frequency Shifter, Modal Resonator, BBD Delay,
Reverse Gate Reverb, Granular FX, Shimmer Reverb and Vocoder.

#### Ten voice module amendment

The maintainer approved ten voice-module conversions and their new V3 variants on 2026-11-20.
They cover pitched and percussive sources, filters, ring modulation and modulation signals.
Native drift and mechanical noise derive their random streams from native node and voice identity.
Converted V1 instances can consequently start with a different random sequence. Core voice resets restore the
initial random stream, while the V1 drift generator continues its random stream across a reset. Per-oscillator glide
is preserved on disk; the bounded host reports nonzero per-oscillator glide as unsupported.
AM Formant samples vowel CV at the beginning of each processing block. Formant Filter accumulates vowel CV
within the block and restores the authored vowel for the next block. Import reports the block-size sensitivity
when either vowel input is connected.
See the [readiness matrix](inventories/module-readiness.md) for execution coverage.

#### Final module amendment

On 2026-11-21 the maintainer approved the last 23 module conversions and their new V3 node types. The native engine implements its own FFT within its existing dependency closure. The [module matrix](inventories/module-readiness.md#final-module-conversion-batch) lists the types and their playback checks. Existing V3 nodes retain their serialized meanings. Earlier V3 readers reject documents containing a new variant.

| Selected disposition | Exact V1 ModuleType members | Consequence |
|---|---|---|
| Migrate capability (71) | `AdditiveOsc`, `AmFormant`, `Amplifier`, `AudioInput`, `AudioScript`, `BbdDelay`, `BeatDetector`, `BodyResonance`, `ChaoticOsc`, `Chorus`, `Compressor`, `Convolver`, `CrossoverSplitter`, `Delay`, `Distortion`, `DriftGenerator`, `EnsembleChorus`, `Envelope`, `EnvelopeFollower`, `Eq`, `Euclidean`, `Filter`, `Flanger`, `Fof`, `Fooglers`, `FormantFilter`, `FractalOsc`, `FrequencyShifter`, `GranularFx`, `GranularOsc`, `KeyboardPanner`, `KineticModulator`, `LaSynth`, `LadderFilter`, `Lfo`, `Limiter`, `MathOscillator`, `MechanicalNoise`, `MidSide`, `Mixer`, `ModMatrix`, `ModalResonator`, `Mseg`, `Noise`, `Oscillator`, `PadSynth`, `PhaseVocoder`, `Phaser`, `PitchTracker`, `RandomGates`, `Reverb`, `ReverseGateReverb`, `RingMod`, `Sampler`, `Script`, `ShimmerReverb`, `SidOscillator`, `SpatialPanner`, `SpectralBlur`, `StereoOutput`, `SubOscillator`, `TiltEq`, `TransientShaper`, `TuringMachine`, `Univibe`, `VectorMixer`, `VocalTract`, `Vocoder`, `VoiceSynth`, `Waveshaper`, `WavetableOsc` | Retain this synthesis/sampling/input/modulation/effect scope through declared native V2 nodes; qualify all accepted laws before supporting it |
| Replace observation implementation (4) | `LevelMeter`, `Oscilloscope`, `SignalMonitor`, `SpectrumAnalyzer` | Retain useful authored analyzer/monitor intent through taps/workers; do not keep a second engine mirror or promise the same node/wire representation |
| Defer from initial product (0) | None | All source module types have an authored mapping. Playback qualification is tracked per module. |

Keep original preset/example sources as developer conversion/refusal fixtures.
For production content, ship only explicitly selected patches/templates/examples
that fully convert and qualify within the chosen scope; defer the rest rather
than rewriting them to sound different. This recommendation does not approve
removing test corpus inputs or declare any of the 80 programmatic content items
converted. The catalog source audit names each candidate and its direct module
references; a helper reference is not a complete dependency or fidelity proof.

The October selection was 22/4/49. The amended selection is 71/4/0. The ledger's catalog rows still
require reconciliation with that selection. Import/export
and content selections still need their explicit lists before the relevant
consumer is enabled. **Remaining concrete selection:** approve shipping
patch/template and import/export lists against the refreshed census; reconcile
the approved module scope with the ledger.
Unsupported parameter values and routes still require explicit diagnostics under ADR-0102.

**Acceptance check:** each current entry has one evidenced disposition, an owner
and a migration/refusal check; new source registrations appear as uncovered
entries rather than being hidden by a fixed baseline count.

## 0B-08 — Note processing

**Maintainer answer (2026-10-21):** approved starting with one canonical Note
Grid model for authoring, persistence and execution, replacing the separate
legacy rack authoring/runtime model in V2. Legacy racks require verified
behavior-preserving conversion or explicit refusal. A simple chain view may use
the same underlying model. This approves retiring the separate rack model, not
loss of musical behavior in successful conversion. Complete the model, timing,
ordering and resource-bound contracts and P07-R001 qualification before enabling
the accepting consumers.

**Recommend:** one canonical Note Grid model with explicit ordering, timing,
stable identity, resource bounds and fidelity. Treat serialized legacy linear
racks as converter input, with either an evidenced graph conversion or a named
refusal; do not build two new authoring/runtime systems.

**Consequence:** saved rack and Note Grid lowering remain gated by P07-R001 until
that model exists. Approving retirement of legacy authoring/runtime does not
approve loss of musical behavior in a successful conversion.

**Acceptance check:** saved graph/rack fixtures exercise ties, overlap, generated
notes, ordering and bounded expansion against their declared source law.

## 0B-09 — Small public facade

**Maintainer answer (2026-10-21):** approved a shared supported Application API
for project reads, operations and results, replacing direct exports of engine
implementation types, old command-batch helper APIs and the separate unused
multi-client engine hub in V2. This explicitly approves those public Rust API
breaks without compatibility shims; retained callers must use the replacement
surface. Multiple clients remain supported through Application Core. Reconcile
the detailed export surface and owning contracts before implementation. The
separate suggestion to internalize six synth_core helper macros was not presented
in this question and is not approved by this answer.

**Recommend:** expose typed Application reads/operations/jobs and host lifecycle
as the supported API. Retire direct engine re-exports, command-batch helper APIs
and the exported multi-client engine hub from the initial V2 supported surface.
Keep implementation crates internal/experimental as appropriate. Multiple
frontends can share Application Core without independent engine truth.

**Evidence:** CAP-0017 and CAP-0510 record the hub and command-batch helpers;
[ADR-0039](decisions/ADR-0039-multi-client-hub-delivery-contract.md) is still a
proposal. Absence of workspace callers does not prove absence of external users.

**Consequence:** explicit public Rust API breaks; no compatibility shim unless
requested. The export annex and visibility trace enumerate the candidate paths.
The recorded approval is bounded by those audited candidates; it does not expand
the removal set to newly discovered APIs. Also
consider internalizing the six root-exported impl_* helper macros from synth_core,
whose current observed calls are inside that crate. Those six macro
internalizations still need explicit approval before implementation; retaining typed domain values
in the new facade need not preserve every old alias path. This decision does not remove a shipping API during Phase 0B.

**Acceptance check:** retained adapters depend on the facade; unsupported direct
mutation paths disappear from supported exports and examples.

## 0B-10 — OSC and standalone visualization

**Maintainer answer (2026-10-21):** approved one shared, versioned observation
interface for OSC telemetry and external visualizers, without separate engine
state mirrors. Slow consumers may lose observation updates without changing
authored project content. Project-changing control requests use Application Core.
The question explicitly reserved the retained OSC control commands, addresses,
payloads and particular protocol changes for separate decisions. This answer does
not remove a standalone consumer or approve an existing wire-contract break.

**Recommend:** retain useful telemetry through ADR-0027's common versioned
observation facade. Do not preserve a second engine mirror merely to feed OSC or
the visualizer. Separately decide which OSC control addresses remain useful;
telemetry-only migration does not imply that all OSC control behavior survives.

**Consequence:** changed addresses/payloads require an explicit protocol-version
decision and coordinated consumer update. A defer/remove choice for a standalone
consumer must be explicit in its inventory row.

**Acceptance check:** every retained address and external consumer has a declared
schema, observation/mutation owner and conformance test; dropped packets never
become durable project state.

## 0B-11 — Local service defaults

**Maintainer answer (2026-10-21):** approved local-only service bindings by
default. Remote access requires explicit configuration, authentication and
assigned permissions, enforced for individual requests and batches alike. Host
paths and permitted devices belong to service configuration outside the project
file. This is the V2 service direction; detailed deployment support and policy
remain to be specified and this answer does not claim the current server already
enforces these controls.

**Recommend:** local operation by default, with host paths/device access owned by
service configuration. Remote binding needs explicit authentication/authorization
and capability policy. Destructive mutations and filesystem jobs pass through
the same application validation and service authorization boundary.

**Consequence:** this does not retrofit security into the current server or claim
that read-only tool annotations enforce access control. Exact remote deployment
support remains a Phase 10E decision, not a reason to freeze it in Phase 0B.

**Acceptance check:** unauthenticated remote configuration fails before binding;
unauthorized reads/writes/jobs cannot bypass the service boundary via a batch.

## 0B-12 — Platforms and configurations

**Maintainer answer (2026-10-21):** retained Linux, macOS and Windows as V2
platform goals, with strong priority on Linux because it is the only platform
currently available to the maintainer. Prioritize implementation and physical
collection work on Linux. This does not establish macOS/Windows qualification or
waive their existing acceptance obligations; missing hardware evidence remains
explicit. No Linux-only release/phase-exit scope change was approved.

**Recommend:** retain Linux/macOS/Windows as the release goal and current feature
and MSRV coverage. Use Linux for the presently selected physical collection work,
without turning its scheduling priority into a Linux-only exit claim.

**Alternative requiring explicit approval:** narrow the release/qualification
scope and rewrite the named obligations, collection method and analyzer together.
Dropping a platform to simplify work is a legitimate product option, but is not
implied by the user's general willingness to simplify.

**Acceptance check:** the chosen matrix is explicit, CI covers each supported
configuration and Phase 9 retains real physical evidence for every required
platform/adapter boundary. No hardware result is supplied by this audit.

## 0B-13 — History, saving and recovery

**Maintainer answer (2026-10-21):** approved revision-based history, saving and
recovery from the shared project model. Save captures a specific committed
revision and its assets, advances the saved marker only after successful
persistence, and leaves later edits dirty. Failed saving preserves the previous
valid file. Undo/redo and crash recovery preserve the declared entity identities.
This replaces save-time reconstruction from engine and GUI as canonical
replacements become available. The internal history representation remains a
later design decision; reconcile the detailed owning contracts before
implementation.

**Recommend:** one canonical committed revision owns content; save captures it
with immutable asset references; the saved-revision marker advances only after
successful atomic persistence. A later edit remains dirty after an older save
finishes. Recovery uses the same content/assets with a separate recovery record.
Undo/redo restores the declared IDs and allocation history. Choose the internal
history representation in 10C after real operation shapes exist.

**Consequence:** remove dirty-state fingerprints and save-time engine/GUI
reconstruction only as their canonical replacements are enabled. A session token
or lowering-input digest is not a canonical project revision. Long-running jobs
remain revision-pinned Phase 10B work under ADR-0028/P04-R004.

**Acceptance check:** failed save leaves the previous valid file and saved marker
unchanged; in-flight older saves cannot clean newer edits; recovery retains
canonical PCM and authored sample metadata; failed transactions need no
reconstruction-based rollback.

## Additional concrete simplifications and behavior choices

The answers below record approval scopes for later V2 work; they do not themselves
alter shipping surfaces or establish implementation readiness.
Items that repair ordinary false-success/error reporting can be implemented as
separately tested fixes without approving a broad API removal.

| Item | Recommendation and exact scope | Consequence / first consumer | Answer |
|---|---|---|---|
| 0B-14 | At cutover remove producer-less V1 commands `Reset`, `PlayFromPattern`, `ClearAllModules`, `DisconnectAll`, `SetVoiceParameter`, `SetMetronomeVolume` and the uncalled public wrapper `EngineHandle::set_voice_parameter`; remove the six never-produced V1 events `RmsMeter`, `VoiceCount`, `ParameterChanged`, `CpuUsage`, `EnvelopeStage`, `WaveformData` after checking consumers | Public Rust API break; complements 0B-09; surface findings are source-audit observations, not proof of no external users | Approved 2026-10-21 for the exact named API removals at V2 cutover; check and update consumers together; retained musical and observation capabilities use their replacement paths |
| 0B-15 | At cutover remove exported-only `event_priority`, `visual_state`, per-module `cpu_tracker`, sequencer `input`, obsolete `EffectType` and `gui::views`; keep actual stage profiling if useful | Public API break; inspect exports and examples before removal; 10E | Approved 2026-10-21 for the exact named removals at V2 cutover, including public Rust API breaks; check and update callers/examples and retain useful active-path profiling |
| 0B-16 | Remove unused `PatchManager` operations and ineffective directory settings unless a real user-patch-library workflow is selected | Rust API and persisted settings change; 10E/11 | Approved 2026-10-21: remove unused list/load/save/delete/existence operations and `DirectorySettings::patches_dir` / `projects_dir`, including their Rust API and settings-contract breaks; retain `last_open_dir`, `last_save_dir` and `last_project_dir` dialog history; version the replacement settings contract or reject old input clearly before enabling the removal; ordinary file dialogs and the built-in patch picker remain in scope; no removal of `PatchManager` itself, its constructors or other accessors is approved here; preserve the currently used `default_patches_dir()` fallback and update settings-reset consumers of the two removed fields; a dedicated library is deferred |
| 0B-17 | Prefer removing the currently unused MCP tool-filter API; otherwise enforce the filter in direct and batch dispatch. Keep resources only if they share the generated catalog and surface errors | Rust/wire choices are separate: approve filter removal and resource retention/removal individually; 10E | 17a approved 2026-10-21: remove `SynthMcpServer::with_filter` and `with_registry_and_filter`, including their public Rust API break; service authorization remains required. 17b approved 2026-10-21: retain MCP module-type and patch resources with the same catalog as tools, explicit errors and service authorization; detailed schema/protocol reconciliation remains pending |
| 0B-18 | Parse service configuration strictly and report parse failures; do not silently replace a malformed `pertylizer.toml` with defaults | Configuration contract break; ADR-0029/10E | Approved 2026-10-21, including the configuration contract break: reject unknown fields, invalid values and syntax errors with file/field/cause diagnostics; do not start the affected service using silent replacement values. Missing configuration may use documented defaults |
| 0B-19 | Drop derived `canvas_size` from V2 authored data if it represents only the content extent; keep positions and explicitly authored viewport intent | Persisted field disposition; verify actual editor law before selecting; ADR-0018/10A/11 | Approved 2026-10-21: omit V1 `patch.settings.canvas_size` from V2 authored data, reporting its disposition during conversion and deriving content extent when needed; V1 reloads it as a retained minimum-size hint, while the audited Scene rendering has no reader of `content_size()` (GUI follow-up N16); preserve module positions, groups and separately declared authored viewport intent |
| 0B-20 | Make patch opening an explicit import/replace operation on an instrument; use one built-in patch picker. Curate file examples only after checking apparent duplicate names for different content | Workflow/content break; 10A/10D/11; never mark the enclosing project saved after an import | Approved 2026-10-21: import as an instrument or explicitly replace the selected instrument sound; integrate with project undo/history and dirty state; one built-in picker. Compare similarly named examples before content selection; no name-only deletion approved |
| 0B-21 | Refuse deletion of referenced entities by default; expose explicit typed cascade operations for useful cases | Behavior change; define each instrument/module/sample/bus relationship before 10B; never leave silent dangling targets | Approved 2026-10-21: explain and refuse ordinary deletion while dependencies remain; useful explicit dependency-handling alternatives name affected content, are atomic and undoable. Define rules per entity type; no automatic track deletion merely because its instrument is deleted |
| 0B-22 | A save of the active canonical document updates one shared saved-revision marker; Export Copy writes a copy without rebinding the active path | Changes MCP/GUI save-path and dirty behavior; 10C/10E | Approved 2026-10-21: Save updates shared saved-revision state for the active project, including MCP saves; successful Save As binds the new active path; Export Copy changes neither the active path nor its saved marker. GUI and MCP share save status; failed persistence retains prior path/marker guarantees |
| 0B-23 | Failed/partial project opening preserves the old project. A separate explicit repair/import workflow may create an untitled dirty candidate with a retained loss report | Complements 0B-04/13; decide editable-invalid document policy separately before 10D | Approved 2026-10-21: fully load and validate a candidate before replacing the active project; failed opening preserves current content and unsaved edits. Any offered salvage is a separate explicit repair/import flow producing an untitled dirty project with a retained loss report; editable-invalid policy remains separate |
| 0B-24 | Share synchronous connection validation across adapters; report metering units and unavailable CPU profiling honestly; use one parameter selector law | Correctness/diagnostic repairs plus any separately approved wire change to represent unavailable values; 10B/10E | Approved 2026-10-21: common connection checks and parameter identification/validation across adapters; a valid connection preview agrees with admission for unchanged project state; correct measurement units and explicit unavailability. Particular existing wire-format changes remain separate decisions |
| 0B-25 | Project Core owns the musical instrument-category vocabulary; OSC and analysis adapt it explicitly | Persisted/OSC semantic change if vocabularies are merged; 10A/10E | Ownership direction approved 2026-10-21: GUI and MCP use the project definition; analysis/OSC map explicitly where needed; category describes musical role and does not itself route MIDI or audio. Exact vocabulary and particular persisted-value/OSC changes remain separate decisions |

Census scope and GUI granularity are engineering completion obligations already
stated by the master plan, not product choices to hand back to the maintainer.
Include experimental/developer targets as such and the release-shipped visualizer;
separate tested-only exports from shipping behavior. Keep view-local edits with
explicit subentries under their owning view and do not call seven app shortcuts
an exhaustive GUI audit.

## 0B-26 — Specialized sampler tools

**Recommend:** replace `get_sampler_state` and `set_sampler_parameter` with the
common descriptor-backed module read/write tools in Phase 10E. Their current
hand-written parameter table duplicates the declaration system and does not
supply the same validation. Retain the musical sampler capabilities and metadata;
retire only the redundant specialized API after generic conformance covers them.

**Consequence:** an explicit MCP tool/schema break. The two CAP rows still require
reconciliation with the approval below; their Investigating status does not mean
the maintainer has not answered. See the
[MCP inspection](reviews/phase-00b-mcp-audit.md)
for source limits; a successful generic replacement must cover every retained
specialized operation. The old tools are not removed by this pass.

**Acceptance check:** generic get/set covers the declared sampler parameter set,
invalid values and missing/wrong-type module cases before the specialized tools
are retired.

**Maintainer answer (2026-10-21):** approved replacing `get_sampler_state` and
`set_sampler_parameter` with the common descriptor-backed module read/write tools,
including the MCP API break and required client-call updates. Retire the old tools
only after verifying that the common path covers all retained specialized
operations, sampler parameters and metadata, invalid-value handling and
missing/wrong-type module errors. Retain the sampler's musical capabilities.

## Decision walkthrough status

All 26 main questions, including 17a/17b, are answered. Initial ADR/specification
and inventory reconciliation is recorded in the post-walkthrough section below.
Detailed consumer schemas, implementation, conversion qualification and the
explicitly reserved product choices remain owned by their first consumers.

## Decision timing

The current accepted recording, tuning, observation and device-lifecycle
contracts remain authoritative. Do not reopen them merely to close an ADR list.
The format-envelope, operation-result and state-boundary proposals need decisions
for their own Phase 0B contract acceptance. Detailed history storage, remote
deployment and release policy can remain proposed with their named first
dependent slices. A decision can be deferred without declaring a missing source
audit or missing fixture complete.

## Post-walkthrough reconciliation — 2026-10-21

The original answer paragraphs preserve the scope at the time of each response;
references there to pending reconciliation are discharged for the initial 0B
contracts by the accepted ADRs and Current specifications below. They do not
mean that consumer implementation or V2 migration is verified.

| Scope | Durable authority | Result |
|---|---|---|
| Project-local ID and allocation/copy/seed rules | ADR-0014; PID specification | Initial contract accepted; 10A bridge/traversal and 10C/10D tests still gate consumers |
| Canonical state/editor/binding ownership | ADR-0013/0018/0034; STATE specification | State ledger reconciled, including STATE-0032 and directory-field disposition |
| Atomic operations, revisions, results and save/open semantics | ADR-0035; APP specification | Initial contract accepted; exact operations/history storage stay 10B/10C implementation tasks |
| ZIP for every project, strict version/assets/open policy | ADR-0016/0017; FORMAT specification | Initial envelope accepted; full 10A document schema and 10D codecs/tests precede real files |
| Catalog/content and public/external dispositions | ADR-0101; disposition closure | 22/4/49 module scope; exact programmatic candidates; ledger and sampler CAP rows reconciled |

Reserved choices are resolved conservatively for 0B: keep existing OSC address/
payload meanings, category vocabulary and all six public macros. Any change
still needs its own approval before the 10E consumer. The exact remote deployment,
final facade export shape and cutover build/release policy remain Deferred to
10E/12. Linux remains the hard practical priority. No reserved choice is treated
as approval to remove a capability or alter a wire contract.

Deletion implementation clarification under the approved 0B-21 rule: editor
focus, group membership and exposed ports are dependencies too. An explicit
typed deletion operation may declare their atomic cleanup together with the
musical deletion and history effect. Ordinary deletion has no silent exception;
this does not add an unapproved cascade or remove a retained capability.

## Supplemental 0B-23 answer — editable but unrenderable projects

Maintainer answer (2026-10-21): explicitly approved opening a valid project for
editing with playback disabled and a clear diagnostic if compilation fails or
host audio resources are insufficient. Such a project can be repaired and saved.
Corrupt files, missing assets and invalid references still refuse before the
active project is replaced. This resolves the previously reserved editable-open
policy; it is not approval for partial decoding or silently discarded content.
The new project's editing-only state must not play the previous project's audio.

## Closure

[REV-P00B](reviews/phase-00b-exit-review.md) is Accepted. The initial contracts and
inventory dispositions are closed; named implementation and later-only decisions
remain due before their first consumers. The supplemental editable-open answer
is included. No API, production behavior or existing serialized file was changed
by this documentation-only closure.
