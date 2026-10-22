# Phase 0B: Focused GUI Source Follow-up

Date: 2026-10-21. Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.
Status: source investigation; no runtime reproduction or phase acceptance.

Claude performed this focused source read with Read/Grep/Glob only, no shell,
MCP, mutations or subagents. Local B/N/U labels refer to the GUI inspection and
its source findings, not to new globally allocated domain identities. Codex
reconciles confirmed corrections into the living GUI inspection. The source-file
coverage matrix explicitly separates fully/partly read code and search-only
paths; unread user-operation boundaries require the next focused completion.
Runtime unknowns are future checks with their owning consumers, not proved bugs.
The independent semantic reader is a fresh Codex process, separate from this
Claude source-authoring context.

## 1. Corrections to the earlier census

| Item / row | What the census said | What the source actually shows |
|---|---|---|
| **B2: volume while muted** | Volume edits are ignored while the instrument is muted | **Half true.** The MCP mirror is already fixed: `reconcile_snapshot_settings` (`project_flow.rs:24-57`) copies volume while muted. The test at `project_flow.rs:66-118` checks that, including that it survives unmute. The patch toolbar still drops the edit (`egui_backend.rs:2625-2639`, `.changed() && !inst.muted`). The GUI has no mute control of its own (`toggle_mute` has no caller), so this only bites after MCP or a loaded project mutes an instrument. |
| **B2: unison detune/spread** | Missing from the dirty condition | **Not a defect.** They are missing from the `mark_dirty` list (`egui_backend.rs:3034-3049`), but the commands are sent (`:2986-2999`). `control_snapshot::publish_instrument_param` then advances `instrument_snapshot_revision`, which `current_revision` watches (`egui_backend.rs:728`). The dirty-coverage test `command_published_instrument_volume_advances_its_snapshot_revision` checks the same mechanism. |
| **B2: max voices** | Only marks dirty; takes effect on reload | **Worse than reported.** No `MaxVoices` command is sent (`:2793-2808`). The save path reads max voices from the engine snapshot (`project_apply.rs:698`), so the GUI edit is **never saved**. In default (mcp) builds, the per-frame `reconcile_instruments` puts the old value back on the next frame. Yet an undo entry is recorded, and undo/redo *does* send `MaxVoices` (`sync_instrument_settings_to_engine`, `:2082`). The tooltip "Takes effect on project reload" is false. |
| **B18** | Only the MCP sample bridge reloads live samplers | **False premise.** MCP normalize/reverse/trim (`mcp_bridge/samples.rs:113-168`) only call `replace_data`, the same as the GUI. `LoadSampleData` is sent in only four places: the GUI SampleSelect change (`egui_backend.rs:3246`), MCP sample assignment (`samples.rs:460`), project load (`project_apply.rs:1070`) and preview/offline render (`audio/preview.rs`). The undo comment (`undo_flow.rs:1069-1074`) promises a reload "when the graph next syncs"; no such path exists. Export and Analyze render from the library *(inf.)*, so they diverge from live playback after a destructive edit. |
| **B17** | `MidiCcNumber::new(cc).unwrap_or_default()` can silently replace an invalid CC | **Can't happen through this widget.** The DragValue is clamped to `0..=127` (`mod_grid_view.rs:1009`) and `MidiCcNumber::new` accepts exactly `0..=127` (`synth_core/src/types/pitch.rs:795`). The fallback is dead code, not a reachable defect. |
| **B9** | Suspected | **Confirmed by reading.** `bypass_and_remove` (`patch_editor.rs:1360-1428`) prunes the module's cables from the editor before the backend captures `attached` (`egui_backend.rs:3318`). The `SetRackModules` entry therefore holds no cables. The `AddConnection` bypass entries and `RemoveConnection` entries come after it, and undo never merges cable entries (`undo.rs` merge keys). Undo would reconnect cables to a module that doesn't exist yet *(inf. at runtime)*. Both delete routes (header ✕ at `patch_editor.rs:2098`, inline monitor ✕ at `ports.rs:223`) go through this function. |
| **B9 (extra)** | — | When the automation guard refuses a removal (`egui_backend.rs:3298`), the editor's bypass cable and cable removals are still sent to the engine (`:3351-3381`). The guard protects the module but not its wiring *(inf.)*. |
| **B10** | Only the removed cable is recorded in undo | **Narrower.** Inline-monitor insertion (`:3479-3555`) runs *before* the add-diff snapshot (`:3563`), so it gets no module-add undo. The only undo entry is the `RemoveConnection` from `canvas.rs:364`; the two new cables aren't tracked. The monitor reaches the shared graph via the raw `AddModuleInstance` publication. Whether it reloads as an inline monitor is still unknown (U3). |
| **B11** | Parameter values cached under renameable display names | **Partly fixed.** Envelope and MSEG now resolve parameters by stable `type_id` (`node.rs:896-930`, with a test). Still keyed by literal display names: sampler `"Sample"` (`node.rs:523,538`, and the `as u64` cast remains), signal monitor `"Gain"`/`"Trig"` (`node.rs:589-590`), visualizer `"Gain"`. Visualizer parameters can't be edited: `draw_visualizer_display` ignores `_param_changes` (`patch_editor.rs:2914`). |
| **B13** | GUI/engine disagree; undo restores nothing *(inf.)* | **Confirmed by reading.** `delete_group` calls `self.remove_module` per member (`groups.rs:195-198`) before the backend's guard and before `extract_module_states`. A refused member is gone from the editor but still in the engine, and the undo entry has no modules or cables. |
| **B14** | Whether the transport tempo is saved is unverified | **Resolved: not saved, not marked dirty, no undo.** `transport.rs:322-349` only sends `SetTempo`. The save builder reads the song clone and never the engine tempo (`project_apply.rs:636-658`), and the global fingerprint doesn't include tempo. The Project Info tempo, by contrast, writes `song.default_tempo` *and* sends the command (`egui_backend.rs:4458-4520`). |
| **B16** | Shortcuts not blocked while text has focus | **Partly fixed.** The computer-keyboard piano is now gated (`InputGate::allows_piano_keys`, `egui_backend.rs:2036`). `handle_piano_roll_shortcuts` (`piano_roll.rs:2785-2970`) is still called unconditionally (`:1834`) with raw `key_pressed` and no gate. Tracker keys check `ui.memory().focused()` (`tracker.rs:677,750`) but not the modal gate. Whether TextEdit leaves Backspace visible to `key_pressed` is unexecuted (U1). Piano firing during step entry or tracker entry stays *(inf.)*. |
| **B19** | Analyze Save-WAV dialog not modal-gated *(inf.)* | **Confirmed.** `AnalyzeWindow::wav_dialog` (`analyze.rs:189`) has no field in `ModalDialogs` (`dialogs.rs:299-324`). |
| **B1** | UI copy dropped even if the session refuses | **Confirmed** (`egui_backend.rs:920-925`). In mcp builds, `reconcile_instruments` would re-add the refused instrument next frame with an empty editor, so its layout is lost *(inf.)*. The delete dialog itself says it can't be undone and that tracks keep the reference (`:4557-4560`). |
| **B6** | Progress assumes 48 kHz | **Confirmed** (`export_dialog.rs:244-245`). |
| **B7** | Imports resampled to 48 kHz | **Confirmed** (`dialog_flow.rs:344`, `DVD_QUALITY`). Recordings keep the device rate (`egui_backend.rs:1818`). |
| **B5** | Patch via Open Project is marked saved | **Confirmed** (`dialog_flow.rs:244-253`, `project_flow.rs:965-974`). |
| **B8** | Settings saved every keystroke | **Confirmed.** Any change returns `LiveChange` and saves (`dialogs.rs:650`, `dialog_flow.rs:24-26`). Theme and font are applied live, so "Close" can't undo them visually either. |
| **B12** | Cut/paste record no undo | **Confirmed** (`undo_flow.rs:61-148`). Paste runs after the add-diff (`egui_backend.rs:3679`). Modules that fail to create are skipped silently (`patch_bridge.rs:883-892`). |
| **APP-05** | Errors go only to `eprintln` | Partly: rename uses `tracing::warn` (`:4741`); the others use `eprintln` (`:4750-4779`). |
| **APP-02, APP-15, solo rows** | APP-02 "state class open"; APP-15 "Migrate as performer state" | These are **already decided** (2026-08-29, `state-ownership.md:85-90`): focus is EditorMetadata in the document (STATE-0004, now observed by the `focus` dirty term); octave is **user settings** (STATE-0008); solo for instruments, tracks and returns is **runtime session** (STATE-0061/0063/0064). In the GUI audit doc, APP-15's "performer state" wording conflicts with its own STATE-0008 cell. MIX-02, MIX-07 and SEQ-27 record solo with undo but don't cite the solo decision. |
| **APP-16** | "Replace — unify with `InstrumentParam::GlideTime`" | That is new policy. STATE-0009 already classifies global glide as authored project data. `publish_instrument_param` ignores `GlideTime` (`control_snapshot.rs:409`). Whether to unify is left open (U10). |
| **"Source audit missing"** | The linked file doesn't exist | **Obsolete.** `plans/v2/reviews/phase-00b-source-audit.md` exists, and the GUI audit doc's Reconciliation section already says so. |
| **GRP-07** | Whether insertion is undoable is unverified | **No undo.** `project_flow.rs:170-199` → `patch_bridge.rs:741-845` runs outside the rack diff. Failure partway leaves the modules already installed but ungrouped (`?` at `:773`). Connect failures only `eprintln`. |
| **NG-05** | Undoability unverified | **Undo-tracked** (`set_note_script` → `with_graph_undo`, `note_grid_view.rs:741-760`). The `try_insert_node` result inside it is discarded (`:755`). |
| **TRK-07** | Not saved *(inf.)* | **Confirmed.** It is a view-only `TrackerViewState::voice_columns` (`tracker.rs:91`): one minimum shared across all patterns, reset by Clean (`:1371`). |
| **SEQ-03 / SEQ-07** | Saved? unverified | **Corrected by the engine trace:** metronome is session-only. The GUI repeat flag is not saved, but SetRepeat writes the actual engine loop, which is saved as Song.transport_loop and observed by the global dirty fingerprint. See the GUI completion record for replacement behavior. |
| **PE-16** | Whether z-order is saved is unverified | **Not saved.** `z_order` appears only in `patch_editor.rs` and `selection.rs`; `ModuleState` has no such field. |

