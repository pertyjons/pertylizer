# Phase 0B: GUI Operation Source Inspection

Date: 2026-10-21. Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.
Status: initial source inspection; the focused follow-up corrects the initial observations; final unread operation boundaries remain explicit.

This is Claude authoring research, reconciled by Codex, not the final independent
review or an accepted phase exit. Stable CAP mappings are in the living ledger.
Recommendations labeled Replace/Remove/Defer are proposals, not approved
functional/API breaks. Inferred/unverified findings are not reproduced failures.


This is a read-only census, as you asked. I changed no files, ran no commands, and used no MCP tools or subagents. It enumerates operation/workflow rows across the tables below and records 26 source findings to verify (B1–B26 below).

**How to read it.**
- **Scope.** The rows are proposed classifications only; nothing has been migrated or verified. I grouped entry routes that share one widget onto a single row.
- **Evidence.** Everything comes from reading the source. Cells marked *(inf.)* are inferences. *(unv.)* means I could not confirm the claim by reading. I ran no tests.
- **Reach.** **D** means the default build (`gui-egui`, `mcp`, `osc`). **D/mcp** needs the `mcp` feature. **L** means `v2-lowering` and **M** means `v2-mixed-app`; both are opt-in and off by default.
- **Owner.** **Song** is `SharedSong`. **Sess** is the `SynthSession` / engine graph mirror. **Eng** is an engine command or atomic state. **InstUI** is the `InstrumentUiState` mirror. **Ed** is `PatchEditor` state, saved through the GUI overlay. **Lib** is `SampleLibrary`. **Set** is `settings.json`. **View** is unsaved frontend state. **V2** is the experimental V2 playback session (`SongSwitch`).
- **Undo.** ✔undo means an undo entry is recorded.
- **Future check.** **op** is a 10B operation test for the result contract and revision, **undo** a 10C history test, **fx** a round-trip fixture, **ad** a Phase 11 GUI adapter test, and **par** a parity check against MCP.
- **Source paths.** They are relative to `gui/`. `eb` stands for `egui_backend`.

## App shell, menus, top bar, status bar

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Blockers / notes |
|---|---|---|---|---|---|---|---|
| APP-01 | Switch view (8 tabs) | `eb.rs::render_view_selector` | D | View | Migrate (frontend) | ad; CAP-0511–0518 | — |
| APP-02 | Select active instrument (top dropdown, rack list) | `eb.rs::render_instrument_selector`, `render_instruments_panel` | D | View + Eng focus; saved as `active_instrument_id` | Migrate; persisted editor focus under the existing maintainer choice | STATE-0004: persisted EditorMetadata; keep the existing choice | Switching instrument marks the project dirty (it is part of the dirty fingerprint) |
| APP-03 | New instrument (top menu, rack +, Home) | `eb.rs::add_new_instrument` | D | Sess + InstUI | Migrate | op returns a stable ID; undo | No undo entry; MIDI channel comes from the list position; a session failure is silently dropped |
| APP-04 | Delete instrument (confirm dialog) | `render_instrument_delete_confirm` → `delete_instrument` | D | Sess + InstUI | Replace | op with refuse-or-cascade (0B-21); undo | B1 |
| APP-05 | Instrument edit window: name, category, description, patch description, colour | `render_instrument_edit_window_inner` | D | InstUI → Sess | Migrate | op; undo; par | ✔undo (whole-settings snapshot); errors only go to `eprintln` |
| APP-06 | Patch toolbar: colour, category, MIDI channel, volume, pan, voice mode, voice stealing, unison detune/spread, transpose, oversampling, max voices, velocity→amp/filter, sidechain source | `render_patch_toolbar_inner` | D | InstUI → Eng/Sess | Migrate | per-field op; par | ✔undo; B2 |
| APP-07 | Project info: song name/author/description, default tempo, default time signature, project author | `render_project_edit_window` | D | Song + GUI field `current_project_author` | Migrate | op; undo; decide who owns the author | No undo entry; time signature also editable in SEQ-06 with undo (two paths) |
| APP-08 | PANIC (all notes off + DSP reset) | `eb.rs::ui` | D | Eng | Migrate (runtime command) | Phase 9 session test | — |
| APP-09 | Play/pause (Space) | `toggle_playback` | D | Eng | Migrate | CAP-0054 | Blocked while text or a modal has focus |
| APP-10 | Undo / Redo | `undo_flow.rs::execute_undo/redo` | D | Undo | Migrate | CAP-0052/0053 | — |
| APP-11 | Optimize Project | `undo_flow.rs::optimize_project` | D | Song + Sess + Lib | Replace | previewed, undoable cleanup op; par CAP-0171 | B3 |
| APP-12 | MIDI port select (auto-connects the first port at startup) | `render_midi_status`, `MidiHandler::new` | D | MidiHandler (not saved, *inf.*) | Migrate → host config | ADR-0036 / 10E | Errors go to `eprintln` only; selector locked while V2 is active |
| APP-13 | Read-only indicators: MCP, OSC, sample memory, CPU/breakdown, voices, latency | `render_mcp_status`, `render_osc_status`, `render_status_bar` | D (+mcp/osc/rt-profiling) | Eng telemetry | Migrate (observation) | 10E telemetry | CPU shows OFF without rt-profiling |
| APP-14 | Load-warning badge → opens Home log and clears the warnings | `render_status_bar` | D | View | Migrate | operation-result diagnostics | Clicking the badge discards the diagnostics list |
| APP-15 | Keyboard octave ± (stepper, −/+ keys) | `render_status_bar`, `input.rs` | D | PianoKeyboard; counted in project dirty state | Migrate as user settings (existing STATE-0008 choice) | STATE-0008: approved V2 user settings | V1 currently persists the octave; conversion disposition is already recorded |
| APP-16 | Global glide slider | `render_status_bar` → `SetGlideTime` | D | `glide_time` + Eng | Migrate authored glide under STATE-0009; any consolidation pending | 0B-01; preserve the approved authored owner | The instrument/global relationship requires its own consumer decision |
| APP-17 | Computer-keyboard piano | `process_keyboard_input`, `input.rs` | D (+M) | Eng live notes | Migrate (runtime input) | Phase 9 software-source tests | Hard-coded to channel 1 + focused instrument |
| APP-18 | On-screen keyboard click | `draw_keyboard`, `keyboard.rs::show_keys` | D (+M) | Eng | Migrate | same | — |
| APP-19 | Rack instrument search | `render_instruments_panel` | D | View | Migrate (frontend) | ad | — |
| APP-20 | Open Analyze window (button, Ctrl+Shift+A) | `handle_analyze_shortcut` | D | View | Migrate | ad | — |
| APP-21 | Quit (menu or window close, with unsaved prompt) | `menu_file`, `ui` close handler | D | — | Migrate | ad | — |
| APP-22 | About dialog | `menu_help` | D | — | Migrate | — | — |

