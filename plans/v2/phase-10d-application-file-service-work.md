# Phase 10D production application file service

Status: Cold file service implemented and full Linux gate passed. Windows runtime/durability and GUI integration remain unqualified.

## Scope and frame

Deliver the approved unconditional application-to-model dependency together with
real native archive file I/O and a serial application file service. GUI native
open/save integration must use that service's retained ProjectFileRoot. Existing
V1 GUI state and the V1 lowering switch cannot impersonate canonical ownership.
Native V2 meaning remains unchanged in this slice; V3 recovery follows under its
separate approval. Full GUI authoring migration remains a later phase obligation.

A failed decode, conversion, destination admission, write, or replacement must
leave the incumbent document and its unsaved state available. Successful manual
publication must distinguish a durable replacement from replacement followed by
parent-directory sync failure. No frontend-decoded document may gain a native
saved marker, and no successor may be published before actual incumbent runtime
retirement. An editing-only document must retain its canonical data and explicit
runtime refusal rather than being projected through V1.

## Implementation sequence

1. Apply the approved normal dependency and exact boundary inventory changes.
2. Implement a bounded regular-file adapter using synth_project_v2::archive and
   the existing durable atomic writer. Reject nonregular inputs before opening;
   retain alias checks and prepare .ptz.zip names in a separate helper before
   caller confirmation. Publish to the exact confirmed destination. Preserve
   external library versions and account for the approved getrandom/std effect.
3. Make unavailable native recovery an explicit immutable SaveBackend policy.
   A disabled backend must still support manual Save/Save As/Export Copy and
   protected close, must reject Autosave explicitly, and must never discover,
   fabricate, write or delete a recovery slot. Existing enabled backends keep
   their behavior. The production adapter stays disabled until V3 is qualified.
4. Own a single ProjectFileRoot in the application service, using its private
   native read and import job authority. Preserve managed replacement guards,
   close intent, source evidence, cancellation and original owners on failure.
5. Integrate actual frontend routes only with qualified owner/runtime adapters.
   Initial cold document admission is distinct from replacing a running owner;
   neither an empty unrelated ledger nor a stopped flag certifies retirement.
   Keep the existing V1 project usable until the transition can actually commit.

## Falsifiers and acceptance

Refuse acceptance for loss of incumbent data or source evidence, a false clean
marker, a recovery side effect while disabled, a second normal model consumer,
a new normal model-to-renderer edge, an unexplained external version/feature,
blocking/nonregular reads, or publication without real runtime retirement.
Exercise actual ZIP/PCM round trips, corrupt and resource-limited reads, write
failures before replacement, post-replacement durability refusal, aliases and
native extension handling, disabled recovery methods that fail if invoked, and
managed replacement refusal/abort custody. Run the full repository gate and a
fresh independent review over the final dependency/adapter/consumer change.
Optional implementation detail is not a blocker; a contract hole is.

## Design consultation

The concrete unresolved boundary is connecting current V1 GUI ownership to the
canonical managed replacement owner. Review the sequence and these falsifiers
before implementing that transition. The file adapter and explicit recovery
policy can be built independently while that consultation runs; they alone do
not qualify GUI native file support or Phase 10D exit.


## Pause checkpoint — 2026-11-11

The maintainer requested a pause at a suitable checkpoint. Do not resume work
without a subsequent instruction. No staging or commit has occurred.

Implemented draft changes: the approved application-to-model dependency moved
from dev to normal, and its normal/build boundary expectations were updated.
The SaveHost now captures a typed recovery policy once at construction. Disabled
hosts reject autosave before capture/queue admission, return no recovery offer,
skip manual-save recovery discovery and discard-close discovery, and allow
separate untitled sessions. Two tests use recovery-call counters/assertions and
check empty cleanup/warning receipts, including a backend policy changed after
construction. These changes are not a qualified application integration.

The [design consultation](reviews/phase-10d-application-file-service-design-review.txt)
rejects the original transition frame. Its disabled-recovery findings require
host-side branching, observable zero backend calls and fixed policy sampling;
the draft addresses these but has not received an independent implementation
review. Its V1 transition findings remain open: actual V1 retirement proof,
first-consumer obligations, exclusive post-commit GUI/MCP ownership, isolation
from V1 autosave, preservation of dirty state on failed transitions, V2/V3 writer
reachability, and cross-format/source-file protection. Define and independently
review these before wiring GUI native open/save. An empty canonical owner is
not a V1 runtime-retirement witness.