## 2. New findings from the bodies I hadn't read

**Max voices and patch loading**
- **N1:** Max voices is never saved and reverts on the next frame (see B2 above).
- **N2:** Every patch load re-enables the instrument. `load_patch` always sends `SetInstrumentEnabled{true}` (`patch_bridge.rs:252`), which unmutes an instrument muted by MCP or a project. This applies to GUI open, built-in, Example Patches and MCP pending patches.
- **N3:** Patch load does things in a bad order and keeps stale undo:
  - `load_patch_data` marks dirty and renames before graph clearing. `SynthSession::clear_graph` can log failed removal sends and retain their registry entries while still returning Ok. The caller therefore continues, clears the editor and installs new content after a partial old-graph removal. The apparent early-return branch does not establish all-or-none failure behavior.
  - The undo stack is never cleared.
  - Module and connection failures only `eprintln`, and send results are discarded.
- **N4:** New Patch (`reset_to_new_patch`, `project_flow.rs:539-589`):
  - Resets the project keyboard octave.
  - Sets the GUI glide to 0 without sending `SetGlideTime`. The audible engine glide and the saved `global.glide_time` disagree until reload.
  - Has no undo and doesn't clear the undo history.

**Bypass**
- **N5:** Instrument-module bypass marks the project dirty but appears not to be saved. `SetBypass` → `set_module_bypass` bumps the `graph` version (`shared_state.rs:688-705`). `ModuleState` (`patch.rs:134-159`) has no bypass field and the save builder never reads `bypass_state`, so a bypassed module would reload active *(inf. from absence; needs a fixture)*. Bypass also has no undo (B24).

