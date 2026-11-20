# Persisted-State Ownership Inventory

| Field         | Value                  |
|---------------|------------------------|
| Status        | Current                |
| Phase         | 00B                    |
| Last reviewed | 2026-10-21 (source refresh and accepted state/identity/binding dispositions; original schema audit remains 2026-08-29) |

This ledger records every field currently saved, reconstructed, mirrored, or used as a dirty/undo signal, then assigns
one intended V2 state partition.

## V2 ownership classes

- `Project document` — authored state, including intentionally persisted
  `EditorMetadata`;
- `Runtime session` — transport, focus/selection, preview, recording, active
  device connection, and compile/plan coordination;
- `User settings` — persisted per-user preferences outside the project;
- `Frontend-local transient` — hover, scroll caches, open dialogs, temporary
  input, drag state, and comparable view-local state;
- `Host/service configuration` — deployment, protocol, authorization, feature,
  and default resource policy;
- `Runtime job` — revision-pinned render, export, analysis, or conversion work;
- `Runtime telemetry` — lossy observation and counters;
- `Removed` — a current field or mirror with no V2 equivalent.

These classes are mutually exclusive. `EditorMetadata` is not a peer of the
project document: it is the persisted presentation-intent section inside it.
Frontend-local presentation state is a separate non-persisted class.

## How to read the `Dirty/undo behavior` column

The original audit read `crates/pertylizer/src/dirty.rs` and `crates/pertylizer/src/undo.rs`.
The 2026-10-21 source refresh finds nine dirty observers, compared against a
baseline captured at load/save:

| Term | Kind | Covers |
|------|------|--------|
| `song` | counter (`SharedSong::revision`) | notes, patterns, placements, tempo, time signatures, automation, Note/Mod Grid graphs, tracks, mixer controls, return buses and sends |
| `graph` | counter (`SharedGraph::version`) | instruments, modules, parameters, connections |
| `instrument_snapshot` | counter (`EngineState::instrument_snapshot_revision`) | command-published instrument settings and metadata outside the graph |
| `samples` | counter (`SampleLibrary::revision`) | sample import/delete/rename/metadata and destructive edits |
| `ui` | counter, explicitly reported via `mark_dirty()` | instrument properties and project metadata held in `InstrumentUiState` |
| `layout` | **fingerprint** | module positions, group boxes and their persisted fields |
| `global` | **fingerprint** | master volume, keyboard octave, glide, transport loop, master and return-bus effect chains |
| `effect_order` | **fingerprint** | the order of each instrument's effect chain |
| `focus` | saved typed selection comparison | focused instrument persisted as `active_instrument_id` |

The three fingerprints exist because their state is reached from too many places for "remember to report" to hold —
dragging a module never marked the project dirty until `layout` was derived from the data itself.

`SynthApp::is_dirty` also treats the project as clean when the undo stack is back at its saved depth, but only until
`observe_untracked_mutation` sees a revision move that the undo manager did not record; after that the counters answer
for the rest of the session. So a `Dirty` entry below is reliable; an `Undo` entry of `none` is what disables the
stack-depth shortcut.

## Ledger

Entries use `STATE-NNNN` identifiers. Next free identifier: `STATE-0066`.

Uniform collections are recorded at **section granularity**: one entry per persisted structure, not one per element of
a repeated record. Where a single field carries a distinct migration question of its own, it gets its own entry.
`Intended V2 owner` is proposed only where the class is unambiguous from the field's meaning; the contested ones are
left blank because they *are* ADR-0013 and ADR-0018.

**Status rule.** The [register vocabulary](README.md) defines `Classified` as required fields *and* disposition filled
**with supporting evidence**, and it is a **row-level** status: an entry classifies on its own completeness, never on
another entry's. Every entry cites [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md), which
establishes that the entry claims its persisted fields and that nothing else claims them, and every classified entry
carries a `Migration` cell stating its migration question — or an explicit `N/A` with a reason, which inventory rule 7
permits and rule 6 requires instead of a blank.

`scripts/check_state_ownership_coverage.py` enforces the rule rather than trusting it: an entry marked `Classified`
while a required cell is blank fails the documentation gate. That is what downgraded every status here once before,
when passes 1 and 2 classified entries on the strength of their facts being settled.

**All 65 entries are `Classified`** after the 2026-10-21 source refresh and decision reconciliation; the register is `Current` against its recorded source.

### Contested-case decisions

The eleven entries this ledger left blank were the ones the master plan names as borderline: they must not stay in the
project document merely because a save path can reach them. Seven were settled by reading what the field actually
reaches; four are product choices and were **decided by the maintainer on 2026-08-29**:

| Entry | Choice | Consequence for delivered behavior |
|---|---|---|
| STATE-0004 `active_instrument_id` | Project document, as editor metadata | Unchanged, and V2 must make it dirty-observed |
| STATE-0008 `global.octave_offset` | User settings | **Break**: a V1 project's keyboard octave is dropped, not migrated |
| STATE-0061/0063/0064 `solo` | Runtime session, for instruments, tracks and return buses alike | **Break**: V1 saves and restores solo |
| STATE-0045 `song.transport_loop` | Project document | Unchanged |

These are proposed owners, which is what the Phase 0B exit gate asks for. **ADR-0013 owns all four**, and carries
both breaks when it is drafted. Three are named in the master plan's own list for that record — keyboard octave,
transport loop, active selection. `solo` is not, and the list is not a closed one: it is the same boundary
question the other three are, transient monitoring against authored content, which is what ADR-0013 decides. The
same list names two cases this pass resolved elsewhere: its "preview glide" does not describe `global.glide_time`,
which reaches every sequenced note, and record-arm state is persisted by no field in this ledger. ADR-0018 is
scoped to which *layout and organization* fields are shared project content rather than user-local presentation,
so it governs STATE-0004's durability inside an `EditorMetadata` section without deciding where the field belongs.
ADR-0013 and ADR-0018 are now Accepted and reflected in the Current state-boundary specification.
0B-19 additionally approves omitting the derived canvas-size hint; conversion reports its disposition.
The source trace is GUI follow-up N16; it does not remove separately authored viewport intent.

Two claims earlier passes recorded were checked against the code and are **wrong**, and both were load-bearing for a
blank cell:

- **`global.glide_time` is not the master plan's "preview glide".** Project load sends it to the engine and a voice
  falls back to it at every note start, so it is audible on sequenced playback and is authored project data.
- **`patch.settings.octave_offset` is not a duplicate of `global.octave_offset`.** It is a per-patch field that the
  standalone-patch path mirrors through the GUI keyboard in **both** directions, and that a separate engine map
  carries to the preview path; `global.octave_offset` is the keyboard's own base octave on the project path. A
  project load reaches the patch field's mirror on neither side. The field is split out as STATE-0062, which also
  records the conflict the mirror creates: the keyboard holds one value while the field is per patch.

