# Project Instructions for Pertylizer

## Scope and priority

These instructions apply to the entire repository. More specific instructions in
a nested `AGENTS.md` take precedence for files below that directory.

### Language

All code, comments, UI strings, documentation, and commit messages are in
**English**.

### Development scope

Develop new features in Studio and V2. Keep V1 and its standalone visualizer
as references and maintain existing import, verification and release paths.
At the workspace root Cargo defaults to Studio. Select V1 explicitly with
`-p pertylizer`. The egui and V1 engine guidance below applies to legacy code.

### Project phase and compatibility

Pertylizer is in active development. Backward compatibility is **not promised**.
The user's 2026-10-26 standing approval permits clean breaks to internal and
public code APIs throughout the repository when they improve code structure,
simplicity or functionality. Update all affected repository-local consumers in
the same change. Compatibility shims are not required unless requested.

This approval does not cover changing an existing persisted format or native
serialized meaning, manifest, wire contract, protocol, shipping dependency edge,
a separately declared supported external-consumer contract, or introducing
`unsafe` code; those still require specific approval. The user separately
approved best-effort V1-project-to-V2 conversion on 2026-10-26:
conversion differences and omissions must be reported, and native V2 is not
required to reproduce V1 execution behavior. This does not authorize silent loss
or reinterpretation in native V2 files.

`synth_engine_v2` remains an explicitly unstable experimental boundary until a
production dependency or supported external consumer is declared. Its existing
2026-09-01 API-break approval is included in the broader standing approval above.

After approval, make the break cleanly; compatibility shims and migrations are
not required unless the user asks for them. For persisted and wire contracts,
prefer a format or protocol version change. Never silently give an existing
version or serialized field a different meaning. If an approved break remains
unversioned, document that decision and make old input fail clearly rather than
being misinterpreted.

---

## Read before working in an area