At this historical pause checkpoint, no production file adapter, canonical
application owner, GUI native route or native V3 implementation had been added. The earlier archive promotion's full
32-command receipt applies to that previous source snapshot, not this draft.
The full repository gate and final independent review remain required. The
initial targeted test attempt stopped on two unused-must-use warnings in the
new tests; those have been replaced with receipt assertions. The corrected
save-test run is recorded below when it completes.


The corrected [targeted result](reviews/phase-10d-disabled-recovery-draft-tests.txt)
passes all 43 save tests without warnings or errors, including both new disabled
recovery controls. No full gate or implementation-review acceptance is claimed.


## Resumed service boundary

The resumed milestone supplies an experimental library-level file service for
separately owned cold documents. Its opaque document handles never expose an
ApplicationService or runtime activation capability. It can create/open, edit,
save/export and explicitly close those cold documents through one retained
ProjectFileRoot; it cannot replace a running V1 or native document. Opening
another document leaves existing handles, dirty state and active paths intact.
The public service is an app-layer consumer of the approved normal model edge,
including headless builds. It is not a GUI cutover or a supported stable SDK.

No GUI, recent-file, MCP, V1 autosave or V1 lowerer route is changed by this
milestone. Thus it supplies no V1 retirement witness and does not discharge the
named first-product-GUI/renderer obligations. GUI native writers remain
unreachable before the approved V3 publication format and exclusive frontend
ownership/real retirement integration are qualified. This sequence avoids
turning the current V2 codec into a new GUI save format before its approved
version change. Native service reads dispatch by content; legacy input is a
named import-required refusal, not a native open or implicit overwrite.

Save targets the exact active path. A separate naming helper prepares the
case-insensitive native suffix before the caller confirms a Save As/Export Copy
destination. The save operation refuses unprepared names and never changes a
confirmed path; backend normalization is identity-preserving. The service does not import V1 in this
milestone and never marks V1 input as a saved native document. Import jobs and
source-path overwrite protection remain prerequisites for that later consumer.
Disabled recovery is sampled once by SaveHost construction and all relevant
host call sites branch; tests assert zero backend calls plus empty cleanup and
warning receipts. A backend policy change after construction cannot enable it.

The cold-service falsifiers add: a frontend can activate a runtime through an
opaque handle; an open/close failure removes an existing handle; Save retargets
an active path; legacy input creates a native saved marker; disabled recovery
calls any backend method; or any GUI/MCP/V1 path reaches the new native writer.
Full uncommitted review must inspect these boundaries and actual filesystem
controls before qualification. The V1-to-native GUI transition remains a
separately unresolved part of the broader integration, not an accepted design.


## Implementation review repairs

The first implementation review found a stray default-GUI test module
declaration, incomplete non-Unix identity handling, symlink open/save admission
mismatch, hidden Save As retargeting, misleading error naming, and missing
failure-path evidence. The module declaration is removed; final-component
 symlinks are refused on open, matching the writer. Authority errors are named
 for the complete file-service boundary. Explicit naming preserves suffix case
 and is separate from exact-path publication. Test-only directory-sync injection
 uses the real atomic writer, including actual replacement. Recovery methods
 panic in tests if reached while disabled.

At that repair checkpoint, the Windows identity issue remained pending the proposed
[dependency approval](phase-10d-windows-file-identity-proposal.md). No Windows
qualification or complete-gate acceptance is claimed. Windows directory
opening/synchronization also remains unqualified: the current durable writer
cannot open a parent directory with standard File::open on Windows. The implementation
review and focused repair results must be retained before qualification.


The [focused repair review](reviews/phase-10d-application-file-service-repair-review.txt)
accepts the Unix code repairs by inspection and retains the Windows blocker.
Its mechanical plan contradiction and missing proposed lockfile edge have been
corrected. The proposed Windows patch was amended to include Cargo.lock. Tests pin the
corrupt/nonregular and whole-input-budget errors, exercise uppercase Save As,
and check directory-sync refusal for both clean and edited documents. The
corrupt-open test is Unix-only until Windows identity is qualified; it must not
pass there merely because identity checking fails first. These test assertions
and mechanical repairs use author self-audit; they change no reviewed
production contract or qualification conclusion.

The [partial check receipt](reviews/phase-10d-application-file-service-repair-checks.txt)
records nine passing service tests under both default and headless builds,
clean headless all-target Clippy and formatting, and the fast documentation gate.
Full repository checks,
Windows durable-write qualification,
and GUI native ownership integration remain outstanding. No commit is made.


## Windows identity approval implementation