### Project document — root and envelope

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0001 | `file_type` | `String`, always `"project"` | `ProjectFile` | Written by every save path | Dirty: never — a constant. Undo: N/A | Project document | Replaced by the Format V2 envelope | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0002 | `version` | `String`, `ProjectFile::FORMAT_VERSION` = `"1.1"` | `ProjectFile` | Every save path | Dirty: never — a constant. Undo: N/A | Project document | Replaced by the Format V2 envelope's own version, with STATE-0001. A V1 `"1.1"` document must be refused or converted, never reinterpreted under the new meaning; the envelope and its conversion policy are P00B-T007 and the unknown-field half is ADR-0016 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0003 | `author` | `Option<Author>` (name, email, website, license) | `SynthApp::current_project_author` — a **per-project** field, not the settings value | **Three holders.** The GUI edits `current_project_author` in Project → Edit metadata (`egui_backend.rs:4367-4397`) and `build_save_options` writes it, mapping empty to `None` (`project_flow.rs:569-573`). Load overwrites it from `project.author`, falling back to `settings.author` only when the file carries none (`project_flow.rs:758-760`). MCP keeps its own slot (STATE-0060), mirrored from the loaded project. `AppSettings.author` is the **seed for a new project only** (`egui_backend.rs:608`). | Dirty: `ui` (project metadata). Undo: **none** | Project document | The three holders must not drift; nothing reconciles the GUI field with the MCP slot today | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0004 | `active_instrument_id` | `u64` | `ProjectFile` | GUI selection, written straight onto the built project (`project_flow.rs:560`); `ProjectBuildOptions.active_instrument_id` on the MCP path, where `None` falls back to "first instrument built" | Dirty: current `ProjectRevision::focus` observes the typed GUI selection; the historical seven-term omission is repaired. Undo: no dedicated focus action | Project document (`EditorMetadata`) | Intentionally persisted editor focus, decided on 2026-08-29 (see [Contested-case decisions](#contested-case-decisions)). ADR-0013 owns the classification — the master plan lists active selection among its fields. V2 must retain explicit dirty observation; current V1 now has the dedicated focus term. Accepted ADR-0018 requires every writer to preserve retained EditorMetadata | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0005 | `instruments[]` | `Vec<InstrumentState>` | `ProjectFile` | Engine snapshots via `build_project_from_engine`, overlaid with GUI `PatchEditor` metadata | Dirty: `graph`. Undo: `SetRackModules` (a whole-rack snapshot with severed connections and a direction flag); **no dedicated instrument add/remove action** | Project document | The list moves as authored content, and its order may keep the meaning it has — `active_instrument_id` falls back to the first element (STATE-0004). What must change is that **nothing identifies an instrument by its position**: `SequencerTrack.instrument` and `AutomationTarget::Instrument` address one by id today, and the master plan forbids display order as identity. The identity itself is `IDN-0001` under ADR-0014 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0006 | `song` | `Song` | `SharedSong` (`RwLock` + `ArcSwap`) | Read from `SharedSong` at save | Dirty: `song`. Undo: broad — see the song rows below | Project document | The section moves, but the V2 `song` is **not** the V1 `Song` struct: two of its current members are re-homed by this ledger — the transport loop stays only by decision (STATE-0045) and the allocator cursors become one namespace/high-water record (STATE-0046) | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### Project document — global state

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0007 | `global.master_volume` | `Gain` | Engine master bus | The authoritative copy. `patch.settings.master_volume` also exists but is a constant on this path — see STATE-0035. | Dirty: `global` fingerprint. Undo: `SetMasterVolume` | Project document | Authored mix state, not a monitoring gain: the master fader is applied inside `SynthEngine::process()` so it is in every rendered and exported sample, and the Mod Grid modulates it through a separate offset that deliberately does not mutate the persisted value | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0008 | `global.octave_offset` | `i32` | GUI keyboard | The authoritative copy for a project (`project_flow.rs:770` sets it on load, `:578` reads it back at save). The two octave fields meet on the **standalone-patch** path only, and there in both directions: Save Patch writes STATE-0062 from this widget and `load_patch` writes this widget back from STATE-0062. A **project** load reaches neither, so the earlier "the two paths can fight" reading holds for patch load and not for project load. | Dirty: `global` fingerprint. Undo: **none** | User settings | Decided on 2026-08-29 (see [Contested-case decisions](#contested-case-decisions)). It is the on-screen keyboard's base octave and reaches no rendered sample. **Not** the same concept as `patch.settings.octave_offset` (STATE-0062), which is a per-instrument preview transposition. Leaves the project document; a V1 project's value is dropped rather than migrated | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0009 | `global.glide_time` | `Seconds` | Engine | The authoritative copy; the per-patch copy is a constant — see STATE-0035. | Dirty: `global` fingerprint. Undo: **none** | Project document | Authored and audible on sequenced playback, not a preview-only knob: project load sends it to the engine and a voice falls back to it at every note start when the note carries no glide of its own. The master plan's "preview glide" borderline case does not describe this field | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0010 | `global.return_bus_effects[]` | `Vec<ReturnBusEffectsState>` | Engine return buses | Reconstructed from engine at save. The bus *identity and fader* live in `song.return_busses`; only the effect chain lives here — one concept split across two sections of the file. | Dirty: `global` fingerprint (it hangs off `EngineState`, so the `graph` counter never saw it — this term had to be added after the fact). Undo: `SetChainEffect`, `SetChainEffectParameter`, `SetChainEffectBypass` | Project document | The migration **is** the rejoin. A return bus is one concept stored in two file sections, and V2 must give the bus a single owner carrying identity, fader and chain together, rather than reproducing the split that made this chain invisible to the `graph` counter | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0011 | `global.master_effects[]` | `Vec<ModuleState>`, chain order = array order | Engine master bus | Reconstructed from engine at save | Dirty: `global` fingerprint — adding a master effect is the documented case that reported clean before this term existed. Undo: same three chain actions | Project document | Array position expresses **processing order**, not identity, and `IDN-0021` records the open question these chains actually carry: they live in `global`, outside the patch that owns every other module, so their module ids are allocated in a different namespace whose overlap with a patch's is unchecked. The per-patch chain expresses the same order differently, as `IDN-0020` and STATE-0033 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### Project document — per instrument

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0012 | `instruments[].id` | `InstrumentId` | Engine | Engine snapshot | Dirty: `graph`. Undo: N/A — identity, not a value | Project document | This identity is `IDN-0001`, and its generation and encoding is [ADR-0014](../decisions/ADR-0014-persistent-id-generation-and-encoding.md): a bare integer becomes an project namespace plus a never-reused local ordinal. `IDN-0029`'s audible-renumbering edge belongs to the **module** id, not this one — `script_seed_base` folds the voice index and the module type and instance, and no instrument id | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0013 | `instruments[].name`, `.description`, `.color` | `String`, `String`, `Option<String>` | Engine/GUI | Engine snapshot | Dirty: `ui` (instrument properties). Undo: **none** | Project document | `color` is an `Option<String>` hex string while a track, return bus or graph uses `TrackColor { r, g, b }` and a section uses `SectionColor { red, green, blue }` — **three encodings of one concept** in one document. V2 needs one, and converting the other two is the migration | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0014 | `instruments[].category` | integer-encoded enum | GUI / MCP `set_instrument_category` | Engine snapshot | Dirty: `ui`. Undo: **none** | Project document | See `IDN-0014` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0015 | `instruments[].channel` | MIDI channel selection | Engine | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | The persisted form is an integer where **`0` means OMNI** (`project_flow.rs:704`), a sentinel inside the value range. `MidiChannelSelection` already exists as the domain type; V2 should persist that rather than the sentinel | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0016 | `instruments[].key_range` | array | Engine | Engine snapshot; also settable by MIDI learn (`EngineEvent::KeyRangeLearned`) | Dirty: `ui`. Undo: `SetInstrumentSettings`. Whether the MIDI-learn path pushes an undo entry is **not** established | Project document | A positional two-element array. V2 should carry a named low/high range so the pair cannot be read in the wrong order. Whether the MIDI-learn path (`EngineEvent::KeyRangeLearned`) pushes an undo entry is still **not established** | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0017 | `instruments[].max_voices`, `.allocation_mode`, `.stealing_strategy` | voice-allocator config | Engine `AllocatorConfig` | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | Interacts with the V2 admission model; `max_voices` is silently clamped (`LIMIT-0056`) | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0018 | `instruments[].oversampling` | integer factor | Engine | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | Per-instrument render quality that changes the produced audio (2x/4x with half-band FIR downsamplers), so it is part of the instrument's sound rather than a host performance knob. Interacts with the V2 admission model | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0019 | `instruments[].muted` | `bool` | Engine mixer | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | `solo` was split out to STATE-0061 on 2026-08-29 because the two fields no longer share an owner. Mute is authored mix state | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0061 | `instruments[].solo` | `bool` (`SoloState`) | Engine mixer | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Runtime session | Decided on 2026-08-29 (see [Contested-case decisions](#contested-case-decisions)): solo is transient monitoring and leaves the project document, while mute stays authored. This **breaks delivered behavior** — V1 saves and restores solo. Split from STATE-0019 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0020 | `instruments[].volume`, `.pan` | `NormalizedValue`, `BipolarValue` | Engine mixer | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | Instrument volume and pan are one of **two gain stages** for the same audio — the track carries its own (STATE-0039). Accepted ADR-0034 retains both: TrackPerformanceMix owns track controls and the instance ChannelStrip owns instrument controls; distinct automation targets remain distinct | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0021 | `instruments[].transpose`, `.unison_detune`, `.unison_spread` | `Semitones`, numbers | Engine | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | A third, instrument-level unison concept distinct from `LIMIT-0028`'s two | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0022 | `instruments[].velocity_amp_sensitivity`, `.velocity_filter_sensitivity` | numbers | Engine | Engine snapshot | Dirty: `ui`. Undo: `SetInstrumentSettings` | Project document | `N/A` — two scalar sensitivities with no identity, no mirror and no shape question. They move as authored instrument data | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0023 | `instruments[].sidechain_source_id` | `Option<integer>` | Engine | Engine snapshot | Dirty: `ui`. Undo: **none** | Project document | See `IDN-0013` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### Project document — patch

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0024 | `patch.name`, `.version`, `.description`, `.notes`, `.tags`, `.color`, `.author` | patch metadata | `Patch` | GUI patch editor; also written standalone to `.json` patch files | Dirty: `ui`. Undo: **none** | Project document | Instance-owned patch metadata follows accepted ADR-0034/STATE-INV-004; standalone/template envelopes use the same graph schema under 10D | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0025 | `patch.modules[]` | `Vec<ModuleState>` (75-variant enum) | Engine graph, mirrored in `shared_graph` | Engine reconstruction; `shared_graph` mirrors commands **by id**, so it is not a valid oracle for engine state | Dirty: `graph`. Undo: `SetRackModules` | Project document | The 75-variant `ModuleState` enum is what Phase 5's declarative node API replaces, together with `SOUND-INV-012`'s uncovered second sentence. Its `shared_graph` mirror is **not** a valid oracle for engine state, so a V2 reconstruction must not be written against it | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0026 | `ModuleState.parameters` (patch/master/return locations) | open map, keys are `ParamId` strings | Engine modules; dedicated EngineState master/return effect snapshots | Engine/control snapshots | Dirty: instrument parameters use `graph`; master/return parameters use the `global` fingerprint. GUI undo: instrument `SetModuleParameter`; master/return `SetChainEffectParameter` addressed by EffectChain and ModuleId. Both merge within 600 ms (`LIMIT-0065`) | Project document | Key set and unknown-key policy are ADR-0016 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0027 | `module.position` | `Position { x, y }` | **GUI `PatchEditor` only** | Present in the project **only** via the GUI overlay. `build_project_from_engine` writes `Position::default()`. | Dirty: `layout` fingerprint — derived from the data precisely because the canvas has ~30 mutation points and none reported themselves. Undo: **none for a drag**; a position only rides along inside a `SetRackModules` snapshot | Project document (`EditorMetadata`) | Reachable **only** through the GUI overlay: `build_project_from_engine` writes `Position::default()`, so the MCP timeout fallback silently saves a project with every module at the origin. V2 must give `EditorMetadata` one writer instead of an overlay that a timeout can skip | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0028 | `module.description` | `String` | GUI / MCP `set_module_description` | Engine snapshot | Dirty: `graph`, established 2026-08-29. Neither the GUI nor MCP calls `SharedGraph::set_module_description` directly, but `CommandSender::send` calls `control_snapshot::publish` before enqueueing (`synth_engine.rs:204`), and its `SetModuleDescription` arm calls it (`control_snapshot.rs:75`), bumping the version the `graph` counter reads. That command names an instrument, so it is the **instrument-module** description this establishes; a master or return-chain description does not travel it. Undo: **none** | Project document | This entry spans three places a module can sit — a patch, the master chain and a return chain — and only the patch case is traced. An instrument-module description is carried by the same control-snapshot publication that makes it dirty, so V2 must keep the two together: a metadata field routed around `control_snapshot::publish` would be both unobserved and unsaved. The master and return chains take a different path and are **not** established here, nor is whether any of the three survives an actual save and reload — the existing round-trip test exercises set, read and clear through the bridge, not a project write. Both are owed to P00B-T005 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0029 | `module.scripts` | YAMS sources per module | Engine / script host | Engine snapshot | Dirty: `graph`. Undo: **none** — editing a YAMS script is not an undoable action | Project document | Script state identity is ADR-0008; `IDN-0029` makes the script's PRNG stream depend on the module's instance number | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0030 | `patch.connections[]` | `Vec<ConnectionState>` | Engine graph | Engine reconstruction | Dirty: `graph`. Undo: `AddConnection`, `RemoveConnection`, plus the `severed` list inside `SetRackModules` | Project document | See `IDN-0019` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0031 | `patch.groups[]` | `Vec<ModuleGroupState>` — name, color, position, collapsed, members, exposed ports | **GUI `PatchEditor` only** | GUI overlay only; lost on the engine fallback path | Dirty: `layout` fingerprint. Undo: **none** | Project document (`EditorMetadata`) | Same overlay-loss path as STATE-0027, and worse: groups exist **only** in the GUI copy, so the engine fallback writes none at all. See also STATE-0055, where a user's saved templates carry the same shapes outside the project | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0032 | `patch.settings.canvas_size` | `Option<CanvasSize>` | **GUI `PatchEditor` only** | GUI overlay only | Dirty: `layout` fingerprint. Undo: **none** | Removed | Approved removal under 0B-19/ADR-0018: report the saved minimum-size hint disposition; GUI follow-up N16 finds no Scene-rendering reader. Preserve positions and separately authored viewport intent | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0033 | `patch.settings.effect_chain_order` | ordered module-id strings | Engine effect chain | Engine reconstruction (`project_apply.rs:760`) | Dirty: `effect_order` fingerprint — its own term, added after the fact for the same reason as `layout`. Undo: `SetEffectChainOrder` | Project document | See `IDN-0020` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0034 | `patch.settings.bpm` | `Option<Bpm>` | Patch | **Written as a constant on the project save path.** `build_project_from_engine` starts each patch from `PatchSettings::default()` and fills only `effect_chain_order`, so every instrument in a saved `.ptz` carries `bpm: 120.0` whatever the song's tempo is. | Dirty: no term watches it, correctly — nothing in a project can change it. Undo: N/A | Removed | Dead weight inside a project: written as a constant on the project save path. The concept stays alive only in standalone `.json` patch files, whose envelope/schema alignment is Phase 10D's subject, not a retained project setting | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0035 | `patch.settings.master_volume`, `.glide_time` | duplicates of STATE-0007 and STATE-0009 | Patch | Constants (`0.8`, `0`) on the project save path: `build_project_from_engine` starts each patch from `PatchSettings::default()` and fills only `effect_chain_order` | Dirty: no term watches them; nothing in a project can change them. Undo: N/A | Removed | Dead weight inside a project, like STATE-0034. `octave_offset` was split out to STATE-0062 on 2026-08-29: it is **not** a duplicate of STATE-0008 and the earlier reading was wrong | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0062 | `patch.settings.octave_offset` | `i32` | GUI `PianoKeyboard` on the standalone-patch path; `EngineState.octave_offsets`, keyed by `InstrumentId`, on the preview path | **Not a duplicate of STATE-0008, and a bidirectional GUI mirror.** Save Patch writes this field *from* the keyboard (`gui/patch_bridge.rs:588`) and `load_patch` writes the keyboard back *from* it (`:242`); a **project** load reaches neither, because it populates instruments through `populate_editor_from_patch` (`project_flow.rs:713`) and sets the keyboard from `global.octave_offset` instead (`:770`). Separately, `session.rs:1372` fills the per-instrument engine map that `audio/preview.rs:183` reads. The keyboard is **one** global widget value while this field is per patch, so loading a second instrument's patch overwrites what the first one set | Dirty: no term watches it; nothing in a project can change it. Undo: **none** | Project document | The concept is authored per-instrument data and survives, but as one instrument field rather than a patch-settings constant the project save path overwrites. Split from STATE-0035, whose "duplicates of STATE-0007..0009" reading was wrong for this field | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### Project document — song

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0036 | `song.name`, `.author`, `.description` | `String` | `SharedSong` | MCP `set_song_*`, GUI | Dirty: `song`. Undo: **none** | Project document | `song.author` is a bare `String` while `ProjectFile.author` is an `Author` struct — two author fields of different shape in one file, on top of the three holders in STATE-0003 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0037 | `song.default_tempo`, `.default_time_signature`, `.row_resolution` | `Bpm`, `TimeSignature`, `RowResolution` | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: `SetTempo`, `SetTimeSignature`; `row_resolution` has **none** | Project document | Two unrelated questions share this row. The tempo and time-signature defaults are the **timeline segment before the first applicable change** in STATE-0038's lists, so they are complementary to the maps and may legitimately differ from every entry in them; V2 must keep that baseline explicit rather than deriving it. `row_resolution` is not part of either map — it is the piano-roll grid division — and it has no undo action, so an edit to it cannot be undone even though it changes how a pattern is read | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0038 | `song.tempo_changes[]`, `.time_signature_changes[]` | tempo map | `SharedSong` | GUI, MCP `set_tempo_at` | Dirty: `song`. Undo: `SetTempo`, `MoveTempo`, `SetTimeSignature` | Project document | A tempo change carries a `ramp` flag, and the law that flag selects is [ADR-0049](../ADR.md), registered for Phase 3/4 and not yet decided. The map must migrate under whichever law is accepted, not before | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0039 | `song.tracks[]` | `Vec<SequencerTrack>` — id, name, description, color, instrument, mode, volume, pan, mute, sends | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: `AddTrack`, `DeleteTrack`, `RenameTrack`, `SetTrackMixer`, `SetTrackSend`; `description`, `color`, `mode` have **none** | Project document | Accepted ADR-0034 retains track controls and typed TrackSendBinding separately from instance ChannelStrip controls; shared unsupported execution shapes remain diagnosed. `solo` was split out to STATE-0063 on 2026-08-29 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0063 | `song.tracks[].solo` | `bool` | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: `SetTrackMixer` | Runtime session | Decided on 2026-08-29 (see [Contested-case decisions](#contested-case-decisions)): solo is transient monitoring and leaves the project document, while mute stays authored. This **breaks delivered behavior** — V1 saves and restores solo. Split from STATE-0039 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0040 | `song.patterns[]` | `Vec<Pattern>` — notes, automation, processors, note graph. Its `next_note_id` cursor is **not** here: an allocator cursor is STATE-0046, so it appears exactly once | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: the largest group — 17 note actions, 6 automation actions, `AddPattern`, `DeletePattern`, `RenamePattern`, `SwapPattern`, `SetPatternLength`, `FreezePattern`, `RestorePattern`, `SetPatternNoteGraph`. **`IDN-0027`: undoing a note deletion allocates a new `NoteId`** | Project document | The largest structure here, and the one ADR-0014 changes most: note identity becomes document-scoped, so `IDN-0004`'s "a `NoteId` must always be paired with a `PatternId`" goes away. `next_note_id` is **not** part of this entry — see STATE-0046 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0041 | `song.arrangement[]` | `Vec<PatternPlacement>` | `SharedSong` | GUI, MCP `place_pattern` | Dirty: `song`. Undo: `InsertPlacement`, `RemovePlacement`, `MovePlacement`, `SetPlacementLength`, `SetPlacementLoopMode` | Project document | Every placement is a **cross-boundary reference**, to a pattern and a track it does not own. ADR-0014's never-reused ordinal is what keeps a placement from silently addressing whatever later occupies a freed id | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0042 | `song.sections[]` | `Vec<ArrangementSection>` — id, name, kind, color, start, length | `SharedSong` | GUI | Dirty: `song`. Undo: `SetArrangementSections` (whole-list snapshot) | Project document | Sections use a third color encoding, `SectionColor { red, green, blue }` — see STATE-0013. Their `start` and `length` are positions in the same arrangement space as STATE-0041, but a section holds no reference to the placements it spans — `Song` keeps the list sorted by `start` and nothing else — so moving a placement neither moves nor invalidates the section around it | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0043 | `song.return_busses[]` | `Vec<ReturnBus>` — id, name, description, color, volume, pan, mute, sends | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: `SetReturnBus`, `SetReturnBusMixer`, `SetReturnSend` | Project document | Effect chain lives in `global.return_bus_effects` — see STATE-0010. `solo` was split out to STATE-0064 on 2026-08-29 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0064 | `song.return_busses[].solo` | `bool` | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: `SetReturnBusMixer` | Runtime session | Decided on 2026-08-29 (see [Contested-case decisions](#contested-case-decisions)): solo is transient monitoring and leaves the project document, while mute stays authored. This **breaks delivered behavior** — V1 saves and restores solo. Split from STATE-0043 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0044 | `song.mod_graphs[]`, `.note_graphs[]`, including hosted `ModuleNode.params` | graph pools with node configurations, positions and descriptions | `SharedSong` | GUI, MCP | Dirty: `song`. Undo: `SetModGraph`, `SetNoteGraph` (whole-graph snapshots, so node positions *are* undoable here — unlike patch module positions) | Project document | Node positions here **are** persisted, unlike patch module positions (STATE-0027) | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0045 | `song.transport_loop` | `Option<LoopRegion>` | `SharedSong` | GUI, MCP `set_transport_loop` | Dirty: `global` fingerprint (not `song`, despite living in the `Song`). Undo: **none** | Project document | Decided on 2026-08-29 (see [Contested-case decisions](#contested-case-decisions)): the loop region is authored arrangement intent and is restored on open, as today. Its dirty term is the `global` fingerprint despite the field living in `Song` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0046 | `song.next_*_id` (6 counters) + `pattern.next_note_id` | integers | `SharedSong` | Song mutation | Dirty: `song`, incidentally — the counters move whenever the collections do. Undo: **none**, and they never decrease, so an undo/redo cycle leaves them permanently advanced | Project document | **Not `Removed`.** The [accepted identity contract](../specs/spec-project-stable-identity.md#invariants) replaces per-kind cursors with one project namespace and a retained document-wide high-water mark. Allocation state stays in the document through deletion, undo and reload; deriving it from survivors would lose retired identities. This is accepted ownership/allocation policy, not an implemented format. See `IDN-0024`, `IDN-0025` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### State outside the project document

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0047 | Sample library | `SharedSampleLibrary` | Session | Persisted **only** in a `.ptz.zip` bundle; a plain `.ptz` saves no samples although modules reference `sample_id` | Dirty: `samples`. Undo: `SetSample`, `SetSampleMeta`, `SetSampleData`, bounded by a 256 MiB retained-audio budget (`LIMIT-0064`) | Project document | The sample set is project content — modules reference `sample_id`, and a plain `.ptz` dropping it is the omission the bundle exists to cover. Whether audio data is embedded or referenced is ADR-0017, not this cell. See `IDN-0010`, `IDN-0030` | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0048 | `AppSettings.theme`, `.font` | `ThemePreset`, `Option<String>` | `settings.json` (platform config dir) | GUI | Dirty: never — not project state. Undo: N/A | User settings | GUI-feature-gated fields | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0049 | `AppSettings.author` | `Author` | `settings.json` | **Seed only.** Cloned into `current_project_author` at startup (`egui_backend.rs:608`) and used as the fallback when a loaded project carries no author. It is *not* the source of `ProjectFile.author` at save — see STATE-0003, which the first two passes both got wrong. | Dirty: never — editing it does not change the open project | User settings | Its **seed-only** role must survive the collapse STATE-0003 and STATE-0060 require. Folding all three author holders into one owner must not fold this one in: it is a user preference for new projects, not a copy of the open project's author | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0050 | `AppSettings.directories` | 5 optional paths (patches, projects, last open/save/project dir) | `settings.json` | GUI file dialogs | Dirty: never. Undo: N/A | User settings | 0B-16 removes only patches_dir/projects_dir with versioned settings or clear old-input refusal; keep last_open_dir/last_save_dir/last_project_dir. All remain outside project ownership | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0051 | `AppSettings.window` | width, height, x, y | `settings.json` | GUI | Dirty: never. Undo: N/A | User settings | `N/A` — window geometry, per user and per machine. It has no project meaning and no V2 question beyond staying out of the document | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0052 | `AppSettings.recent_projects` | `Vec<PathBuf>`, max 10 (`LIMIT-0054`) | `settings.json` | GUI | Dirty: never. Undo: N/A | User settings | `N/A` as data, but note the shape: a bare `Vec<PathBuf>` capped at 10 (`LIMIT-0054`), so a moved or deleted project leaves a stale entry with nothing to relink against. That is a UI concern, not a document one | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0053 | `AppSettings.load_warning` | `Option<String>`, `#[serde(skip)]` | In-memory only | Set when settings fail to load | Dirty: never. Undo: N/A | Frontend-local transient | `N/A` — `#[serde(skip)]`, set only when settings fail to load and never written anywhere | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0054 | Recovery snapshots | `RecoveryMeta { project_path, project_name, saved_at_unix }` + a full `ProjectFile`, max 20 entries (`LIMIT-0053`) | `RecoveryStore` | Autosave; `supersedes_manual_save` compares against the manual file's mtime | Dirty: **consumes** it — autosave compares the whole `ProjectRevision` and skips an unchanged snapshot. Undo: N/A | Runtime session | Recovery contract is Phase 10C | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0055 | User group templates | `GroupTemplate` JSON files | `GroupTemplateManager` | Read from disk alongside 12 built-ins | Dirty: never — not project state. Undo: N/A | User settings | A user's templates embed `Vec<ModuleState>`, `Vec<ConnectionState>` and `Vec<ExposedPortState>` — the **same shapes as STATE-0025, STATE-0030 and STATE-0031**. They therefore pin the project's module and group format from outside the project, and no project-format migration reaches them: changing those shapes silently breaks every template a user has saved | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0056 | Bundle metadata | `BundleMetadata`, `BundleSampleEntry`, `BundleLoopRegion`, `BundleCropRegion` | `.ptz.zip` | Bundle save | Dirty: via `samples`. Undo: N/A — regenerated from the library at save | Project document | The bundle root has one property, `samples`; each entry carries id, name, channels, frame_count, sample_rate, root_note, crop, loop_region | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0060 | MCP project-author slot | `Arc<Mutex<Option<Author>>>` | `McpSharedState.author` (`mcp_shared.rs:115`) | A second live copy of STATE-0003, mirrored from the project on load and read by the MCP save path's own `ProjectBuildOptions` (`mcp_bridge.rs:1131-1145`) | Dirty: not observed by any term | Runtime session | Must collapse into one owner together with STATE-0003 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### Session state discovered by the workflow trace

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0057 | Autosave scheduling state | `AutosaveState` — store handle, last attempt, last snapshotted `ProjectRevision`, `snapshotted_path`, failure-reported flag, in-flight write | GUI app shell | Not persisted | Is itself part of the dirty mechanism | Runtime session | `snapshotted_path` exists because Save As and the `.ptz`→`.ptzb` normalization move the current path out from under a snapshot keyed by the old one | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0058 | Saved-state baseline | `saved_revision: ProjectRevision`, `saved_undo_position`, `untracked_mutation_since_save` | GUI app shell | Not persisted | This *is* the dirty baseline | Runtime session | `untracked_mutation_since_save` latches for the rest of the session once set | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |
| STATE-0059 | Undo/redo stacks | `Vec<UndoAction>` — 60 variants, depth 100 (`LIMIT-0063`) | `UndoManager` | Not persisted; discarded on load | Undo history does not survive save/load, so "clean" after reopening a project is decided by the counters alone | Runtime session | History representation is ADR-0015 | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) | Classified |

### Framework-managed frontend persistence

| ID | Field/state | Domain type | Current owner | Mirrors/save sources | Dirty/undo behavior | Intended V2 owner | Migration | Evidence | Status |
|----|-------------|-------------|---------------|----------------------|---------------------|-------------------|-----------|----------|--------|
| STATE-0065 | eframe native window/egui memory in `app.ron` | Framework RON key/value store; native window settings and serializable egui Memory | eframe 0.35.0 native integration under app ID `pertylizer` | Framework `create_storage` / `EpiIntegration::save`; App default `persist_egui_memory` is true; SynthApp does not override App::save | No project dirty/history effect is declared; separate from explicit AppSettings window fields | User settings (framework-local frontend preferences) | Keep outside canonical project content. Any later removal/replacement of this preference store needs an explicit policy; do not assume settings.json is the only GUI persistence path | [Framework source trace](../reviews/phase-00b-source-audit.md#framework-managed-preferences); pinned eframe source and repository startup configuration | Classified |

### Schema coverage map

The ledger claims every persisted field appears exactly once. This map is what makes that claim falsifiable, and
`scripts/check_state_ownership_coverage.py` enforces it: it walks explicitly declared leaf/key paths in
`schemas/project.schema.json` and requires each to be claimed by exactly one entry, the longest matching prefix
winning so a field-level entry beats the container it sits in. A rule matching nothing fails just as loudly as an
unclaimed field, so a renamed or deleted schema field cannot leave a stale ledger row behind.

The current traversal uses `[]` for homogeneous elements, `[index]` for tuple
positions, `{}` for map values and `{key}` for persisted map keys. It descends
through both patternProperties and explicitly declared additionalProperties;
implicit unconstrained extras are not invented as fields. Union alternatives
merge equal paths; scalar alternatives retain their parent path even beside
container alternatives. Recursive definitions stop at the re-entry path. This is
an ownership census of declarations, not an instance validator or complete
conversion map. Dynamic Script descriptor names absent from the generated schema
remain outside its proof.

The repaired census reports 1451 paths under 83 rules and 65 entries
(17 outside project JSON). It removes 12 opaque paths, adds 90 expanded map/tuple
paths and retains 14 scalar-alternative paths beside container alternatives.
The expanded paths include graph map contents/keys, module script slots, key-range
ends and patch connection endpoint components. The earlier 1359 count measured
the old walker, which omitted map/tuple children and scalar alternatives; historical EVD-0018 figures remain
historical measurements. Parent ownership of graph containers still does not
supply type-qualified V2 field destinations or conversion laws.

Two readings are deliberate and are what the longest-prefix rule encodes. A **ModuleState record's four sub-concepts** —
parameters, position, description and scripts — carry their own migration question in patch, master and return-effect ModuleState locations, so
they claim their paths inside the master and return chains too, and the chain entry keeps the rest. A **container**
entry claims nothing directly; it is covered when its fields are, which is why STATE-0005 and STATE-0006 appear in
the second table rather than this one.

Hosted Mod Grid ModuleNode.params keys and values remain STATE-0044 song data,
not STATE-0026 Engine ModuleState parameters. Their current owner is SharedSong,
tracked by the song revision and whole-graph SetModGraph undo. The GUI writes
these descriptor-keyed values via GraphEdit::SetNode and finalizes a graph
snapshot. ModuleState locations instead use instrument/module-addressed
SetModuleParameter or master/return SetChainEffectParameter; their dirty terms
are graph and global respectively. This is checked in
[dirty.rs](../../../crates/pertylizer/src/dirty.rs) and
[control_snapshot.rs](../../../crates/synth_engine/src/control_snapshot.rs). See
[mod_grid_view.rs](../../../crates/pertylizer/src/gui/mod_grid_view.rs),
[shared_song.rs](../../../crates/synth_sequencer/src/shared_song.rs) and
[undo.rs](../../../crates/pertylizer/src/undo.rs). This is an explicit exception to
ModuleState-specific sub-concept routing, not a second owner of the same value.
The 75-kind static ModuleState parameter map does not cover this hosted source
surface or qualify its descriptor-to-definition conversion. Per-node position
and description maps in NoteGraph/ModGraph mix Module and non-module nodes; they
also stay STATE-0044. Their graph/editor destination split needs field-level proof.

| Schema path prefix | Entry |
|---|---|
| `.file_type` | STATE-0001 |
| `.version` | STATE-0002 |
| `.author` | STATE-0003 |
| `.active_instrument_id` | STATE-0004 |
| `.global.master_volume` | STATE-0007 |
| `.global.octave_offset` | STATE-0008 |
| `.global.glide_time` | STATE-0009 |
| `.global.return_bus_effects` | STATE-0010 |
| `.global.master_effects` | STATE-0011 |
| `.instruments[].id` | STATE-0012 |
| `.instruments[].name` | STATE-0013 |
| `.instruments[].description` | STATE-0013 |
| `.instruments[].color` | STATE-0013 |
| `.instruments[].category` | STATE-0014 |
| `.instruments[].channel` | STATE-0015 |
| `.instruments[].key_range` | STATE-0016 |
| `.instruments[].max_voices` | STATE-0017 |
| `.instruments[].allocation_mode` | STATE-0017 |
| `.instruments[].stealing_strategy` | STATE-0017 |
| `.instruments[].oversampling` | STATE-0018 |
| `.instruments[].muted` | STATE-0019 |
| `.instruments[].solo` | STATE-0061 |
| `.instruments[].volume` | STATE-0020 |
| `.instruments[].pan` | STATE-0020 |
| `.instruments[].transpose` | STATE-0021 |
| `.instruments[].unison_detune` | STATE-0021 |
| `.instruments[].unison_spread` | STATE-0021 |
| `.instruments[].velocity_amp_sensitivity` | STATE-0022 |
| `.instruments[].velocity_filter_sensitivity` | STATE-0022 |
| `.instruments[].sidechain_source_id` | STATE-0023 |
| `.instruments[].patch.name` | STATE-0024 |
| `.instruments[].patch.version` | STATE-0024 |
| `.instruments[].patch.description` | STATE-0024 |
| `.instruments[].patch.notes` | STATE-0024 |
| `.instruments[].patch.tags` | STATE-0024 |
| `.instruments[].patch.color` | STATE-0024 |
| `.instruments[].patch.author` | STATE-0024 |
| `.instruments[].patch.modules` | STATE-0025 |
| `.instruments[].patch.modules[].parameters` | STATE-0026 |
| `.instruments[].patch.modules[].position` | STATE-0027 |
| `.instruments[].patch.modules[].description` | STATE-0028 |
| `.instruments[].patch.modules[].scripts` | STATE-0029 |
| `.global.master_effects[].parameters` | STATE-0026 |
| `.global.master_effects[].position` | STATE-0027 |
| `.global.master_effects[].description` | STATE-0028 |
| `.global.master_effects[].scripts` | STATE-0029 |
| `.global.return_bus_effects[].effects[].parameters` | STATE-0026 |
| `.global.return_bus_effects[].effects[].position` | STATE-0027 |
| `.global.return_bus_effects[].effects[].description` | STATE-0028 |
| `.global.return_bus_effects[].effects[].scripts` | STATE-0029 |
| `.instruments[].patch.connections` | STATE-0030 |
| `.instruments[].patch.groups` | STATE-0031 |
| `.instruments[].patch.settings.canvas_size` | STATE-0032 |
| `.instruments[].patch.settings.effect_chain_order` | STATE-0033 |
| `.instruments[].patch.settings.bpm` | STATE-0034 |
| `.instruments[].patch.settings.master_volume` | STATE-0035 |
| `.instruments[].patch.settings.glide_time` | STATE-0035 |
| `.instruments[].patch.settings.octave_offset` | STATE-0062 |
| `.song.name` | STATE-0036 |
| `.song.author` | STATE-0036 |
| `.song.description` | STATE-0036 |
| `.song.default_tempo` | STATE-0037 |
| `.song.default_time_signature` | STATE-0037 |
| `.song.row_resolution` | STATE-0037 |
| `.song.tempo_changes` | STATE-0038 |
| `.song.time_signature_changes` | STATE-0038 |
| `.song.tracks` | STATE-0039 |
| `.song.tracks[].solo` | STATE-0063 |
| `.song.patterns` | STATE-0040 |
| `.song.patterns[].next_note_id` | STATE-0046 |
| `.song.arrangement` | STATE-0041 |
| `.song.sections` | STATE-0042 |
| `.song.return_busses` | STATE-0043 |
| `.song.return_busses[].solo` | STATE-0064 |
| `.song.mod_graphs` | STATE-0044 |
| `.song.note_graphs` | STATE-0044 |
| `.song.transport_loop` | STATE-0045 |
| `.song.next_mod_graph_id` | STATE-0046 |
| `.song.next_note_graph_id` | STATE-0046 |
| `.song.next_pattern_id` | STATE-0046 |
| `.song.next_return_bus_id` | STATE-0046 |
| `.song.next_section_id` | STATE-0046 |
| `.song.next_track_id` | STATE-0046 |

### Entries outside the project schema

These entries are real persisted or session state that the project JSON does not contain. They are declared here so
that the coverage check can tell "not in the schema" from "forgotten".

| Entry | Why it is not in the project schema |
|---|---|
| STATE-0005 | A container: `instruments[]` is covered by the per-instrument entries below it |
| STATE-0006 | A container: `song` is covered by the per-song entries below it |
| STATE-0047 | Sample audio lives in the `.ptz.zip` bundle, not in the project JSON |
| STATE-0048 | `settings.json`, outside the project |
| STATE-0049 | `settings.json`, outside the project |
| STATE-0050 | `settings.json`, outside the project |
| STATE-0051 | `settings.json`, outside the project |
| STATE-0052 | `settings.json`, outside the project |
| STATE-0053 | In-memory only (`#[serde(skip)]`) |
| STATE-0054 | The recovery store; its payload is a whole `ProjectFile` already covered above |
| STATE-0055 | User group-template files on disk |
| STATE-0056 | The bundle envelope, a separate format from the project JSON |
| STATE-0057 | Session state, never persisted |
| STATE-0058 | Session state, never persisted |
| STATE-0059 | Session state, never persisted |
| STATE-0060 | A live MCP-side copy of STATE-0003, never persisted on its own |
| STATE-0065 | eframe-managed app.ron preferences outside project JSON; framework storage may be unavailable |

## Required workflow coverage

Audit GUI save, MCP save, autosave, recovery, rollback, patch/preset save, bundle save, import/export, and offline
render reconstruction. A field is not complete until every current mirror and save source is understood.

### Save-path map

All project save paths converge on one builder with one command-drain barrier:

- `build_project_from_engine` (`crates/pertylizer/src/project_apply.rs:583`) reconstructs the project from engine +
  session + song state, after `session.wait_for_pending_commands(SNAPSHOT_SYNC_TIMEOUT_MS)`. It writes
  `Position::default()` for every module and no group/canvas metadata.
- The **GUI overlay** (`project_flow.rs:561`, `overlay_ui_metadata`) supplies module positions, groups, canvas size,
  and visualizer modules from `PatchEditor` state, and writes `active_instrument_id` from the GUI's own selection.
- **MCP save and rollback** (`build_project_for_persistence`, `crates/pertylizer/src/mcp_bridge.rs:948`) request the
  GUI's project first and fall back to the engine reconstruction when no GUI is attached *or* when the GUI does not
  answer within `GUI_PROJECT_SNAPSHOT_TIMEOUT_MS`. The timeout case logs a warning and silently loses the overlay.

The two paths do **not** share their `ProjectBuildOptions` sources: the GUI fills them from `SynthApp` state
(`project_flow.rs:568`) and MCP from `McpSharedState` (`mcp_bridge.rs:1131`). STATE-0003/STATE-0060 is the first
confirmed case where those two sources hold the same concept separately.

### Workflows traced

- **Autosave** (`gui/egui_backend/autosave_flow.rs`) — debounced at 30 s (`LIMIT-0066`), skipped when the
  `ProjectRevision` is unchanged since the last snapshot, and written on a worker thread because a sample-heavy project
  serializes to a ZIP with every sample embedded. It builds through `create_project_from_app()`, i.e. **the GUI path**,
  so a recovery snapshot carries the layout overlay. It never writes to the user's project file. At most one write is
  in flight.
- **Patch save** (`project_apply.rs:492`) — has its own two-part barrier rather than the shared one: a command drain
  *and* a bounded wait for the instrument to appear in the async mirror, so an instrument created in the same MCP
  batch is not saved stale or truncated.
- **Bundle save/load** (`bundle.rs`) — save writes the project JSON plus one WAV per sample, keyed by `SampleId`.
  **Load calls `library.clear()` first**, so opening a bundle discards whatever samples the session held; ids are
  restored verbatim with `add_with_id` and never remapped. There is no merge or import-into-session path.

### Historical workflow trace limits (2026-08-12)

The following list records the original source pass, not current missing work.
The [2026-10-21 source audit](../reviews/phase-00b-source-audit.md) now maps
rollback, imports/exports, offline reconstruction and the catalog sources.

- **Rollback** as a distinct path — it shares `build_project_for_persistence` with MCP save, but the restore side was
  not read.
- **Preset/example-patch save**, and the 68 programmatic built-in patches as a *write* source.
- **Import/export** — WAV export and sample import. Tracker-module import is on an unmerged branch and is not present
  at `dd69b657`.
- **Offline render reconstruction** as a *reader* of this state, including whether it sees the overlay fields at all
  (it does not: the render CLI has no GUI, so it takes the engine-reconstruction fallback by design).

## Audit passes

| Date | Source revision | Paths inspected | Coverage/result | Evidence |
|------|-----------------|-----------------|-----------------|----------|
| 2026-08-12 | `dd69b657` | `schemas/project.schema.json` walked programmatically (121 `$defs`, 276 declared properties); `crates/pertylizer/src/project.rs`, `io/settings.rs`, `recovery.rs`, `bundle.rs` read directly; save paths read in `project_apply.rs` and `mcp_bridge.rs`. | 56 entries at section granularity. Three duplicate-value conflicts recorded (later corrected), one split concept (STATE-0010/STATE-0043), one shape mismatch (STATE-0036), and the one documented GUI overlay. The `Dirty/undo behavior` column is entirely unpopulated. | Pending `EVD` record for P00B-T001 |
| 2026-08-12 | `dd69b657` | `crates/pertylizer/src/dirty.rs` (all seven revision terms), `undo.rs` (60 `UndoAction` variants enumerated by a brace-depth parser), `gui/egui_backend.rs:754-780`, `gui/egui_backend/undo_flow.rs`, `gui/egui_backend/autosave_flow.rs`, `project_apply.rs:492`, `bundle.rs:175-280`. | `Dirty/undo behavior` filled for all entries; 3 session entries added (STATE-0057..0059); three workflows traced. Findings: **`active_instrument_id` (STATE-0004) is observed by no dirty term** — the three instrument-switch sites set it without `mark_dirty()` while every save writes it, so changing the focused instrument changes the saved file with no `*`, no autosave snapshot and no close prompt. The four `PatchSettings` value fields turned out **not** to be live duplicates (STATE-0034/0035): the project save path writes them as constants, correcting pass 1's "persisted twice, precedence unknown" reading. 14 entries have no undo action. Method limit: undo coverage is read from the variant list and dispatch arms, not exercised. | Pending `EVD` record for P00B-T001 |
| 2026-08-12 | `dd69b657` | Review follow-up: `gui/egui_backend.rs:552,608,4367-4397`, `gui/egui_backend/project_flow.rs:560-573,758-760`, `mcp_shared.rs:115`, `mcp_bridge.rs:1131-1145`. | Corrected STATE-0003 and STATE-0049, added STATE-0060. Both earlier passes recorded `ProjectFile.author` as coming from `AppSettings.author`; it does not — the save path reads a separate per-project field, the settings value is only a seed for a new project, and MCP holds a third copy. **The error came from reading the declaration (`ProjectBuildOptions.author`) rather than following who fills it** — precisely the mistake this ledger exists to catch, so every remaining `Mirrors/save sources` cell derived the same way should be treated as unconfirmed until a caller has been traced. All `Classified` statuses were also downgraded: the register vocabulary requires supporting evidence and the `Evidence` column is empty throughout. | Pending `EVD` record for P00B-T001 |
| 2026-08-29 | `177acc23` | `project_apply.rs:158`, `synth_engine/src/voice.rs:833`, `synth_engine/src/synth_engine.rs:2588,4372-4389`, `synth_engine/src/state.rs:582-714`, `pertylizer/src/audio/preview.rs:180-321`, `gui/keyboard.rs:189`, `gui/patch_bridge.rs:242`, `session.rs:1372`, `synth_engine/src/instrument.rs:995-1004`. | All eleven blank `Intended V2 owner` cells filled; 60 entries became 64 as `solo` and `patch.settings.octave_offset` were split to their own entries so that every persisted field still appears exactly once under one owner. Four owners are maintainer product choices; the other seven were settled by tracing the consumer. Two earlier claims were **refuted**: `global.glide_time` reaches every sequenced note rather than only preview, and `patch.settings.octave_offset` is a per-instrument preview transposition rather than a duplicate of the keyboard octave. An independent review then found four defects, all repaired: the standalone-patch path mirrors the octave field through the GUI keyboard in **both** directions and this pass had recorded only one; `pattern.next_note_id` was enumerated under STATE-0040 *and* STATE-0046, so the exactly-once claim was false; `Removed` for STATE-0046 contradicted ADR-0014, which **replaces** the seven cursors with one validated `AllocationRecord` rather than deleting persisted allocation state; and the two delivered-behavior breaks were routed to both ADR-0013 and ADR-0018 when the master plan scopes them to ADR-0013 alone. Method limit: consumers were read, not executed, so no cell here is verified by a round-trip fixture — that is P00B-T005. | Pending `EVD` record for P00B-T001 |
| 2026-08-29 | `278c7c26` | `schemas/project.schema.json` walked mechanically; `synth_engine/src/shared_state.rs:579`, `pertylizer/src/session.rs:390-407`, `gui/egui_backend.rs:3204-3212`, `mcp_bridge/instruments.rs:715-729`, `crates/pertylizer/tests/mcp_project_load.rs:465`; `synth_sequencer/src/song.rs:506-556`; the schema's three colour definitions and `InstrumentState.key_range`. | The 27 blank `Migration` cells filled, so all 64 entries are now `Classified` under the row-level status rule the coverage check enforces. Four findings worth the phase's attention. **A patch module's description is `graph`-dirty after all** (STATE-0028), which this pass first recorded as observed by no term at all: the trace stopped at the two direct callers and missed `control_snapshot::publish`, which `EngineCommandSender::send` runs before enqueueing and whose `SetModuleDescription` arm bumps the version. An independent review caught it. Then: **one concept has three colour encodings** in one document (STATE-0013); **a user's group templates embed the project's own module, connection and exposed-port shapes** from outside the project, where no format migration reaches them (STATE-0055); and a section holds no reference to the placements it spans (STATE-0042). Method limit: every path here was traced by reading, not executed, and the module-description trace shows what that costs — a caller reached through a generic publication step is invisible to a search for direct callers. Whether the description survives an actual save and reload is left to P00B-T005. | [EVD-0018](../evidence/phase-00b/EVD-0018-state-ownership-coverage.md) |

## Source refresh — 2026-10-21

At `064cd8bc337589ffe49dd52f625448cac4a03759`, `dirty.rs::ProjectRevision`
and `SynthApp::current_revision` contain nine terms, including the added
instrument-snapshot and focus observations. STATE-0004 no longer has the old
unobserved-focus defect. The living summary/row above are corrected; the dated
seven-term audit and EVD-0018 remain historical observations, not current bug claims.
The maintainer's existing focus/octave/solo classifications are preserved.
The [Phase 0B source audit](../reviews/phase-00b-source-audit.md) maps current
save/reconstruction suppliers and the limits of their revision capture. This
refresh changes no schema ownership claims or their coverage map.

The refresh also discovers STATE-0065, the framework-managed window/egui-memory
store enabled by eframe persistence. It is outside the project schema and has a
proposed frontend-preference owner. The living register therefore has 65 entries;
the historical 64-entry closure remains the original schema audit, not a claim
that later GUI persistence could not be discovered.


## Complete source-root ingress qualification — 2026-10-25

The [actual ProjectFile input entry](../phase-10a-legacy-project-source.md#recorded-result)
qualifies closed full root/Song vocabulary for supported additive import, raw
routing, separate project credit/free author, explicit exact/V1-load focus
resolution and six historical cursor captures replaced by the actual selected
native authority. This supplements STATE-0001/0003/0004/0046 component addresses;
it is no native envelope or fresh-namespace full-open qualification and does
not close pending Mod/editor/automation domains or full value/identity coverage.
The generated-schema-only field registers retain their narrower proof scope.

## Fresh-namespace source opening — 2026-10-25

The [supported source-opening entry](../phase-10a-legacy-project-source.md#fresh-namespace-source-opening)
now qualifies the namespace/lifetime join beyond additive import. It uses a fresh
excluded namespace and native allocation authority; all six Song cursor captures
remain historical data, while the existing pattern-local cursor validation stays
in the timeline converter. A4=440 12-TET is authored native data for V1's absent
tuning, with explicit host seed choice. Source/default/reference/diagnostic data
survive without staging snapshots or preparation capabilities in callbacks or
returned receipts. Failed conversion or final admission leaves the caller's
registry unchanged. The complete gate and focused repair reread pass under the
branch-only review waiver. This does not close other retained-value conversion,
assigned S007/P07 lifecycle/fidelity or the ownership exit itself.

## Current request-value reconciliation — 2026-10-27

All nine component breaks are approved and integrated, as recorded in the
[final exit review](../reviews/phase-10a-exit-review.md). Actual saved-note value
controls cover all u8 octave requests and Chord counts through publication,
strict reload and independent copy. Approved MIDI and Note Delay version-2
components retain the full raw request domains. The Note/Mod field register has
90 addresses and 14 conversion gaps across 104 paths. Address evidence does not
itself prove conversion or runtime fidelity. Historical counts and pending-model
phrases below describe their dated baselines, not additional approval requests.

## Phase 10A canonical field routing — 2026-10-23

This source-checked routing table connects all 65 existing ledger entries to the
current authoring model or their already classified external/removal owner. Paths
start at ProjectCandidate unless a named type or outside owner is given. A located
field is not proof of conversion, runtime behavior or nested leaf coverage. This
is an implementation gap audit, not a new product decision, format approval or
Phase 10A exit. The original V1 schema coverage map above remains authoritative
for which source leaves each STATE entry claims.

The current model sources are [document.rs](../../../crates/synth_project_v2/src/document.rs),
[graph.rs](../../../crates/synth_project_v2/src/graph.rs),
[native.rs](../../../crates/synth_project_v2/src/native.rs),
[editor.rs](../../../crates/synth_project_v2/src/editor.rs),
[patterns.rs](../../../crates/synth_project_v2/src/patterns.rs),
[timeline.rs](../../../crates/synth_project_v2/src/timeline.rs),
[transport.rs](../../../crates/synth_project_v2/src/transport.rs),
[sampling.rs](../../../crates/synth_project_v2/src/sampling.rs),
[scripts.rs](../../../crates/synth_project_v2/src/scripts.rs) and
[mod_matrix.rs](../../../crates/synth_project_v2/src/mod_matrix.rs).
The field addresses below are reconciled with the current uncommitted model.
All nine component format scopes are approved and integrated. Later consumer
work remains separate from native storage; ADR-0102 assigns the product V1
converter to 10D without imposing general V1 execution compatibility on 10A.

| Entry | Existing canonical field or classified disposition | Remaining boundary |
|---|---|---|
| STATE-0001 | Format V2 envelope, outside ProjectCandidate | 10D envelope implementation; no file_type field is smuggled into authoring data. |
| STATE-0002 | Format V2 envelope version, outside ProjectCandidate | 10D versioned codec; V1 1.1 must not be decoded as native V2. |
| STATE-0003 | metadata.author: Option<Author> | [Captured song](../phase-10a-legacy-song-source.md#recorded-result) preserves absent/null/partial structured credit with actual member defaults, separately from free song author. All GUI/MCP/settings writers must still converge through the future Application owner. |
| STATE-0004 | editor.focused_instrument: Option<InstrumentId> | Identity conversion and all-writer preservation remain consumer checks. |
| STATE-0005 | instruments: Vec<InstrumentInstance> | Container; descendant mappings below are authoritative. |
| STATE-0006 | patterns, placements, tracks, returns, transport, note_graphs, mod_grids, metadata and editor | Container split; descendant fields and typed references have separate owners. |
| STATE-0007 | master.volume: LinearGain | [Captured mixer](../phase-10a-legacy-mixer-joins.md#recorded-result) reports actual installed V1 clamp0..2, retaining raw input. Full master-kernel qualification remains. |
| STATE-0008 | User settings; absent from ProjectCandidate | Accepted ADR-0013 drops V1 project keyboard octave; preserve per-patch preview intent separately under STATE-0062. |
| STATE-0009 | default_glide: GlideTime | [Captured mixer](../phase-10a-legacy-mixer-joins.md#recorded-result) reports installed V1 clamp0..5 from observed engine state; the legacy save builder needs an explicit glide option. Full glide execution remains unqualified. |
| STATE-0010 | returns[].effects: GraphDefinition; returns[].effect_order: Vec<NodeId> | [Captured mixer](../phase-10a-legacy-mixer-joins.md#recorded-result) joins reordered carriers by typed source bus ID in the same publication. Ambiguous legacy ID repair and full effect DSP remain unqualified. |
| STATE-0011 | master.effects: GraphDefinition; master.effect_order: Vec<NodeId> | Explicit order is separate from the unordered node pool. |
| STATE-0012 | instruments[].id: InstrumentId | Use a deliberate V1-to-V2 identity map, not a widened old number. |
| STATE-0013 | instruments[].name, .description, .color: Option<ProjectColor> | Color parsing and missing-color preservation require conversion checks. |
| STATE-0014 | instruments[].category: InstrumentCategory | V1 category meaning retained; protocol migration is separate. |
| STATE-0015 | instruments[].performance.midi_channel: MidiChannelSelection | Omni versus a specific channel remains explicit. |
| STATE-0016 | instruments[].performance.key_range: KeyRange | [Captured headers](../phase-10a-legacy-instrument-shells.md#recorded-result) report actual V1 MIDI-note saturation and endpoint ordering before native checked construction. Malformed/out-of-u8/nonfinite input refuses; native invalid endpoints are never silently clamped. |
| STATE-0017 | instruments[].performance.max_voices, .allocation_mode, .stealing_strategy | These are instance voice-allocation settings. V1 track mode is a separate constant-field disposition under STATE-0039. |
| STATE-0018 | instruments[].performance.oversampling: Oversampling | Authored selection is distinct from a supported render profile. |
| STATE-0019 | instruments[].channel.mix.mute | Keep track mute separate; execution law remains unqualified for complete owners. |
| STATE-0020 | instruments[].channel.mix.volume and .pan | Keep TrackPerformanceMix and instance/patch trims as distinct stages. |
| STATE-0021 | instruments[].performance.transpose, .unison_detune, .unison_spread | No prepared oscillator or voice cache is persisted. |
| STATE-0022 | instruments[].performance.velocity_amp_sensitivity and .velocity_filter_sensitivity | Target kernels must qualify both independent controls. |
| STATE-0023 | instruments[].performance.sidechain: Option<AudioTap> | Resolve the V1 source instrument to its stable ChannelId plus the declared tap position; no index-based source. |
| STATE-0024 | instruments[].patch.metadata: PatchMetadata | All seven metadata members have fields; standalone-patch conversion and root credit remain separate. |
| STATE-0025 | instruments[].patch.graph.nodes and .channel.inserts.nodes | Native definitions include the four authored observation replacements. Scope/connection execution is qualified only for each enabled consumer. |
| STATE-0026 | GraphNode.definition: NodeDefinition; graph.rs and native.rs | Twenty-five variants cover twenty-two retained musical kinds and four observation replacements; Control/Audio Script share one variant. The module register checks all 559 type-qualified source keys, including ten observation addresses. This is native schema evidence; product conversion follows ADR-0102 in 10D. |
| STATE-0027 | editor.layouts[].nodes[].position: CanvasPosition | NodeLayout.node is a stable reference. Cover patch, channel, master and return graphs. |
| STATE-0028 | GraphNode.description: String | Preserve authored instance text, not the kind descriptor description. |
| STATE-0029 | ScriptDefinition.source/parameter_state/bindings; ModMatrixDefinition.slots[].script.definition | Approved Script v2 retains source, local parameter history/values and typed bindings, including inactive values. Source-slot conversion is a 10D importer responsibility; normal native serialization requires no VM or V1 constructor. |
| STATE-0030 | GraphDefinition.edges[].from and .to: GraphEndpoint; edges[].id: EdgeId | Convert endpoint nodes through the identity map and preserve semantic port keys; actual interface admission remains required. |
| STATE-0031 | editor.layouts[].groups: Vec<ModuleGroup> | Native nullable color retains absence. The saved editor-group adapter joins captured voice/effect IDs on one instrument layout; invalid colors or references refuse before publication. Current verification is recorded in the [work frame](../phase-10a-work.md#current-saved-editor-group-import). |
| STATE-0032 | Removed derived canvas-size hint | Approved 0B-19; conversion must report the omission. Separately authored viewport is not removed. |
| STATE-0033 | instruments[].channel.insert_order: Vec<NodeId> | Effect order is authored intent, never declaration order. |
| STATE-0034 | Removed project-path patch BPM constant | STATE-0034 classification; real tempo is transport.default_tempo and tempo_changes. |
| STATE-0035 | Removed project-path patch master-volume/glide constants | STATE-0035 classification; actual authored values are master.volume and default_glide. |
| STATE-0036 | metadata.name, .song_author and .description | [Captured song](../phase-10a-legacy-song-source.md#recorded-result) retains exact text through publication/reload/copy; free song_author stays independent of structured credit. Full source-root/song joins remain open. |
| STATE-0037 | transport.default_tempo, .default_meter; editor.row_grid.rows and .ticks_per_row | [Captured song](../phase-10a-legacy-song-source.md#recorded-result) promotes source f32 exactly, retains positive u8 meter and raw positive u16 grid values including below40, and refuses malformed zero values. Grid remains editor intent; full runtime qualification remains. |
| STATE-0038 | transport.tempo_changes and .meter_changes | [Captured song](../phase-10a-legacy-song-source.md#recorded-result) requires explicit ADR-0049 period-law acceptance or refuses followed ramps under V1 timing policy; preserves strict map order and reports source flags. No silent shape rename or timing parity claim; full timeline/P07 remain open. |
| STATE-0039 | tracks: Track::Instrument or Track::Automation; track metadata/mix/sends/automation | Native track kind supplies event/control structure without an instance allocation mode. V1 constant Polyphonic is interpreted/reported by the existing mixer adapter, never copied into InstrumentInstance allocation policy. |
| STATE-0040 | patterns[].notes, .automation, .node_slots and .note_graph; root/track automation lanes | Native notes are instrument-neutral with separate editor lanes; clip targets are relative and concrete targets have explicit owners. Source fixed-target extraction and behavior/default differences belong to 10D best-effort conversion; native lane/value validation and remapping remain required. |
| STATE-0041 | placements: Vec<Placement>; PatternPlacement fields | [Captured timeline](../phase-10a-legacy-timeline-source.md#recorded-result) allocates each source occurrence a fresh PlacementId, retaining duplicate multiplicity, typed imported track/pattern bindings, loops/overrides/transpose/gain. Source index is a capture address only. Reusable patterns stay instrument-neutral; full automation/graph binding remains open. |
| STATE-0042 | transport.sections: Vec<Section> | [Captured song](../phase-10a-legacy-song-source.md#recorded-result) maps typed u32 source keys to fresh SectionIds, all nine kinds/RGB/spans, appending to existing sections with stable equal-start order. Zero/overflow spans refuse; full arrangement conversion remains open. |
| STATE-0043 | returns: Vec<ReturnBus>; .id, .metadata, .mix and .sends | [Captured mixer](../phase-10a-legacy-mixer-joins.md#recorded-result) joins identity/header/control/send/effect data; disabled sends remain authored. Duplicate targets and active cycles refuse without tightening generic native editing validation. Full return DSP remains open. |
| STATE-0044 | note_graphs: Vec<NoteGrid>; mod_grids: Vec<ModGridDefinition>; editor graph layouts | Approved native roots retain ordered Note/Mod topology, targets, scopes, assignments, metadata, seeds and owned/reference identities. Central traversal/copy and current-source joins are implemented. Unqualified dynamic execution remains explicit; stored intent does not claim V1 parity. |
| STATE-0045 | transport.loop_region: Option<TransportLoop> | [Captured song](../phase-10a-legacy-song-source.md#recorded-result) retains valid disabled bounds, reports absent/null as none and refuses invalid bounds. Current loop pass/cursor remains session state; runtime qualification remains open. |
| STATE-0046 | allocation: AllocationState(namespace, high_water) | Source cursors are captured/reportable historical data, never native allocation authority. Fresh opening allocates a new namespace/monotone floor and remaps scoped old IDs; same-namespace authoring retains its committed floor. |
| STATE-0047 | sampling.samples: Vec<SampleAsset>; sampling.maps: Vec<SampleMap>; CanonicalAssets | Sample metadata/provenance/defaults and map zones are authored; PCM bytes are referenced canonical assets, not renderer buffers. |
| STATE-0048 | User settings: theme/font | Absent from ProjectCandidate; frontend preferences remain outside the project. |
| STATE-0049 | User settings: new-project author seed | Existing project credit is metadata.author; do not overwrite it on reopen. |
| STATE-0050 | User settings: directory preferences | Absent from ProjectCandidate; asset source provenance is separate authored data. |
| STATE-0051 | User settings: window preferences | Absent from ProjectCandidate and EditorMetadata. |
| STATE-0052 | User settings: recent-project list | Absent from ProjectCandidate. |
| STATE-0053 | Frontend-local transient load warning | Not serialized as project authoring data. |
| STATE-0054 | Runtime recovery service holding canonical snapshot payloads | Recovery scheduling/generation is not a ProjectCandidate field; the snapshot payload uses the canonical document. |
| STATE-0055 | User settings/library: group-template files | Template instances use central owned copy; source library metadata is not project state merely because it can be imported. |
| STATE-0056 | sampling.samples[].id and .name; .defaults.root_key, .defaults.crop and .defaults.loop_region (SampleLoop.region and .crossfade); .pcm references CanonicalAsset PCM shape rate/channels/frames | This bundle metadata carries STATE-0047 sample authoring state. Remap foreign id references through the unique WAV/native identity map. For ordinary best-effort V1 import under ADR-0102, metadata sample_rate/channels/frame_count are source-unused information: report them as ignored, preserve the actual WAV shape/PCM, and do not drop an otherwise valid asset because these fields disagree. Strict conformance adapters retain their declared shape-agreement refusal. Canonical native PCM headers must still match their actual bytes. 10D still owes complete bundle conversion, optional crop/root/loop and crossfade interpretation; see the active sample-library frame. |
| STATE-0057 | Runtime autosave scheduling | Absent from ProjectCandidate. |
| STATE-0058 | Runtime saved-state baseline | Absent from ProjectCandidate; immutable Application revisions remain instance-qualified. |
| STATE-0059 | Runtime undo/redo authority | No history stack in ProjectCandidate; 10C owns durable history. Retained allocation/Script history is its separately specified canonical data. |
| STATE-0060 | Runtime MCP adapter mirror, to be replaced by canonical snapshot access | STATE-0003 alone owns persisted author credit; never add another author field to serialize this mirror. |
| STATE-0061 | Runtime instrument solo | Accepted ADR-0013: do not migrate V1 solo into the project or infer mute from it. |
| STATE-0062 | instruments[].performance.preview_octave: PreviewOctave | Per-patch preview intent retained separately from the removed global keyboard octave. |
| STATE-0063 | Runtime track solo | Accepted ADR-0013; [captured mixer](../phase-10a-legacy-mixer-joins.md#recorded-result) validates and reports session omission without encoding solo as mute. |
| STATE-0064 | Runtime return-bus solo | Accepted ADR-0013; [captured mixer](../phase-10a-legacy-mixer-joins.md#recorded-result) validates and reports session omission without encoding solo as mute. |
| STATE-0065 | Framework/user preferences: native window and egui memory | Absent from ProjectCandidate and EditorMetadata; not the authored graph viewport. |

### Historical gaps found by the 2026-10-23 routing audit

The list below preserves that dated audit's baseline. Approved model/root/request
integrations, the saved editor-group join and the authored observation definitions
supersede its missing-shape statements; the current table above and Work own the
reconciliation. Source conversion qualifications now follow ADR-0102 and 10D.
No historical pending-approval phrase reinstates a permission requirement.

- STATE-0025/0026: the four observation replacements (Oscilloscope, LevelMeter,
  SpectrumAnalyzer and SignalMonitor) have no authored Project definition.
  ADR-0027 permits intent/settings only, never live sample/FFT buffers, meter
  peaks, freeze snapshots, subscribers or OSC connection state.
- STATE-0044: Mod Grid is distinct from both ModMatrix and Note Grid. Standalone
  typed definitions now retain scopes, assignments, six node kinds and targets/taps.
  Its ProjectCandidate root pool and complete copy/census paths remain unintegrated.
  No existing graph field may silently acquire that different meaning.
- STATE-0040: V1 pattern automation can explicitly name an Instrument, a specific
  Track, Global controls or a Module. RelativeTarget cannot carry those identities.
  AbsoluteTarget, ProjectAutomationLane and tracks[].automation provide concrete
  song-time destinations elsewhere, but extracting clip-local repeating lanes there
  is not an established lossless map. Qualify a schema/placement binding or explicit
  conversion law without baking one placement into a reusable pattern.
- STATE-0040/0044: V1 Chord persists an eight-value interval bank plus raw active count;
  inactive interval values and the raw count are separate saved data. The current
  NoteGridConfig::Chord has one all-active intervals Vec and no defined direct
  representation of both values. Slicing to the active prefix would lose the
  saved tail; copying the full bank would activate it. A verified representation
  or deliberate pre-publication refusal is required; no silent removal is approved.
- STATE-0031: the primary model's mandatory color still lacks V1 absence.
  The isolated required-nullable-color proposal covers native absence/valid RGBA,
  pending approval. Closing this gap also requires a defined treatment or named
  refusal for unparseable Some text and a qualified valid-hex normalization rule
  (including spelling and six-digit alpha). Approving Option<ProjectColor> alone
  does not qualify the complete V1 field conversion or authorize text removal.
- STATE-0026/0040: the full per-parameter and nested note/automation field map still
  needs source-leaf evidence. A catalog count, section match or green round trip
  of a hand-built fixture cannot establish this exit criterion.

At the original audit the 22 retained musical kinds had 21 NodeDefinition variants because Control and
Audio Script share one tagged definition. That is a shape census only. Approved
module dispositions in [capabilities](capabilities.md) still govern every deferred
kind; it is wrong either to revive all V1 modules or to omit a retained setting on
the strength of that count. Those statements describe the historical audit. The current explicit dispositions
below and final exit review govern closure; the audit does not itself grant
additional removal authority.

### Current explicit constant and dormant-field dispositions

STATE-0039: V1 TrackMode has exactly one valid value, Polyphonic. Its native
representation is the event-bearing `Track::Instrument` variant, rather than a
second independently varying mode field. This preserves all source choices;
instance voice allocation remains independent. Source decoding still validates
the constant and reports its spelling as `RemovedConstant` in the development
receipt. This is a constant representation, not approval to remove a varying
capability. The earlier routing audit's unresolved-constant statement is
superseded by this disposition.

STATE-0044: V1 `NoteConnection.to_input` has two dispositions. For Value/Gate
edges, resolve the ordinal to the existing native semantic control port. For
NoteStream edges, V1 explicitly ignores the ordinal
([source declaration](../../../crates/synth_sequencer/src/note_graph.rs#L1022));
the native endpoint is the singleton `NoteInput::Notes`. The dormant raw ordinal
is omitted from the native document and retained in the source conversion
report. This explicit import omission uses the user's approved best-effort
project-import policy in ADR-0102; it changes no existing native serialized
field and removes no native input choice. No execution or persistent identity
may be inferred from that raw ordinal. Actual source-port resolution and
report/default conformance remain converter qualifications.

STATE-0040: the approved master-plan Work removes vestigial per-note track
ownership. The [actual playback trace](../phase-10a-legacy-timeline-source.md)
verifies that placement track, not `Note.track`, selects execution. Report its
raw source value as omitted; native note editor lane is a separate authored
concept. This existing removal authority supersedes the source register's
former pending-authority wording.

STATE-0040's processor-rack route follows [0B-08](../phase-00b-decisions.md#0b-08--note-processing):
a verified conversion to the one Note Grid model or a named refusal. It is not
permission to invoke V1's capacity-truncating migration or drop a shadowed rack.

STATE-0056's native physical rate/channels/frames are the checked canonical PCM
header in [assets.rs](../../../crates/synth_project_v2/src/assets.rs), which must
agree with its actual decoded bytes. Ordinary best-effort V1 import under
ADR-0102 takes that shape from the WAV, as the source loader does. The duplicated
metadata.json sample_rate/channels/frame_count fields are source-unused
information, recorded as ignored even when they conflict; they are not another
native shape assertion or permission to reinterpret samples. The earlier strict
source-conformance adapters keep their separately declared metadata-agreement
refusals and are not the ordinary importer. This reconciles this ledger with the
[active sample-library frame](../phase-10d-sample-library-work.md), without relaxing
native asset/header/byte validation. Loop crossfade remains retained metadata;
conversion must not silently activate behavior V1 never read.

### Type-qualified module parameter addresses — 2026-10-23

[module-parameter-fields.json](module-parameter-fields.json) supplements STATE-0026
with the type discriminator that the root leaf walk merges. The current strict
ModuleState schema has 75 types and 559 type-qualified parameter keys, compared
with the 372 distinct parameter leaf paths per saved module location reported by
the source census. These are different units of coverage, not competing totals.
The map covers patch, master and return-effect module locations under the same
accepted 0B-07 capability dispositions.

After the voice and stereo insert amendments, the 369 keys across the 48 retained kinds name actual canonical NodeDefinition
field addresses relative to the selected NodeDefinition payload; the source
chain-to-canonical graph partition remains conversion work. The two Script kinds
share one variant and the generated default-module schema lists no descriptor
parameter keys. That schema is not the full persisted Script
surface: installed programs add declared knob descriptors, get_params emits their
values, and the GUI save path writes them into parameters. Those values remain
STATE-0026. Their separate known_source_gaps rows point at parameter_state.values
through reserved parameter_state.history identity; actual conversion and a full
saved-surface census remain unqualified. Script source and matrix child source
text belong to STATE-0029, outside this static schema-key proof. Matrix and MSEG
array selectors name checked fixed domain positions, not collection identity.
Native tuple inputs similarly name declared input_N roles. generated_fields names
fixed roles; outside_static_keys names fields outside this static key map,
including dynamic STATE-0026 values as well as state owned by other entries.
Neither list declares that a source value was converted.

The checker requires exact schema/discriminator/key sets and the selected 0B-07
scope; renamed, deleted, added or double-claimed keys fail. The only alias
exception is Delay.time, with its exact two time_left/right targets, each also
owned by its named value key. Arbitrary aliases and changed alias owners fail.
Ancestor/descendant pointer overlaps also fail across parameter addresses,
generated roles and outside-static-key fields, so a container cannot absorb
another parameter's fields or hide a lost field. A Rust integration
oracle deserializes actual NodeDefinition cases, serializes them, and resolves
every retained pointer under its actual variant. It also rejects uncovered
serialized configuration fields. Reverse declaration order for MSEG and matrix
slots demonstrates that their checked canonical role order supplies the selectors.
Mutation controls exercise both source coverage and real target-shape failures.
These controls run through the fast documentation gate and the Project Rust tests.

The 23 deferred types retain named whole-capability conversion refusal; this
strict development map neither removes their source fixtures nor implements
product conversion. The separate product importer follows ADR-0102.
The four observation replacements now have native authored definitions and real
addresses for all ten keys. Their buffers/peaks/subscriptions remain outside the
document; no observation runtime or V1 conversion fidelity follows from addresses.

This proves field addresses, not value/default reconstruction, V1 conversion,
unit/choice decoding, clamping, nested reference resolution or audible fidelity.
In particular, Sampler sample_select needs sample-to-map/zone resolution, not a
numeric ID cast. Delay time is a legacy write-only link-both macro whose current
get_params emits only time_left/right; mixed alias/channel-key input still needs
an explicit precedence/refusal conversion law. The final exit review owns native leaf/ownership acceptance. Observation
runtime and V1 source conversion are later consumer work under ADR-0102;
observation shapes and group-color storage are implemented. The narrower
address proof alone closes no Phase 10A exit checkbox.

The dynamic Script limitation above was verified against descriptor/get_params
in [script_module.rs](../../../crates/synth_modules/src/script_module.rs) and
[audio_script.rs](../../../crates/synth_modules/src/audio_script.rs), the
[GUI save loop](../../../crates/pertylizer/src/gui/patch_bridge.rs), and
[default-descriptor schema generation](../../../crates/pertylizer/src/bin/gen_schemas.rs).
No V1 schema change is made here, and the empty default descriptor is never
accepted as evidence that a saved Script has no authored knob values.

### Chord bank/count source mapping — reconciled 2026-10-25

Actual V1 [Chord](../../../crates/synth_sequencer/src/note_processor.rs) serializes
the complete eight-entry bank and raw u8 count; intervals() exposes a prefix
capped at that bank's length. The approved canonical Chord now retains the full
bank plus explicit Prefix request. Native All remains separate authored intent.
The [joined value trace](../phase-10a-note-request-value-trace.md) checks every
raw count, actual omitted defaults, publication, reload and independent copy.
It closes the prior missing representation/address for this leaf without
claiming full Chord timing or every graph/rack source join. STATE-0040's rack and
STATE-0044's pooled node vocabulary share this configuration conversion; full
source closure and fidelity remain separate obligations.

### Legacy group-color text boundary

V1 HexColor is String. load_groups_from_patch/group_states keep Some text
verbatim, and group_color uses accent_cyan when parsing fails. Invalid Some and
None can display alike while remaining distinct saved data. Valid hex spelling
and six-digit forms also retain source text. The approved nullable-color model
stores native absence and valid RGBA only. The
[saved editor-group adapter](../phase-10a-work.md#current-saved-editor-group-import)
now normalizes valid text with the shared V1 color interpretation, adding opaque
alpha to six-digit colors; original text remains in the source receipt. Invalid
Some text refuses the entire candidate rather than becoming None or a fallback.
The full-root controls retain group/member/port ordering and empty groups,
including groups spanning both owned instrument graphs. This import boundary
introduces no native format change and claims no V1 DSP execution compatibility.

### Saved Note/Mod graph component addresses

[note-mod-graph-fields.json](note-mod-graph-fields.json) enumerates all 104
STATE-0044 source paths: 91 component-field addresses and 13 dynamic routes
outside this static component-address proof.
Typed Rust witnesses check actual serialization, every nondelegated leaf,
vector tails, null/unit alternatives and exact identity joins. Python checks
source coverage, lineage, cardinality and reserved target laws. Neither oracle
alone proves value/default conversion or runtime execution.

The 13 dynamic component-address gaps are three hosted-module fields, nine
legacy-target fields and input-ordinal resolution. Separately
implemented pooled conversion is recorded below; its checks/reviews qualify
declared subscopes without turning this
static serializer witness into value or reference-resolution evidence. The
[current explicit dispositions](#current-explicit-constant-and-dormant-field-dispositions)
resolve the input-ordinal route as semantic control ports or singleton Notes
input, with reported omission of the ignored stream ordinal.

Approved native MIDI version 2 stores Omni or the full zero-based u8 channel
request, including 16..255; its effective read cell is derived separately.
Both native alternatives now have direct addresses. Phase 9's old lowerer still
refuses saved indices above 15; raw storage does not lift that consumer refusal.
Approved native Delay version 2 likewise stores full u32 spacing and u8 repeats,
with separate bounded effective types. These are no longer storage gaps.

Required initial editor metadata, graph/edge/layout identities, semantic input
and terminal selection, RGB alpha, tap position, component versions and hosted
subtrees still have explicit target laws/reservations. The pre_fader witness is
not a V1 timing certificate. Product source/default/port/report qualification
belongs to 10D under ADR-0102; native shapes, references and enabled-consumer
safety remain covered by the final 10A exit review. Remaining conversion gaps
are not automatically missing retained native fields or a phase-exit blocker.

### Pooled Mod Grid descriptor conversion

The source-version-qualified producer is
[prepare_project_mod_grids](../../../crates/synth_project_v2/src/conversion/project/mod_grids.rs),
with bounded ModModule parameter interpretation in
[parameter_object.rs](../../../crates/synth_project_v2/src/conversion/parameter_object.rs).
The component-address register's three dynamic Module fields have these native
routes or explicit ADR-0102 dispositions; their static gap entries are not a
claim of missing retained native data:

| V1 source path | Native destination or explicit disposition |
|---|---|
| `.song.mod_graphs[].nodes{}.Module.module_type` | The checked source-version/kind catalogue selects `ModGridConfig::Module.definition: NodeDefinition`; the original numeric source node key joins a fresh globally allocated NodeId. Missing/invalid discriminators omit the owning object as InvalidValue. Kinds absent from the native catalogue omit it as UnsupportedKind. AudioScript is omitted as UnsupportedKind specifically because native Mod Grid Script domains must be Control; a graph-owned native-role-unrepresented capability reports that loss. No Audio-to-Control coercion is permitted. |
| `.song.mod_graphs[].nodes{}.Module.params{key}` | Native scalar/structured roles use exact descriptor type_id lookup; Patch aliases are not used. Unknown keys retain explicit ignored/invalid dispositions and invalid requests use declared native fallback with diagnostics at their source paths. Script names reserve or resolve retained local history instead of static descriptors; resource and Matrix roles use separately checked bindings. An omitted owning module carries its complete source params in the explicit object omission. |
| `.song.mod_graphs[].nodes{}.Module.params{}` | Direct f32 persisted requests select checked native scalar fields or the retained inactive Script value/history. Sampler references join original-batch map/sample bindings; Matrix references use source-host per-kind addresses before native filtering. Directly representable authored values remain Exact; catalogue type/setter laws are named normalizations, then declared native defaults/absence apply. Covered non-voice effects/visualizers retain native config under separately named unhosted catalogue-interpretation policies; their missing parameter initialization is NativeDefault, never an observed source grid constructor default. |
| `.song.mod_graphs[].nodes{}.Module.seed` | The optional full-u64 seed request remains `ModGridConfig::Module.seed`, with source/default presence explicit. Unhosted nodes report that V1 did not apply it. Source host counting, source seed salting and future native execution are not inferred from this stored request. |

The code/control checkpoint is tracked in
[phase-10d-work.md](../phase-10d-work.md). Parameter, resource, Matrix, inactive
Script, source cable history and final candidate/report controls are separate
from this static ownership note. The latest unhosted code still requires its
final independent review and affected gates; this note declares the concrete
routes without claiming whole-project conversion, enabled execution, published
native import, or Phase 10D acceptance. The import report is session data, not a
persisted editing-only mode; a future qualified native consumer may execute the
retained native config. Cables into or out of a source-unhosted node require
explicit descriptor/topology dispositions and source-order history; no invented
port lets an unmappable cable reappear as a later writer.

### Remaining project-source component routes

[project-source-fields.json](project-source-fields.json) enumerates the other 231
declared source paths: 162 projected component addresses, ten accepted omissions,
21 references to saved processor fields in the graph register, three module-kind
disposition references and 35 source-conversion gaps. Together the source registers account
for all 1451 declared paths: 1116 merged static parameter paths, 104 Note/Mod graph
paths and these 231. These units differ from the type-qualified module map's 559
keys; no dynamic Script descriptor omitted from the schema is thereby covered.

Each projected address is checked against selected fields of actual typed Rust
serialization. Node/config subtrees and introduced native defaults are outside
those explicit projections, not silently claimed as converted. RGB projections
select the three actual channels from RGBA without proving the extra alpha law.
Every projected leaf must have a source claim; the only shared claim is the
return-bus identity join between song metadata and the effects carrier. Fixed
source tuple roles and target RGB roles are not entity indices. Negative controls
exercise missing/extra fields, projection entry, duplicate ownership, lost vector
tails, unsupported scopes, altered gap/omission authorities and delegated routes.

The omission set is limited to ADR-0013's keyboard-octave/solo split, ADR-0018's
0B-19 canvas hint and the ledger's project-path patch constants. Standalone-patch
settings are not removed. Processor references inherit the graph register's
current address/gap result, including the addressed raw octave and Chord selections; a
second storage route does not establish rack order or source fidelity. Module
kind references inherit the accepted retained/replaced/deferred scope table.

The 35 source-conversion gaps include the future file envelope, allocation-cursor conversion,
hex color/absence/spelling policies, category code dispatch, sidechain tap,
script-slot dispatch, constant TrackMode, per-note track
ownership, focus ambiguity and owner-dependent pattern automation dispatch. They are not the only
outstanding conversion work: addressed paths still need value/range/enum/default,
identity/port resolution and timing laws. Projected fields are not published roots
or a V1 converter. Outside-schema entries/bundle assets remain separate. This source partition alone does not prove native ownership; the final exit
review evaluates that conclusion with the native model and explicit dispositions.


The remaining-source register leaves the shared automation target/point paths in
an owner-dispatch gap. Track(None) is placement-relative, unlike Track(Some),
Instrument, Global and Module; points inherit that distinction and its unresolved
repeating-time law. A required V1 track instrument ID can default to real ID 0;
native optional binding adds an editing capability, not source absence. Focus
uses the same 0 for absence and real identity and V1 load can fall back to the
first instrument, so its conversion disposition remains unresolved. Master and
return array order must reach their explicit effect_order independently of node
identity. Patch/channel layout partition and groups spanning both graphs are qualified
by the saved editor-group join. Other open source-conversion obligations are
not implemented fallbacks.


### Requested arpeggiator octave retention — reconciled 2026-10-25

The approved primary model stores all 256 requests in ArpOctaveRequest and derives
1..4 only as an effective execution view. The original
[proposal artifact](../reviews/phase-10a-arp-octave-request-proposal.patch) and
[verification record](../reviews/phase-10a-arp-octave-request-proposal-quality-results.json)
remain unchanged historical evidence. The
[current joined trace](../phase-10a-note-request-value-trace.md) verifies actual
V1 sparse/materialized defaults, every request and source receipt, publication,
strict reload and independent copy. The address gap is closed for this leaf;
full arpeggiator event/source fidelity is not inferred from raw retention.

### Delay: historical raw-retention audit

The following records the pre-approval audit baseline. The approved
[request-format integration](../phase-10a-approved-request-formats.md) supersedes
its missing-range and pending-approval statements: current DelayRepeatRequest
retains all u8 values and spacing retains u32. Its LIMIT-0045 policy retains
native tails/zero echoes rather than emulating V1 cutoffs. Historical measured
comparisons remain evidence of differences; product reporting belongs to 10D.


The [Delay corpus](delay-semantic-cases.json) executes actual V1 and primary canonical code for a
single impulse/node. Its [record](../reviews/phase-10a-delay-semantic-audit-quality-results.json)
retains five passing audit tests and the dev-oracle boundary check. All raw u8 repeat values survive
V1 serde; native DelayRepeats retains only 0..16. The repeat clamp probe now uses spacing 100 with
echo 17 inside both reach and observation extent. Native-valid parameters can still differ at the
node: V1 has per-echo reach 7680 and gain 1/127 cutoffs, while native finite material retains full
tails and zero-velocity echoes. Neither a generic velocity filter nor pattern-window cut is a
qualified replacement. Non-binary output bits describe one build only.

This does not choose a canonical Delay policy, change runtime behavior or repair the declared
integer-range gaps. A selected representation/consumer must address coupled spacing, repeats and
gain, occurrence identity, default reconstruction, rounding, scope/depth, overlap and boundary
behavior. Full-u32 spacing is a retention/refusal observation only. Existing arpeggiator, MIDI
selector and dormant input-ordinal gaps are separate; pending model approvals remain pending.


### Core prepared sampler ownership

The bounded singleton migration derives PreparedSamplerMap/PreparedSamplerZone
from Core IR into an immutable boxed bank owned by CompiledPlan. Scoped root
frequencies and SampleSlot/SamplerMapSlot addresses belong to that plan, rather
than the persisted ProjectDocument. Renderer NodeState owns each fixed sampler
cursor and playback scalars. Default/foreign resources fail closed, and both
continuation paths explicitly refuse nonempty banks; retirement retains the bank
with its old plan. The qualification below supersedes the original pending
status; derived runtime resources are never persisted as authored state.


This derived sampler ownership is qualified by
[the bounded map/player record](../reviews/phase-10a-sampler-map-quality-results.json):
boxed plan bank, fixed renderer cursors, scoped root preparation, owner checks,
explicit continuation refusal and retirement through the existing plan owner.
All qualification gates pass. Its scope remains manual Core IR and singleton
admission; canonical-field dispositions and remaining phase exits are unchanged.
