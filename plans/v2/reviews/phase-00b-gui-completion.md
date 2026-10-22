# Phase 0B: GUI Operation Boundary Completion

Date: 2026-10-21. Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.
Status: focused source investigation; final large-span coverage is separate.

Claude read the previously named interactive helper/V2 scopes without shell,
MCP, file mutation or delegation. This record closes those source questions,
not runtime defect reproductions. Its final coverage section explicitly retains
large interactive spans for the final GUI coverage pass. Codex reconciles the
corrections into the living GUI inspection; fresh Codex semantic review remains
separate from this Claude authoring context.

## 1. Engine trace: metronome and repeat on project replacement (U8)

All three replacement paths go through `project_apply::apply_project` (`project_apply.rs:73`): GUI open, New Project (`project_apply.rs:387-400`) and MCP load (`mcp_bridge.rs:896`). That function sends `Stop`, `SetTempo`, `SetSong`, `SetLoop`, `SetMasterVolume` and `SetGlideTime` (`:87-161`). It never sends `SetMetronome` or `SetRepeat`. The `SetSong` handler only swaps the song and clears preview (`synth_engine.rs:1760-1766`).

| State | Engine handler | On project replacement | Saved | Dirty |
|---|---|---|---|---|
| Metronome | `SetMetronome` sets `click_generator` and the `transport.metronome` atomic (`synth_engine.rs:1844-1847`) | **Kept.** Nothing touches it. | No | No (not in `dirty.rs:159-180`) |
| Repeat | `SetRepeat` → `SequencerEngine::set_repeat_song` (`sequencer_engine.rs:549-558`) writes the single loop region `[0, song_end at toggle time)`, or clears it to 0..0 disabled. It is mirrored by `sync_loop_to_transport` (`synth_engine.rs:2446-2452`). | The engine loop is replaced by the project's loop, or an explicit disabled loop (`project_apply.rs:141-158`). | **Yes, as a plain loop region.** `build_project_from_engine` copies `transport.loop_state()` into `Song.transport_loop` (`project_apply.rs:636-648`). | **Yes.** `global_fingerprint` hashes `loop_state` (`dirty.rs:176-179`). |
| GUI repeat flag | `SequencerViewState::repeat_enabled` (`sequencer/mod.rs:252`) | **Stale.** `SequencerViewState` is built once (`egui_backend.rs:657`) and no load path resets it. | No | — |

What follows from the source:
- Enabling repeat overwrites a user loop, and disabling it clears any user loop. Clearing the loop from the LOOP badge (`transport.rs:446-454`) or the ruler's "Clear loop" (`arrangement.rs:1496-1506`) leaves the repeat icon on.
- After loading a project, the icon can still show ON. The next click then sends `SetRepeat{false}`, which wipes the loaded project's saved loop.
- A reloaded repeat is a fixed loop ending at the old song end. It doesn't follow later arrangement growth.
- The GUI loop markers are mirrored from the engine only while a loop is enabled (`arrangement.rs:466-474`). After loading a project without a loop, the previous project's `loop_start_tick`/`loop_end_tick` stay. "Set loop end here" can then combine with the stale start (`arrangement.rs:1483-1494`) *(inf.)*.

**New defect, metronome leak.** Pressing Play while armed forces the clicks on for the count-in (`synth_engine.rs:1564-1565`). `Stop` restores them from the atomic (`:1602-1604`), but `DisarmRecord` (`:1825-1843`) does not. Both GUI record buttons disarm with `DisarmRecord` (`transport.rs:235`, `piano_roll.rs:1295`). Nothing else turns the clicks off (`:4293-4300`). Result: after a disarm during playback, clicks keep sounding while the metronome indicator reads off. This is traced in source; the audible effect is a future check (R2).

**Reconciled with existing decisions.**
- STATE-0045 already puts `song.transport_loop` in the project document (decided 2026-08-29, `state-ownership.md:90`). The master plan requires persisted loops to be "explicit document objects, not inferred from the current transport" (`master-plan.md:2888-2889`). V1 does infer the loop from `TransportState` at save, and lets repeat write into it.
- Metronome as session/host state matches `master-plan.md:2890-2892`. Whether session state should survive a document replacement is for ADR-0013/10A to decide, not this audit.

## 2. Corrections to earlier rows

