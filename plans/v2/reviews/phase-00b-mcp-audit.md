# Phase 0B: MCP Source Inspection

Date: 2026-10-21. Status: **Source classification; not migration verification**.
Source: `064cd8bc337589ffe49dd52f625448cac4a03759`.

Claude read the remaining handlers, concrete bridge implementations and inherited
trait defaults in a read-only invocation without delegation. Codex reconciled the
result with the current registry/ledger and existing loop/dirty/save tests. This
is authoring investigation, separate from the final independent review.
No MCP call or physical collection was performed. Source findings below are not
reproduced failures. Named tests constrain a claim only when actually executed
and only to their assertions.

The 200 tools in these tables together with the twenty MCP rows inspected before
this pass cover all 220 registered names. The existing dated inspections remain
the evidence for those twenty. Reconcile by names with
`scripts/check_capability_coverage.py`, not by adding overlapping table counts.
The current ledger retains each tool's stable CAP identifier. The two specialized
sampler replacement proposals remain Investigating until decision 0B-26; the V2
observation capability remains Migrate, with its later wire consolidation only a
proposal under 0B-24. No API removal is implemented or approved here.

Registration facts: the ten tool routers are composed by the server, the shipping
HTTP/stdio launch paths do not select a tool filter, and preview has an explicit
batch refusal. Handler reachability does not prove successful device access or
V2 support. The current census reports 72 read / 97 mutating / 51 destructive
annotations. These annotations describe declared metadata, not verified effects
or authorization. The concrete discrepancies below must not be treated as a
sound access-control policy.

## Abbreviations and shared behaviour

Handlers live in `crates/synth_mcp/src/server/tools/<file>.rs` and bridges in `crates/pertylizer/src/mcp_bridge/<file>.rs`. "default" means the trait default in `crates/synth_mcp/src/bridge.rs`. In the tables, `name/` means that file and `name.rs:N` is a bridge line; handler line numbers appear only for the discovery tools. Numbers in parentheses are CAP IDs.

**Effect classes:** R = document read, M = mutation, J = job (offline render), S = session, Sv = service.

**Shared behaviour, cited by tag in the tables:**

- **L1 – engine-mirror writes.** Changes go through `SynthSession` and are queued as engine commands. The control mirror publishes at submission before the ring push, not audio application; even a failed push can leave requested mirror state. Error propagation depends on the specific helper: several paths return CommandSendFailed, others translate/discard errors, and clear_graph logs failed removals but returns Ok after retaining their registry entries. No synchronous audio admission verdict is established.
- **L2 – song writes.** One `SharedSong` write guard per call. Any mutable access bumps the song revision and republishes the song, including a `*_mut` lookup that then fails (`shared_song.rs:91-108`).
- **L3 – array tools.** One result per item, in request order. Earlier items are never rolled back. Pre-flight validation rejects the whole call at the first bad item.
- **L4 – offline renders.** Run on a blocking worker. They render the live song plus the engine mirrors, so live instrument mute/solo state is replayed. A duration that is NaN or ≤0 becomes 10 s; over 300 s is refused (`analysis_impl.rs:2724`).
- **L5 – sample library.** A separate `std` RwLock outside `SharedSong`, so edits never bump the song revision.
- **L6 – clamping types.** `NormalizedValue` and `BipolarValue` clamp when deserialized (`normalized.rs:301,491`). Handler range checks on these types never fire, and out-of-range input is silently clamped.

**Base check before `Verified` (Vbase):** exercise each retained tool through every supported dispatch route and transport against its published schema, including named refusals such as batch preview. Document reads/changes identify their canonical snapshot/effect; session/service observations use their own declared identity, not a fabricated project revision. An atomic refusal leaves canonical content/history unchanged; a declared non-atomic coordinator reports any partial effect explicitly. These are future conformance requirements, not executed checks in this audit.

**Disposition rule:** `Migrate` keeps the capability, not V1's wording, mirrors or partial-failure behaviour. Every non-Migrate disposition below is marked *(proposal)*.

## Discovery (8)

