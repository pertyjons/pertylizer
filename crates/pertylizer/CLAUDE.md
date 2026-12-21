# Legacy Pertylizer application

## Architecture

### Thread model

- **Audio thread:** real-time and lock-free. Runs `SynthEngine::process()` and
  communicates through `EngineCommand` and `EngineEvent` ring buffers.
- **UI thread:** renders egui and holds `EngineHandle` for commands and shared
  atomic state.
- **Shared state:** `Arc<SharedSong>` keeps editable sequencer data behind an
  `RwLock` and publishes immutable `Arc<Song>` snapshots through `ArcSwap`. The
  audio thread reads snapshots lock-free. The UI thread uses `write()` for
  mutations. Collect snapshots before rendering, release locks, and then draw.

### GUI architecture

- Import icons as `egui_remixicon::icons as ri`.
- Panel order is TopPanel, SidePanel, `TopBottomPanel::bottom`, then CentralPanel.
- Patch-editor modules use `egui::Area` at `Order::Background`. The keyboard
  panel renders at `Order::Middle` for input priority.
- Collect pattern snapshots with `collect_arrangement_data` and
  `collect_piano_roll_data` before drawing to minimize lock hold time.

### Shared widgets

Small reusable widgets and composite controls belong in
`crates/pertylizer/src/gui/widgets/controls.rs`: themed labels, icon buttons,
toggles, drag/slider presets, and layout idioms such as `right_aligned_row`.

Add a helper even for a single current caller when the primitive is a reusable
idiom. Large view-specific composites remain with their view or chrome module;
for example, `ModuleFrame`, `draw_module_header`, and `draw_module_footer` stay
in `widgets/frame.rs` and call small controls helpers.
