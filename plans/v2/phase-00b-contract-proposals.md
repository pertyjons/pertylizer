# Phase 0B: Contract Proposals

Date: 2026-10-21. Status: **Historical proposal; superseded by Current contracts**.

The accepted 0B decisions are now reflected in
[stable identity](specs/spec-project-stable-identity.md),
[application operations](specs/spec-application-operations.md),
[state boundaries](specs/spec-project-state-boundaries.md) and
[format envelope](specs/spec-project-format-envelope.md). The proposal body below
is retained as design history, including its then-unresolved questions. It is
not a competing normative authority.

This file makes P00B-T006/T007 and the state-boundary questions reviewable before
the maintainer decides them. It does not add a Current specification or approve a
format/API break. Decisions are collected in
[the decision inbox](phase-00b-decisions.md). Current specifications and accepted
ADRs still bind their existing consumers.

## Operation-result proposal

Decision owners: 0B-01, 0B-04, 0B-13; ADR-0035 and Phase 10B.

### Domain values and ownership

| Value | Proposed meaning and owner |
|---|---|
| `ProjectRevision` | Application-issued identity of one immutable canonical snapshot; not a dirty fingerprint, GUI stack depth, session-confirmed plan token or lowering-input digest |
| `ExpectedRevision` | Required precondition for an ordinary document mutation; reads and explicit session-only operations do not manufacture a document mutation |
| `OperationId` | Application operation identity, independent of a client, entity ID, revision and audio command sequence |
| `OperationEffect` | `Complete`, `Partial` or `None`, describing actual committed effects rather than diagnostic severity |
| `CompileImpact` | `None`, `Controls` or `Plan`, derived from changed authored semantics, with Plan dominating Controls |
| `DomainRef` | A tagged, typed reference to an entity of the canonical schema; no collection position or display name substitutes for identity |
| `Diagnostic` | Stable code, severity, explanation and optional typed target/field locator; display text is not a machine verdict |
| `ActivationState` | Separate runtime observation tied to the committed revision and session: pending, active, compile-failed, admission-refused or session-ended |

No proposed value is a primitive exposed to domain logic. The concrete revision
representation, document/session scoping and minting rules must be settled with
10A's identity model before accepting this contract. Equality of a revision must
identify the same immutable canonical snapshot in its declared scope. Reload,
fork and two open instances must not make stale requests appear current. A
revision supplied by an untrusted caller is a precondition, never allocation
authority. Exhaustion/collision fails before publication.

### Result fields

An operation result contains exactly these semantic fields; external field
spellings and protocol version are selected by the Phase 10E adapter:

| Field | Required semantics |
|---|---|
| Operation identity | The request's validated `OperationId` |
| Base revision | The actual canonical revision against which validation ran |
| Result revision | The revision after the operation, even when unchanged |
| Effect | Actual `OperationEffect` |
| Diagnostics | Ordered diagnostics; empty is an explicit empty collection |
| Compile impact | Impact of actual committed changes, not the attempted request |
| Created references | IDs minted and published by this operation; never private candidates |
| Affected references | Deterministic unique set of other changed entities |
| Item results | Present only for an explicitly declared non-atomic bulk coordinator; ordered in request order |

Runtime activation is a separately queryable/subscribable observation, not a
promise hidden in a successful document result. A snapshot may commit while its
compilation is pending or fails. The last valid plan continues under the current
Sound Core and host contracts; a client can see the authored/running distinction.

### Atomic mutation lifecycle

1. Validate operation syntax, service authorization, project/session identity and
   expected revision before staging. A stale precondition returns `None`, the
   actual unchanged revision and a stale-revision diagnostic.
2. Resolve all typed targets and validate numeric, reference and ownership rules.
   Stage candidate content, allocator changes, assets and the history entry away
   from the published snapshot. Asset writes before commit are provisional and
   cannot replace an asset referenced by an existing snapshot.
3. Admit declared document/resource limits. On failure, publish no content,
   revision, IDs or history entry. Release provisional resources off audio.
4. Publish the complete immutable content and its new revision with the matching
   allocation/history effect in one application commit. Notify adapters from
   that committed outcome. Schedule compilation/control work separately.