| Tool | Handler → bridge | Cls | Disposition → owner | Limits / failure / partial | Verify beyond Vbase |
|---|---|---|---|---|---|
| check_connection (0091) | `discovery.rs:511` → `discovery.rs:35` | R | Migrate → 5 port declarations; 10B connect-admission dry run; 10E | Checks session descriptors and the `output`/`input` aliases. Matches a port by name before direction, whereas `connect` filters by direction first. Doesn't check for cycles or duplicates, so `valid:true` doesn't mean the engine will accept the cable (see CAP-0129) | Same verdict as 10B `connect` for duplicate, cycle, wrong-type and alias cases |
| get_engine_status (0130) | `discovery.rs:175` → `instruments.rs:382` | S | Migrate → 9 runtime telemetry; 10E | Description promises dB; values are linear. Fields come from separate atomics (no single frame). `instrument_count` comes from the mirror | Units declared and tested; one coherent telemetry frame; null-backend values defined |
| get_v2_playback_status (0564) | `discovery.rs:189` → `instruments.rs:402` → `mcp_shared.rs:495`; default reports `no_publisher` (`bridge.rs:492`) | S | Replace *(proposal)*: fold into one 10E session-status read at Phase 12; 9 owns the observation | Reports `not_compiled` without `v2-lowering`, `no_gui` headless or detached, otherwise `not_published`, `invalid_observation` or `identity_exhausted`. Publisher exists only with gui-egui+mcp. Age measures the GUI poll. Schema `pertylizer.v2-playback/1` rejects unknown fields; tests exist but weren't run | Every unavailable reason in each feature configuration; the existing schema tests pass |
| get_graph_diagnostics (0131) | `discovery.rs:221` → `instruments.rs:426` | R | Migrate → 10A graph; 5 declarations; 10E | Heuristics over the mirror. Skips effects, Mod Matrix, KineticModulator and matrix sources. Appends Info "intent" entries. No cycle check, although `lint_project` (built on it) promises "feedback loops" | Fixtures with cycles, inserts, matrix-only routes and an empty graph |
| get_instrument_profiles (0135) | `discovery.rs:70` → `instruments.rs:70` (`infer_all_profiles`) | R | Migrate → 10A category; 10E analysis service | Heuristic; covers only instruments some track routes to; a manual category wins | Deterministic order; same classification the analyzers' drum filter uses |
| get_mod_matrix_routings (0138) | `discovery.rs:143` → `instruments.rs:294` | R | Migrate → 7 modulation composition; 10A; 10E | Read from the mirror; Mod Matrix only (not Mod Grid); module order unspecified | Compare against canonical modulation after edits |
| get_version (0149) | `discovery.rs:207` → `instruments.rs:410` | Sv | Migrate → 10E service metadata | Build-time values; git fields null outside a checkout; the same source feeds the handshake `app_version` | Equals the Cargo version and the initialize server info |
| get_yams_reference (0150) | `discovery.rs:496` → `synth_script::REFERENCE` | Sv | Migrate → 7 YAMS; 10E | A compiled-in document returned as text, with no output schema | The reference matches the dialects that compile |

## Instruments and graph (`instruments/` handlers; 27 here, 4 more in the analysis and sample tables)