**Focus**
- **N6:** The mixer's "Edit channel FX" jump sets `active_instrument_id` without `set_focused_instrument` (`egui_backend.rs:1379`). Every other switch site calls it, so engine keyboard focus stays on the previous instrument.

**MCP refresh path**
- **N7:** An MCP project load or reset (`engine_events.rs:30-45`) runs `refresh_ui_from_project` + `mark_saved`. Unlike the GUI load path (`project_flow.rs:877-919`), it does not:
  - clear the undo stack;
  - reset the Note/Mod Grid view state;
  - invalidate the sample peaks or the Mod Grid version.

**Samples**
- **N8:** Sample descriptions edited in the GUI are never saved. `draw_sample_edit_window` writes the description on every keystroke with undo (`sample_view.rs:575-591`), but a project with samples always saves as a bundle, and `BundleSampleEntry` has no description field (source-audit finding).

**Automation and undo granularity**
- **N9:** Dragging an automation point onto an occupied tick replaces the point there (`piano_roll.rs:4206-4224`). `MoveAutomationPoint` undo doesn't bring it back, which extends the source audit's overwrite finding from add to move. Undo of an add leaves the empty lane that `get_or_create_automation` created *(inf.)*.
- **N10:** Undo granularity *(inf.)*:
  - A Decay-node drag emits Decay *and* Sustain every frame (`envelope.rs:642-660`). An MSEG segment-count edit can push segments, loop_start and loop_end together (`node.rs:685-715`). Parameter merging is keyed per parameter kind (`undo.rs:1345-1379`), so alternating kinds produce entries every frame.
  - A Mod Grid Macro-name keystroke is a `SetNode`, and `finalize_config_undo` runs on any frame without a drag, which gives one undo entry per keystroke.

