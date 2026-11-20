# ADR-0101: Phase 0B Migration Scope and Consumer Gates

| Field | Value |
|---|---|
| ID | ADR-0101 |
| Status | Accepted |
| Phase | 0B/10A/10D/10E/11/12 |
| Created | 2026-10-21 |
| Last reviewed | 2026-11-20 |
| Related | 0B-07–26; ADR-0013/0014/0016/0017/0018/0034/0035 |
| Supersedes | — |
| Superseded by | — |

## Durable boundary and readiness

The maintainer selected product scope and named API/functionality breaks that govern the migration ledger. Phase 0B needs this choice for its current contract and migration
inventory, before any canonical implementation starts. The maintainer's answers
are recorded in the [decision inbox](../phase-00b-decisions.md). Acceptance here
records that approved direction and its coherent contract; it does not claim
V2 implementation or authorize unrelated existing-contract breaks.

## Evidence

The [source audit](../reviews/phase-00b-source-audit.md),
[state ledger](../inventories/state-ownership.md),
[identity ledger](../inventories/identities.md) and
[capability ledger](../inventories/capabilities.md) bound the V1 facts. They are
source/fixture evidence, not executed V2 migration or hardware qualification.

## Options

Require every V1 implementation, or retain useful capabilities with explicit replacement/refusal. The initial decision selected the maintainer-approved 22/4/49 scope and named simplifications.

## Decision

The [decision inbox](../phase-00b-decisions.md) owns the exact approval list.
The [capability ledger](../inventories/capabilities.md) records one disposition
per member, with source reachability and first consumer. Classified means an
accepted migration plan, never implemented migration. Preserve retained behavior;
replace architecture only within those approvals. Keep all six synth_core macros
public unless a later specific approval permits internalization.

The original 0B-07 selection retained 22 musical capabilities and four observation replacements.
The [2026-11-20 Tilt EQ amendment](../phase-00b-decisions.md#tilt-eq-scope-amendment),
[Mid/Side amendment](../phase-00b-decisions.md#midside-scope-amendment),
[five stereo insert amendment](../phase-00b-decisions.md#five-stereo-insert-amendment) and
[nine stereo insert amendment](../phase-00b-decisions.md#nine-stereo-insert-amendment) add sixteen musical capabilities.
The [ten voice module amendment](../phase-00b-decisions.md#ten-voice-module-amendment) adds ten more.
The 23 remaining module types are deferred,
with 10A native declaration/preparation and 10D conversion as their first possible
reintroduction consumers; they remain refused until those consumers qualify them.
Catalog content using excluded capabilities is deferred under that same scope;
retain all original sources as development fixtures. Selected content within the
scope still requires full dependency/conversion/render qualification in 10D.

Retain OSC and the packaged visualizer through the common observation facade.
Retain the existing address/payload contract until 10E defines and obtains approval
for a particular versioned replacement. This Phase 0B disposition does not invent
new OSC commands or silently remove existing controls. Preserve the existing
category vocabulary behind explicit adapters until a specific approved schema
change; musical category does not route MIDI.

Use local service defaults and strict configuration. Remote service activation
is not an initial requirement and remains gated by authenticated/authorized 10E
policy. Keep existing public helpers/aliases outside the audited approved removal
set. The approved facade replacements cannot license new API removals. Keep the
current feature/MSRV matrix and three-platform goal, strongly prioritizing Linux.
Physical qualification remains Phase 9/12 work, not Phase 0B evidence.

## Specification update

[spec-project-state-boundaries](../specs/spec-project-state-boundaries.md) is the normative contract. Exact implementation
schemas and consumer tests remain due at their named first consumer; no consumer
may silently invent a conflicting interpretation.

## Consequences, falsifiers and revisit

- A capability absent from the ledger, a blank disposition, or an unsupported input reported as successfully migrated blocks 0B exit.
- Capability owner tables are plans; conformance still blocks each first consumer. No production code/API is changed by this acceptance.
- A new source member, external consumer, category/OSC schema change or new removal outside the list requires a fresh decision before implementation.

Revisit when a new consumer cannot meet the contract without a new durable
commitment. A future persisted/wire/API break outside the recorded approvals
still requires the maintainer's explicit approval.

## Review

Fresh read-only Claude semantic/uncommitted review is required before the Phase
0B exit is accepted. Its outcome is recorded in
[REV-P00B](../reviews/phase-00b-exit-review.md).
Stopping rule: false factual claims affecting the conclusion, contradictions,
unfillable contract holes and safety/correctness defects block acceptance.