| Tool(s) | Bridge | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| create_instrument (0104) | `instruments.rs:592` | M | Migrate → 10A InstrumentInstance; 10B | Names checked up front. The reply is synthesized defaults, not read back. L1, L3 | The reply equals the canonical instance |
| delete_instrument (0110) | `instruments.rs:629` | M | Migrate → 10A/10B | Refuses `InstrumentId::FIRST`. Tracks and automation that reference it stay behind | Reference cleanup or diagnostics |
| rename_instrument, set_instrument_description, set_instrument_color, set_patch_color, set_patch_description (0195, 0216, 0215, 0234, 0235) | `instruments.rs:643-703` | M | Migrate → 10A (patch definition vs instance split); 10B | Same pattern: check the instrument, then a session setter. Colors normalized to `#RRGGBBAA`; `""` clears. No length cap on these descriptions. `set_patch_description` takes one item, not an array | Patch fields land in PatchDefinition, the rest in the instance |
| set_module_description (0226) | `instruments.rs:705` | M | Migrate → 10A graph node; 10B | Capped at 2000 characters; unknown module refused | Persisted and returned by the canonical node |
| set_sidechain_source (0250) | `instruments.rs:739` | M | Migrate → 8 routing; 10A | Self and cycle check runs against the mirror; the engine also refuses cycles | Cycle refused by the operation itself |
| set_instrument_mixer (0218) | `instruments.rs:779-857` | M | Migrate → 10A channel strip; 8; 10B | Volume range check works; the pan check doesn't (L6). Fields apply one by one and stop at the first failure, leaving earlier fields applied. Mute is sent as "enabled" (CAP-0158) | Atomic per item; one mute concept |
| set_allocator_config (0212) | `instruments.rs:874-944` | M | Migrate → 6 allocator; 10A | Partial per item, as above. `max_voices` takes effect only at the next rebuild | The result states live vs deferred effect |
| set_instrument_midi_channel (0217) | `instruments.rs` channel setter | M | Migrate → 9 MIDI routing; 10A instrument input binding; 10E | A channel fallback must not become a canonical identity/validation policy | Refusal instead of fallback |
| set_instrument_category (0214) | `instruments.rs::set_instrument_category` and engine category handler | M | Migrate → 10A instrument metadata; 10E analysis/OSC category adapters; vocabulary decision 0B-25 pending | Category labels metadata and note telemetry; it does not route MIDI | Canonical metadata round trip and explicit analysis/OSC vocabulary adaptation |
| add_module (0059) | `instruments.rs:1329` | M | Migrate → 5 declarations; 10A; 10B | Refuses visualizers; descriptor registered after the command is queued. L3 | Only the declared, supported catalog |
| remove_module (0187) | `instruments.rs::remove_module` | M | Migrate → 10A/10B | Reports every session error, including a full queue, as ModuleNotFound | Keep error classes and actual effects explicit |
| clear_graph (0093) | `instruments.rs::clear_graph` → `SynthSession::clear_graph` | M | Migrate → 10A/10B | Session helper logs failed removal sends, retains those registry entries and still returns Ok; a successful reply can follow partial removal | Atomic clear or explicit partial effect; failed sends cannot become a false complete verdict |
| connect (0099) | `instruments.rs:1372` | M | Migrate → 10A cables; 10B admission | As CAP-0129 recorded: no cycle or duplicate check | Same as CAP-0129 |
| disconnect (0117) | `instruments.rs:1403` | M | Migrate → 10A/10B | Checks the ports exist, not that the cable exists, before queuing | Missing cable refused |
| insert_module_between (0152) | default `bridge.rs:830` (not overridden) | M | Migrate → 10B single transaction | Not atomic: add, disconnect, then two connects. The compensation steps discard their results (`let _`, `bridge.rs:957-964`) | Atomic splice; no orphan module |
| set_parameter (0233) | `mixing.rs:770` → `instruments.rs:946` | M | Migrate → 5 parameter IDs; 10A; 10B | NaN refused. Lookup accepts `type_id` or display name, wider than `get_parameter` (CAP-0142). Values range-checked. Per-item results | One selector policy shared with reads |
| set_mseg_segments (0227) | `instruments.rs:883` → `set_parameters` | M | Migrate → 5; 10B | 1–16 segments. Module type checked by its "MSEG" display name. Expands into 1+3n parameter writes that aren't atomic | The whole shape applies atomically |
| set_mod_matrix_script (0225) | `instruments.rs:313` | M | Migrate → 7 YAMS; 10A | Slot range depends on module type. A compile error is a failure. Name implies Mod Matrix only but it also covers Script and AudioScript. AudioScript source can't be read back (CAP-0139) | Install and read back every dialect |
| build_instrument (0090) | `instrument_build.rs:5/208` | M | Migrate → 10B transaction | Rebuilding an existing instrument clears its graph first and never restores it. New instruments are rolled back only when every connection fails or a later spec errors, and those removals discard their results. Parameter errors give `partial_success` | No orphans; atomic outcome |
| note_on, note_off (0176, 0175) | `instruments.rs:1083/1107` | S | Migrate → 9 live MIDI input; 10E | The note and channel validators do nothing (the types check at deserialize). Channel falls back to 1. Per item. No note-off guarantee when a session ends | Live session input conformance |
| auto_layout (0088) | `instruments.rs:1248` | S | Migrate → 11 editor operation; 10A layout | Only sets a flag and always reports OK; nothing consumes it in headless mode. Annotated destructive | The result reports whether layout was applied or there is no GUI |
| get_ui_snapshot (0148) | `instruments.rs:1255` (written by GUI, `project_flow.rs:482`) | R | Migrate → 11 / 10A editor state | `instrument_id` is only checked to exist; the reply is the GUI's current patch editor whichever instrument was asked for. Empty in headless mode | Layout of the requested instrument |

