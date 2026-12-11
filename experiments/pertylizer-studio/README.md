# Pertylizer Studio

A disposable pert-ui workspace experiment. It is a separate application, not a
new backend for the shipping Pertylizer executable. The first slice explores
navigation, patch layout and retained views in separate native windows.

## Run

For the locked build, place a `pert-ui` checkout beside `pertylizer` at commit
`71cffaf` (0.3.155) from
[pertyjons/pert-ui](https://github.com/pertyjons/pert-ui). From this directory:

```bash
cargo run --locked
```

Or, from the Pertylizer repository root:

```bash
cargo +1.100.1 run --locked --manifest-path experiments/pertylizer-studio/Cargo.toml
```

This experiment pins Rust 1.100.1 in its `rust-toolchain.toml`, which meets
pert-ui's 1.100.0 requirement. The default renderer is GPU-backed. Linux native
windows require Wayland; other platforms retain pert-ui's experimental native
support.

For a headless CPU image of the actual mounted interface:

```bash
cargo run --locked -- --capture preview.png
```

Open an existing native archive with `--project FILE.ptz.zip`. The File menu opens
and saves native archives including edits to the bundled example. Canvas layout
gestures remain local to Studio.

To connect an MCP client to the same document as the visible Studio window,
build Studio and configure a stdio server whose command is the
`pertylizer-studio` executable and whose arguments include `--mcp`. Add
`--project FILE.ptz.zip` to select an archive at startup. Call `v2_project`
for the open document token, revision and stable node IDs, then `v2_parameters`
and `v2_read_parameter` for field paths, native values and display metadata.
`v2_write_parameter` accepts an expected revision and one JSON token in native
units as a string in `native_json`. For example, writing `"0.125"` to
`envelope /attack` requests 0.125 seconds. Opening another archive issues a
fresh document token. Tools remain available while tabs are detached or Studio
windows are minimized. After an edit is restored because its view could not
be updated, read the current revision before retrying. The V1 server retains
its own endpoint.

For a static numeric field, `native_bounds` and its inclusion flags describe the
serialized domain in `native_unit`. `minimum`, `maximum`, `scale` and
`display_unit` describe the editor gesture. The field reports its current
`native_value` and `display_value`. Read `playback_class`, `playback_route`,
`core_check`, `adapter_check` and `effective_behavior` for the documented preparation
conditions and limits. Open the **Project parameters** tab to edit master
effects, return effects and modulation grid nodes. Instrument patch and channel
insert nodes appear in the Patch Editor. A script's active declaration supplies
its parameter names, units and limits.

## Local verification

From this workspace run `cargo fmt --check`, `cargo clippy --locked --all-targets`
and `cargo test --locked`. The repository CI omits this sibling-checkout experiment.

## Try it

- Patch Editor opens **Escape from Stockholm → Carpenter Pulse Bass**. The bundled
  song is converted with the V2 project converter. Both browsers and the canvas
  use its validated document. Select **Pad → Carpenter Strings** to see nine
  voice modules and three ordered channel inserts.
- Every card draws all the sockets its type declares, each with its short name:
  audio in blue, control in purple and gates in yellow. A connected socket is
  filled and a free one is a ring. Hover a socket or its name for what it
  carries and how many cables it has.
- Expand **Processors → Filter 1 → Connections** on the bass. Each socket has a
  row with its cables beneath it. Selecting a socket highlights all its cables;
  selecting a cable highlights it and the card at its other end. Click the link
  count beside Cutoff, or beside Amplifier Level, on the card or in the tree to
  open the socket that modulates it. Under **Parameters**, click the Cutoff number to
  edit it. Enter applies the frequency and Escape cancels. The filter's seven
  dials and its model and mode selectors write to the selected V2 filter.
  Under **Generators**, select **Oscillator 2 · Sine**. Its waveform, frequency
  (Hz) and pulse width (%) can be edited in either the tree or the module. The
  row follows the selected waveform.
- Every module's card and Parameters rows are built from the V2 field register:
  dials, steppers, dropdowns and switches follow each field's type, travel, unit
  and default. A whole number with at most 128 values, such as Oscillator unison
  voices or MSEG segments, turns on a stepped dial; a register, mask or seed keeps
  a stepper for typing any value. Enter Envelope attack, decay and release in seconds on either. For
  a long attack, type 12 and press Enter. Arrays such as MSEG segments and SID
  steps are tables. Those with more than eight rows start closed.
- Some types draw their fields as one picture. Click a waveform button on an
  Oscillator, LFO or Sub oscillator, or use the arrow keys. Drag the A, D, S and
  R handles of an Envelope, or a hollow bend handle to curve Attack, Decay or
  Release using V2's ADR-0105 power-curve law. Drag a Mixer fader, or an MSEG
  node or its hollow bend handle. A drag writes all the fields it changed as one
  edit when you let go, and the dials and tree follow.
- Cards are grouped. Advanced groups start closed unless a field differs from its
  default. Click the info button to open the module's description. Hover over a card
  control to see what it does and where its dial travels. A Parameters row's help
  adds the native range and what V2 playback does with the field. The footer tells the category, and whether the type has a
  playback route.
- Drag module titles to move them, middle-drag or scroll to pan, and use
  Ctrl/Cmd+wheel to zoom. Fold either left panel independently. Drag a view tab
  out for a separate window and close it to redock.
- Save the native project from the File menu to retain filter edits. Audio is disconnected.
- Run `cargo run --locked -- --conversion-report report.json` for the converter's
  full field-level report, including normalization, omissions and unqualified
  execution behavior.

## Isolation and removal

This directory owns its Cargo workspace, lockfile, toolchain selection and target
directory. The root workspace explicitly excludes it. The ordinary application,
its lockfile and V2 integration remain unchanged. No existing package depends on
Studio. Studio uses the pert-ui facade, the canonical project model, domain
values, the V2 engine node catalog and the YAMS compiler.
Cargo still reads configuration from ancestor directories and the user's Cargo
home; in particular the root `.cargo/config.toml` currently denies build warnings.

Delete this directory and remove `experiments/pertylizer-studio` from the root
manifest's `exclude` array to remove the experiment. The File menu writes native project archives at the selected path. The capture and report commands write to the supplied output path.

`src/app.rs` owns the main frame and view composition. `src/views/patch.rs` owns
the canvas. `src/views/module` builds every card and its tree rows: `field` reads
the register, `plan` places fields on a card, `binding` is the one path between a
control and the document, and `build` assembles them. Future V2 adapters belong here and should use the existing typed
Application operations rather than recreate save, history or musical authority.
Studio uses the V2 archive codec for native I/O.

Cargo reads the sibling checkout directly. A different pert-ui package version requires updating the experiment lockfile and verifying it again.
`pert-ui-checkpoint.json` identifies the initial checkout and its dirty-tree
fingerprint; it does not archive or pin those uncommitted changes. Keep that
checkout if reproducing the first experiment. No pert-ui source was modified as
part of this slice. A portable pinned dependency can be selected later.

## Trying the Filter and LFO pilot

Open an instrument and choose **Add module**. Search for “modulation” to see
the LFO description and create one. Its card and **Parameters** tree share the
same project values. Click a numeric readout to type a value, press Enter to
apply it, or Escape to cancel. Rate starts at 1 Hz. Try 0, 0.125 and 128 Hz.
LFO Rate has a progressive dial: each decade from 0.01 Hz to 1 kHz takes an
equal share of its turn, its track widens along the turn, and from 20 Hz, where
modulation is heard as sidebands, it is drawn in the warning colour. Its
scale never changes, so the same drag moves the rate by the same amount before
and after typing 128 Hz. A typed rate outside the scale keeps its value, and a
dot beyond the nearer end shows it. On other dials, typing outside the initial travel extends that
dial for the current view.
Double-click a Filter or LFO knob, or focus it and press Backspace, to restore
its exact creation-preset value. The register holds a default for every field except
the Sampler's map, so this works on all modules. **Reset parameter** lists the
selected module's fields that differ from their defaults. In an open filter mode or filter model list, or a waveform list in the tree,
move the highlight to read the description for that option. Filter percentages accept display units, so entering 24 sets the stored
ratio to 0.24.

On the Stockholm bass, follow the number beside Cutoff to inspect its incoming
cables. Selecting a cable row highlights the cable and the card at its other
end. The **Connections** picker lists removable voice cables. Studio edits this song through its V2 document owner.

In a song instrument, use **Add module** to create an Oscillator and a Filter.
Drag the Oscillator output to the Filter audio input, then drag the Filter
output to the Amplifier audio input. If the Amplifier input already has a
cable, remove that cable under **Connections** first. The same menu lists
available routes with the module and port names shown on the patch for keyboard selection. Hover over an input
during a drag to see whether the cable can be added. Escape cancels.

**Add module** also offers a Mod matrix. Its card lists its routes, each with a
source, an amount dial, an On switch and a destination, followed by one
**New route**. The From and To dropdowns list None, then the macros and each
module's outputs or parameters under a heading of their own; a chosen one reads
as "LFO 1 › Out". Choose a source and a destination there to add a route. The
status beside each route says whether the owned-patch path plays it, and its
tooltip says why not. Run `cargo run --locked -- --connection-lab`, add an LFO
and drag its output onto the Filter's **Cutoff CV** to connect a direct control
cable, or onto the Amplifier's **Pan CV** where the owned-patch path takes no
direct cable so the drop adds a route to the patch's matrix instead, adding a
matrix when the patch has none with a free slot. A route marks its
source socket with a square and its destination dial with a small grid. The
eye button on a route selects the matrix and outlines the cards the route
joins.

**Add module** also offers a Script. **Edit source** on a Script card opens the
**Script** panel on the right. Type in the source: the line under it says whether
it compiles, or where and why not. A module reference such as `lfo-1.out` or
`flt-1.cutoff` reads the node its binding names, and the **Bindings** table lists
one row per reference with a dropdown of the graph's outputs and dials under a
heading per module. An unbound reference is marked, and **Use …** offers the module of that
name and number for you to confirm. Nothing is written until **Apply**, which
stores the source and its bindings as one edit; a source that does not compile
may be applied, and the panel says the Script will not run until it does.
**Revert** reads the Script from the project again.

Run `cargo run --locked -- --connection-lab` from the experiment directory
for a smaller starting patch. Studio can save the edited graph in a native project archive. Audio rendering
is exercised by the owned-patch integration test with the creation presets.

## Verification

From this directory:

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Headless interaction tests exercise real pointer input, cancellation, tab changes
and retained module layout across simulated detach/redock. The capture command
uses the same mounted tree as the native application.

The experiment's falsifier is a workspace that cannot retain its layout across
view/window changes, or requires consumer-specific changes in the framework for
basic patch navigation. The next evaluation is hands-on native use, before any
audio or file integration is added.