**Grid views**
- **N11:** Note/Mod Grid Auto Layout clears the persisted `node_positions` with no undo (`note_grid_view.rs:859-869`, `mod_grid_view.rs:584-590`); the tooltip says it discards manual positions. Node drags write the song every frame (`note_grid_view.rs:985-992`). They are untracked, so they disable the undo-to-clean shortcut.
- **N12:** Note/Mod Grid node descriptions can't be edited in the GUI; they are read-only there (`note_grid_view.rs:1154`, `mod_grid_view.rs:855`). Only MCP writes them (`mcp_bridge/sequencer.rs:409,809`). This is another B26-style missing control. Graph deletes in both pools are immediate even though the menu label says "Delete…".

**Quick-add, mixer and imports**
- **N13:** Quick-add and context-add module creation failures are dropped silently (`create_palette_module(...).ok()`, `egui_backend.rs:1721-1729`).
- **N14:** Mixer:
  - Return rename has no undo and accepts an empty name (`mixer_view.rs:997-1002`).
  - Deleting a return ignores the result of the `RemoveReturnBus` send (`:1457`).
  - The effect-parameter undo entry is pushed whether or not the send succeeds (`:1243-1250`).
- **N15:** False success on lock failure: Import Sample reports "Imported sample" and recording reports "Recording saved" even when `sample_library.write().ok()` returned `None` (`dialog_flow.rs:348-363`, `egui_backend.rs:1842-1852`).

**Canvas size and key-range learn**
- **N16 (evidence for 0B-19, not a defect):**
  - `PatchEditor::content_size` (`patch_editor.rs:1634-1656`) is position extent plus fixed padding, ratcheted up by the loaded `min_canvas_size` hint.
  - Since the switch to Scene, its only callers are the save paths (`project_flow.rs:666`, `patch_bridge.rs:592,725`). No rendering code reads it.
  - The hint is cleared by Auto Layout or by removing any module (`patch_editor.rs:904,2691`).
- **N17:** Key-range learn is unreachable from `crates/pertylizer/src` (no `LearnState` sender anywhere there). Its handler writes `key_range` with no undo and no `mark_dirty` (`engine_events.rs:137-148`). The learned value isn't published to the snapshot the save path reads *(inf.)*.

## 3. Added operation rows (source symbols and owners)

New IDs extend the existing prefixes. Dispositions are left blank where a pending decision owns them.