## Analysis and composition (32 + `find_motifs`, `compare_mix_before_after`, `validate_instrument_audio` from `instruments/`)

| Tool(s) | Bridge | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| analyze_harmony, analyze_pattern, analyze_drum_groove, analyze_bass_drum_lock, analyze_harmonic_function, analyze_arrangement, analyze_form_map, analyze_hook_strength, find_motifs (0068, 0075, 0065, 0064, 0067, 0063, 0066, 0069, 0124) | `analysis.rs:60-241` → `analysis_impl.rs` | R | Migrate → 10E analysis service over 10A snapshots | Symbolic and run on the async thread. Read the song under a read lock plus mirror-based profiles. Fixed caps and clamps (motif length 12, occurrences 50, similarity clamped) | Deterministic over a pinned revision |
| analyze_mix_bus, analyze_section, analyze_master_chain, analyze_return_busses, analyze_masking_matrix (0073, 0079, 0072, 0076, 0071) | `analysis.rs:295-673` | J | Migrate → 10A revision + 10B job service (P04-R004); 10E | L4. Render count grows with tracks, effects or returns. Masking analysis clamps a long range and reports the clamp | Revision-pinned job contract; progress/cancellation remain gated task selections under ADR-0028/P04-R004 |
| analyze_spectrum, analyze_spectrogram (0081, 0080) | `analysis_impl.rs:3047/3092` | J | Migrate → same as above | L4. Isolates an instrument on a cloned song; warns when live instrument mute/solo will interfere (`:2876`) | Isolation unaffected by live mute/solo |
| analyze_sample_spectrum, analyze_sample_spectrogram (0078, 0077) | `analysis_impl.rs:3251/3209` | J | Migrate → 10D asset reads; 10B job | Accepts a library id or any filesystem WAV path, with no path check | Path policy enforced (see gap 9) |
| compare_spectra, compare_envelopes (0098, 0096) | `analysis_impl.rs:3503/3758` | J | Migrate → 10B job | Mixes render and sample sources; inherits both rows above | Same |
| analyze_tension_curve, suggest_music_fixes (0082, 0269) | `analysis_impl.rs:1999/2393` | J | Migrate → 10B job; 10E | Built from other analyzers; audio optional. `suggest_music_fixes` samples the densest 300 s window and warns that it did | Composite results tied to one revision |
| analyze_note, analyze_instrument_range, analyze_velocity_response, validate_instrument_audio (0074, 0070, 0083, 0274) | `analysis.rs:24/675/700` | J | Migrate → 6 offline instance; 10B job | Blocking worker. `validate_instrument_audio` skips the 1–30000 ms duration and tail checks that `analyze_note` applies | Same input checks on every entry point |
| preview_note (0180) | `analysis.rs:4` | J | Migrate → 10B job; 10E audio content | Renders on the async thread without `block_in_place`. Errors come back as protocol errors, not tool errors. Batch refuses it. Annotated mutating although it changes nothing | Offloaded rendering; read-only annotation |
| render_to_wav (0200) | `analysis_impl.rs:2811` | J | Migrate → 10B job; 10D export | L4, plus a 32-bit float file written to any path with no path check. Tail 0–30 s | Path policy; no overwrite surprises |
| compare_mix_before_after (0097) | `analysis_impl.rs:4119` | J+S | Migrate → 10E session-scoped baseline | Annotated read-only, but `capture` overwrites a session baseline in shared state. Reset only by project lifecycle | Annotation matches effect |
| auto_gain_stage (0087) | `analysis_impl.rs:4239` | J+M | Migrate → 10B job + mixer operation | One render, then a master-volume command. Clamps to 0..2 while `set_master_volume` accepts 0..4. Post-adjustment figures are predicted, not re-measured | One volume range; measured result |
| generate_chord (0126) | `composition_impl.rs:3` | Sv | Migrate → 10E composition service | Pure computation, but annotated mutating, so it counts as a mutation for batch rollback's concurrency check | Annotated read-only |
| create_chord_progression_pattern (0103) | default `bridge.rs:2507` | M | Migrate → 10B transaction | Creates the pattern before parsing the chords, so a bad symbol leaves an empty pattern behind | Atomic: no pattern on failure |
| transpose_notes, quantize_notes_to_scale, quantize_notes_to_grid (0270, 0182, 0181) | `composition_impl.rs:30/83/136` | M | Migrate → 10B; 10A notes | L2, one guard each. Out-of-range notes are left untouched; transpose rounds semitones; grid quantize uses `move_note` | Invariants hold; refusal leaves the revision unchanged |

