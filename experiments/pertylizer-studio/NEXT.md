# Studio checkpoint — 2026-12-04

Studio builds against the local pert-ui checkout at 0.3.138 (commit
`e621c83`), which added grouped choices and reports a chosen option's group in
its value. The Mod Matrix work below is on the `studio/mod-matrix` branch,
and the Script editor on `studio/script-editor` built from it, until they are
merged to `main`. See the [README](README.md) for running, MCP use and the interaction walkthrough, and
the [parameter consistency plan](parameter-consistency-plan.md) for the field
register and its playback evidence.

## Current state

Every module card and tree row is built from the V2 field register by
`src/views/module`, through one edit path. The register's `default_value`
column is filled and tested against the creation presets and the catalogue
constructors. Control Lab is gone; its Script and canvas tests run on project
documents.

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
previews locally and sends every field it changed as one atomic document edit,
which is refused if the document changed after the gesture began; the axis
holds still during a drag so a handle stays under the pointer. Between updates
and through a drag an editor holds the document's own types, such as
`AuthoredSeconds`, `UnitValue`, `CurveShape` and `MsegSegmentSlot`; it converts
at the dials' plain pert-ui numbers and reports a value outside a type rather
than replacing it. Waveform buttons replace the card's list and faders replace
the level table; every field keeps its tree row. The ADSR graph draws straight
stages, as V2 plays them, and marks a bent one in the warning colour. MSEG has
no V2 playback, so its bends are drawn as V1 shaped them.

Card sections are pert-ui `Grid::equal` grids whose columns touch, with 4 points
between rows. The column minimum is the theme's dial diameter plus room for the
caption and readout, resolved at every layout. A whole number with at most 128
values is a stepped `Knob`; registers, masks and seeds keep the stepper. A
card's tooltip gives the field's description and travel; the Parameters row
keeps the native range and playback evidence. Card width follows from the cells
and the socket names; no module has needed a width of its own. The MCP endpoint
receives requests through a `Runtime::mailbox`, so a request wakes the
application even with every window hidden.

A Mod Matrix card lists its routes (`views/module/routes.rs`): the slots that
hold a route and the first free one, each with source and destination
dropdowns over its graph (pert-ui grouped choices: a heading per module, plus
Macros, in the card and the tree rows alike), an amount dial, an On switch, a remove button and a status that
says whether the owned-patch path plays the route. The slot fields keep their
tree rows. A control output dropped on an input that modulates a field, where
the owned-patch path takes no cable, becomes a matrix route (`src/matrix.rs`).
A matrix is added when none has a free slot, and is deleted again if the
document refuses the route. A new route starts at amount 0, as in V1. Routes
mark their source sockets and destination dials through a signal that the
matrices' slot fields update, so the marks follow every edit. A route's eye
button selects its matrix and outlines the cards it joins.

The Script editor (`views/module/script_editor.rs`, `src/script.rs`) is a tool
window that **Edit source** on a root Script's card opens. It compiles the
draft as it is typed and lists one binding row per module reference, with
a grouped dropdown over the graph's outputs and dial fields and a name-based
proposal for an unbound one, offered only when the dropdown holds the same
target. A draft whose parameter range is not finite or does not hold its
default is refused, as the document refuses it. **Apply** writes `SetScriptSource` (reserving
newly declared names) and the new `SetScriptBindings` as one edit, then reads
the Script again; **Revert** only reads it again. **Add module** offers a
control Script with a starter source.

LFO Rate has Studio's own progressive dial (`views/module/progressive.rs`): a
fixed logarithmic scale from 0.01 Hz to 1 kHz with a track that widens along the
turn and turns to the warning colour from 20 Hz. A typed rate outside the scale
keeps its value; the pointer rests at the nearer end with a dot beyond it. The
`PROGRESSIVE` list in `field.rs` names each such field with its scale and warm
value. The native format accepts every finite rate; a hard upper limit would be
a format change and needs approval.

## Open work

- **Mod Matrix follow-ups.** The Stockholm bass's imported direct cutoff cables
  stay cables, which the owned-patch renderer rejects; converting them to routes
  would need to keep their identities. A hosted Script in a slot shows as a
  route that only its Script removes. A new card is placed at the view's top
  left and can cover an existing card; this applies to every added module.
- **Script editor follow-ups.** A Script hosted in a Mod Matrix slot has no
  editor. Bindings offer native outputs and dial fields only: not another
  Script's parameters, constants or audio-signal targets, and a parameter is
  bound at its normalized base value. The menus show the graph as the editor
  opened it; **Revert** reads it again. Studio does not yet show what a
  compiled Script computes. `SetScriptBindings` checks only that a target node
  is in the Script's graph, not that its port or field exists; a stricter check
  must use the converter's key scheme (`seg3_time`, `slot_1_amount`) and a port
  table for every type.
- **Envelope curves and time scale do not play.** V2's voice envelope has
  straight stages only, and the owned-patch path refuses an Envelope whose
  `attack_curve`, `decay_curve` or `release_curve` differs from 0, or whose
  `time_scale` differs from 1×: the whole patch then does not render. The ADSR
  graph draws such a stage in the warning colour, but the **Curves** and
  **Time scale** dials say nothing. Studio: mark such a dial and give it a
  short status such as "Not played by V2", ideally for every field whose value
  the owned-patch path refuses, as the register records. Core V2, not Studio:
  playing curves needs an implemented curve law in the V2 envelope
  ([owned-patch integration](../../plans/v2/phase-10a-owned-patch-integration.md),
  "Envelope curves/time-scale ... must execute or receive specific refusals");
  Studio's graph should then draw the bends as V2 plays them.
- **Optional dial work.** Other open-ended times (envelope and MSEG times,
  glide, delay) could join `PROGRESSIVE`.
- **Not connected.** Audio output, Undo/Redo, Settings → Audio, Help → About and
  the module kebab menu's settings. Piano Roll and Mixer are placeholder tabs.
- **Per-field acceptance.** Steps 4 and 5 of the parameter consistency plan
  close fields one at a time; no field is recorded as closed.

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

## Checks

`cargo test --locked` runs Studio's tests. `cargo test --locked contact_sheet --
--ignored` with `STUDIO_SHEET` set to a directory writes an image of every card;
set `STUDIO_LIGHT` for the light theme. Regenerate the preview with
`cargo run --locked -- --capture preview.png`. Concrete pert-ui findings go in
the sibling checkout's `WISHLIST.md`.