| Area | Instructions |
|---|---|
| Studio and pert-ui | [Studio](crates/pertylizer-studio/CLAUDE.md) |
| V1 application, egui and thread model | [Legacy application](crates/pertylizer/CLAUDE.md) |
| V2 design and current specifications | [Core V2](plans/v2/README.md) |
| Shared V2 rules, parameter fields, ports and editor capabilities | [Shared contract ownership](#shared-contract-ownership) |
| V2 engine and simulator | [Engine](crates/synth_engine_v2/CLAUDE.md) |
| V2 persistence and probes | [Project](crates/synth_project_v2/CLAUDE.md) |
| Planning and status | [Plans](plans/README.md) |
| Before using the synth MCP server | [Mandatory feedback rules](docs/workflow/mcp.md) |

## Required delivery workflow

### Before committing

First inspect `git status --short` and the relevant diffs. Preserve unrelated
changes already in the worktree, and do not stage them. "Clean" below means that
the checks report no warnings or errors and that the intended change contains no
unexplained files; it does not mean that the worktree has no uncommitted change.

Choose the smallest gate that covers the changed risk. While iterating before
a commit, run only the narrowest targeted test targets or filters that exercise
the edited code (`cargo test -p <pkg> --test <target> <filter>` or `--lib
<module>::`). Reserve the commit gate for an intended commit. For implementation or
a local preview, stop after verifying the affected behavior unless broader
checks were requested.


Before selecting or running checks, read the
[gate table and commands](docs/workflow/gates.md#gate-selection).
Use the strongest applicable row, including its reviews and affected features.
Add the [JSON matrix](docs/workflow/gates.md#json-feature-union-matrix-gate)
only when its own rule applies, even for merges and complete gates.

| Change | Base verification |
|---|---|
| Documentation | Select by risk, including evidence and normative review |
| Ordinary Studio or other Rust | Targeted checks on affected packages |
| Ordinary engine V2 | V2 plus targeted V1 application |
| Boundary-sensitive changes or merge to main | Core plus affected checks |
| Feature, dependency or build configuration, phase exit or release | Complete, except qualifying Studio pert-ui revision updates |

For [squash merge reuse](docs/workflow/gates.md#squash-merge-reuse), inspect
and stage the intended paths before the branch gate and record the tree ID
with each result. Repeat the checks below before committing.

Before the commit, inspect `git status --short`, `git diff`, and
`git diff --cached`. Stage only the intended paths:

```bash
git add -- <path>...
git diff --cached --check
git diff --cached
git commit -m "<short description of changes>"
```

Use `git add --all` only after verifying that every worktree change belongs in
the same commit.

### Review and design protocol

Before designing measurements or durable decisions, reviewing or repairing,
follow the [review protocol](docs/workflow/review.md). Independent readers
must have fresh context, belong to a different model family and never
delegate. Invoked readers must also read the protocol. Use its exact
invocation. If no qualifying reader is available, a fresh same-family
reader may substitute only under the documented waiver. Name the waiver
and reason in the commit. No waiver applies to a merge to main or a
release. Report findings before acting.
Re-run affected checks and apply the focused reread rules after repairs.

### Merging a branch to `main`

Follow the [merge procedure](docs/workflow/gates.md#merging-a-branch-to-main).
Always squash. Reuse verified results for identical trees with unchanged
inputs and qualifying reviews for unchanged content. Delete the branch
only after the squash commit succeeds.

### Creating a new version

Follow [`docs/workflow/release.md`](docs/workflow/release.md), which also fixes
the `docs/history.md` style.

---

## Engineering invariants

### Shared contract ownership

Give each semantic rule one owner. Before adding or changing a rule, find
the applicable [V2 specification](plans/v2/specs/README.md), the executable
definition and its consumers. Reuse that definition or move the rule to a
shared owner within the existing dependency boundaries. Avoid parallel
allowlists, range checks and type inference in Studio, MCP and rendering.
Keep independent test oracles and boundary validation.

- For native patch fields start with the [parameter register](crates/synth_project_v2/src/authoring/parameter_domains.rs)
  and [discovery and edits](crates/synth_project_v2/src/authoring/parameter_fields.rs).
  Edit the [source table](crates/synth_project_v2/src/authoring/parameter_domains/v2-parameter-domains.csv)
  and run `python3 -B scripts/generate_v2_parameter_domains.py` for generated fields.
  Typed decoding checks local values. Validate references against the full
  candidate document. Use the existing [grid](crates/synth_project_v2/src/authoring/parameter_fields/grid.rs)
  and [instrument](crates/synth_project_v2/src/authoring/instrument_ranges.rs)
  definitions for their respective fields. Display travel, playback behavior,
  modulation support and live editability are separate questions. Resolve
  dynamic Script fields from their declarations. Check live availability
  against the [native bindings](crates/synth_native_render/src/owned_patch/jobs/live_parameters.rs)
  for the active plan. Check [matrix targets](crates/synth_native_render/src/owned_patch/modulation/targets.rs)
  and [automation conversion](crates/synth_native_render/src/owned_patch/automation/values.rs)
  separately. Test Script output names and binding representations from
  authoring through [native compilation](crates/synth_native_render/src/owned_patch/scripts.rs).
- For cables distinguish [catalog metadata](crates/synth_project_v2/src/authoring/presentation/ports.rs)
  from [voice signal resolution](crates/synth_project_v2/src/voice_signals.rs)
  and [native admission](crates/synth_native_render/src/owned_patch/lower.rs).
  A category or label alone cannot establish placement, routability or
  observation support. Preserve the distinction between direct cables and
  modulation routes. [Known gaps](plans/studio-signal-audit.md) are an
  investigation record.
- When changing a shared rule, update affected consumers and test agreement
  in both directions. Check what consumers offer against what the owner
  accepts, and cover supported cases consumers should expose. Include
  rejected cases and document intentional differences. Keep audio-thread
  execution bounded by preparing any required mappings off the audio thread.

### Newtypes for domain concepts (critical)

Never use a raw primitive for a domain concept. Search the codebase first; a
suitable newtype likely exists.

```rust
// Wrong: raw primitive for a domain value.
fn set_frequency(hz: f32) { ... }

// Right: the unit and invariant are explicit.
fn set_frequency(freq: Hertz) { ... }
```

Raw primitives are acceptable for loop counters, intermediate arithmetic, and
FFI or serialization internals.

Newtype invariants:

- Fields are private unless an external representation requires otherwise.
- Construction validates the domain invariant. Use `Result` or `TryFrom` for
  fallible external input; invalid values must not enter domain logic.
- Clamp only when clamping is explicitly documented domain behavior. Do not
  silently replace invalid persisted, protocol, or user input with another
  value.
- Expose named accessors such as `as_f32()`. Implement only arithmetic meaningful
  for the unit; a newtype protects a concept rather than merely renaming a
  primitive.

### State changes and errors

- Never discard a `Result` or boolean success value from I/O, serialization,
  command sends, state reconstruction, or persistence.
- Propagate failure, surface a diagnostic, or explicitly document why failure is
  harmless. Best-effort behavior must not silently leave engine or project state
  at a default or partial value.

### Serialized contracts

- Breaking a serialized or protocol contract requires the explicit approval
  described under [project phase and compatibility](#project-phase-and-compatibility).
- Prefer a format or protocol version change for every approved semantic break.
  No backward reader or migration is required unless explicitly requested, but
  old data must never be silently reinterpreted as the new contract.
- Closed persisted schemas, manifests, receipts, and protocols use
  `#[serde(deny_unknown_fields)]` so misspelled fields cannot be ignored.
- Required fields do not use `#[serde(default)]`. Optionality is deliberate; when
  it matters, preserve missing versus explicit `null`.
- Add round-trip tests and rejection tests for unknown, missing, and invalid
  fields, including old-version rejection when an approved break has no
  migration.
- Persisted output is deterministic: use canonical ordering or sort collections
  before serialization and digesting.

### Numeric invariants

- Validate external and persisted numeric values at the boundary. Reject
  non-finite floats and out-of-domain values unless a documented saturating type
  owns that policy.
- Prefer `From` for infallible conversions and `TryFrom` for checked conversions.
  Avoid `as` casts at domain boundaries and keep units typed through calculations.
- Use `total_cmp` when floats require ordering. Do not use raw floating-point
  values as identity or map keys without a documented canonical representation.

### Stable identity

- Do not use collection position, vector index, display order, name, or module
  instance number as persistent identity unless the domain explicitly defines it
  that way.
- Keep stable IDs distinct from indices, counts, ordering positions, and sample
  or tick offsets through their dedicated newtypes. Reordering a collection must
  not change what persisted references identify.

### Code style

- Use `Self` in impl blocks, not the type name.
- Use `thiserror` for error types; do not manually implement both `Display` and
  `Error`.
- Do not use `.unwrap()` or `.expect()` in production code. Use `?`, `if let`, or
  an explicit safe default such as `unwrap_or` where the fallback is correct.
- Use `pub(crate)` for internal types and minimize public API surface.
- Add `#[must_use]` to newtypes and builder methods.
- Do not add `unsafe` code without discussing it with the user first.

### Real-time safety

In `process()` functions and other real-time-critical code:

- Do not allocate on the heap. This includes operations that may allocate even
  if capacity often happens to be available, such as `Vec::push`, plus
  `Box::new` and `String::clone`.
- Do not acquire blocking locks, including any `Mutex` or `RwLock` read/write
  guard.
- Do not panic. Avoid `unwrap`, `expect`, unchecked assumptions about indices,
  and indexing that has not been proven in bounds.
- Do not perform system calls, file I/O, or logging.
- Use preallocated buffers, atomics, and lock-free structures. An explicit safe
  fallback such as `unwrap_or(0.0)` is allowed when zero is the correct domain
  behavior.
- Use `for` loops for DSP sample processing. Keep iterator-based traversal
  outside the hot path.

### Clippy exceptions

The only pre-approved Clippy exceptions are `too_many_lines` for large
`process()` functions, `cast_precision_loss` for `usize` to `f32` conversion in
audio code, `cast_possible_truncation` when the value is proven to fit, and
`chunks_exact_to_as_chunks` inside an evidence harness whose recorded figures
were measured on the existing code shape, where the rewrite would change the
bounds checks the timed loop emits. Every exception still needs a narrowly
scoped allowance at the relevant site.

## Repository tools

### pert-ui wishlist

For the [UI tooling plan](plans/ui-tooling/README.md#repository-ownership),
only the corresponding plan may be edited in pert-ui. Other Studio work
records pert-ui findings in the pert-ui checkout's `WISHLIST.md`, as
[`crates/pertylizer-studio/CLAUDE.md`](crates/pertylizer-studio/CLAUDE.md)
describes.

### Search and structural rewrites

Use `rg` for file discovery, literal text, and regular-expression searches. Use
`ast-grep` when the question concerns a syntax shape such as calls, expressions,
fields, or Rust items independent of formatting.

Quote metavariables so the shell does not expand them:

```bash
ast-grep run --lang rust --pattern '$EXPR.unwrap()' crates
```

Use the full `ast-grep` name; its `sg` alias is deprecated and may collide with
`shadow-utils`. After a structural rewrite, inspect the complete diff. A
syntactic match does not establish domain correctness or real-time safety.
