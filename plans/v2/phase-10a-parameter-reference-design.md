# Phase 10A: stable parameter-reference completion

Status: user-approved implementation integrated into the uncommitted worktree,
2026-10-25; see the [approval record](phase-10a-approved-model-breaks.md).
The design and staged qualification history below precede that authorization.
This work addresses the open stable-reference exit, not the already qualified
reusable-source independence exit. The prior goal turn completed that exit and
is classified as progress.

## Current defect boundary

`automation::AbsoluteTarget`, `timeline::RelativeTarget::Node`, reusable
`ThisTarget`, track-owned `ThisTarget`, and `mod_matrix::ModulationParameter`
carry `ParameterKey`. Native descriptors have fixed semantic keys, but dynamic
DSP Script knobs have retained `ScriptParameterId` values scoped to their owning
Script. Script bindings already distinguish these address spaces in
`ScriptParameterAddress`. Other parameter-target vocabularies do not.

The present semantic clip resolver returns the authored key; it does not compile
or validate the target descriptor. Therefore this is an incomplete identity
contract, not evidence of an observed running-engine retargeting bug. No renderer
behavior is inferred from authored acceptance. Script reservation names are not
freely renameable labels: a new name reserves a new local ID and prior names/IDs
remain retained. The proposed fix must preserve that law.

## Proposed common selector and complete affected scope

Introduce a closed tagged `ParameterSelector` with `Native(ParameterKey)` and
`Script(ScriptParameterId)`. The surrounding owner or explicitly bound node slot
supplies the Script identity. A local ID without its owner is never a globally
resolved identity. Existing explicit Script-binding addresses may keep their
wire shape and expose conversion to this selector for shared validation.

Use the selector for every absolute automation target, every track/clip
`ThisTarget`, relative Node target and ModMatrix source/destination parameter.
Mod Grid reuses `RelativeTarget`, so its source vocabulary must move too. Update
semantic resolution, exhaustive copy walkers, all repository-local consumers,
normal-dependency witnesses, schema fixtures and field inventories together.
The fix must not create a parallel name-based fallback or resolve by display
name, collection position, module prefix or current runtime slot.

Native keys remain descriptor keys, not globally allocated parameter IDs.
ModMatrix's fixed slot role keys remain typed role-derived native keys; their
position is domain-defined and does not identify a dynamically authored entity.
Existing Script binding selectors are lexical source tokens associated with
explicit typed targets, not a second project identity lookup path.

## Binding and validation law to assess before implementation

For a known concrete owner, a Script selector requires an existing DSP Script
and a reserved local ID in that exact Script's retained history, including a
retired knob. Native selectors on a DSP Script are rejected. Script selectors
on non-Script nodes or track/channel/instance/patch/bus owners are rejected.
Native descriptor availability remains compiler admission, as today.

An explicitly unbound track target or node slot retains typed editing intent;
it cannot yet prove Script history membership because it has no concrete owner.
Every later explicit binding must check against the newly identified owner.
No missing-ID lookup falls back to a matching knob name. Binding a local ID on a
second Script is an explicit context choice, never an automatic equivalence
between the two Scripts' local ordinal spaces.

Relative Node binding ownership failures continue to produce the existing
`DifferentSourceOwner` semantic unavailability; this change must not widen what
DSP nodes a context may address. Membership of a Script ID is checked against
its explicitly named concrete node whenever a node is present, even if the
placement's instrument does not own it. `ThisTarget` uses only an automation
track's explicit target. Pattern `ThisTarget` remains invalid. ModMatrix
references retain their existing graph/ordinary-node role restrictions; this
proposal does not admit child Script targets where they were previously refused.

## Falsifiers and stopping rule

The design fails if a key-only Script target remains accepted as canonical
identity; an unreserved ID is admitted for a bound Script; a local ID resolves
in another owner by accident; copying a Script fails to carry its parameter
namespace; tombstoned IDs lose their identity; or binding/unbinding a relative
source silently invents a different selector. It also fails if any current
parameter-target family is missed, or the implementation widens graph roles.

