# Studio UI foundation

Stage A establishes a document session, a shared shell, registered editors
and instrument context. The [workspace specification](workspace-spec.md)
describes the workflows these decisions support. The
[pert-ui inventory](pert-ui-integration.md) lists the controls to check
before writing a reusable widget.

## Ownership

| Lifetime | Owner | Responsibility |
|---|---|---|
| Runtime | [Commands](src/app/commands.rs) | Register application commands once. Resolve the current session on invocation. |
| Native workspace | [Document service](src/document.rs) | Own open projects, saves, recovery and render jobs. Check revisions and close intents. |
| Mounted document | [Session](src/app.rs) | Retain the song owner, patch projection, navigation, instrument context and palette controller. The document root retains this session. Commands hold a weak reference. |
| Shell | [Shell composition](src/app/shell.rs) | Compose the menu, transport, status, global tools and their restore buttons around the editor area. |
| Editor | [Editor registry](src/app/workspace.rs) | Give each editor a stable key, title and tab policy. Use the same destination for visits, links and commands. |
| Patch | [Patch composition](src/app/patch.rs) | Own instrument and module trees, canvas selection, Script editing and local panels. |
| Gesture | [Keyboard](src/app/keyboard.rs) | Capture the resolved instrument and pitch at press. Release or cancellation clears both. |

### Open, import and recover

[Mounting](src/app.rs) prepares the candidate document and view while the
previous session still handles commands. Only a successful checked retirement
allows the candidate to take over application commands and the Studio MCP
endpoint. A stale close intent removes the candidate view and the file service
cleans up the candidate document. If an already closed view cannot be removed,
report the failure and keep the new session active. Opening starts fresh
navigation and audition state even when local instrument numbers repeat.
Document undo and redo update the existing projection through the native
document service. Editor visits do not change project revisions.

### Adding an editor

Start with the editor's typed destination and its tab content. Register the
command once and check availability against the current session. A conversion
report exists only for a document with an import report. The seven layout
previews share the same registration path. Preview labels and sample graphs
remain illustrative. Keep editor controls inside their tab so detaching the
tab carries its controls along. Add a global tool to the shared layout only
when its lifetime and actions span editors.

### Instrument choice

The [instrument context](src/app/context.rs) resolves tree keys against the
mounted inventory. Labels are display data. Patch chooses its initial example
by name when available, otherwise the first instrument. An empty inventory
has no audition target. Choosing a category clears the patch selection while
the keyboard follows the last eligible instrument. Pinning freezes the
keyboard target. Choosing another instrument while pinned updates the choice
that unpinning will resume. A held key retains its original target.
The inventory is fixed for this mount. Before enabling instrument creation,
renaming or removal, update the inventory and invalidate missing targets
during projection.

## Checks and boundaries

Reject Stage A if a stale replacement redirects commands, a valid replacement
keeps commands on the closed view, a report command opens a nonexistent tab,
two equally named instruments share a pin, or navigation moves project undo.
Exercise the Studio tests for replacement, registered editors, audition pins,
keyboard detachment, command history and failed canvas projection.
Use a small viewport as well as a desktop layout.

- **B** adds object links and return locations, including pattern placement,
  note processing, modulation bindings, editor selection and window focus.
- **C** covers native window behavior, restoring layouts, screen changes
  and accessibility. No layout format is introduced here.
- **D** connects live audition and transport and coordinates background jobs.
  The existing native WAV export and recovery services keep their owners.
  Analysis needs its own captured source, settings and reference results.

The keyboard currently provides visual feedback. A future audio path needs
a voice handle and explicit cancellation on teardown before it can play notes.