## Project, patch, and file workflows

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Blockers / notes |
|---|---|---|---|---|---|---|---|
| PRJ-01 | New project | CAP-0048 | D | — | Migrate | existing | — |
| PRJ-02 | Open project (smart open, bundle) | CAP-0049/0525 | D | — | Migrate | existing | See PRJ-09 |
| PRJ-03 | Open recent (menu, Home) | `project_flow.rs::load_recent_project` | D | Set | Migrate | CAP-0551 | Drops the entry from the list if loading fails |
| PRJ-04 | Clear recent list | `menu_file` | D | Set | Migrate (user settings) | — | — |
| PRJ-05 | Save / Save As | CAP-0050/0051/0527 | D | — | Migrate | existing | — |
| PRJ-06 | Unsaved prompt (Save / Don't Save / Cancel) | `show_unsaved_changes_dialog` | D | — | Migrate | ad | — |
| PRJ-07 | New Patch (reset the active instrument) | `reset_to_new_patch` | D | Sess + Ed | Replace | explicit replace op (0B-20) | B4 |
| PRJ-08 | Open patch file into the active instrument | `dialog_flow.rs` OpenPatch → `load_patch_data` | D | Sess + Ed | Replace | 0B-20; CAP-0524 | B4; also renames the instrument to the patch name |
| PRJ-09 | Patch file opened through Open Project | `dialog_flow.rs` / `load_recent_project` `LoadedFile::Patch` | D | — | Replace | 0B-23 | B5 |
| PRJ-10 | Load built-in patch (dialog, File▸Example Patches, Home) | `show_load_patch_dialog`, `menu_file` | D | Sess + Ed | Replace | one picker (0B-20); CAP-0547 | Two separate built-in pickers |
| PRJ-11 | Save Patch | `dialog_flow.rs` SavePatch | D | file | Migrate (export) | 10D; CAP-0526 | — |
| PRJ-12 | Export WAV (sample rate, bit depth, duration, tail, cancel) | `export_dialog.rs`, `dialog_flow.rs` | D | worker job | Migrate | 10B render job (ADR-0028); CAP-0521 | B6 |
| PRJ-13 | Import sample | `dialog_flow.rs` ImportSample | D | Lib | Migrate | CAP-0522/0546 | ✔undo; B7 |
| PRJ-14 | Startup recovery offer | CAP-0055 | D | — | Migrate | existing | — |
| PRJ-15 | Settings: theme, font, author, directory reset; Save & Close / Close | `dialogs.rs::show_settings_dialog`, `dialog_flow.rs` | D | Set | Replace | settings transaction test | B8 |

## Background workflows (no direct gesture)

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Notes |
|---|---|---|---|---|---|---|---|
| BG-01 | Autosave recovery snapshot (debounced, worker thread) | `autosave_flow.rs::tick/poll` | D | recovery store | Migrate | 10C; STATE-0057 | — |
| BG-02 | Retire recovery snapshot on save/load | `mark_saved` | D | recovery store | Migrate | 10C | — |
| BG-03 | Mod Grid runtime rebuild and send to engine | `engine_events.rs::sync_mod_grid` | D | Song → Eng | Replace (V2 lowering) | — | — |
| BG-04 | Engine events: keyboard mirror, key-range learned, recording preview, recorded notes written into the pattern | `poll_engine_events` | D | Song | Migrate | ADR-0024 take commit | ✔undo; if the pattern was deleted the notes are dropped with an `eprintln` |
| BG-05 | Drain asynchronous audio errors into the log | `poll_engine_events` | D | log | Migrate | observability | — |
| BG-06 | Mirror MCP load/reset into the GUI and mark saved | `drain_mcp_state` | D/mcp | mirrors | Replace | 0B-13 (single document) | — |
| BG-07 | Apply a patch queued by MCP to the active instrument | `drain_mcp_state` | D/mcp | Ed | Replace | CAP-0178 | — |
| BG-08 | MCP auto-layout request (waits for the next Rack frame) | `render_rack_central` | D/mcp | Ed | Replace | — | — |
| BG-09 | Reconcile editors with the session after MCP edits | `reconcile_with_session` | D/mcp | Ed | Replace | ad observes revisions | — |
| BG-10 | Publish GUI layout; answer MCP save-snapshot requests | `write_mcp_layout`, `service_mcp_project_requests` | D/mcp | overlay | Replace | 0B-13: no save-time GUI overlay | — |
| BG-11 | Window title / dirty marker; save geometry and settings on exit | `ui`, `on_exit` | D | Set | Migrate | — | — |
| BG-12 | Analyze render worker poll | `analyze.rs::poll_pending` | D | View | Migrate | — | — |
| BG-13 | V2 per-frame poll (rebuild on edits, auto-leave, MIDI reconnect) | `v2_flow.rs::poll_v2` | L | V2 | Replace | Phase 9 gate tests | — |
| BG-14 | Publish V2 playback status to MCP | `v2_flow.rs::cache_v2_view` | L+mcp | V2 | Migrate | CAP-0564 | — |

## Patch canvas (Rack view)

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Blockers / notes |
|---|---|---|---|---|---|---|---|
| PE-01 | Add module from canvas or module-body context menu | `patch_editor/canvas.rs::bg_context_menu_contents` → `handle_context_add` → `patch_bridge::create_editor_module` | D | Sess + Ed | Migrate | op, including visualizers and monitors | ✔undo (computed by comparing modules before and after) |
| PE-02 | Insert a module into a hovered cable | `handle_context_add(inline_cable)` | D | raw engine commands + Ed | Replace | validated splice op | Sends raw Disconnect/Connect, bypassing session validation; results ignored |
| PE-03 | Quick-add from a port's context menu (auto-connects) | `patch_editor/wiring.rs::draw_port_context_menu` → `handle_quick_add` | D | Sess | Migrate | op | Connect failure only goes to `eprintln` |
| PE-04 | Delete module (header ✕, inline-monitor ✕), rewiring around it | `header.rs`, `ports.rs`, `bypass_and_remove`, `render_rack_central` | D | Sess + Ed | Replace | single-step undo | B9 |
| PE-05 | Connect ports (drag or click-click) | `node_canvas/wiring.rs`, `patch_editor/wiring.rs::handle_port_interactions` | D | Ed + raw `Connect` | Replace | shared validation (0B-24) | GUI checks type and cycles, but an engine refusal is never seen, which can leave a cable that does not exist in the engine (*inf.*; compare the phantom cables in CAP-0129) |
| PE-06 | Delete cable | `canvas.rs` | D | Ed + raw `Disconnect` | Migrate | op | ✔undo |
| PE-07 | Insert signal monitor on a cable | `canvas.rs` → `render_rack_central` | D | Ed + manual instance counter + raw add | Replace | op | B10 |
| PE-08 | Edit a module parameter: knob drag/scroll/double-click reset, sliders, choices, toggles, envelope editor, MSEG editor, sampler sample, Mod Matrix source/destination/amount/enable | `patch_editor/node.rs::draw_module_panel_params`, `widgets/{knob,param_grid,envelope,mseg}.rs` | D | Ed cache → Eng | Migrate | op; one parameter-selector rule (0B-24) | ✔undo (merged within a time window); B11 |
| PE-09 | Remove a Mod Matrix routing | `draw_mod_matrix_grid` | D | as PE-08, plus clears the script | Migrate | composite undo | Four parameter changes plus a script clear; the script clear is not undone (*inf.*) |
| PE-10 | YAMS expression editor (Mod Matrix slot, Script, AudioScript): apply, clear, format, select input, help | `patch_editor/popups.rs::draw_slot_expression_editor` → `session.set/clear_mod_script` | D | Sess | Migrate | op; undo | No undo entry |
| PE-11 | Edit module description | header menu → `popups.rs` → `set_module_description` | D | Sess | Migrate | op; undo | No undo entry |
| PE-12 | Toggle module bypass | `header.rs` → `SetBypass` | D | Ed + Eng | Migrate | op; undo | No undo entry; raw command |
| PE-13 | Reorder effect chain (▲▼) | `header.rs` → `ReorderEffect` | D | Eng | Migrate | op | ✔undo |
| PE-14 | Audio-input module: monitor / record → save as sample | `node.rs` + `render_rack_central` | D | input manager + Lib | Migrate | ADR-0024/0036 | Uses the device selected in the Sample view |
| PE-15 | Move modules (drag, multi-drag, grid snap) | `patch_editor.rs::show` | D | Ed (layout overlay) | Migrate (editor metadata) | layout fx | Not undoable |
| PE-16 | Select (click, Shift/Ctrl, marquee, Esc) and bring to front | `selection.rs`, `canvas.rs` | D | Ed | Migrate (frontend) | — | Whether z-order is saved *(unv.)* |
| PE-17 | Pan, zoom, fit, 1:1 | `scene_canvas.rs` | D | Ed | Migrate (frontend) | 0B-19 | — |
| PE-18 | Auto Layout (toolbar, MCP) | `apply_auto_layout` | D | Ed | Migrate | layout op | Not undoable |
| PE-19 | Copy / cut / paste modules (Ctrl+C/X/V, context menu) | `undo_flow.rs`, `patch_bridge::paste_clipboard_modules` | D | in-memory clipboard + Sess | Replace | undoable op | B12 |
| PE-20 | Module info popup | `header.rs` | D | View | Migrate | — | — |
| PE-21 | Overlays: zones, mod markers, macro rail, automated badge | `patch_editor/analysis.rs`, `canvas.rs` | D | read-only | Migrate | — | — |

## Groups and group templates

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Blockers / notes |
|---|---|---|---|---|---|---|---|
| GRP-01 | Create group from selection | `groups.rs::create_group_from_selection` | D | Ed (overlay) | Migrate | editor-metadata op; fx | No undo; group ID from a local counter |
| GRP-02 | Rename / recolour group | `draw_group_context_menu` | D | Ed | Migrate | fx | No undo |
| GRP-03 | Collapse / expand; move collapsed box | `groups.rs` | D | Ed | Migrate | fx | No undo |
| GRP-04 | Ungroup | `groups.rs::ungroup` | D | Ed | Migrate | — | No undo |
| GRP-05 | Delete group and its members | `groups.rs::delete_group` | D | Ed + Sess | Replace | op; undo | B13 |
| GRP-06 | Expose / hide a group port | `patch_editor/wiring.rs` | D | Ed | Migrate | fx | Results discarded with `let _` |
| GRP-07 | Insert group template (built-in or user list, Browse…) | `dialog_flow.rs`, `patch_bridge::insert_group_template` | D | Sess + Ed | Migrate | CAP-0028/0029/0523 | Whether insertion is undoable *(unv.)*: it happens outside the rack's before/after comparison |
| GRP-08 | Save group as user template | `dialog_flow.rs` SaveGroupTemplate | D | user files | Migrate (10D) | — | If building the template fails, nothing happens and nothing is reported |

## Sequencer view: transport and arrangement

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Blockers / notes |
|---|---|---|---|---|---|---|---|
| SEQ-01 | Play/pause, stop (to cursor, then start), go to start, phrase back/forward | `sequencer/transport.rs` | D | Eng | Migrate (runtime) | Phase 9 | — |
| SEQ-02 | Arm/disarm recording (main and piano-roll buttons), including preview of an unplaced pattern | `sequencer/mod.rs::arm_recording_for_pattern` | D | Eng | Migrate | ADR-0024 | — |
| SEQ-03 | Metronome toggle | `transport.rs` | D | Eng | Migrate | — | Whether it is saved *(unv.)* |
| SEQ-04 | Record quantize cycle; overdub toggle | `transport.rs` | D | View | Migrate (session) | — | — |
| SEQ-05 | Tempo drag; tap tempo | `transport.rs` → `SetTempo` | D | Eng transport only | Replace | single tempo op + fx | B14 |
| SEQ-06 | Time signature popup | `transport.rs` | D | Song | Migrate | — | ✔undo; duplicates APP-07 |
| SEQ-07 | Song repeat | `transport.rs` → `SetRepeat` | D | Eng | Migrate | — | Saved? *(unv.)* |
| SEQ-08 | Loop start / end / clear (ruler menu, LOOP badge) | `arrangement.rs::draw_ruler_context_menu`, `transport.rs` | D | Eng | Migrate | transport-loop fx | No undo |
| SEQ-09 | Click ruler to seek | `draw_arrangement_ruler_strip` | D | Eng | Migrate | — | — |
| SEQ-10 | Tempo map: add, edit, ramp, remove, drag (ruler menu and tempo lane) | `draw_ruler_context_menu`, `draw_arrangement_tempo_lane` | D | Song | Migrate | op | ✔undo |
| SEQ-11 | Sections: create (double-click), move, resize, rename, type, colour, duplicate, 4 bars, delete | `draw_arrangement_section_strip`, `draw_section_context_menu` | D | Song | Migrate | op | ✔undo |
| SEQ-12 | Create pattern and place it (double-click empty area, "New Pattern Here") | `handle_arrangement_pointer`, context menu | D | Song | Migrate | op | ✔undo |
| SEQ-13 | Place an existing pattern | context menu | D | Song | Migrate | op | ✔undo |
| SEQ-14 | Move a placement (time and track) | `handle_arrangement_pointer` | D | Song | Migrate | op | ✔undo; a placement is identified only by (pattern, track, start) |
| SEQ-15 | Resize a placement (length override) | same | D | Song | Migrate | op | ✔undo |
| SEQ-16 | Placement playback mode: Repeat / Clip | context menu | D | Song | Migrate | op | ✔undo |
| SEQ-17 | Set pattern length (value or preset) | `apply_pattern_length` | D | Song | Migrate | op | ✔undo |
| SEQ-18 | Duplicate pattern and place it after | context menu | D | Song | Migrate | op | ✔undo |
| SEQ-19 | Remove placement from timeline | context menu | D | Song | Migrate | op | ✔undo |
| SEQ-20 | Delete pattern (with its placements) | context menu | D | Song | Migrate | op | ✔undo; no confirmation |
| SEQ-21 | Rename pattern (opens the inline editor in the piano roll) | context menu → `commit_pattern_rename` | D | Song | Migrate | op | ✔undo |
| SEQ-22 | Open pattern in the piano roll | double-click / menu | D | View | Migrate | — | — |
| SEQ-23 | Add track (empty-state button, "+ Add Track") | `draw_arrangement`, `draw_arrangement_track_headers` | D | Song | Replace | op; undo | B15 |
| SEQ-24 | Rename track | track headers | D | Song | Migrate | op | ✔undo |
| SEQ-25 | Delete track | track headers | D | Song | Migrate | op | ✔undo |
| SEQ-26 | Assign track instrument | track headers | D | Song | Replace | op; undo | B15 |
| SEQ-27 | Track mute / solo (arrangement) | track headers | D | Song | Replace | op; undo | B15 |
| SEQ-28 | Reorder tracks ▲▼ | track headers | D | Song | Replace | op; undo | B15 |
| SEQ-29 | Track volume, pan, colour, description (properties popup) | track headers | D | Song | Replace | op; undo | B15 (description deliberately has no undo) |
| SEQ-30 | Arrangement view: zoom, Ctrl+scroll, snap, follow, go to playhead, track select/highlight | `draw_arrangement_toolbar` | D | View | Migrate (frontend) | — | — |
| SEQ-31 | Auto-open the pattern playing on the selected track | `sequencer/mod.rs::draw_sequencer_view` | D | View | Migrate | — | — |

## Piano roll (Sequencer bottom panel and Pattern view)

| ID | Operation | Source | Reach | Owner | Disp. | Future check | Notes |
|---|---|---|---|---|---|---|---|
| PR-01 | Draw note (click or drag; Draw tool; length preset; default velocity) | `piano_roll.rs::handle_piano_roll_interaction` | D | Song | Migrate | op | ✔undo |
| PR-02 | Select notes (click, Shift, marquee, Ctrl+A, Esc) | same, `handle_piano_roll_shortcuts` | D | View | Migrate (frontend) | — | B16 |
| PR-03 | Move/transpose by drag; ↑↓ / Shift+↑↓ | same | D | Song | Migrate | op | ✔undo |
| PR-04 | Resize note | same | D | Song | Migrate | op | ✔undo |
| PR-05 | Delete / cut notes | shortcuts | D | Song | Migrate | op | ✔undo; B16 |
| PR-06 | Copy / paste at playhead / duplicate | shortcuts | D | View clipboard + Song | Migrate | op | ✔undo; B16 |
| PR-07 | Velocity: lane click/drag, inspector, Scale | interaction, inspector, toolbar | D | Song | Migrate | op | ✔undo |
| PR-08 | Quantize (with strength), Humanize, Swing | `draw_piano_roll_toolbar` | D | Song | Migrate | op | ✔undo |
| PR-09 | Step entry mode | toolbar, shortcuts | D | Song | Migrate | op | ✔undo; B16 |
| PR-10 | Per-note expression inspector: tie, glide, accent, gate, probability, ghost, vibrato | `draw_piano_roll_selection_inspector` | D | Song | Migrate | op | ✔undo |
| PR-11 | Per-note note-graph binding; jump to Note Grid | inspector | D | Song | Migrate | op | ✔undo |
| PR-12 | Per-note ornament editor | `sequencer/ornament.rs` | D | Song | Migrate | op | ✔undo |
| PR-13 | Automation lanes: pick target, focus lane, add/drag point, curve brush and type, delete point, remove lane | interaction, `draw_automation_target_selector` | D | Song | Migrate | op | ✔undo |
| PR-14 | Mod Grid lane tools: open the graph that writes this target, "New graph + LFO" | `draw_mod_grid_lane_tools`, `quick_assign_mod_grid` | D | Song | Migrate | op | ✔undo |
| PR-15 | Pattern length (bars) | toolbar | D | Song | Migrate | op | ✔undo (on release) |
| PR-16 | Pattern description (Sequencer piano roll only) | toolbar | D | Song | Migrate | — | No undo (intended) |
| PR-17 | Working-instrument selector (preview and colour only) | `draw_pattern_instrument_transport` | D | View | Migrate (frontend) | — | — |
| PR-18 | Mini transport: play pattern (solo or with others), stop, pattern-solo toggle | same | D | Eng | Migrate (runtime) | — | — |
| PR-19 | Toggles: Note FX panel, Ghosts, grid, length preset, zoom, help | toolbar | D | View | Migrate (frontend) | — | — |
| PR-20 | Close piano roll (resets solo/preview) | toolbar | D | View + Eng | Migrate | — | — |

## Tracker, Pattern view, Note FX panel

| ID | Operation | Source | Reach | Owner | Disp. | Notes |
|---|---|---|---|---|---|---|
| TRK-01 | Cursor navigation (arrows, Page, Home/End, click) | `tracker.rs::handle_tracker_keys` | D | View | Migrate | Only acts when no widget has focus |
| TRK-02 | Note entry (piano letters) and delete; voice-lane migration | `edit_voice_cell` | D | Song | Migrate | ✔undo; B16 |
| TRK-03 | Expression cells: number entry, toggle, clear | `edit_expression_cell` | D | Song | Migrate | ✔undo |
| TRK-04 | Ornament cell: open editor, clear | `edit_ornament_cell` | D | Song | Migrate | ✔undo |
| TRK-05 | Note-graph cell: pick, clear | `edit_graph_cell`, `draw_note_graph_popup` | D | Song | Migrate | ✔undo |
| TRK-06 | Automation cell: value entry, delete | `edit_automation_cell` | D | Song | Migrate | ✔undo |
| TRK-07 | + Voice column | `draw_tracker` | D | View | Migrate (frontend) | Not saved *(inf.)* |
| TRK-08 | + Auto column (empty lane) | `draw_tracker` | D | Song | Migrate | ✔undo |
| TRK-09 | Clean empty columns | `clean_empty_columns` | D | Song | Migrate | ✔undo |
| TRK-10 | Cell context menu: delete note, legato, glide, ornament, graph, clear field, clear point, delete lane | `apply_ctx_action` | D | Song | Migrate | ✔undo |
| TRK-11 | Expression/Graph column toggles, zoom, help | `draw_tracker` | D | View | Migrate (frontend) | — |
| PAT-01 | New pattern (browser +) | `pattern_view.rs::draw_pattern_browser` | D | Song | Migrate | ✔undo |
| PAT-02 | Open pattern; search | browser | D | View | Migrate (frontend) | — |
| PAT-03 | Rename / description window | `draw_pattern_edit_window` | D | Song | Migrate | Rename ✔undo; description has none |
| PAT-04 | Duplicate pattern | `draw_browser_row` | D | Song | Migrate | ✔undo |
| PAT-05 | Delete pattern | `draw_browser_row` | D | Song | Migrate | ✔undo; no confirmation |
| PAT-06 | Switch Piano roll / Tracker | `draw_pattern_view` | D | View | Migrate (frontend) | — |
| NFX-01 | Bind / clear the pattern's note graph | `note_fx.rs::draw_note_fx_panel` | D | Song | Migrate | ✔undo |
| NFX-02 | Make unique (fork a shared graph) | same | D | Song | Migrate | ✔undo |
| NFX-03 | Freeze (bake graph or ornaments into notes) | same | D | Song | Migrate | ✔undo; events dropped by overflow are only logged |
| NFX-04 | Jump to Note Grid | same | D | View | Migrate | — |

## Note Grid and Mod Grid

| ID | Operation | Source | Reach | Owner | Disp. | Notes |
|---|---|---|---|---|---|---|
| NG-01 | Graph pool: create, duplicate, rename, recolour, delete (clears pattern bindings) | `note_grid_view.rs::draw_pool_panel` | D | Song | Migrate | ✔undo |
| NG-02 | Graph metadata window | `draw_graph_edit_window` | D | Song | Migrate | Description has no undo |
| NG-03 | Add / remove / connect / disconnect nodes | `apply_graph_edit`, `draw_bg_context_menu` | D | Song | Migrate | ✔undo |
| NG-04 | Edit node settings (ratchet, delay, Euclidean, probability gate, LFOs, step LFO, envelope, scale, chord, strum, arpeggiator…) | `edit_node_config`, `note_fx.rs` editors | D | Song | Migrate | ✔undo (merged per gesture) |
| NG-05 | Note-script node: edit, apply, clear, format, help | `draw_note_script_editor`, `set_note_script` | D | Song | Migrate | Undoability *(unv.)* |
| NG-06 | Node drag; Auto Layout | `draw_graph_canvas` | D | Song (`node_positions`) | Migrate (editor metadata) | Not undoable (intended) |
| NG-07 | Pan, zoom, fit; cancel wire | `scene_canvas.rs` | D | View | Migrate (frontend) | — |
| MG-01 | Graph pool: create, duplicate, rename, delete | `mod_grid_view.rs::draw_pool_panel` | D | Song | Migrate | ✔undo |
| MG-02 | Scope Global / Track; assign tracks | `draw_graph_canvas` | D | Song | Migrate | ✔undo |
| MG-03 | Add / remove / connect / disconnect nodes (LFO, MSEG, envelope follower, Euclidean, random gates, transport, macro, audio tap, MIDI CC, target) | `node_catalog`, `apply_graph_edit` | D | Song | Migrate | ✔undo |
| MG-04 | Edit node settings (module parameters, macro name/value, transport source, CC and channel, tap source, target picker and amount) | `edit_node_body`, `edit_target_body` | D | Song | Migrate | ✔undo; B17 |
| MG-05 | Node drag, Auto Layout, pan/zoom | `draw_graph_canvas` | D | Song / View | Migrate | Layout not undoable |
| MG-06 | Mod Grid CPU readout | toolbar | D (+rt-profiling) | Eng | Migrate (observation) | — |

## Mixer

| ID | Operation | Source | Reach | Owner | Disp. | Notes |
|---|---|---|---|---|---|---|
| MIX-01 | Track volume / pan | `mixer_view.rs::draw_channel_strip` | D | Song | Migrate | ✔undo (per gesture) |
| MIX-02 | Track mute / solo | same | D | Song | Migrate | ✔undo (mute and solo restored together) |
| MIX-03 | Track→return send: level, pre/post, enable | `draw_send_row` | D | Song | Migrate | ✔undo |
| MIX-04 | Create return bus | `apply_mutation` | D | Song + Eng | Migrate | ✔undo; rolled back if the engine refuses |
| MIX-05 | Delete return bus (its inserts are captured for undo) | `apply_mutation` | D | Song + Eng | Migrate | ✔undo; no confirmation |
| MIX-06 | Rename return bus | `draw_return_strip` | D | Song | Migrate | No undo |
| MIX-07 | Return volume, pan, mute, solo | `draw_return_strip` | D | Song | Migrate | ✔undo |
| MIX-08 | Return→return sends | `draw_return_sends` | D | Song | Migrate | ✔undo |
| MIX-09 | Add effect to a return or master chain | `add_effect` | D | Eng chain | Migrate | ✔undo; new instance number = highest existing + 1 (*inf.*: may reuse a deleted effect's number) |
| MIX-10 | Effect: remove, bypass, parameter edit | `draw_effect_module` | D | Eng chain | Migrate | ✔undo; return/master chains cannot be reordered in the GUI |
| MIX-11 | Master volume | `draw_master_strip` | D | Eng | Migrate | ✔undo |
| MIX-12 | Jump to Rack to edit channel inserts | `MixerViewAction::EditChannelFx` | D | View | Migrate | — |

## Sample view, Home, Analyze

| ID | Operation | Source | Reach | Owner | Disp. | Notes |
|---|---|---|---|---|---|---|
| SMP-01 | Select / search samples | `sample_view.rs::draw_sample_view` | D | View | Migrate (frontend) | — |
| SMP-02 | Rename / description | `draw_sample_edit_window` | D | Lib | Migrate | ✔undo |
| SMP-03 | Export sample WAV | `dialog_flow.rs` ExportSample | D | file | Migrate | Always 16-bit; CAP-0520 |
| SMP-04 | Delete sample (blocked while referenced) | sample list | D | Lib | Migrate | ✔undo |
| SMP-05 | Normalize / Reverse | `normalize_sample`, `reverse_sample` | D | Lib | Replace | ✔undo; B18 |
| SMP-06 | Auto-trim | `auto_trim_sample` | D | Lib | Replace | ✔undo; B18 |
| SMP-07 | Root note ±; loop and crop enable/start/end | `draw_properties` | D | Lib | Replace | ✔undo; B18 |
| SMP-08 | Waveform zoom / scroll / fit | toolbar | D | View | Migrate (frontend) | — |
| SMP-09 | Input device select | toolbar | D | View | Migrate → host config | ADR-0036; not saved *(inf.)* |
| SMP-10 | Monitor; record → new sample | `eb.rs` StartMonitoring/StopRecording | D | input manager + Lib | Migrate | ✔undo; ADR-0024/0036 |
| ACT-01 | Home screen actions (6) | `welcome_view.rs::show` | D | — | Migrate | CAP-0546–0551 |
| ACT-02 | Activity log: severity filter, debug, search, autoscroll, expand row, clear | `activity_log_view.rs::show` | D | View / log | Migrate | — |
| ACT-03 | Export activity log | `dialog_flow.rs` | D | file | Migrate | CAP-0519 |
| AN-01 | Analyze: note, velocity, duration, tail, expected note; Re-analyze (worker thread) | `analyze.rs::render_header`, `spawn_render` | D | View + session | Migrate (render/analysis job) | Compare with MCP `analyze_note` (CAP-0074) |
| AN-02 | Pin / Unpin A/B reference | `analyze.rs` | D | View | Migrate | — |
| AN-03 | Copy JSON; Save WAV | `copy_as_json`, `begin_save_wav` | D | file | Migrate | B19 |
| AN-04 | Waveform display mode | `analyze.rs` | D | View | Migrate | — |

## Experimental V2 controls

None of these exist in the default build.

| ID | Operation | Source | Reach | Owner | Disp. | Future check / notes |
|---|---|---|---|---|---|---|
| V2-01 | Enter/leave V2 song playback (stops V1, disconnects/reconnects MIDI) | `v2_flow.rs::toggle_v2` | L | V2 | Replace (bridge goes at cutover) | `gui::egui_backend::v2_flow::` tests; ADR-0077 |
| V2-02 | V2 play / pause / stop | `render_v2_toggle` | L | V2 | Replace | Phase 9 |
| V2-03 | V2 status badge (plan, omissions, session, installation) | `render_v2_badge` | L | V2 | Migrate (observation) | CAP-0564 |
| V2-04 | Run mixed (score plus software keyboards) | `toggle_mixed` | M | V2 | Replace | — |
| V2-05 | Mixed: loop song / leave loop; seek to start | `render_v2_toggle` | M | V2 | Replace | — |
| V2-06 | Mixed: master monitor toggle and level readout | same | M | V2 | Replace | — |
| V2-07 | Mixed: note capture start/stop, take count, discard retained sessions | same | M | V2 | Defer | ADR-0024; the UI itself says song insertion is not available yet |
| V2-08 | Software MIDI CC controller (channel, CC, value, Send) | `v2_flow/controller_input.rs` | M | in-process only | Replace (Phase 11 controller input) | Skips CC 123 |
| V2-09 | ALSA audio input: refresh, select, start input with mixed playback, stop, diagnostics, retained recordings | `v2_flow/native_input.rs` | M + Linux | V2 native input | Defer | ADR-0036; one-second capture, never saved |
| V2-10 | Route keyboard notes into mixed playback | `draw_keyboard`, `process_keyboard_input` | M | V2 | Replace | — |
| V2-11 | MIDI selector locked while V2 is active | `render_midi_status`, `midi_locked_by_v2` | L | V2 | Replace | — |

## Exported but unused GUI code

| ID | Item | Evidence | Disp. |
|---|---|---|---|
| X-01 | `gui::views` (`MasterEffectParams` / `MasterEffectUiState` types and a meters re-export) | No draw function; only re-exported through `app/state.rs` | Remove (0B-15, still pending) |
| X-02 | `dialogs::show_confirm_dialog` | No caller found | Remove |

## Defects found (B1–B26)

These findings need source confirmation or reproduction before a repair claim.
Only a finding that invalidates a relied-on migration guarantee blocks its
consumer; do not treat every inferred observation as a proved defect.

- **B1 (APP-04):** Instrument delete drops the UI copy even when the session refuses the removal, so the GUI and engine can disagree. There is no undo, and tracks keep pointing at the deleted instrument.
- **B2 (APP-06), corrected by the focused read:** the toolbar sends no MaxVoices
  command and saving reads the engine snapshot; the GUI-only edit is not retained
  through that supplier. Unison detune/spread are observed by the command-published
  instrument-snapshot revision, so the original dirty-gap claim is withdrawn.
  MCP volume mirroring while muted is already fixed/tested; the toolbar's own
  changed-and-not-muted condition is a separate remaining source path.
- **B3 (APP-11):** Optimize Project deletes patterns, tracks, instruments and samples with no confirmation, no undo and only `eprintln` output. Undo history pointing at the deleted items is left behind *(inf.)*.
- **B4 (PRJ-07, PRJ-08):** New Patch and Open Patch replace the active instrument's graph with no confirmation and no undo. The undo history is not cleared, so older entries can point at modules that no longer exist *(inf.)*.
- **B5 (PRJ-09):** Opening a patch file through Open Project marks the project saved and adds the patch to the recent-projects list.
- **B6 (PRJ-12):** Export progress converts frames to seconds assuming 48 kHz. Closing the window hides a running export, whose result is not reported until the dialog reopens *(inf.)*.
- **B7 (PRJ-13):** Imported samples are always resampled to a fixed 48 kHz.
- **B8 (PRJ-15):** Settings are saved on every keystroke, so "Close" cannot actually discard anything.
- **B9 (PE-04), suspected:** Deleting a module removes its cables in the editor before the undo entry captures them. The cables are then recorded as separate undo steps in an order that would reconnect them before the module is restored *(inf.)*.
- **B10 (PE-07):** Inserting a signal monitor:
  - assigns the instance number by hand through `counters_lock`;
  - registers a GUI-only descriptor and sends a raw module-add command;
  - records only the removed cable in undo.

  Whether the monitor is saved with the project is unverified.
- **B11 (PE-08), narrowed:** Envelope/MSEG use stable type_id lookup; some sampler/monitor/visualizer values still use display names ("Sample", "Gain", "Trig"). The selected sample's ID is stored through an `f32` and read back with `as u64`. Visualizer parameters such as Gain cannot be edited in the GUI at all.
- **B12 (PE-19):** Cut and paste of modules record no undo entry.
- **B13 (GRP-05):** Deleting a group removes its modules from the editor before the automation guard runs. If the guard then refuses, the GUI and engine disagree. Module state is captured after the removal, so undo has nothing to restore *(inf.)*.
- **B14 (SEQ-05), resolved source boundary:** the transport tempo control writes the engine, not the saved Song default, and has no authored dirty/history effect. Whether it should be a runtime override or an authored edit remains a product/ownership choice; this is not automatically a bug.
- **B15 (SEQ-23, SEQ-26–29):** These arrangement track-header edits have no undo, while the mixer's equivalent edits do. Add Track also discards its result (`let _`).
- **B16 (PR, TRK):** Piano-roll shortcuts (Delete/Backspace, Ctrl+A/C/X/V/D, arrow keys, step-entry letters) are not blocked while a text field has focus. Typing a pattern name with notes selected may delete them *(unv.)*. Step entry and tracker note entry also trigger the computer-keyboard piano *(inf.)*.
- **B17 (MG-04), withdrawn:** the bounded GUI widget admits 0..=127, exactly the validated CC domain. The fallback does not establish a reachable invalid-input defect.
- **B18 (SMP-05–07):** GUI sample edits never resend the sample data to live samplers. MCP destructive sample edits also replace library data without establishing live sampler refresh; see the MCP/source audit. The audible effect is unverified, but the source search found no GUI path.
- **B19 (AN-03):** Analyze's "Save WAV" file dialog is not part of the modal-dialog keyboard gate *(inf.)*.
- **B20 (GRP-06), withdrawn after body inspection:** the boolean means changed/already-present-or-absent, not a discarded error. Layout fingerprints observe actual changes; no undo is supplied.
- **B21 (SMP-03):** Sample export is always 16-bit.
- **B22 (PE-03):** Quick-add connection failures only go to `eprintln`.
- **B23 (PE-02):** Cable splicing sends raw commands and ignores their results.
- **B24 (PE-10, PE-11, PE-12):** Expression edits, module descriptions and bypass toggles have no undo.
- **B25 (APP-07):** Project-info edits have no undo, and the time signature has two paths with different undo behaviour.
- **B26 (missing GUI controls):** The engine has instrument mute/solo, key range and key-range learn, return/master effect reordering, and sample duplicate, but the GUI has no control for any of them. `KeyRangeLearned` events are handled, but nothing in the GUI starts a learn.

## Coverage and runtime limits

The initial read used search/header inspection for several bodies. The
[focused follow-up](phase-00b-gui-followup.md),
[operation-boundary completion](phase-00b-gui-completion.md) and
[final GUI coverage](phase-00b-gui-final-coverage.md) close those source gaps,
including the remaining arrangement/piano-roll/tracker/mixer interaction spans.
Their file/function matrices are the coverage authority. Pure painting/math
helpers are separately classified and are not additional user operations.

No runtime UI or audible-effect reproduction is claimed. The named U/R controls
remain with their owning migration/adapter/history consumers; a source finding
marked inferred does not become a proved defect merely because its body was read.

## Reconciliation

The source-audit document now exists; its earlier absence during concurrent
research is not an outstanding finding. View-local edits need explicit members,
as required by the master plan; the historical app-shortcut table was never an
exhaustive view-action census. Source details left above are assigned to the
focused GUI follow-up rather than declared complete from search hits.

The [focused follow-up](phase-00b-gui-followup.md) owns the later source-path
coverage and additional body-level observations. Its F/T/S/P matrix prevents the
initial row list from being mistaken for complete source inspection. Runtime
unknowns remain named future controls; they are not executed evidence.

The [operation-boundary completion](phase-00b-gui-completion.md) resolves the
V2/helper/group source gaps and corrects repeat-loop persistence and the
expose/hide boolean interpretation. Repeat's GUI flag is not persisted, but its
loop effect is persisted and dirty-observed. The final source coverage record closes the large GUI interaction spans; its
future runtime controls remain distinct from source completeness.