5. An actual semantic no-op returns `None`, no created/affected IDs and an
   unchanged revision. A committed complete operation returns `Complete` even if
   it includes warnings. Validation failure can contain errors with effect None.

`Partial` is forbidden for an operation advertised as atomic. An explicitly
non-atomic bulk coordinator may commit a sequence of complete item operations;
it reports the exact result of each attempted item, a declared stop/continue
policy, initial/final revisions and every committed ID. An error after earlier
commits is `Partial`, not `None`. A multi-item success with no changes is None.
No coordinator reconstructs an old engine snapshot and calls that atomic rollback.
The initial recommendation is to expose atomic compound mutations first and add
best-effort bulk behavior only when a real consumer needs it.

### Concurrency, history and jobs

All canonical mutation adapters use the same serialized application authority.
The optimistic revision check and publication are one indivisible application
step. No GUI-only or MCP-only mutation may bypass it. Retry is explicit; ordinary
mutations are not assumed idempotent from their name. At-most-once retry or
deduplication requires a bounded operation-record retention contract before it
is advertised.

Undo/redo operates on committed canonical changes and preserves the identity and
allocation rules selected in 10A. Save captures one immutable revision and asset
set; successful persistence updates the saved marker for that captured revision
only. A later edit remains dirty. Jobs pin that same kind of snapshot under
ADR-0028; streaming/progress/cancellation remain refused task selections until
its Phase 10B consumer is accepted.

### Falsifiers and conformance cases

- The final item of an atomic compound operation is invalid: none of the earlier
  candidate changes, IDs or history is visible.
- Two adapters mutate from the same expected revision: at most one commits; the
  other reports stale input with the actual committed revision.
- Reload or a second project/session cannot turn an old expected token current.
- A warning does not erase a committed effect; an enqueue does not claim activation.
- Failed compilation preserves authored state plus a visible failure and the last
  valid plan, instead of silently reverting the document or claiming new audio.
- An old in-flight save finishing after another edit cannot clear that edit's
  dirty state; failed persistence changes neither the old file nor saved marker.

**Unresolved acceptance points:** revision representation/scope and exact
canonical operation/history schemas. These are actual contract prerequisites;
this proposal is not marked complete or Current while they remain open.

## State-boundary proposal

Decision owners: 0B-01/05/06/13; ADR-0013/0018/0034 and Phase 10A.

