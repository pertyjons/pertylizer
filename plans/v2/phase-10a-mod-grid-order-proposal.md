# Phase 10A Mod Grid order and multiplicity proposal

Status: explicitly approved by the user on 2026-10-26 and applied to the active
worktree. The [integration record](phase-10a-mod-grid-order-integration.md)
owns current verification. Private checks and review reports below retain their
historical preapproval scope; they do not replace actual-worktree verification.

## Concrete requested break

The [prepared patch](reviews/phase-10a-mod-grid-order-proposal.patch) adds a
required integer `version: 2` to every native ModGridCandidate and changes its
ordered-data law. It also updates all repository-local construction, copy,
import, strict decoding, standalone normal-dependency and field-checker consumers.
No manifest, dependency, unsafe, shipping or V1 saved-file change is proposed.

The versioned component has this shape; referenced tracks must exist in its
containing project:

```json
{
  "version": 2,
  "id": "42",
  "name": "Ordered control",
  "description": "",
  "color": null,
  "scope": "track",
  "assigned_tracks": ["8", "3", "8"],
  "nodes": [],
  "edges": []
}
```

The existing vectors become authored sequences:

| Collection | Preserved meaning |
|---|---|
| ProjectCandidate.mod_grids | Graph invocation order |
| ModGridCandidate.assigned_tracks | Track invocation order, including repeated references |
| ModGridCandidate.nodes | Module construction and target visitation order |
| ModGridCandidate.edges | Cable construction and cheap-source injection order |

IDs retain their existing identity and ownership laws. Position supplies order,
never persistent identity. Reordering a sequence changes its authored execution
intent, not what any reference identifies. Graph, node and edge identities remain
unique; endpoint, input-writer, ownership and reference checks remain enforced.
Only repeated track references become valid.

The Rust API adds ModGridVersion and its checked version error, requires the new
candidate field, and removes the obsolete DuplicateAssignment error variant.
The patch removes the five automatic sorts at local admission, root
canonicalization and copied-pool construction. Existing source import and copy
walks already construct each sequence in the required source order; controls
now require that order to survive validation, reload and namespace remapping.

Ordinary selected copy retains the destination's existing grids as a prefix,
then appends selected source grids in their captured source order. Each copied
grid retains its node, edge and assignment sequences while remapping references
through the existing explicit identity plan. An independent copy starts with an
empty destination pool and uses the same rewrite kernel.

## Old input and approval boundary

Every old nonempty native Mod Grid pool fails clearly because its components
lack required version 2. Explicit version 1, unknown versions, null, floating
versions, malformed values and unknown fields reject too. No migration or
compatibility reader is proposed, and no existing version is reinterpreted.
An old root with an empty pool may still decode: it contains no ordering or
multiplicity intent whose meaning changes. The unfinished project prototype
keeps its existing root shape, as with the eight earlier approved component
breaks. Those approvals remain valid and do not cover this additional break.

V1 ProjectFile data retains its existing format. Its importer would construct
version-2 native components without replacing captured assignments or orders.
Approval would authorize the exact named native format and Rust API changes;
integration would still require the applicable repository gate and review.
Integration must also update the active storage-status statements in NOW.md,
the static execution frame and the source inventory; their current unapproved
status is deliberately unchanged while this remains a proposal.

## Observable completion and stopping rule

Actual raw V1 deserialization and the running builder establish that B,A,B
assignments produce three independent instances in that order, source graph
pool order is retained, and numeric source-node order selects target visitation.
The [static execution work](phase-10a-static-master-mod-grid.md) owns those
observations. These are deliberately separate from the native converter.

The component, native-root and standalone-probe controls require exact
non-ID-sorted graph, node and edge sequences and B,A,B assignments through
reload and independent namespace copy. Actual saved-source import separately
checks V1 source order and repeated assignments; its monotonically allocated
native IDs alone cannot distinguish retained order from native-ID sorting.
A new ordinary selected-copy control checks the nonempty destination prefix,
copied source-order suffix, B,A,B and full identity remapping. A standalone normal
dependency consumer checks the same version/order boundary. Required/unknown/
invalid/old-version rejection and target-only field coverage stay explicit.

Any reordered or lost occurrence, unstable reference, missing copy rewrite,
accepted old component, changed V1 wire format, failed required check or
consequential review defect blocks integration. Optional runtime detail does not.

## Remaining execution obligations

This patch preserves sequence intent; it does not implement full Mod Grid
execution. V1 DSP scheduling also sorts actual module type/instance addresses,
adjacency and incoming connections. The future lowerer must qualify those laws,
seed folding, taps, MIDI, transport, stored-only modules and all target behavior.
It must not equate source construction order with DSP scheduling parity.

Repeated assignments are ordered invocations without a new persisted assignment
identity. Continuation across reordered duplicate invocations remains unqualified
until an explicit identity/continuation law is chosen; a collection index must
not silently become that persistent identity. Whole ownership/value/default,
assigned S007/P07 fidelity and final Phase 10A acceptance remain open.

## Verification receipt

The [quality record](reviews/phase-10a-mod-grid-order-proposal-quality-results.json)
pins the final 17-path patch, exact baseline/candidate hashes, focused command
logs and both independent Claude reports. The initial review found the example
ID spelling and ordinary-copy evidence defects; the focused reread accepted
their repairs without consequential defects. The final archived patch
reconstructs all reviewed candidate files exactly from the active baseline.

All 331 document controls, twelve local grid controls, four MIDI controls, seven
field controls, 88 bridge controls, 196 headless application controls and 43
standalone controls pass. Package and standalone Clippy, standalone Rust 1.98,
formatting, fast documentation checks and 92 Python controls pass without
warnings. These are private candidate checks; the full active-worktree gate
still must run after any approved integration.

This scope required separate approval because [AGENTS.md](../../AGENTS.md#project-phase-and-compatibility)
requires that "breaking an existing API, persisted format, manifest, wire contract,
or protocol requires the user's explicit approval for that break."
That approval has now been given for the exact archived patch and its named
format and Rust API changes. No further permission is required for this scope.