## Sequencer (63)

| Tool(s) | Bridge (`sequencer.rs` unless noted) | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| get_song_info (0146) | `:4` | R | Migrate → 10A song; 9 transport | Mixes song fields with transport-loop state read from the engine | Persisted and session fields separated |
| get_tempo_map, list_patterns, list_notes, list_tracks (0147, 0166, 0165, 0170) | `:91/104/145/1020` | R | Migrate → 10A; 10E | Patterns and tracks sorted by id | Deterministic order |
| list_arrangement (0154) | `:1127` | R | Migrate → 10A placements | Silently drops placements whose pattern is missing | Dangling placements reported |
| set_song_name, set_song_author, set_song_description, set_song_time_signature (0254, 0252, 0253, 0256) | `:96`, `mixing.rs:743-766` | M | Migrate → 10A; 10B | L2. Author can't be empty, so it can't be cleared. Time signature validated | Field round trip |
| set_song_tempo (0255) | `:52` | M | Migrate → 10A; 10B | Writes the song, then queues the tempo command. A queue failure returns an error after the song already changed | Atomic success or refusal |
| set_tempo_at, remove_tempo_at (0257, 0193) | `:70/84` (`SongMutationService`) | M | Migrate → 10A tempo map | BPM limited to 20–999; removal is idempotent | Tempo-map invariants |
| set_transport_loop, clear_transport_loop (0263, 0095) | `:24/42` → `session.rs:416` | S | Migrate → 9 transport; 10A persisted loop intent | Engine command with explicit save/apply loop capture; see `mcp_project_load::transport_loop_persists_through_build_and_apply`. End > start checked only when the loop is enabled | Persisted intent and session position stay distinct |
| seq_play, seq_stop, seq_seek (0209, 0211, 0210) | `:1715-1742` | S | Migrate → 9 transport; 10E | Queue only; beat limited to 0–9999 | Session transport conformance |
| create_pattern (0107) | `:1320` | M | Migrate → 10B | Every item reports success; skipped automation appears as an error string inside a success item | Partial outcome explicit |
| delete_pattern, rename_pattern, set_pattern_description, set_pattern_length, duplicate_pattern (0113, 0196, 0236, 0237, 0121) | `:135`, `mixing.rs:695-739` | M | Migrate → 10A/10B | L2. A failed lookup still bumps the revision. Shortening a pattern leaves the cut events in place, hidden (the lint reports them) | Revision unchanged on refusal |
| add_note, replace_notes, remove_note, clear_pattern (0060, 0203, 0188, 0094) | `:1155/1263/206/1309` | M | Migrate → 10A notes; 10B | L2, L3. `replace_notes` clears and refills under one guard | Note identity stable |
| update_note (0272) | `:1199` | M | Migrate → 10B | Moves note starts through `note_mut`, which breaks the pattern's "sorted by start" invariant (`pattern.rs:115`) that `move_note` (`:327`) keeps. Effect on playback not established | Order invariant after moves |
| freeze_pattern (0125) | `:276` | M | Migrate → 7 note graph; 10B | Reported as partial when the 128-event cap drops events | Faithful freeze or refusal |
| set_note_ornament (0232) | `:992` | M | Migrate → 10A | Ornament JSON parsed; `null` clears | Round trip |
| list_note_graphs, get_note_graph (0164, 0141) | `:291/299` | R | Migrate → 7; 10A | Falls back to id order when no processing order exists | Order stated |
| create_note_graph, duplicate_note_graph, delete_note_graph, set_note_graph_metadata (0106, 0120, 0112, 0228) | `:342-500` | M | Migrate → 7; 10A | Deleting a graph unbinds the patterns that used it | Binding diagnostics |
| add_note_graph_module, set_note_graph_module, remove_note_graph_module, connect_note_graph (0061, 0229, 0189, 0101) | `:391-613` | M | Migrate → 7; 10B | Validated on insert and connect; scripts compile while the song lock is held. There is no `disconnect_note_graph` tool | A single edge can be removed |
| set_note_graph_script (0230) | `:502` | M | Migrate → 7 YAMS | Source always saved; a compile failure is reported as failure | Install status is truthful |
| set_pattern_note_graph, set_note_note_graph (0238, 0231) | `:615/636` | M | Migrate → 7; 10A | Dangling graph ids refused | — |
| list_mod_graphs, get_mod_graph, list_mod_targets (0160, 0137, 0161) | `:663/668/965` | R | Migrate → 7; 10A | — | Deterministic order |
| create_mod_graph, duplicate_mod_graph, delete_mod_graph, set_mod_graph_metadata, set_mod_graph_scope, assign_mod_graph (0105, 0119, 0111, 0222, 0224, 0085) | `:704-856` | M | Migrate → 7; 10A | Unknown tracks refused; switching to global clears assignments | — |
| add_mod_graph_node, remove_mod_graph_node, connect_mod_graph, disconnect_mod_graph, set_mod_graph_node (0058, 0186, 0100, 0118, 0223) | `:791-963` | M | Migrate → 7; 10B | Ports and graph validated; `set_mod_graph_node` swaps in a validated copy | — |
| create_track (0109) | `:1373` | M | Migrate → 10A; 10B | No check that the instrument exists, so orphan tracks are possible | Reference refused |
| place_pattern, update_placement, remove_placement (0179, 0273, 0190) | `:1403/1491/1107` | M | Migrate → 10A placements | Occupied positions refused. Loop auto-extension discards its result (`mcp_bridge.rs:840`) | Loop extension reported |
| set_song (0251) | `:1578` | M | Migrate → 10B replace operation | Replaces the whole song with a fresh one (buses, graphs, tempo map) without removing the engine's return-bus runtime. A tempo queue failure returns an error after the song is replaced (the local `lineage_tests`) | Atomic replace; runtime matches the song |