The maintainer approved the Windows-only same-file dependency after the
separate explanation. The manifest, lockfile edge and adapter patch are applied.
The existing locked package versions remain unchanged. Cross-platform tests now
require two distinct existing documents to open, refuse hard-link aliases on
open/Save As/export, and refuse path-resolution errors. The previously
Unix-only corrupt/nonregular admission test is enabled on Windows with exact
error assertions. Windows execution and durable-write qualification are still
separate obligations; the identity change does not repair parent-directory
opening or enable a GUI cutover. Full checks and independent review follow.


The final review found no blocking issue in the approved dependency patch. Its
wording corrections are applied: the missing-parent test is a path-resolution
refusal, not injection into the Windows identity API. The proposal now describes
its original limitation in past tense. A boundary test pins the Windows-only
normal dependency. A conservative repair additionally refuses comparison of
two absent destinations unless their resolved paths are identical; after an
external deletion, missing case variants cannot silently acquire two owners on
case-insensitive filesystems. The first owner and the proposed second document
remain available; an exact-path retry is still identifiable. This repair needs
focused review and restarts full qualification; the earlier partial run was
stopped during workspace test compilation and is not a completed gate.


## Verification checkpoint after approved Windows edge

The [final cross-family review](reviews/phase-10d-application-file-service-final-review.txt)
found no blocking defect in the Windows dependency and scoped service. Its
missing-destination repair received a [fresh-context same-family review waiver](reviews/phase-10d-application-file-service-focused-waiver.txt)
with no defects, after the qualifying reader hit its documented
[usage limit](reviews/phase-10d-application-file-service-review-unavailable.txt).
This waiver does not authorize a merge to main or a release; any commit must
name the waiver and its reason. No staging or commit has occurred.

All 12 native file-service tests pass on Linux, including exact path naming,
PCM round trips, ownership, nonregular input, bounded reads, disabled recovery,
and post-replacement durability refusal. The [Windows identity checks](reviews/phase-10d-windows-file-identity-checks.txt)
record the Windows-only dependency graph, its boundary test, successful Windows
library cross-compilation and the unsuccessful Windows test cross-build caused
by the host C-toolchain limitation. No Windows runtime result is claimed.

The full Linux gate passed its first six commands. The workspace test command
then stopped during the fourth JSON feature combination because the disk filled
and the linker failed; this was not a completed gate. Generated incremental
build caches were removed, freeing approximately 285 GB, with no source/config
hash drift. The maintainer subsequently requested disk cleanup; completed
Windows cross-build artifacts were also removed while preserving logs and the
installed toolchain. The workspace test command was restarted on the same code.
Its resumed 32-command runner retains the six earlier successful checks and
continues from command seven. At this checkpoint, final gate acceptance remained pending; the completed result follows below.


## Completed Linux verification

All 32 commands of the complete repository gate pass on the final source with
no diagnostic warnings or errors; the source/configuration hashes did not drift.
The [quality receipt](reviews/phase-10d-application-file-service-quality-result.txt)
links the machine results, source snapshot, review scope and waiver, and records
the disk-space recovery and unchanged-source continuation. The 12 service tests
pass with default features and headless. The final documentation/status updates
use author audit and the fast documentation gate.

The approved Windows dependency is applied and library cross-compilation passes.
Windows runtime file-identity testing, Windows durable publication, native V3
recovery and the actual GUI ownership/retirement transition remain outstanding.
This is a cold-library milestone, not a qualified GUI file flow or Phase 10D exit.
No staging, commit, merge or release has occurred.

## Native startup consultation — rejected frame

A separate [experimental startup frame](reviews/phase-10d-native-startup-consumer-frame.txt)
was considered while the recovery continuation gate ran. The
[independent consultation](reviews/phase-10d-native-startup-consumer-review.txt)
accepts that startup before constructing a V1 owner is distinct from pretending
to retire one, but rejects the frame as written. Current cold APIs do not finish
protected native replacement or import, a bounded source reader and source-path
protection are unspecified, and declared intent, compile/admission diagnostics,
first-consumer obligations and frontend isolation need concrete implementation
and evidence. No startup selector or GUI mode was implemented. This rejected
proposal does not discharge any phase requirement or approve a scope reduction.


## Maintainer integration stop — 2026-11-13

The maintainer explicitly requires stopping before integrating the native format
into the application and is unsure whether to proceed. Existing format/dependency
approvals do not authorize crossing this newly stated boundary. No native GUI
open/save wiring or shipping recovery enablement is implemented by this continuation.
The [stop checkpoint](phase-10d-recovery-work.md#stop-before-native-format-app-integration--2026-11-13)
preserves the test-only storage prerequisites and verification state. A separate
explicit decision is required before proceeding with native-format app integration.