Conformance must cover absolute root/track lanes, track `ThisTarget`, both reusable
source forms, Mod Grid relative targets and ModMatrix parameter reads/writes;
active and retired local IDs; exact owner/id failures; explicit unbound intent;
copy/import/namespace remapping; deterministic serialization; and old-input
rejection. Test actual validation/publication and context resolution, not just
the selector's standalone serialization. Re-run composed proposal witnesses and
the complete repository gate for the final implementation.

A false identity claim, missing target family, role widening, unchecked bound
Script ID or contract hole blocks acceptance. Optional implementation detail does
not. An independent design consultation must assess the bound/unbound asymmetry
before this law is built into canonical validation. The reader must not author
the constraints or delegate its review.

## Approval boundary

Changing existing `parameter` fields from strings to explicit tagged selectors,
and changing the corresponding Rust field types, breaks the unfinished Project
prototype's persisted/Rust contracts. Prepare a complete isolated patch and its
verification before asking for specific approval. Do not change Main's accepted
schema while approval is pending. The existing pending Script-v2, Mod Grid root,
Chord/color and Arp request proposals do not approve this separate break.

The proposed tags make old key-only input fail clearly, with no inference or
migration. The [implementation boundary](inventories/parameter-reference-boundary.md)
now proposes an explicit unversioned prototype break until the native-file
envelope in 10D. Its rationale, nine old-input rejection cases and separate
required user approval are recorded there. The final source review and complete/composed gates assessed that concrete
choice without granting the required user approval.


## Initial consultation and isolated foundation — 2026-10-24

The [design record](reviews/phase-10a-parameter-reference-design-results.json)
retains a current-schema counterexample and the consultation outcome. A normal
public consumer validates and round-trips absolute project/track targets,
track `ThisTarget`, pattern/clip Node slots, clip `ThisTarget` and ModMatrix
parameter reads/writes against a DSP Script with no reserved parameter IDs.
The semantic clip resolver returns the key. This establishes the storage-contract
gap; it establishes no actual rendering behavior.

Claude exited 1 because its weekly quota was exhausted. Gemini was also checked:
it exited 55 with an unsupported-client authentication failure and an untrusted
workspace refusal. It performed no review. A fresh read-only Codex CLI process
reviewed the declared design without delegation and found no blocking design
defect. This is the AGENTS/CLAUDE same-family review waiver, not a qualifying
independent review. The waiver and unavailable-reader reasons must be named in
any eventual commit using this consultation; they cannot support a merge to main
or a release. No reader authored these constraints and no contract was approved.

At the initial stage, `/tmp/pertylizer-10a-parameter-reference-proposal`
contained the tagged selector and shared known-owner history check, reused by
existing Script-binding validation without changing that binding's saved shape.
Two selector tests, five existing Script-binding tests and all fifteen consumer
tests pass; the fifteenth is explicitly the temporary old-schema counterexample,
which must become rejection conformance in the final proposal. Package Clippy
passes without warnings. These are partial development checks, not a complete
gate or final code review. At that stage the selector was not yet integrated into automation, ModMatrix,
copy/resolution and every consumer. Later integration/qualification supersedes
that initial status; specific contract approval remains required.
Main's Rust and accepted schemas are unchanged; five exits remain checked and
three open. The entire Phase 10A objective remains active.


## Current integration state

The integrated worktree includes the approved Mod Grid root and parameter-reference
changes, composed from the previously verified isolated proposal. All nine target families, semantic output types,
normal consumers and known-owner validation are integrated. The temporary old
acceptance test is replaced by constructive rejection/round-trip/copy/publication
conformance; twenty consumer tests and the Project package tests pass. The
[implementation boundary](inventories/parameter-reference-boundary.md) describes
the current scope and completed full/composed qualification. The earlier foundation
section records the initial stage, not the current integration state. The full
stable-reference exit still requires its separate whole-scope audit.