| Row / item | Earlier claim | What the source shows |
|---|---|---|
| **SEQ-03/SEQ-07** (follow-up §1) | "Neither is saved or marked dirty" | Metronome: correct. Repeat: the flag isn't saved, but its effect is saved and marks the project dirty (section 1). |
| **SEQ-08** | Owner Eng; no undo | Eng loop, persisted as `Song.transport_loop` (STATE-0045, project document), dirty through `global`. No undo, which is a history gap for authored data. |
| **B20 / GRP-06** | Expose/hide results discarded | **Not a defect.** `expose_port`/`hide_port` return "changed"; `false` only means already present/absent or no such group (`patch_editor.rs:1252-1300`). Hide is disabled while the port has external cables (`wiring.rs:407-420`). Changes mark the project dirty through `layout_fingerprint` (`patch_editor.rs:1598-1629`). No undo. |
| **PE-10** | No undo | Still no undo, but a failed apply is reported: `set_mod_script`/`clear_mod_script` errors go to the status bar (`egui_backend.rs:3261-3272`). Apply is enabled only while the live compile in the matching dialect succeeds (`popups.rs:236-249,358-366`). An empty draft can't be applied; Clear is the only removal path. |
| **PE-11** | No undo | Still none. OK sends `set_module_description(Some(..))`, with empty meaning clear and errors going to status (`popups.rs:119-125`, `egui_backend.rs:3276-3284`). Cancel discards. |
| **PE-09** | Script clear not undone *(inf.)* | **Confirmed.** Removing a routing resets four parameters (undo through the PE-22 snapshot) plus a separate `mod_script_actions` clear that has no undo (`patch_editor.rs:3326-3367`). |
| **PE-19, PE-04, GRP-08/10** | Cut/paste have no undo (B12); template failure not reported | **Wider than that: content is lost.**<br>• `extract_module_states` (`patch_editor.rs:2369-2388`) and `build_group_template` (`:1066-1146`) build modules from the editor's `param_values` cache, with `description: String::new()` and empty `scripts`.<br>• So copy, cut, paste, delete-undo capture (`egui_backend.rs:3317`) and templates all drop module descriptions and YAMS scripts.<br>• Mod Matrix addresses live in `slot_addrs`, not in `param_values`, which holds only the legacy index (`module_panel.rs:31-35`), so they are likely lost too *(inf.)*.<br>• Paste looks parameters up by `type_id`, then display name (`patch_bridge.rs:334-357`), so the key format isn't the problem. |
| **PR-06** | Copy/paste ✔undo | Undo is right, but `copy_selected_notes` captures only offset, pitch, velocity and duration (`sequencer/mod.rs:1201-1244`). Paste therefore drops legato, glide, expression, ornament, note-graph binding and lane (`:1247-1284`). |
| **PAT-05** | Delete with undo, no confirmation | It also closes the piano roll but doesn't send `SetSoloPattern(None)`/`SetPreviewPattern(None)` (`pattern_view.rs:385-406`). Every other close path does (`:166-168,242-245`; `sequencer/mod.rs:1454-1457`). |
| **APP-18** | On-screen keyboard click | Dragging across keys adds a note-on for each new key with no note-off; all notes release together on pointer-up (`keyboard.rs:525-546`). Velocity is fixed at 0.8. `KeyboardEvent::octave_change` is never set (dead field). |
| **ACT-02/03** | Activity log | Clear empties the shared `ActivityLog` with no confirmation (`activity_log_view.rs:210-213`). Export writes the whole unfiltered buffer (`format_export`, `:148-160`). Rows expand by the stable `LogEntry::seq`. |
| **PE-16** | Selection | Click or drag-start selects (Shift/Ctrl toggles) and brings the card to front (`selection.rs:38-57`). Marquee selects, Shift adds (`canvas.rs:44-109`). An empty click deselects; Esc cancels interactions and menus (`canvas.rs:128-168`). Esc is read without a focus gate, which is harmless. |
| **PE-05** | Wiring | `open_patch_connection` (`patch_editor.rs:2287-2311`) checks distinct modules, opposite directions, `can_drive` and no cycle. It does **not** check whether the input is already occupied. The commit sends a raw `Connect` and ignores its result (`egui_backend.rs:3351-3366`). A click-to-click wire stays pending until it's completed or Esc is pressed (`node_canvas/wiring.rs:98-111`). |
| **NG-10** | `script_editor.rs` not read | Now read: it is purely presentational and owns no mutation. |
| **APP-01** | View | Confirmed. `AppView` derives serde (`app/state.rs:12`), but `active_view` is never persisted. |

