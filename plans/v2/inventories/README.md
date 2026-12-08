# V2 Inventories

Inventories are exhaustive migration ledgers. They protect against both silent loss of shipped behavior and accidental
migration of dead or aspirational V1 architecture.

The four initial inventories are:

- [resource-limits.md](resource-limits.md) — real-time caps and V2 admission rules (**Phase 0A**, gates Phase 1);
- [state-ownership.md](state-ownership.md) — persisted and transient state plus intended V2 ownership (Phase 0B);
- [capabilities.md](capabilities.md) — product, protocol, format, module, and external-consumer coverage (Phase 0B);
- [identities.md](identities.md) — domain identities and cross-boundary references (Phase 0B).

The [public re-export annex](public-exports.md) extends CAP-0046 using CAP identifiers
allocated by the main capability ledger. It records declarations; parent visibility,
feature gates and actual consumers determine their API reachability.

The fast documentation gate checks registered capability names and MCP annotations
against the capability ledger. Its bounded census does not replace the semantic GUI,
public API, format and protocol audit. Presence in that census is not classification
or implemented migration.

The resource-limit audit is separated because `HostProfile` and admission control depend on it before any V2 code
renders. The other three gate Phase 10 and may be completed while Phases 1-4 run.

Each ledger owns one identifier series and records its own next free number:
`CAP` for capabilities, `STATE` for state ownership, `IDN` for identities, and `LIMIT` for resource limits.

## Register status vocabulary

- `Draft` — the register structure exists but its audit has not begun;
- `Active` — an audit is in progress against a named source revision;
- `Current` — the audit is complete against its recorded revision and no known
  repository change has invalidated it;
- `Needs review` — later changes may have invalidated coverage or conclusions.

The current register is never marked `Superseded` or moved to the archive. A
frozen snapshot may be archived for a review while the living register remains
at its stable path.

Each ledger row uses one of these entry statuses:

- `Discovered` — the entry exists but required fields are incomplete;
- `Investigating` — ownership, reachability, behavior, or migration is being
  established;
- `Classified` — required fields and disposition are filled with supporting
  evidence;
- `Verified` — implementation or an explicit removal/defer decision has passed
  its named migration verification;
- `Needs review` — a later change may have invalidated this entry.

Disposition and entry status are independent. For example, a capability may
have disposition `Remove` and status `Verified` after removal and its coverage
test are confirmed.

## Inventory rules

1. Every entry receives a stable identifier before it is referenced elsewhere.
2. Coverage is not complete merely because a known baseline count matches.
3. Record the discovery method and source revision for every audit pass.
4. Never delete an entry to hide removal. Mark its disposition explicitly.
5. Link decisions, tasks, evidence, implementation, and tests by identifier.
6. A blank field means "not yet investigated", never "not applicable".
7. Use `N/A` only with a short explanation.

Inventory files are living registers. A frozen audit snapshot needed for a review may be archived, but the current
register stays at its stable path.

## Current old/new application comparison preparation

The [module readiness matrix](module-readiness.md) separates conversion, native
model/authoring, bounded development-host execution and product integration. Its
[dated source snapshot](module-readiness-snapshot.json) records the module census
and existing comparison-project inputs; it does not replace the capability ledger
or qualify audio from successful file conversion.

## Stage 0 `synth_core_v2` migration inventory

The [`synth_core` migration inventory](synth-core-v2-migration.md) implements
Stage 0 slice 1 under
[ADR-0104](../decisions/ADR-0104-v2-catalogue-and-crate-independence.md). It
classifies all 198 canonical `synth_core` items named across V2 crates, the two
standalone probes, and Studio, lists every persisted native field and silent-clamp
call site, and must be accepted before `synth_core_v2` is written.