## Automation (12)

| Tool(s) | Bridge (`automation.rs`) | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| add_automation_points (0056) | `:4` | M | Migrate → 7 automation; 10A | Targets checked against the live registry and owner; `instrument_id` defaults to 0. L3 | One target selector policy |
| list_automation_lanes, get_automation_points, get_instrument_automation_targets (0155, 0127, 0133) | `:79/191/104` | R | Migrate → 7; 5 | A missing lane is an error | — |
| get_automation_summary (0128) | default `bridge.rs:1543` | R | Migrate → 10E | Assembled from separate reads, so not pinned to one revision | One revision |
| remove_automation_points, clear_automation_lane (0184, 0092) | `:222/275` | M | Migrate → 7; 10B | Lane must exist; per-beat results | — |
| scale_automation_lane, offset_automation_lane, copy_automation_lane (0207, 0177, 0102) | `:402/446` | M | Migrate → 7 | Values clamped to 0..1; copy merges unless told to clear | — |
| simplify_automation (0264) | `:300` | M | Migrate → 7; 10C | A dry run takes the write guard and calls `pattern_mut`, so the song revision bumps even though nothing changes. The target filter skips the owner check | Dry run leaves the revision unchanged |
| rebuild_instrument_preserve_automation (0183) | `instrument_build.rs:236` | M | Migrate → 10B; ADR-0014 identity | Resets instance counters, then clears and rebuilds as `build_instrument` does. Orphan lanes dropped only when the rebuild had no errors | Identity-based lane preservation |

## Mixing (30)

