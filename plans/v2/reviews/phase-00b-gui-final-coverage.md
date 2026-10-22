# Phase 0B: Final GUI Source Coverage

Date: 2026-10-21. Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.
Status: source-operation census complete; runtime checks and product choices remain open.

Claude used Read/Grep/Glob only, without mutation, shell, MCP or delegation.
Codex confirms no production GUI source changed during the investigations.
Together with the initial/focused/helper reads, this pass covers the remaining
interactive source boundaries. Pure painting/math/preset data are explicitly
classified separately; a search hit is not substituted for an interactive-body
read. Source findings remain source observations or marked inference, never
executed V2 migration or audible-behavior evidence.

Independent semantic review of these Claude-authored findings is a separate
fresh Codex read. The source completeness claim does not accept a capability
removal, phase exit or the not-yet-implemented canonical contracts.

### 1. Checklist by remaining file and function group

Status key: **F** means every non-test line has now been read (this pass plus earlier spans). **C** means classified as pure or presentational from a function inventory, not read line by line.

| File · function group | Status | Operation labels covered | Notes |
|---|---|---|---|
| **sequencer/arrangement.rs** | F (1–3360; tests from 3362) | | |
| `edit_sections`, `record_created_pattern`, `record_placement`, `apply_pattern_length` | F | SEQ-11/12/13/17/18 (undo capture) | `apply_pattern_length` pushes only on a real change |
| `collect_arrangement_data`, `ArrangementCoords`, `tempo_lane_range` | F | — | Pure |
| `draw_arrangement_toolbar` | F | SEQ-30 | |
| `draw_arrangement` | F | SEQ-08 (loop mirror `:466-474`), SEQ-23 (empty-state Add Track `:493`), SEQ-30 (follow, scroll-away) | |
| `draw_arrangement_section_strip`, `draw_section_context_menu` | F | SEQ-11 | Changing the type also resets the colour to the type's default (`:1237-1239`) |
| `draw_arrangement_ruler_strip`, `draw_ruler_context_menu` | F | SEQ-09, SEQ-08, SEQ-10 | N19, N22 |
| `handle_arrangement_pointer` | F | SEQ-12, SEQ-22, SEQ-14, SEQ-15, SEQ-30 (Ctrl+scroll, highlight) | N28 |
| `draw_arrangement_tempo_lane` | F | SEQ-10 (double-click/right-click add, handle drag `MoveTempo`, ramp, remove) | |
| `draw_arrangement_context_menu` | F | SEQ-12/13/16/17/18/19/20/21/22 | N18 |
| `draw_arrangement_track_headers` | F | SEQ-23 to SEQ-29, SEQ-30 (select) | N27 |
| grid lines, track rows, placements, loop markers, playhead | F | — | Painting only |
| **sequencer/piano_roll.rs** | F (all 4261 lines) | | |
| `collect_piano_roll_data`, `displayed_automation_targets`, `note_at_pos`, `has_note_at`, velocity helpers, `PianoRollCoords` | F | — | Pure |
| expression helpers, `draw_piano_roll_selection_inspector` | F | PR-07, PR-10, PR-11, PR-12 | N22, N23 |
| `draw_automation_target_selector` | F | PR-13 (also used by TRK-08) | Module-target identity is already inventoried (`inventories/identities.md`) |
| `draw_pattern_instrument_transport` | F | PR-17, PR-18, SEQ-02 | N25 |
| `draw_mod_grid_lane_tools`, `mod_target_matches`, `quick_assign_mod_grid` | F | PR-14 | N24 |
| `draw_piano_roll`, keyboard gutter, ruler strip, `draw_piano_roll_grid` | F | PR-09 (banner), PR-19 (Ctrl / Ctrl+Shift scroll zoom, scroll-away) | The PR ruler has no seek |
| `handle_piano_roll_shortcuts` | F | PR-02, 03, 05, 06, 09 | B16 unchanged |
| `draw_piano_roll_toolbar` | F | SEQ-21 (inline rename), PR-16, PR-15, PR-19, PR-01 (tool, default velocity, length), PR-08, PR-07 (Scale), PR-09, PR-20, PR-13 (curve brush) | N22 |
| `handle_piano_roll_interaction` | F | PR-21, PR-22, PR-01 to PR-04, PR-07, PR-13, **PR-23** | N20, N21 |
| **sequencer/tracker.rs** | F (all; tests from 2563) | | |
| view adapter, `TrackerColors`, `compute_np_stages`, graph-pool helpers, `display_lanes`, `assign_voice_lanes`, `sample_at`, `draw_note_cell` | F | — | Pure; the note-processing columns are read-only |
| `handle_tracker_keys` | F | TRK-01 | |
| `edit_voice_cell`, `edit_ornament_cell`, `edit_graph_cell`, `edit_expression_cell`, `edit_automation_cell`, `accumulate_digit_buffer`, `set_expr_field` | F | TRK-02, 04, 05, 03, 06 | N26; B16 (focus gate but no modal gate) unchanged |
| `clean_empty_columns`, `push_actions` | F | TRK-09 | |
| `draw_tracker`, `draw_note_graph_popup`, `apply_ctx_action` | F | TRK-01, 05, 07, 08, 10, 11; PR-13, 17, 18 | |
| **mixer_view.rs 1–940** (940–1468 read earlier; tests from 1470) | F | | |
| `draw_mixer_view` | F | MIX-04, MIX-12 | |
| `collect_snapshot`, `smoothed`, `draw_meter_bar`, `vertical_fader`, `strip_card`, `center_pad`, `cached_descriptor` | F | — | Pure or painting |
| `draw_channel_strip` | F | MIX-01, 02, 03, 12 | |
| track-send and return-send helpers | F | MIX-03, MIX-08 | Level 0 deletes the send; undo restores it, flags included |
| `track_toggle_changes`, `return_toggle_changes` | F | MIX-02, MIX-07 | |
| **sequencer/transport.rs** (1–484) | F | SEQ-01 (start, phrase ◀◀/▶▶ with Shift = bar, play/pause, stop to cursor), SEQ-02, 03, 04 | `draw_ruler_labels` only paints |
| **analyze.rs 1380–2134** | F | AN-05 | Palette, painting, tooltips. The info popups from `pane_title_with_info` are view-only. |
| **patch_editor/analysis.rs** | F | PE-21 markers, PE-10′ loop warning | Read-only; its caches are view-local memos |
| **clipboard.rs** | F | PE-19 | In-memory container with no serialization. Content loss happens upstream (completion's PE-19 row). |
| **views/{master_effects, meters}.rs** | F | X-01 confirmed | Types and re-export only |
| **sample_view.rs 1–173, 610–1201** | F | SMP-05, 06, 07 (**SMP-07′**), 08 | Plain wheel zooms and drag scrolls |
| **instrument_rack.rs** (remainder) | F | APP-05/06 settings snapshot | The snapshot includes `solo`/`muted`; this stays under STATE-0061 and U9 |
| widgets/cable.rs | F | PE-02, 06, 07 hit tests (caller) | |
| widgets/frame.rs | F | caller | The header returns its title response to the caller |
| widgets/module_port.rs | F | PE-05 (caller) | `on_port` callback |
| widgets/port.rs | F | PE-05 | `can_drive` delegates to `synth_core` |
| widgets/waveform.rs | F | PE-25 (caller) | |
| widgets/envelope.rs 1–95 | F | — | `draw_adsr_curve` is hover-only |
| widgets/{meter, scope, spectrum, tooltip}.rs | C | — | Only `Sense::hover` (grep) |
| widgets/mseg.rs helpers outside `show` | C | PE-24 (`show` read earlier) | Pure geometry and drag maths |
| auto_layout.rs algorithm bodies | C | PE-18′ (caller read) | Pure: slices in, `LayoutResult` out |
| theme.rs 220–837 | C | SET-01 (`apply` read earlier) | Constants and preset tables |
| `undo.rs` 960–1200 (non-GUI helpers) | F | MIX and SMP ✔undo confirmed | `DragCoalescer` starts tracking only on `changed()` (`undo.rs:1039-1047`) |

### 2. New operation rows

| ID | Operation | Source | Reach | Owner | Undo / dirty / saved | Notes |
|---|---|---|---|---|---|---|
| PR-23 | Note audition on note click, Draw click, step entry and tracker note entry | `sequencer/mod.rs::preview_note` (`:1014-1017`), called at `piano_roll.rs:3772, 3812, 2960` and `tracker.rs:1061` | D | Eng live notes | — | Sends `NoteOn` then `NoteOff` straight away, on CH1 with `instrument_id: None` (`crates/synth_engine/src/synth_engine.rs:425-431`). N25. |
| SMP-07′ | Loop crossfade (0–4096 frames) | `sample_view.rs:995-1009` | D | Lib | ✔undo, one entry per drag | Extends SMP-07 |

### 3. New and corrected source findings

| # | Row | Finding |
|---|---|---|
| N18 | SEQ-20 vs PAT-05 | **Refines the completion.** Arrangement "Delete Pattern" also sends no `SetSoloPattern(None)` or `SetPreviewPattern(None)` itself (`arrangement.rs:2792-2816`). It leaves `opened_pattern` set, though, so the next-frame "truly gone" guard sends both (`sequencer/mod.rs:1466-1474`; Pattern view `pattern_view.rs:164-169`). PAT-05 is the only path that defeats this guard, because it clears `opened_pattern` first (`pattern_view.rs:403-405`). R5 still applies. |
| N19 | SEQ-08 | "Set loop start/end here" sends `SetLoop` only when both markers exist and are ordered (`arrangement.rs:1470-1495`). Otherwise the marker is view-only and not saved. While an engine loop is enabled, the mirror at `:466-474` overwrites both markers every frame, so a refused set silently reverts *(inf.)*. This adds to the completion's stale-marker finding. |
| N20 | PR-03 | A body drag moves only the grabbed note. Moving the whole selection is keyboard-only (↑↓) (`piano_roll.rs:3933-3945, 4087-4117`). |
| N21 | PR-03 | At drag start, an open-ended note gets a fixed duration with no undo entry, even if the note never moves (`piano_roll.rs:3920-3929`). Undoing the move doesn't make it open-ended again. |
| N22 | PR-07, PR-10, PR-15, SEQ-10 | **Undo baselines captured on focus can record values that were never written** *(inf.)*. These controls snapshot on `gained_focus` and push on `lost_focus` by comparing the displayed value, not the song. Affected cases: <br>• Velocity inspector on a mixed or rounded selection (`piano_roll.rs:406-438`).<br>• Glide From/Time, mixed values or a pitch source (`:542-584`).<br>• Pattern length that isn't a whole number of bars: the floor is shown and the guard covers only the write (`:3113-3139`).<br>• Ruler tempo-point editor on an empty tick: the entry is old `None`, new `Some` (`arrangement.rs:1557-1582`).<br>Redoing such an entry applies a change that never happened. The expression fields (`finish_expression_drag`, `:294-318`) and the mixer/sample coalescer don't have this problem. |
| N23 | PR-10 | Editing a glide's Time, From or Stepped turns an absolute `GlideFrom::Pitch` source (set by MCP) into relative −2 st (`piano_roll.rs:515-518, 554-561, 594-613`). With several notes selected, the first note's values are written to every gliding note; the code comments document this. |
| N24 | PR-14 | Mod Grid quick-assign discards the results of `try_insert_node` and `try_connect`, then pushes `SetModGraph` for whatever was actually built (`piano_roll.rs:1563-1593`). This is the same class as NG-05. |
| N25 | PR-23 | The working-instrument tooltip says the selector controls "note colour and preview" (`piano_roll.rs:1176-1180`). Audition actually goes to CH1 with `instrument_id: None`. `PlayPattern` does use the selector. Which instrument sounds, and whether V2 song-only or mixed playback receives the note, wasn't executed (extends R1). |
| N26 | TRK-03, TRK-06 | Tracker number entry:<br>• Automation cells take raw 0–1 and silently clamp, so "50" becomes 1.0 (`tracker.rs:1137`). Expression cells use ×100 instead (`:1206-1217`).<br>• A buffer that won't parse is dropped on Enter with no feedback (`:1134-1135, 1308-1309`).<br>• Delete or Enter on a field that is already unset or unchanged pushes a no-op undo entry (`:1265-1305, 1149-1166`). |
| N27 | B15 confirmed | Arrangement track headers write instrument, mute, solo, reorder, volume, pan, colour and description with no undo (`arrangement.rs:3094-3330`). Mute and solo use the same `toggle_*` functions as the mixer. Those toggles clear each other, and the mixer records both changes (`mixer_view.rs:481-506`), so an arrangement solo can unmute a track with no history. Add Track discards its result at `:493` and `:3356`. Track and pattern deletes ask for no confirmation. Solo ownership stays with STATE-0061/0063/0064 and U9. |
| N28 | SEQ-15, SEQ-14 | Resize pushes `SetPlacementLength` without checking the result of `set_placement_length` (`arrangement.rs:2106-2118`). The move ghost takes its length from the pattern's first placement (`:2161`), which is visual only. |
| N29 | — | No other new defects in mixer 1–940, transport, Analyze panes, analysis, clipboard, views or widgets. |

All of these describe **current partial effects**. Whether these operations must become atomic or undoable belongs to the 10B/10C operation contracts; this read doesn't decide it.

### 4. Runtime future checks (not proven defects)

| # | Check | Owner |
|---|---|---|
| R14 | Do focus-only interactions in N22 push entries, and does redo apply the unwritten value? (Shares egui focus semantics with U1.) | 10C |
| R15 | Drag an open-ended note without moving it, then undo: is it still open-ended? (N21) | 10C |
| R16 | Which instrument sounds when auditioning; does the note reach V1 while V2 is active? (N25, R1) | Phase 9 `v2_flow::` / Phase 11 adapter |
| R17 | Glide edit on an absolute-pitch source set by MCP: parity check (N23) | 10B par |
| R18 | Tracker entry of "50" on an automation cell; no-op entries (N26) | Phase 11 adapter / 10C |
| R19 | Single-sided or inverted ruler loop set, with the engine loop enabled and disabled (N19) | 0B-23 / STATE-0045 fixture (with R3) |
| R20 | Quick-assign when insertion partly fails (N24) | 10B op |

### 5. Coverage confirmation

- **Every GUI file with input, menu, context, drag or action behaviour has now been read in full.** No user-operation boundary remains uninspected.
- **Classified rather than read line by line, none of which owns an operation:**
  - `auto_layout.rs` algorithm bodies, `theme.rs` constants, `widgets/{meter, scope, spectrum, tooltip}.rs` and `mseg.rs` maths: all pure or hover-only, as section 1 shows.
  - `patch_editor/tests.rs`: test code only.
- **Outside GUI scope:** `SongSwitch` internals, and engine handlers beyond the spans already traced.
- **Decisions left as they were:**
  - Kept: focus as EditorMetadata (STATE-0004), octave as user settings (STATE-0008), solo as runtime session (STATE-0061/0063/0064).
  - Product breaks such as B14 tempo ownership and APP-16 glide stay pending. I authored no new policy.