Use the mutually exclusive classes in the
[state inventory](inventories/state-ownership.md#v2-ownership-classes).
`EditorMetadata` is part of the document, not an independent save supplier.
For every retained field, the canonical schema declares exactly one owner and a
typed reference/value rule. Conversion diagnoses removed/session-only fields.

| Boundary | Proposed rule | Observable violation |
|---|---|---|
| Authored musical content | Project Core stores instruments, notes, graphs, routing, automation, tuning references, seed and canonical asset references | A headless save needs a GUI/engine overlay to recover authored content |
| Editor intent | Persist approved layout/group/analyzer intent with typed node references and explicit ordering | Reordering nodes retargets layout/groups, or editor-only mirrors supply the save |
| Runtime session | Holds transport position, active connection, held input, monitoring, active take, compile status and keyboard state | Opening a document silently restores a live device or outstanding held notes |
| User settings | Holds preferences/default author/default device choices; defaults seed a new document only | Changing global settings rewrites an existing project's author or authored tuning |
| Host/service configuration | Owns resource profiles, listening endpoints, filesystem access and authorization | A project file grants itself service access or silently changes host policy |
| Jobs and telemetry | Pin/read canonical content or declared taps without becoming authored content | Opening an observer changes the semantic document digest |

Do not equate the content classification of a field with its wire encoding.
The state inventory already records the maintainer's focus/octave/solo choices.
Their typed canonical representation, the exact track/source/channel ownership
schema and the stable-ID rule still need their owning contract acceptance. The complete
state schema and its coverage tests must exist before enabling 10A consumers.

## Format-envelope proposal

Decision owners: 0B-02/03/05/07; ADR-0014/0016/0017 and Phase 10D.

### Container and decode dispatch

Recommended native V2 container: ZIP containing exactly one `project.json` and
canonical assets under content-addressed paths. Readers detect the container
before attempting JSON decode and validate archive paths/duplicate entries and
declared resource limits before extraction or allocation. Files are read without
extracting untrusted paths into arbitrary filesystem locations.

Recommended root envelope in `project.json`:

```json
{
  "format": "pertylizer-project",
  "version": 2,
  "document": {},
  "assets": []
}
```

This is a field-shape example, **not a valid empty project**. `format`, `version`,
`document` and `assets` are required; unknown root fields, duplicate object keys,
wrong types, unknown versions and explicit null are rejected. A supported version
must be checked before its document decoder runs. Missing fields never receive
defaults to disguise an older format. The `document` body uses the canonical 10A
schema once accepted; it is not an arbitrary JSON extension bag.

Do not overload V1's string version `1.1`, its file_type semantics or its sample
IDs. V1 plain JSON, patches and bundles go to a separate converter selected by
their own declared input contract. The V2 reader does not reinterpret them.

### Asset records

Each proposed asset record has required typed asset identity, relative canonical
path, byte length, digest algorithm/value and encoding description. Sample
encoding metadata includes validated rate, channel count and frame count;
authored name, description, root note, loop/crop and ownership live in canonical
document records referencing the asset. File paths and source provenance are not
the asset's identity. Shared bytes can share one asset while sample entities keep
distinct authored metadata and stable entity IDs.

Recommend SHA-256 of exact canonical bytes, with the path derived from that full
digest. Verify both declared length and digest before publishing the project.
The exact digest spelling/path grammar, canonical audio byte encoding, treatment
of imported originals/provenance, archive limits and required codec set need
acceptance before implementation. They are deliberately unresolved here rather
than guessed from V1 WAV packaging. Prepared resampling/compiled caches are never
accepted as substitutes for missing canonical source assets.

### Validation, conversion and atomic opening

1. Decode container/envelope within configured limits, without mutating the open
   project or engine. Reject duplicate archive paths/object keys and traversal.
2. Decode the known canonical version with closed schemas, required fields,
   checked finite numeric domains, valid allocation history and typed references.
   Unknown fields are refused at every closed nested record as well as the root.
3. Verify referenced assets and declared byte/encoding metadata. Missing,
   inconsistent or corrupt assets are diagnostics, never silent empty samples.
4. Compile/admit the proposed document according to the selected open policy.
   The policy must explicitly say whether an unrenderable but valid document may
   open for editing; it cannot claim that its audio is active.
5. Atomically publish the validated document/asset ownership and initial canonical
   revision through Application Core. Failure preserves the previously open
   project and its current valid runtime owner. Host retirement still follows
   the existing I/O ownership contract.

The converter has an explicit source contract, produces a new V2 candidate plus
per-field/capability diagnostics, and never modifies source bytes. The recommended
first version either converts the complete supported input or refuses. A future
lossy mode requires an explicit user selection and a retained loss report; it
does not obtain a faithful/parity verdict. No fallback default retargets an
unresolved entity, parameter or asset reference.

V1 owner-qualified identity mappings, legacy modulation addresses, note/rack
conversion, script seed fidelity and catalog dispositions follow the
[identity inventory](inventories/identities.md), capability inventory and current
lowering/fidelity specification. Conversion is not implemented by this proposal.

### Determinism and tests

Semantic serialization orders unordered maps/entity sets canonically by their
typed keys while preserving musical/effect/placement order. Hash canonical
semantic content, not ZIP timestamps, compression output, runtime telemetry,
prepared cache bytes or host configuration. The exact semantic digest protocol
belongs to 10D and must close P05-R002 before being used for migration verdicts.

Required fixtures reject wrong/old versions, unknown/missing/duplicate fields,
invalid values, broken IDs/references, duplicate/traversing archive paths,
missing/corrupt assets and inconsistent sample geometry. Positive fixtures retain
all approved authored/editor fields, asset metadata and canonical PCM. A control
that drops each omission-prone field must fail its preservation assertion.
Save failures must preserve the previous complete package and saved-revision
marker; write/rename success is reported before advancing that marker.

**Unresolved acceptance points:** canonical document/ID schema, asset record and
audio encoding, bounded archive policy, strict versus editable-invalid open and
initial retained catalog. These block T007 acceptance/implementation; the example
envelope does not silently settle them.