| ID | Operation | Source | Reach | Owner | Undo / dirty / saved | Notes · pending decision |
|---|---|---|---|---|---|---|
| PRJ-16 | Patch-load body, shared by PRJ-07/08/10 and BG-07 | `project_flow.rs::load_patch_data` → `patch_bridge::load_patch`, `load_module`, `apply_module_parameters` | D | Sess + Ed + instrument name + keyboard octave (STATE-0062 mirror) | No undo; ui dirty; undo stack kept | N2, N3 · 0B-20 |
| PRJ-17 | Save Patch body | `patch_bridge::create_patch_from_rack`, `create_patch_from_editor` | D | file; params/descriptions/scripts from the engine snapshot, positions/groups from the editor | — | Sorted, deterministic output; octave from the keyboard, master volume from the engine, glide from the GUI field · 0B-20 |
| PRJ-18 | Built-in picker: search name/description/tags, category list, Cancel | `dialogs.rs::show_load_patch_dialog`; File ▸ Example Patches in `menu_file` (`:2353`) | D | View → PRJ-16 | — | Both pickers read the same `categorized_patches()` · 0B-20 |
| PRJ-19 | New Patch body | `project_flow.rs::reset_to_new_patch`, `add_stereo_output_module` | D | Sess + Ed + keyboard + GUI glide | No undo | N4 · 0B-20 |
| GRP-09 | Template browser: list built-in + user templates, search, category grouping, select, Load/Browse/Cancel | `dialogs.rs::show_group_template_browser`; `dialog_flow.rs:86-123` | D | View → GRP-07 | — | 0B-07 |
| GRP-10 | Save-template form: name, category, description | `dialogs.rs::show_save_group_template_dialog`; `dialog_flow.rs:126-182` | D | user files | — | `build_group_template` returning `None` is reported nowhere |
| PE-22 | Route parameter edits to the engine | `egui_backend.rs:3197-3256` | D | Eng via raw `SetModuleParameter`/`SetEffectParameter` | Undo only if the shared graph already holds the old value | SampleSelect also sends `LoadSampleData` · 0B-24 |
| PE-23 | ADSR editor: drag A/D/S/R nodes and three curve handles | `widgets/envelope.rs::EnvelopeEditor::show`; `node.rs:327-391` | D | as PE-08 | Merged per parameter | N10 |
| PE-24 | MSEG: segment count, sustain segment, loop on/start/end, per-segment time/level/curve drag, time_scale | `node.rs::draw_mseg_panel`; `widgets/mseg.rs::MsegEditor::show` | D | as PE-08 | as PE-23 | N10 |
| PE-25 | Generic parameter grid: waveform selector/toggles, sliders, dropdowns (choice index), checkboxes, knobs (drag, wheel, double-click reset) | `widgets/param_grid.rs::draw_parameter_grid`, `draw_knobs`; `widgets/knob.rs` | D | caller-defined (also used by MIX-10, MG-04) | caller-defined | Presentational; the caller owns the mutation |
| PE-26 | Sampler sample picker | `node.rs:521-545` | D | Eng + Lib | Merged undo (SetModuleParameter) | B11 |
| PE-18′ | Auto Layout body | `PatchEditor::apply_auto_layout` (`patch_editor.rs:2684-2783`) → `auto_layout::calculate_layout_with_chain_order` | D | Ed positions, collapsed-group boxes, clears `min_canvas_size`, resets camera | No undo; ui + layout dirty | The algorithm is a pure function (slices in, `LayoutResult` out) |
| BG-15 | Per-frame MCP instrument reconcile | `project_flow.rs::reconcile_instruments`, `reconcile_snapshot_settings` | D/mcp | Overwrites every InstUI setting from the snapshot each frame; keeps a GUI instrument missing from the engine only if its editor is non-empty | — | Explains N1 and B1 |
| BG-16 | Graph reconcile on graph-version change | `project_flow.rs::reconcile_with_session` | D/mcp | Ed: adds session modules at (100,100), removes non-visualizer modules missing from the session, adds missing cables (never removes extra editor cables), syncs params/scripts/descriptions | — | 0B-13 |
| BG-17 | GUI load and refresh | `apply_and_refresh_project`, `refresh_ui_from_project`, `load_bundle_file`, `refresh_ui_after_reset`, `reset_to_new_project` | D | All mirrors; clears undo | `mark_saved` by the callers even after an apply error | Source-audit finding · 0B-23 |
| BG-18 | MCP load/reset refresh | `engine_events.rs::drain_mcp_state:30-45` | D/mcp | Mirrors | `mark_saved`, undo kept | N7 · 0B-13 |
| PR-21 | Automation context menu on any stacked lane: curve kind per point, delete point, delete lane; focus-click switches the lane | `piano_roll.rs:3559-3724` | D | Song | Undo (SetAutomationPointCurve / RemoveAutomationPoint / RemoveAutomationLane) | Lane delete has no confirmation |
| PR-22 | Automation click-add (replaces a point at the same tick) and point drag | `piano_roll.rs:3580-3608, 3822-3850, 4193-4225` | D | Song | Undo, but the displaced point is lost | N9 |
| NG-08 | Note Grid pool: inline rename (commit on Enter/defocus), preset recolor / no colour, duplicate, delete | `note_grid_view.rs::draw_pool_panel`, `with_graph_undo` | D | Song | Undo; delete has no confirmation and also unbinds patterns | — |
| NG-09 | Graph edit window: name (commit on defocus/close), description (live, no undo), colour | `note_grid_view.rs::draw_graph_edit_window` | D | Song | as stated | — |
| NG-10 | Note-script popup: live compile, Format, Apply, Clear, Close, help window | `note_grid_view.rs::draw_note_script_editor`, `set_note_script`; `script_editor.rs` (not read) | D | Song | Undo | `try_insert_node` result discarded |
| NG-11 | Per-kind node editors: Scale Quantize, Chord, Arpeggiator, Humanize, Euclidean, Probability Gate, Note LFO, Step LFO, Note Envelope, Note Script, Delay, Ratchet | `note_grid_view.rs::edit_node_config` and helpers; `sequencer/note_fx.rs::edit_*` | D | Song | Undo coalesced per gesture | Add auto-connects to the stream tail; failure goes to `last_error` |
| MG-07 | Mod Grid pool: inline rename, duplicate, delete (no recolor) | `mod_grid_view.rs::draw_pool_panel` | D | Song | Undo; delete has no confirmation | — |
| MG-08 | Node bodies: Macro name/value, Transport source, MIDI CC number/channel/Omni, Audio Tap source, Target tree picker (This Track / Global / per-instrument macros and module params) + Amount, hosted module parameter grid | `mod_grid_view.rs::edit_node_body`, `edit_module_body`, `edit_target_body`, `transport_combo`, `audio_tap_combo` | D | Song | Undo coalesced | N10; the channel is a raw `u8` |
| AN-05 | Analyze panes: waveform (+ note-off marker), RMS/ADSR, pitch track, spectrum (attack/sustain/release), harmonics 1–10×, goniometer + stereo meters; bottom strip with centroid trend, trimmed tail windows, warnings, raw debug | `analyze.rs::render_status_strip`, `render_*_pane`, `render_bottom_strip` | D | Read-only (worker snapshot) | — | Pin/A-B deltas are view state |
| SET-01 | Settings: 8 theme presets, bundled font, author fields, reset patches/projects directories, template-directory display, Save & Close / Close | `dialogs.rs::show_settings_dialog`; `theme.rs::ThemePreset::apply`, `set_theme`; `egui_backend::apply_fonts` | D | `AppSettings.theme` / `.font` / `.author` / `.directories`; global `THEME` static | Saved live | B8 · 0B-16 |
| SMP-11 | Sample description edit (per keystroke) | `sample_view.rs::draw_sample_edit_window` | D | Lib | Undo; **not saved in a bundle** | N8 · 0B-03 |