| Tool(s) | Bridge (`mixing.rs`) | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| rename_track, set_track_description, set_track_color, delete_track (0199, 0259, 0258, 0116) | `:68-113` | M | Migrate → 8; 10A | L2 | — |
| set_track_mixer (0261) | `:5-48` | M | Migrate → 8; 10A | Volume is `NormalizedValue` (L6): "up to 2.0 for boost" is false and the 0..2 check never fires; pan clamps the same way. Partial within an item | Boost semantics decided; refusal of out-of-range input |
| set_track_instrument (0260) | `:50` | M | Migrate → 10A | `null` does nothing but reports success, although the description says it unassigns (`:60-65`). No check that the instrument exists | Truthful result |
| list_return_busses (0168) | `:117` | R | Migrate → 8; 10A | Combines song faders with the engine's effect-chain snapshot | One canonical source |
| create_return_bus (0108) | `:148` | M | Migrate → 8; 10B | Rolls the song back when the queue refuses | — |
| delete_return_bus (0114) | `:174` | M | Migrate → 8; 10B | Deletes from the song, then queues; a queue failure returns an error with the song already changed | Atomic |
| set_return_bus_mixer, set_return_bus_color, set_return_bus_description, rename_return_bus (0241, 0239, 0240, 0197) | `:197-285` | M | Migrate → 8; 10A | Volume check never fires (L6) | — |
| set_track_send, set_return_send (0262, 0244) | `:287/332` | M | Migrate → 8 | Raw level checked before conversion; return-send cycles refused | — |
| remove_track_send, remove_return_send (0194, 0192) | `:318/371` | M | Migrate → 8 | Removing a send that doesn't exist reports success | Defined idempotence |
| add_return_effect, remove_return_effect, set_return_effect_parameter, set_return_effect_enabled, reorder_return_effect (0062, 0191, 0243, 0242, 0202) | `:544-691` | M | Migrate → 8 inserts; 10A | Effect chains live only in the engine (L1). Only the bus is checked to exist; remove, set, enable and reorder succeed for unknown module ids. Parameters resolved against the type's factory descriptor | Instance refusal; chain persisted canonically |
| get_master_volume, list_master_effects (0136, 0159) | `:386/411` | R | Migrate → 8; 10A | Read from engine state, not the document | — |
| set_master_volume (0221) | `:390` | M | Migrate → 8; 10A | 0..4, finite; engine command only | One range (see `auto_gain_stage`) |
| add_master_effect, remove_master_effect, set_master_effect_parameter, set_master_effect_enabled, reorder_master_effect (0057, 0185, 0220, 0219, 0201) | `:422-542` | M | Migrate → 8; 10A | As the return-effect row; no instance check | Same |

## Samples (16 + `set_sample_description` from `instruments/`)

