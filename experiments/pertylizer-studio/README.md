# Pertylizer Studio

A disposable pert-ui workspace experiment. It is a separate application, not a
new backend for the shipping Pertylizer executable. The first slice explores
navigation, patch layout and retained views in separate native windows.

## Run

For the locked build, place a `pert-ui` checkout beside `pertylizer` at commit
`69a83e996d5cd5b09420ad373c0dfd98162f2d19` from
[pertyjons/pert-ui](https://github.com/pertyjons/pert-ui). From this directory:

```bash
cargo run --locked
```

Or, from the Pertylizer repository root:

```bash
cargo +1.100.0 run --locked --manifest-path experiments/pertylizer-studio/Cargo.toml
```

This experiment uses Rust 1.100.0, as required by pert-ui, independently of the
main application's MSRV. The default renderer is GPU-backed. Linux native windows
require Wayland; other platforms retain pert-ui's experimental native support.

For a headless CPU image of the actual mounted interface:

```bash
cargo run --locked -- --capture preview.png
```

## Local verification

From this workspace run `cargo fmt --check`, `cargo clippy --locked --all-targets`
and `cargo test --locked`. The repository CI omits this sibling-checkout experiment.

## Try it

- Switch between Start, Patch Editor, Piano Roll and Mixer. Patch Editor opens first.
- The Filter frame reads its port list from the V2 low-pass node catalog. Audio
  In is on the left and Audio Out is on the right. Compact IN and OUT columns
  have outlined sockets and vertical dividers. Hover a socket for its full name. Blue example cables meet
  these sockets while dragging, panning and zooming. Cutoff CV is a
  dial in the center. The purple example cable connects Envelope
  to the control input on Amplifier.
- Filter exposes every authored field. Choose among the five models and seven
  modes. Edit resonance, morph, key tracking and both modulation amounts as
  percentages. Drive uses a linear gain multiplier. These are project edits;
  the example runs without audio. The engine's current low-pass node exposes
  cutoff and resonance as runtime controls.
- Drag any of the seven dials vertically, or click the value below it to type an exact value. Shift-drag makes fine adjustments. A top tick marks zero on bipolar dials. YAMS Script shows
  the committed value of its source binding. Edit Depth and Offset, then click
  **Swap declarations**. Their values and the automation lane on Depth follow
  their Script identities through the source edit.
- Drag a module title to move it. Cables follow; the selected module has an outline.
  Each module has a title bar, an informational status icon, a kebab options menu
  and a footer for status. The menu can show/hide status; module settings are not
  connected yet. The content area and title actions do not initiate module dragging.
- Middle-drag or use the wheel to pan. Ctrl/Cmd+wheel zooms at the pointer.
  Native pinch is additionally supported where pert-ui delivers it (currently
  macOS; Windows precision-touchpad pinch arrives as Ctrl+scroll).
- Focus the canvas and press Home to reset the viewport. Escape cancels a drag.
- Drag a view tab out of its strip to detach it. Click its original tab to focus
  that window. Close the detached window to return the same view to the main window.
- Resize the instrument sidebar or the native window.

Filter and YAMS Script edit an in-memory V2 project. The other modules and
cables illustrate the example patch. The Script panel displays its bound input;
audio execution is disconnected. Piano Roll and Mixer are explicitly
marked placeholders. The transport is visible and disabled. No audio, project
loading/saving, recovery, persistent settings or application undo is connected.
Layout changes last only for this process. Detaching is supported by pert-ui's
experimental native window integration; headless ownership tests do not certify
native behavior across platforms.

## Isolation and removal

This directory owns its Cargo workspace, lockfile, toolchain selection and target
directory. The root workspace explicitly excludes it. The ordinary application,
its lockfile and V2 integration remain unchanged. No existing package depends on
Studio. Studio uses the pert-ui facade, the canonical project model, domain
values, the V2 engine node catalog and the YAMS compiler.
Cargo still reads configuration from ancestor directories and the user's Cargo
home; in particular the root `.cargo/config.toml` currently denies build warnings.

Delete this directory and remove `experiments/pertylizer-studio` from the root
manifest's `exclude` array to remove the experiment. It writes no project files
or settings. `--capture` writes only to the explicitly supplied image path.

`src/app.rs` owns the main frame and view composition; `src/views/patch.rs` owns
the transient demonstration canvas. The latter is a layout sketch, not a second
project model. Future V2 adapters belong here and should use the existing typed
Application operations rather than recreate save, history or musical authority.
Native-format app integration remains a separate decision.

Cargo reads the sibling checkout directly. A different pert-ui package version requires updating the experiment lockfile and verifying it again.
`pert-ui-checkpoint.json` identifies the initial checkout and its dirty-tree
fingerprint; it does not archive or pin those uncommitted changes. Keep that
checkout if reproducing the first experiment. No pert-ui source was modified as
part of this slice. A portable pinned dependency can be selected later.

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