## 4. Coverage checklist by GUI file

Status key:
- **F** – read in full (all non-test code) during this follow-up.
- **T** – the named spans were read in full; the rest only searched.
- **S** – search or function inventory only. **This is not coverage.**
- **P** – not reopened in this follow-up; the earlier census rows stand unverified.

As a weak negative check, I also grepped all of `gui/` for `.write()`, `undo_manager.push`, `handle.send`, `session.`, `std::fs::` and `settings.save`. The files under "no mutation-site matches" had no matches. Search is not coverage, so they stay S or P.

**Fully read (F)**
- `egui_backend/{project_flow, undo_flow, dialog_flow, dialog_state, engine_events, autosave_flow}.rs`
- `patch_bridge.rs`, `dialogs.rs`, `note_grid_view.rs`, `mod_grid_view.rs`
- `sequencer/{note_fx, automation}.rs`
- `widgets/param_grid.rs`, `patch_editor/{node, header}.rs`
- `export_dialog.rs`, `input.rs`, `welcome_view.rs`, `shortcuts.rs`, `views/mod.rs`

**Targeted read (T)**

| File | Read in full | Not read |
|---|---|---|
| `analyze.rs` | 1–1400 (all interactive code) | 1400–2134: inventory only, all `draw_*`/format helpers |
| `egui_backend.rs` | 680–4792, except partial gaps in 2262–2456 | 1–680 (imports, struct, `new`) |
| `instrument_rack.rs` | 135–253 | fields by grep |
| `widgets/envelope.rs` | 90–730 | — |
| `widgets/mseg.rs` | `show` 175–305 | drag maths |
| `theme.rs` | 1–219 | palette constants |
| `sample_view.rs` | 173–612 | properties and waveform by grep |
| `mixer_view.rs` | 940–1468 | 441–940 by grep |
| `sequencer/arrangement.rs` | 470–509, 2884–3360 | rest by grep |
| `sequencer/transport.rs` | 30–110, 290–484 | — |
| `sequencer/piano_roll.rs` | 2770–3030, 3540–3860, 4180–4261 | — |
| `sequencer/tracker.rs` | 80–119, 660–770, 1350–1600 | — |
| `patch_editor.rs` | 1350–1435, 1634–1656, 2085–2104, 2640–2920, 3290–3350 | — |
| `patch_editor/groups.rs` | 1–330 | 330–798: drawing and the group context menu |
| `patch_editor/canvas.rs` | 320–380 | — |
| `patch_editor/ports.rs` | 200–230 | — |