| Tool(s) | Bridge (`samples.rs`) | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| list_samples, get_sample_info (0169, 0144) | `:4/221` | R | Migrate → 10D assets | L5 | — |
| import_sample (0151) | `:25` | M | Migrate → 10D import; 10B | Reads any path (exists check only). Resamples to 48 kHz. A root note above 127 is clamped silently (the handler's check does nothing) | Path policy; asset integrity |
| export_sample (0123) | `:388` | M+file | Migrate → 10D export | Writes any path; an unknown bit depth silently becomes 16-bit | Path policy; refusal |
| delete_sample (0115) | `:55` | M | Migrate → 10D; 10A references | Doesn't check whether a sampler module still uses it | Reference diagnostics |
| rename_sample, set_sample_root_note, set_sample_description (0198, 0248, 0246) | `:66/97/82` | M | Migrate → 10D metadata | L5 | Dirty coupling |
| normalize_sample, reverse_sample (0174, 0204) | `:113/142` | M | Migrate → 10D derived assets | Computes under a read lock, then writes under a separate write lock, so a concurrent edit between them is lost | Atomic, immutable source asset |
| trim_sample_silence (0271) | `:170` | M | Migrate → 10D | Sets crop at threshold 0.01; silence is a no-op that reports success | — |
| duplicate_sample (0122) | `:281` | M | Migrate → 10D | — | — |
| set_sample_loop, set_sample_crop (0247, 0245) | `:312/355` | M | Migrate → 10D | Clearing doesn't check the sample exists. No start < end or bounds check; negative seconds become 0 | Refusal of invalid ranges |
| assign_sample_to_module (0086) | `:414` | M | Migrate → 6 sampler preparation; 10A | Two commands; if the second fails the first stays applied. No module-type check | Atomic assignment |
| get_sampler_state (0145) | `samples.rs::get_sampler_state` | R | Replace *(proposal)* → generic descriptor-backed module read; 0B-26 | Validates instrument and rejects a missing module snapshot. Does not establish that the found module is a sampler; uses a manual parameter table and normalized level report | Preserve existence rejection and cover declared sampler parameter/type semantics |
| set_sampler_parameter (0249) | `samples.rs::set_sampler_parameter` | M | Replace *(proposal)* → generic declared-parameter operation; 0B-26 | Validates instrument, parses module ID and manual parameter names, but lacks the corresponding module-instance/type validation | Missing/wrong-type modules and invalid values refuse before effects |

## Audio input (7)

| Tool(s) | Bridge (`audio_input.rs`) | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| list_input_devices, get_input_state (0157, 0132) | `:4/28` | S | Migrate → 9 devices (ADR-0036); 10E | Error when no host is available | — |
| set_input_device (0213) | `:43` | S | Migrate → 9 | Allowed only while idle; matches by id or name | — |
| start_monitoring (0265) | `:72` | S | Migrate → 9 | Uses the engine sample rate, medium buffer, stereo; stops again if the queue refuses | — |
| stop_monitoring (0267) | `:111` | S | Migrate → 9 | Queues the disconnect first; if that fails, monitoring keeps running | Deterministic stop |
| start_recording, stop_recording (0266, 0268) | `:125/136` | S→M | Migrate → 9 recording; 10D take asset | The take is added to the sample library (L5) | Take becomes a canonical asset |

## Batch (1)

| Tool | Handler → bridge | Cls | Disposition → owner | Limits / failure / partial | Verify |
|---|---|---|---|---|---|
| batch_execute (0089) | `batch.rs:40` → `analysis.rs:527-619` | Sv | Migrate → 10B transactions; 10C revision restore; 10E | At most 50 ops, no nesting. Dry run only checks that parameters deserialize. Rollback restores a whole-project snapshot (serialized with project I/O). Concurrent-change detection counts calls by annotation, so mislabelled tools distort it. Files, transport and recording are outside reconstruction rollback. GUI editor metadata is captured only when the GUI snapshot answers; samples are not captured | Atomic batch on canonical revisions |

**Correction to the automation table:** `simplify_automation` is CAP-0264, not 0164. CAP-0164 is `list_note_graphs`.

## Genuine gaps (code and inventory)

1. **Historical census drift:** this pass found the added V2 observation tool. The living ledger now records it and the current 72/97/51 annotation split; old baseline records remain historical.
2. **Dirty state over-reports:** any mutable access to the song bumps its revision, including failed lookups and `simplify_automation` dry runs.
3. **`update_note`/`update_notes` break the pattern's "sorted by start" invariant.**
4. **Clamping types defeat validation:** track and return volume and pan clamp silently, so their handler checks never fire. `set_track_mixer` falsely promises 2.0 boost.
5. **False descriptions:** `get_engine_status` (dB vs linear) and `set_track_instrument` (`null` doesn't unassign).
6. **Wrong annotations:** `generate_chord` and `preview_note` are labelled mutating but change nothing; `compare_mix_before_after` is labelled read-only but writes a session baseline. This skews batch rollback's concurrency check and any authorization gating under ADR-0029.
7. **`preview_note` renders on the async thread** without `block_in_place`.
8. **Discarded results:** `insert_module_between` compensation, `build_instrument(s)` rollback removals, transport-loop auto-extension.
9. **Inconsistent path policy:** the project tools check paths lexically, but `import_sample`, `export_sample`, `render_to_wav` and the sample analyzers accept any filesystem path.
10. **Non-atomic partial failures:** `set_song_tempo`, `set_song`, `delete_return_bus`, `assign_sample_to_module`, `create_chord_progression_pattern`, and the multi-field mixer items.
11. **Engine-only state with no existence checks:** master and return effect operations succeed for unknown module ids; `set_song` doesn't remove the engine's return-bus runtime.
12. **Sample library edits never bump the song revision;** the separate sample revision feeds dirty state (`dirty.rs`); canonical revision coupling belongs to 10B/10D.
13. **Missing tool:** there is no `disconnect_note_graph`, unlike the Mod Grid tools.
14. **Smaller issues:** `get_ui_snapshot` ignores `instrument_id`; `create_track` and `set_track_instrument` don't check the instrument exists; `remove_module` misreports queue failures as "module not found"; `auto_gain_stage` clamps master volume to 0..2 while `set_master_volume` allows 0..4.
