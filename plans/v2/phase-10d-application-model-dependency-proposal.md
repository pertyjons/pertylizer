# Phase 10D application-to-model dependency proposal

Status: Approved by the maintainer on 2026-11-11. The dependency and boundary
changes are applied and pass the full Linux gate. GUI integration remains
unqualified; see the [work record](phase-10d-application-file-service-work.md).

The maintainer explicitly approved all three linked dependency/format requests.
This approval covers the exact dependency and feature scope below; implementation
and qualification remain due.

## Requested dependency change

Move the existing `pertylizer` to `synth_project_v2` path dependency from
`[dev-dependencies]` to `[dependencies]`, without an optional feature gate.
The [exact manifest and boundary-control patch](reviews/phase-10d-application-model-dependency.patch)
records the approved change. Its declarations and boundary expectations are now
applied; the patch is historical and must not be reapplied. Production consumers
and final qualification remain due.

This makes canonical document authoring, native validation, V1 data conversion
and serial file authority available to the shipping application, including a
headless build. These operations belong to project files and do not require a
selected audio renderer. The request therefore names one unconditional normal
edge rather than making file recognition depend on `v2-lowering` or
`v2-mixed-app`. It does not select native project files as the default save
format or enable a new renderer.

The dependency is already present in the lockfile as a development consumer.
The model's current normal dependencies are `getrandom`, `hound`, `libm`,
`serde`, `serde_json`, `serde_path_to_error`, `sha2`, `thiserror`, `synth_core`,
`synth_script`, and the separately approved/promoted `zip`, `flate2`, and
`crc32fast`. Its Core V2 and V1 engine/module conformance oracles remain
development dependencies. The proposed edge must not turn any of those oracles
into normal or build dependencies. No external library version is requested
here. Normal graph/feature deltas, lockfile and release attribution effects must
still be checked when the production change is built. The requested external
feature scope includes the model's existing workspace `getrandom` declaration
(including `std`) in shipping builds. Newly resolved external versions or other
unexplained external feature additions require review before acceptance; they
cannot be waved through as an incidental consequence of a local path edge.
The current locked headless inverse feature graph already reaches `getrandom
0.3.4` through `tempfile`'s default/getrandom features; that output does not show
`getrandom/std`. The proposed model declaration explicitly enables `std`, so
the request includes that feature effect rather than asserting no feature delta.

## Consumer and ownership plan

The intended production service and file adapter trees are
`crates/pertylizer/src/app_services/native_project/` and
`crates/pertylizer/src/io/native_project/`. A Core adapter belongs under the
existing feature-gated `src/lowering/` tree, with its existing renderer gates.
GUI integration calls that service from `gui/egui_backend/project_flow.rs`.
The source inventory may grow only for those actual service/adapter modules
and their module declarations/call sites as part of the independently reviewed
implementation. It does not grant other subsystems direct model ownership.

The application file service will own one `ProjectFileRoot` for its lifetime.
Native replacement consumes validated loader output under its exclusive file
authority and uses `prepare_native_replacement`; V1 project import uses the
root's private source/job and managed import replacement. The existing shared
instance mint, namespace reservations, close intent, recording custody,
independent successor preparation and actual old-runtime retirement remain the
authority for publication. GUI, recent-file and programmatic file requests must
reach that service rather than opening through a bare constructor or handing
frontend-decoded content a saved-file marker.

The existing `gui/egui_backend/project_flow.rs` and `project_apply.rs` still use
V1 `ProjectFile`/engine state. Adding a dependency cannot itself make those
routes native handlers. Integration must supply a real canonical application
owner and runtime adapter, preserve failure/abort custody and surface conversion
inspection separately from native persistence. Native editing-only documents
must remain editable with named diagnostics when compilation is unsupported.
The current `gui/egui_backend/v2_flow.rs` playback switch is not that canonical
document owner, and its V1 lowering route cannot be used to reopen newly saved
native documents.

Archive promotion remains subject to the separately approved
[archive dependency request](phase-10d-archive-dependency-proposal.md).
Durable recovery remains disabled until the separately approved
[publication/format proposal](phase-10d-recovery-publication-proposal.md) is
implemented and qualified. Neither existing virtual archive fixtures
nor the real-file test backend establish native production recovery.

## Boundary controls and stopping rule

The attached boundary patch permits exactly `pertylizer` as a normal dependent
of the model under all workspace features and targets, and continues to require
no build dependent. It preserves the existing exact test-source inventory and
include controls. This lexical inventory detects direct naming of the crate;
it does not prove the absence of indirect Rust access through alternate include
spellings or re-exports. Production review must check those routes as well as
extend the inventory with its actual consumer files in the same change.
The existing model-to-Core and model-to-V1 normal/build dependency prohibitions
remain in force, as do Core's separately approved application feature edges.

Falsifiers are a second normal model consumer; a build consumer; a normal model
edge to either renderer or V1 module oracle; a native handler using the V1
lowerer; publication before real managed retirement; an unexplained external
package/feature delta outside the requested scope; or claiming native file
support from this manifest move alone. Any such result blocks acceptance.

After approval, apply the patch with the production consumer implementation,
review the complete uncommitted dependency/consumer scope independently and run
the complete repository gate from [AGENTS.md](../../AGENTS.md). Check default,
headless, all-feature, `v2-lowering`, `v2-mixed-app` and MSRV builds, resolved
normal/build graphs, existing conformance consumers and actual native/import
failure paths. A successful patch dry run is only patch applicability evidence;
it is not compilation, runtime or phase-exit qualification.

## Approval boundary

[AGENTS.md](../../AGENTS.md) requires specific approval for a shipping dependency
edge. The standing Rust API-break approval and general instruction to implement
10D do not name this edge. The 2026-11-11 approval permits the application-to-model edge and its bounded
consumer integration. The other two requests were separately approved in the
same decision. No unsafe code or phase exit is approved.