**Search or inventory only (S, not coverage)**
- `auto_layout.rs`: algorithm bodies unread; the caller was read.
- `widgets/{knob, controls}.rs`, `keyboard.rs`, `activity_log_view.rs`, `app/{mod, state}.rs`.
- `sequencer/{mod, ornament}.rs`, `pattern_view.rs`.
- `patch_editor/{wiring, popups}.rs`: expose/hide and the expression editor seen via grep context only.

**Not reopened (P)**
- `clipboard.rs`, `list_panel.rs`, `mod.rs`, `module_panel.rs`
- `node_canvas/{mod, wiring}.rs`, `panels/{mod, meters}.rs`, `scene_canvas.rs`, `script_editor.rs`, `toolbar.rs`
- `views/{master_effects, meters}.rs`
- `widgets/{cable, frame, meter, mod, module_port, port, scope, spectrum, tooltip, waveform}.rs`
- `patch_editor/{selection, analysis, tests}.rs`
- `egui_backend/v2_flow.rs`, `v2_flow/{native_input, controller_input}.rs`: all V2 rows are unverified in this follow-up.

**No mutation-site matches:** `clipboard`, `list_panel`, `module_panel`, `node_canvas/*`, `scene_canvas`, `script_editor`, `toolbar`, `panels/*`, `views/*`, `widgets/*` except where the caller owns the mutation, `keyboard`, `activity_log_view`.

## 5. Remaining genuine unknowns

**Need execution or a fixture:**
- **U1:** Does egui's TextEdit leave Backspace, Delete and Ctrl+A visible to `key_pressed`? This decides whether B16 can delete notes while a pattern name is being typed.
- **U2:** Instrument-module bypass, and master/return chain-effect bypass, across save and reload (N5).
- **U3:** Does an inline signal monitor reload as `SignalMonitor` with the full descriptor, and does `overlay_ui_metadata` save visualizer parameters under display-name keys correctly?
- **U4:** Are per-frame undo entries really produced by alternating parameter kinds and by Macro-name keystrokes (N10)?
- **U5:** The audible effect of B18. Do live samplers keep the old `Arc` buffer, and do root-note, loop and crop metadata edits reach a live sampler at all?
- **U6:** A hidden export completion (B6). Does the export thread read the live, unpinned sample library?

**Unread code:**
- **U7:** Resolved for these named scopes by the [GUI completion record](phase-00b-gui-completion.md); other large spans are tracked separately there.
- **U8:** Resolved by the completion engine trace: metronome remains; project loop replaces the engine loop, but the separate GUI repeat flag can remain stale.

**Product questions that pending decisions own (not answered here):**
- **U9:** Should solo stay in undo history once it becomes runtime-session state? STATE-0061/0063/0064 decide the owner; ADR-0013 is not yet drafted.
- **U10:**
  - Is the transport tempo meant as a live override or an authored edit? (Runtime ownership is 0B-01.)
  - The global glide vs `InstrumentParam::GlideTime` relationship (STATE-0009 already classifies global glide).
  - The classification of metronome, repeat, record-quantize and overdub (0B-01).
- **U11:** Canvas-size disposition (0B-19). N16 is the evidence.
- **Other pending items affected:**
  - 0B-20: patch import, N2–N4, B4/B5.
  - 0B-21: B1, B3, MIX-05, graph deletes.
  - 0B-23: BG-17/18.
  - 0B-24: PE-05, PE-22, B23.
  - 0B-22: the save marker.
  - 0B-07: the template and patch catalog.
  - 0B-16: the directory settings.

The [final source coverage](phase-00b-gui-final-coverage.md) completes the
remaining large interaction bodies from this pass's F/T/S/P matrix. Its source
completeness statement is separate from all future runtime checks.