## 3. Added operation rows

| ID | Operation | Source | Reach | Owner | Undo / dirty / saved | Notes · pending decision |
|---|---|---|---|---|---|---|
| PE-27 | Effect-chain auto-realign when the chain order changes (same set) | `PatchEditor::realign_effect_chain_if_changed` → `align_effect_chain` (`patch_editor.rs:2406-2424, 2508-2549`) | D | Ed positions | No undo; layout dirty; saved | Triggered by PE-13 reorder, undo/redo or MCP. Whether undoing a reorder restores the card positions is R9. · ADR-0018 |
| PE-28 | Mod Matrix attachment auto-stack | `realign_mod_matrix_attachments_if_changed` → `align_mod_matrix_attachments` (`:2468-2504`) | D | Ed positions | No undo; layout dirty; saved | Fires on slot edits and on cable or module add/remove. The anchor is the "first" Mod Matrix in `HashMap` order, so it is nondeterministic with two or more *(inf.)*. · ADR-0018 |
| GRP-11 | Re-parent on drag-stop: module or selection joins the group under its centre, or leaves its group | `PatchEditor::handle_module_interaction` (`selection.rs:64-96`), `remove_from_group`, `add_module_to_group` | D | Ed groups | No undo; dirty via fingerprint; saved | Emptying a group deletes it (`groups.rs:75-87`). With overlapping frames, the first match in `HashMap` order wins *(inf.)*. |
| GRP-12 | Auto-expose group ports when a cable crosses the group boundary | `add_connection` → `ensure_exposed_for_connection` (`patch_editor.rs:1437-1443, 1322-1344`) | D | Ed groups | Side effect of PE-05; dirty; saved | Whether undoing the cable removes the exposed port is R10 *(inf.)*. |
| GRP-02′ | Group rename and colour | `draw_group_context_menu` (`groups.rs:669-797`) | D | Ed | No undo; dirty; saved | Rename commits on lost focus or any Enter press (`:721`, not tied to the field's focus). An empty or whitespace name silently keeps the old one. The colour picker allows alpha (`#RRGGBBAA`); Clear sets `None`. |
| GRP-03′ | Collapse/expand; move a collapsed box | `handle_group_interactions` (`:593-667`), `draw_collapsed_groups` (`:399-591`), `move_collapsed_group` (`:173-189`) | D | Ed | No undo; dirty | Collapse via the icon or a double-click on the frame, which sets `position = rect.min`. Expand via + or a double-click on the box. Moving the box moves its members, snapped to the grid on release. |
| GRP-05′ | Delete group: two entry points | Collapsed-box ✕ (`groups.rs:498-502,566-569`); menu (`:756-759,784-786`) | D | Ed + Sess | B13 | No confirmation on either. |
| PE-10′ | Expression editor: Select input (splices `src` binding plus variable at the caret), Format, Apply (keeps the window open), Clear, Close, Help | `draw_slot_expression_editor` (`popups.rs:147-402`); `insert_module_source`, `draw_select_input_menu` (`patch_editor.rs:3489-3590`) | D | Sess | No undo; failure goes to status | Covers the Mod Matrix, Script and AudioScript dialects. |
| PAT-07 | Pattern edit window | `draw_pattern_edit_window` (`pattern_view.rs:414-478`), `commit_pattern_rename`, `commit_pattern_description` (`sequencer/mod.rs:574-613`) | D | Song | Rename: undo, commits on defocus or close, empty refused. Description: written per keystroke, no undo. | Refines PAT-03. |
| PR-12′ | Ornament popup | `draw_ornament_popup`, `draw_ornament_editor` (`ornament.rs:32-133`) | D | Song | Live write on every change; one `SetNoteOrnament` undo, only when closed with ✕ | R11. Presets: Flam/Drag/Ruff/Roll/Grace. |
| SET-02 | Settings… reloads settings from disk; Clear Recent saves | `menu_file` (`egui_backend.rs:2386-2391, 2307-2311`); `AppSettings::load`/`save` (`io/settings.rs:100-133`) | D | `AppSettings` | — | If the read fails, the in-memory settings are replaced with defaults plus a warning *(inf. consequence)*. A failed save only goes to `eprintln`. · 0B-16 |
| BG-19 | What survives a project replacement | `apply_project` (`project_apply.rs:73-161`), plus `SequencerViewState` and `PatternViewState` never being reset | D | Eng atomic; View | — | Survive: metronome, repeat flag, stale loop markers, `opened_pattern`, `selected_track`, `selected_section`, edit buffers, note clipboard, the open ornament or note-graph edit, record quantize/overdub. · 0B-23, ADR-0014 |
| V2-03′ | V2 badge plus MCP publication | `render_v2_badge` (`v2_flow.rs:436-492`); `cache_v2_view` (`:96-111`) | L(+mcp) | V2 | — | A repeated publication failure is reported once. |
| V2-07′ | Retained-session discard, capture toggle, take count | `render_v2_toggle` (`v2_flow.rs:290-298, 376-392`) | M | V2 | — | Discard shows whenever retained results exist, including back in V1 (it renders before the active check). This matches the completion register's "closed session results remain inspectable". A refused capture is shown as a one-frame label. |
| V2-08′ | Software CC | `InputControl::show` (`controller_input.rs:18-75`); `render_software_controller` (`:79-93`) | M | Process-local `InputControl` → `SongSwitch::mixed_control_change` | Not saved (by design) | Channel 1–16 through `MidiChannel::new`. Skips CC 123. Sends on Send or a value change, never on a selection change. Matches ADR-0100. |
| V2-09′ | Native input | `render_native_input`, `InputSelection::{refresh, choose}`, `prepare_native_input`, `enter_input` (`native_input.rs:26-60,127-141,156-299`) | M+Linux | `SongSwitch` native custodian (ADR-0098) | Not saved | MIDI is suspended before V1 is silenced and restored on any failure. Selection holds the actual device handle; Refresh invalidates it. A top-bar "needs attention" label (`:156-171`). Matches the native-input-gui-frame record. |
| V2-10′ | Keyboard routing | `egui_backend.rs:1941-1972, 2006-2052` | L/M | V2 or Eng | — | Mixed mode routes both keyboards to `mixed_note`, and releases held notes on lost focus or a modal. **Song-only V2 still sends V1 notes** (R1). |

## 4. Reconciled with the V2 ADRs and qualification records

- **V2-01/02/11 match ADR-0077:**
  - Decision 1 (feature gate): `v2_flow` is `#[cfg(feature = "v2-lowering")]`.
  - Decision 2 (enter/leave stops and resets V1): `silence_v1` sends Stop plus ResetDsp, and `leave_v2` keeps V2 if that fails.
  - Decision 5 (MIDI): MIDI disconnects first and reconnects only once `is_released()`; the selector is locked until then.
- **V2-04 matches ADR-0088.** Mixed playback is a separately selected route: "Leave the current V2 route before entering mixed playback" (`v2_flow.rs:223-226`).
- **V2-09 matches ADR-0098** and the `phase-9-autonomous-completion.md` native-input-gui-frame and verification records: handle-based selection, refusal kept for retry, independent stop, one-second capture, not saved.
- **V2-08 matches ADR-0100.** It is a bounded software CC lane, process-local and not saved.
- **No V2 row contradicts an accepted record.** The one open runtime question is R1.

## 5. Runtime unknowns: future checks and owners (not proven defects)

| # | Check | Owner |
|---|---|---|
| R1 | In song-only V2, are V1 note-ons from either keyboard processed or queued, and do they leak after leaving V2? (`leave_v2` resets V1 DSP first.) | Phase 9 `gui::egui_backend::v2_flow::` suite / ADR-0077 |
| R2 | Metronome off → arm → play → disarm while playing: are clicks still audible? | ADR-0024 / recording spec count-in; 10E |
| R3 | Load project B while repeat is on in A: icon state and loop survival; the next click wipes B's loop. | 0B-23; STATE-0045 / ADR-0013 |
| R4 | Stale `SequencerViewState` IDs after replacement (`opened_pattern` etc.) resolving to a different entity in B | 0B-23; ADR-0014 |
| R5 | Deleting a pattern that is being previewed or soloed: engine behaviour with the missing id | 10B operation test |
| R6 | Round-trip fixture for copy/paste, delete-undo and templates with a Mod Matrix (addresses), scripts, descriptions and sample IDs | 0B-20 / 0B-24; 10C |
| R7 | Overlapping group frames and two-Mod-Matrix anchors: does the outcome depend on `HashMap` order? | ADR-0018; 10C |
| R8 | Knob wheel and double-click edits inside `any_dragged` editors: one undo entry per frame? (Extends U4.) | 10C |
| R9 | Does undoing a reorder restore the auto-realigned card positions? | 10C |
| R10 | Is an auto-exposed port removed when its cable is undone? | 10C |
| R11 | Ornament popup open across note deletion or project replacement: stray undo entry or write | 10C |
| R12 | Audible note build-up from dragging across on-screen keys | Phase 11 adapter test |
| R13 | Settings reload with a corrupt file, followed by a live change, overwrites the file with defaults | 0B-16 settings transaction |

U1–U6 and U9–U11 from the follow-up are unchanged.

## 6. Coverage checklist (requested scopes)

**F** means every non-test line was read; combined spans are noted where earlier reads count.

| File | Status | User operations found |
|---|---|---|
| `egui_backend/v2_flow.rs` | F (tests too) | V2-01…07, V2-03, BG-13/14 |
| `v2_flow/controller_input.rs` | F | V2-08 |
| `v2_flow/native_input.rs` | F (tests too) | V2-09 |
| `egui_backend.rs` V2 call sites | F at `:1941-2052, 3778-3792`; `:1055, 1146, 4201` are call-only lines | V2-10, V2-11 |
| `egui_backend.rs` 1–684, 2255–2459 | F (closes earlier gaps) | APP-12 startup auto-connect, menu_file/edit/help, SET-02. The comment at `:592-605` (startup patch) is stale. |
| `script_editor.rs` | F | None (caller-owned text, view-only Help) |
| `node_canvas/{mod, wiring}.rs` | F | None (generic FSM; validator and commit are the caller's) |
| `patch_editor.rs` | F (this pass plus earlier spans) | PE-05, PE-09, PE-15, PE-16, PE-17, PE-27, PE-28, GRP-12, template/clipboard builders |
| `patch_editor/{selection, wiring, popups, canvas, ports, groups}.rs` | F | PE-01/03/06/07/10/11/16/20, GRP-01…06, GRP-11 |
| `widgets/module_port.rs` | 76–184 read | Port column; the response goes to the caller |
| `widgets/port.rs` | Only `show`'s sense line read | `Sense::click_and_drag` → caller |
| `keyboard.rs` | F | APP-18 |
| `activity_log_view.rs` | F | ACT-02/03 |
| `app/{mod, state}.rs`, `gui/mod.rs` | F | None |
| `pattern_view.rs` | F | PAT-01…07 |
| `sequencer/{mod, ornament}.rs` | F | PR-06, PR-12, SEQ-02, SEQ-31, PR-17 |
| `list_panel.rs`, `module_panel.rs`, `panels/{mod, meters}.rs` | F | None (presentational/state) |
| `scene_canvas.rs`, `toolbar.rs` | F | PE-17/NG-07 camera; none |
| `widgets/{knob, controls}.rs` | F | None of their own; all callers compare values or read `dragged()`, so the Knob's missing `mark_changed` loses no edit |

**Not covered by this particular focused read (final GUI coverage owns remaining interactive boundaries):**
- `patch_editor/{analysis, tests}.rs`; `auto_layout.rs` algorithm bodies; `clipboard.rs`; `views/*`.
- `widgets/{cable, frame, meter, mod, scope, spectrum, tooltip, waveform}.rs`, and the rest of `port.rs`.
- The large untouched spans of `arrangement.rs`, `piano_roll.rs`, `tracker.rs` and `mixer_view.rs` 441–940; `transport.rs` 110–290; `analyze.rs` 1400+.
- The internals of `crate::lowering::app::SongSwitch`, which is not GUI code.

Within this focused scope, no remaining user operation was identified. This is
not a completeness claim for the large GUI spans listed above.

## Final source reconciliation

The [final coverage pass](phase-00b-gui-final-coverage.md) reads/classifies the
remaining interactive spans listed in section 6. It adds note audition and
corrects preview-delete behavior through the next-frame guards. The earlier
unread list records this intermediate pass's method limit, not current remaining
GUI source work. Runtime U/R checks remain open with their named consumers.
