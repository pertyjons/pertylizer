# Studio and pert-ui

Studio targets the public facade and extras at the same Git commit, `201266c`
(0.3.179). The commit matters because two source trees can report the same
version. See [Cargo.toml](Cargo.toml) and the [workspace lock](../../Cargo.lock).
The sibling checkout may also have experimental document editing on a feature
branch. Its working tree does not define the available API.

The Linux [read-only MCP host](README.md#read-a-v2-archive-over-mcp-on-linux)
uses rustix for pipe handling and starts without mounting pert-ui.

## UI tooling handoff

The [pilot](../../plans/ui-tooling/README.md) uses scoped queries, exposed
parts, driver input and CPU capture. Keep UI handles local. Resolve project
fields independently of presentation and keep MCP transport in the application.

The global layout reserves 144 logical pixels for the editor. Without
the scrollable EditorSpace, `resized_workspace` still reports an empty
module tree hit area. Keep both mechanisms. The `compact_actions_and_resize`
test checks both trees, the canvas and the two bottom tools after resizing
back to 1280 × 820 at 125% zoom.

Keep deferred expansion synchronization for now. The controller's
`expanded_binding` returns a read-only signal and `InlineToggle` takes
a writable one. Recheck a restored collapsed keyboard, first toggle and
reset in `replacement_switches_commands_only_after_the_original_closes`
when revisiting that binding.

## Before adding a component

1. Run `cargo tree --locked -p pertylizer-studio --depth 1`. Inspect the matching
   revision's `api/pert-ui/cpu.txt`, `api/pert-ui-extras/default.txt`, public
   re-exports, examples, gallery and interaction tests. A runtime implementation
   detail alone is insufficient. Verify the import against Studio's features.
2. Try a stock component, then composition over the public API. Exercise focus,
   keyboard, pointer cancellation, density, accessibility and detached views.
   Check the source of truth, validation, units and terminal edit delivery.
3. For an unmet need, explain the observable gap and the smallest local
   adapter below. Follow the [Studio instructions](CLAUDE.md) for framework
   requests. Revisit exceptions and this inventory when updating the pin.

## Inventory by workflow

The second column lists available candidates. The last column distinguishes
current use from work still to try.

| Need | Public surface | Studio decision |
|---|---|---|
| Shell and chrome | RegionLayout, Toolbar, ToolGroup, MenuBar, MenuItem, InlineReadout, InlineToggle, Tooltip | Compose the transport, menus and bottom restore buttons from these controls. |
| Editors and tools | Tabs, Tab, SplitPane, ToolWindowLayout, ToolWindowController, ToolWindow, StripeGroup | Retain global bottom tools, local panels and whole-editor detachment. Close detached Patch panels through the host even when the owner is hidden. Explicit redock still needs a visible owner. |
| View links | Link, Runtime::reveal, reveal_and_focus, reveal_child, EventContext::defer | Object visits focus the project selector and monitor the activation receipt. The window feedback component follows the diagram editor notification pattern. |
| Visits | NavigationHistory, HistoryNavigator, HistoryButtons, Breadcrumb | Use Back, Forward and the searchable list for editor visits. Evaluate side buttons and breadcrumbs when nested editing lands. |
| Commands | CommandScope, CommandContext, CommandId, KeyChord, MenuItem::command, CommandPalette, CommandReceipt | Edit and editor destinations use runtime commands. File dialogs, global tool toggles and editing a patch still have local actions. |
| Discovery | QuickPick, SearchField, ContentSearch, CollectionFilter, ListFilter | Module creation and connection pickers use QuickPick. Consider search and filters for large browsers. |
| Lists and properties | Tree, TreeSource, TreeController, ListSelection, VirtualList, Table, PropertyGrid | Keep instrument and module trees. Evaluate virtual rows for Tracker and tables for routing. |
| Numeric controls | ParameterSpec, Parameter, RemoteHost, InlineDecimal, InlineInteger, InlineSlider, NumberFormat, Toggle, InlineChoice | Keep revision-checked publication through [binding.rs](src/views/module/binding.rs). A remote submission is a proposal. V2 validates the native value. |
| Music controls | pert-ui-extras Knob, ArcOrigin, Fader, FaderOrigin | Standard continuous and stepped dials use Knob. Mixer module inputs and master use Fader with silence and unity markers. Negative inputs invert. Master remains nonnegative. The Mixer workspace remains illustrative. |
| Forms and drafts | TextField, TextArea, DraftEditor, Form, InlineText, Select, Collapsible, Grid | Keep local text undo in focused editors. Evaluate DraftEditor for explicit reload and conflict handling. |
| Canvas and geometry | Painter, Path, Shape, Shadow, ViewTransform, ZoomView, ZoomController, ScrollArea | Keep patch hit testing, socket geometry and typed graph gestures in Studio. The fixed Piano Roll uses Painter and pointer capture. Studio owns tick snapping, note IDs and edge hit testing because the toolkit has no native note editor. Check move, resize and Escape with `piano_roll`. Arrangement uses SplitPane, Toggle and Painter. Studio shares bar bounds between hit testing and drawing because AxisMapping has no track or clip ownership. Check placement and selection with `arrange_two`. |
| Files and feedback | FileDialog, FileBrowser, AlertDialog, Popover, Banner, ToastHost, ProgressBar | Use FileDialog and the status bar. Consider persistent banners for jobs and error recovery. |
| Live data | LevelMeter, Telemetry, SeriesSource, Mailbox, UiSender, BackgroundTask | Studio uses UI mailboxes. Verify source, rate, capacity and thread ownership before live metering or analysis. No implied audio-thread permission. |
| Layout recovery | Runtime::capture_workspace, restore_workspace, WorkspaceReport, WorkspacePath | Transfer only tool layouts and splits across mounted roots in memory. Report incomplete restoration. Reset from the new root’s defaults. Since restore bypasses on_change, WindowFeedback reads both tool states after controller attachment. Check the indicator and first click in replacement_switches_commands_only_after_the_original_closes. |
| Verification | testing::Driver, Runtime::inspect, Capture, DebugOverlay | Test visible state, geometry and authoritative values after settling. Test native focus and redock separately. |

## Ownership and exceptions

- The stock tool layout can leave only 64 logical pixels for nested tabs.
  Studio wraps the tabs in a ScrollArea. EditorSpace reports a minimum of
  one tab row and seven control rows, then fills the allocated space. Check
  the two trees at 640 × 480 with 125% zoom in `resized_workspace`.
- `replace_root` preserves focus on invalid candidates. Its transaction
  covers widgets only. Studio retains the staged mount because a native
  close intent can still fail after widget validation. See
  `wishlist_replace_root` and `replacement_switches_commands_only_after_the_original_closes`.

- The [command router](src/app/commands.rs) follows the open document. Reopening
  installs a new session and visit history under the existing shortcuts.
  Successful explicit navigation and user tab selections record visits.
  Restoring a visit never appends one. Detached window activation is a host step.
- V2 owns undo and redo. After a successful edit Studio reclaims the oldest
  applied entries above 32 steps or one snapshot budget, keeping at least
  the newest step. Admission allows one extra step and six snapshot budgets
  for two large entries with before and after images and reference lists.
  These are logical storage charges. A refused edit leaves history intact.
  A rollback after a projection failure blocks redo of that operation.
  A successful new edit
  after undo replaces the redo suffix. The history includes external document
  edits. File operations, layout, previews and key presses are separate.
  A new matrix and its first route currently take two transactions. Preserve
  this distinction in tests until V2 supports a single atomic creation and bind.
- The [progressive dial](src/components/progressive.rs) retains an extended
  logarithmic scale, an out-of-range indicator and a warning band. Check
  DragControl and DragFace before further custom input work. Waveform, ADSR,
  MSEG, patch canvas and note keyboard compose domain-specific gestures and
  drawing. Keep reusable presentation and input primitives in pert-ui.
- [Workspace checks](workspace-spec.md#verification-and-release-limits) cover
  the integration. On revision changes run the repository dependency gate and
  recheck open framework findings against the actual pinned revision.
