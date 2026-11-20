# Studio session checkpoint — 2026-11-19

Filter now exposes all nine authored fields alongside the control-rate YAMS Script.
See the [README](README.md) for the interaction and reproduction commands and
the [editing plan](module-editing-plan.md) for the broader proposed cases.
The controls edit an in-memory V2 project. Graph cable editing, live effective
values and composite editors are still open. Native file integration remains
paused.

## Archived session checkpoint — 2026-11-16

The user stopped for the day. This is a continuation note, not authorization to
resume native-format application integration or expand the experiment's scope.

## Current experiment

Pertylizer Studio lives in `experiments/pertylizer-studio` as a separate Cargo
workspace and binary. The root workspace excludes it. It uses the sibling
pert-ui checkout; no existing application or V2 source was changed for it.
The work is currently uncommitted. Inspect Git status and diffs before continuing.

Run from this directory with `cargo run --locked` (Rust 1.100.0). The user explicitly
accepted keeping pert-ui's `cpu` feature for headless captures; ordinary native
execution still uses GPU rendering.

## User's chosen UI direction

- Retain main views: Start, Patch Editor, Piano Roll and Mixer, with detachable
  views for working across native windows.
- First row: only File, Edit, Settings and Help menus, without application branding.
- Second row: inline Play, Stop and Record buttons, followed by inline BPM,
  time signature, song position and audio status. Keep those extra readouts.
- Third row: the view tabs.
- Modules have a title bar with the name and room for status/actions, a kebab
  menu at the far right of the title bar, and a separate bottom status row.
- Module dragging starts on the title area, excluding its actions. Content and
  menu interaction must not move the module.

The current patch contains hardcoded example modules and fixed cables. Moving,
panning, zooming and retained detach/redock are implemented. The kebab menu can
show/hide status text. Settings, audio, musical editing and project files are
not connected. Piano Roll and Mixer remain explicit placeholders.

## Where the discussion ended

The user asked whether V2 has a descriptor specification suitable for dynamic
module rendering, like the old application. Source inspection established:

- `synth_core::ModuleDescriptor` and `ParameterDescriptor` still describe the V1
  GUI-facing parameter catalogue, including widget hints, ranges and curves.
  The old `gui/widgets/param_grid.rs` renders from those descriptors.
- `synth_engine_v2/src/node.rs` has native declarations and public `catalog()`
  metadata for executable node kinds, ports and controls. This is not a complete
  authoring-module UI specification and is not necessarily one-to-one with a
  user-facing module.
- `synth_project_v2/src/graph.rs` owns typed native `NodeDefinition` values.
- `synth_project_v2/src/conversion/catalogue.rs` is frozen V1 import knowledge;
  it should not become the authority for native V2 editor semantics.

The proposed next step, not yet implemented or separately accepted, is to establish
a small descriptor-driven V2 editing path for one module (suggested: Filter)
before hand-coding more controls. Reuse native types, validation and identities;
add presentation metadata where needed, and eventually route writes through
Application operations. Avoid creating a parallel musical model inside Studio.
Keep the existing native-format app-integration pause in `plans/v2/NOW.md` intact.

## Verification at this checkpoint

- Initial scaffold: all 32 repository gate commands passed. Independent Claude
  review findings were addressed, including overlapping-module stacking.
- Later UI changes: experiment formatting, Clippy and five interaction tests pass.
  Tests cover drag/cancel, pan/zoom, overlap, retained view ownership across
  simulated detach/redock, and menu/content interaction without module dragging.
- CPU capture was inspected after the module-frame change. Regenerate with
  `cargo run --locked -- --capture preview.png`.
- Native startup was smoke-checked under Wayland for the initial scaffold.
  Headless detach/redock tests do not constitute native multi-window qualification.
- No commit, merge or push was performed in this session.

See `README.md` for operation and removal instructions. Read current source and
status before treating any of this checkpoint as current after later edits.
