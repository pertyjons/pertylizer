# Studio session checkpoint — 2026-12-02

Work is on branch `studio/module-editors`. Every module card and tree row is
built from the V2 field register by `src/views/module`, through one edit path.
The register's `default_value` column is filled and tested against the creation
presets and the catalogue constructors. Studio builds against pert-ui 0.3.135 (`fd2b4aa`).
Control Lab is gone. Its Script and canvas tests run on project documents.

The tables under `synth_project_v2::authoring::presentation` describe all 73
registered types and Script: name, category, groups, labels, captions and
descriptions. Each registered field has exactly one text. Limits, units and
defaults stay in the register. Cards take their headings, category colors and
footer from there, and an advanced group opens when a field differs from its
default. Texts describe what V2 does. Where the renderer accepts a single value,
such as an envelope curve of zero, they make no claim about other values.

`presentation::ports` names and describes the 200 sockets of the 53 types that
have any. A test holds the table to the V1 catalogue, the voice metadata and the
owned-patch renderer's port map; an input that modulates a field names it.
Insert effects without sockets run in chain order, and Script binds its sources
in its text, so neither has entries. Cards draw every declared socket with its
short name, and keep a socket for a cable whose name the type does not declare.
Each socket has a tree row with its cables beneath it. Selecting either traces
the cables on the canvas, and a field with a connected modulation input links
to that socket, as Cutoff and Amplifier Level do on the Stockholm bass.

`src/views/module/editor` registers editors that show several fields as one
picture: waveform buttons for Oscillator, LFO and Sub oscillator, an ADSR graph
for Envelope, faders for Mixer and a segment graph for MSEG. An editor reads the
same bound parameters as the dials, so either moves the other. A gesture
previews locally and sends every field it changed as one atomic document edit, which is refused
if the document changed after the gesture began;
the axis holds still during a drag so a handle stays under the pointer. Between
updates and through a drag an editor holds the document's own types, such as
`AuthoredSeconds`, `UnitValue`, `CurveShape` and `MsegSegmentSlot`; it converts
at the dials' plain pert-ui numbers and reports a value outside a type rather
than replacing it. Each time keeps its own dial's range. Waveform
buttons replace the card's list and faders replace the level table; every field
keeps its tree row, where the list still describes each waveform. The ADSR graph
draws straight stages, as V2 plays them, and marks a bent one in the warning
colour. MSEG has no V2 playback, so its bends are drawn as V1 shaped them.

Card sections are pert-ui `Grid::equal` grids whose columns touch, with 4 points
between rows. The column minimum is the theme's dial diameter plus room for the
caption and readout, resolved at every layout, so every grid of a card keeps
dial-wide columns through a density change, including grids without a dial. A
card that other content widens shares its width between the columns. A
whole number with at most 128 values is a stepped `Knob`; registers, masks and
seeds keep the stepper. A card's tooltip gives the field's description and
travel; the Parameters row keeps the native range and playback evidence. The MCP
endpoint receives requests through a `Runtime::mailbox`, so a request wakes the
application, even with every window hidden, and an idle endpoint schedules no
wake.

LFO Rate has Studio's own progressive dial (`views/module/progressive.rs`), the
custom component pert-ui suggested instead of a per-knob range. It drives the
field's parameter directly over a fixed logarithmic scale from 0.01 Hz to 1 kHz.
Its face follows the Orbit study in pert-ui's knob lab, with a track that widens
along the turn and turns to the warning colour from 20 Hz, where modulation is
heard as sidebands. A typed rate outside the scale keeps its value; the pointer
rests at the nearer end with a dot beyond it. The `PROGRESSIVE` list in
`field.rs` names each field with its scale and warm value; other open-ended dials
(envelope and MSEG times, glide, delay) could join it. The native format still
accepts every finite rate; a hard upper limit would be a format change.

Next, when asked: graphical Mod Matrix and Script editors.

Card width follows from the cells and the socket names. No module has needed a
width of its own.

`cargo test --locked contact_sheet -- --ignored` with `STUDIO_SHEET` set to a
directory writes an image of every card. Set `STUDIO_LIGHT` for the light theme.

## Archived session checkpoint — 2026-11-24

**Resume with LFO modulation of Filter cutoff.** The proposed gesture is to drag
LFO Out to Filter Cutoff CV. First inspect how V2 represents the modulation
source, target and depth in the modulation matrix. Decide how to show and edit
the amount at the Filter. Stockholm already contains imported direct cutoff
cables that can be inspected and removed. The owned-patch renderer rejects
those direct cables. Preserve their identities when adding matrix editing.

The user tested Oscillator → Filter → Amplifier in an ordinary instrument patch
and confirmed it worked. Filter and LFO now have metadata-driven controls, and
Cutoff has a rounded readout with full precision in its text editor. The last
fix made the Connections picker and tree use the module cards’ instance names
and authored port labels. Studio tests exercise card and tree editing, MCP reads
and writes, and native archive save and reopen. Hands-on confirmation of the
new labels is still pending.

Run `cargo run --locked` here and open **Carpenter Pulse Bass** in the Stockholm
project. Use **File → Save** to persist edits in a native V2 archive and
**File → Open** to reopen it. The [presentation specification](module-presentation.md)
records the pilot design. Concrete pert-ui findings are in the sibling checkout’s
`WISHLIST.md`.

## Archived session checkpoint — 2026-11-19

Filter now exposes all nine authored fields alongside the control-rate YAMS Script.
See the [README](README.md) for the interaction and reproduction commands and
the [editing plan](module-editing-plan.md) for the broader proposed cases.
At that checkpoint, the controls edited a V2 project in memory. Graph cable
editing, live effective values and composite editors were still open.

## Archived session checkpoint — 2026-11-16

The user stopped for the day. This is a continuation note, not authorization to
resume native-format application integration or expand the experiment's scope.

## Current experiment

Pertylizer Studio lives in `experiments/pertylizer-studio` as a separate Cargo
workspace and binary. The root workspace excludes it. It uses the sibling
pert-ui checkout; no existing application or V2 source was changed for it.

Run from this directory with `cargo run --locked` (Rust 1.100.1). The user explicitly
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
