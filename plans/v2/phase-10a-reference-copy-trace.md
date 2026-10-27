# Phase 10A joined reference and copy trace

Status: joined current-root evidence verified, 2026-10-25. The later
[current-source audit](phase-10a-stable-reference-audit.md) completes the separate
source/consumer trace and accepts the stable-reference criterion. Historical
joined-result limitations below retain their original bounded scope.

## Falsifier and boundary

A copied internal reference still names its source; a declared entity is absent
from the census or copy; a literal, local Script ID, explicit order or asset byte
changes; or a missing/wrong-kind reference reaches publication falsifies this
joined witness. The controlled serialized oracle is test evidence, never a
production identity parser. It cannot prove field/type exhaustiveness by itself.

The [master requirement](master-plan.md#phase-10a-canonical-project-model-and-stable-identity)
and [PID contract](specs/spec-project-stable-identity.md) additionally require
every canonical reference to avoid primitive/prefix/name/position/engine-slot
identity, the complete central owned closure and explicit external bindings,
plus full logical identity/seed inputs before enabling a canonical consumer.
This trace preserves those obligations and the
[full exit trace](phase-10a-exit-evidence-trace.md).

## Actual gap and connected fixture

The previous complete-copy fixture predates integrated Mod Grids and typed
parameter references. Separate component tests qualify those models, but the
manual all-root helper omitted the new pool. Production independent copying
already selects its census identities; the helper omission was an evidence gap.
The helper now explicitly includes the Mod Grid roots.

`tests/support/reference_copy_cases.rs`, executed by `tests/document.rs`, composes
the existing complete-root, native-configuration, hidden-ModMatrix and Mod Grid
fixtures through shared test enrichers. Existing fixture entry points retain
their original construction. The joined root contains:

- Tuning/mapping, sample assets/zones/maps, owned instrument patch/channel,
  master/return buses, patterns/notes, Note Grids, clips/placements, transport,
  automation and editor metadata from the complete fixture.
- All sixteen additional reference-free native configurations in each of the
  four DSP graph roles, plus sixteen owned Control Scripts per ModMatrix in
  each role, including dormant/disabled data.
- All six Mod Grid kinds, typed assignments, channel/bus/track taps, absolute
  owners, hosted Sampler/LFO definitions and graph/editor references. The measured
  primary fixture does not add hosted Script/Matrix content; their subsequent
  local reference/copy qualification is recorded separately below.
- All nine typed Script parameter target families; positive owner-local ID 1
  deliberately overlaps a global ordinal. Root and hidden-child binding tables
  cover signal/audio/native-parameter/Script-parameter/constant targets.
- Graph-scoped and instrument-scoped layouts, including a group across patch
  and channel graphs. The fixture combines their old graph surfaces because
  the actual validator permits only one layout per covered graph.
- Duplicate display labels and numeric text equal to a real entity ordinal.
  Those strings remain literal data, distinct from typed references.

## Observable joins

The independent declaration oracle inspects the controlled serialized fixture's
entity declarations, including Script state and excluding parameter-local
history/value IDs. Its set must equal the complete typed ownership closure.
Reference field roles are explicitly classified. The measured fixture currently
has 318 declarations and 303 reference positions; these are fixture counts,
not a claim of 303 schema reference families or complete phase coverage.

Real independent copying creates a fresh namespace and one complete mapping.
Every serialized field is compared modulo the typed entity mapping; local knob
IDs, numeric text, source strings, numeric bits and explicit sequence order stay
unchanged. Canonical assets retain exact bytes. Strict public JSON reload
reproduces the copied root, and its bound ThisTarget Script selector resolves
through the actual placement/track IDs. The source capture stays unchanged.

For every one of the 303 reference positions, missing and existing wrong-kind
identities are tested separately. Strict public JSON admission must refuse;
when local DTO decoding succeeds, actual owner preparation must also refuse.
Earlier local Mod Grid decoding refusal is recorded as refusal, not a claim
that later root traversal executed. No invalid snapshot is committed.

The same root also passes the central current-schema import planner,
prepare_copy and one real commit into an existing destination. A projection of
the selected imported roots must equal the source modulo that plan's exact
mapping. Existing destination content is outside that comparison and its old
snapshot remains intact. The copied relative Script target resolves by IDs.
This is current-schema import, not fresh-namespace V1 file opening.

## Source families to reconcile in the complete audit

| Family | Typed authority and central path |
|---|---|
| Namespace/entity allocation | `identity.rs`; opaque PersistentId types over checked EntityOrdinal, namespace at root; `identity_table.rs` owner/kind validation |
| Tuning and sample ownership | `tuning.rs`, `sampling.rs`; typed tuning/mapping/sample/map/zone declarations and references; central copy tuning/sampling walkers |
| Instruments and buses | `document.rs`; owned patch/channel/graphs, typed tuning/taps/sends/orders; copy instrument/bus walkers |
| DSP graph and native leaves | `graph.rs`, `native.rs`; typed endpoints/output, Script state, sample map, hidden children; exhaustive graph copy and reference-free scalar whitelist |
| Script-local addressing | `scripts.rs`, `script_parameters.rs`, `script_bindings.rs`; owner-local knob history/values and explicit node targets; selectors are authored lookup tokens, not persistent target identity |
| ModMatrix | `mod_matrix.rs`; typed signal/parameter references and owned Control Script/state; shared rewrite callbacks |
| Absolute/relative parameters | `automation.rs`, `parameter_reference.rs`, `timeline.rs`; explicit TargetOwner, typed NodeBindingSlotId, placement/track binding, Native/Script selector separation |
| Patterns, notes and placements | `patterns.rs`, `notes.rs`, `timeline.rs`; typed owned notes/lanes/slots, graph references, note_order and explicit placement context; timeline/relative copy walkers |
| Note and Mod Grids | `note_grid.rs`, `mod_grid.rs`; typed graph/node/edge references, assignments/taps/targets, unsupported Audio Script domains; shared central grid copy paths |
| Editor and transport | `editor.rs`, `transport.rs`; typed layout/group/scope/node/note/section identities; fixed editor lane and musical-time values are separate concepts |
| Content and scalar tokens | `assets.rs`, `values.rs`, shared unit/enum types; content digests, fixed semantic port/descriptor keys, musical degrees, fixed array roles and free text are not entity ordinals |
| Enabled logical/seed consumers | Core `logical.rs` and actual canonical development adapters; full namespace/ordinal and owner-local state/occurrence law must remain distinct from compact execution slots |

This table locates the families for final source reconciliation. The joined
fixture does not establish that every persisted field and every enabled
consumer has been audited. Existing external-binding, stale-capture, wrong-owner,
namespace/high-ID, reorder and seed controls remain required; none is replaced
by a successful whole-root copy. Generic MappingId is reserved by the allocator
but has no current canonical field; specific sample/keyboard mappings use their
own declared types.

## Review and stopping rule

A fresh bounded design read found no consequential method defect under the
established same-family branch-only waiver. It is not implementation or phase
acceptance and cannot qualify merge/release. Review the joined code and actual
results, run the risk-selected complete gate, and finish the source/consumer
audit before changing the reference checkbox. Ownership/value and specifically
assigned S007/P07 source lifecycle/fidelity obligations remain separate and open.


## Recorded joined result

The [quality record](reviews/phase-10a-reference-copy-quality-results.json)
retains all 42 passing repository/conformance/focused commands on frozen Rust
and evidence inputs. The design and code reads found no consequential defect
under the documented branch-only waiver. Three joined tests cover the 318
fixture declarations, 303 reference positions and 606 missing/wrong-kind
mutations, independent copying/reload and actual current-schema import commit.
This verifies the joined fixture boundary; the full field/type and enabled
consumer/seed audit remains required before accepting the reference exit.

## Subsequent hosted Script and Matrix evidence

The [reference-family adapter](phase-10a-mod-grid-reference-import.md) now
qualifies Control Script and Matrix data within Mod Grids. Its separate
mod_grid_reference_models fixture covers root and real nested Script bindings,
state/child remapping, same-role cross-grid/cheap/child endpoint rejection,
parameter selectors and history floors through deletion/restore. Actual V1 source
controls also preserve inactive Script values/local IDs and bind Matrix slots
through actual ModuleGraph instance numbers before reload/copy.

At that historical baseline the primary fixture measured 318 declarations and
303 reference positions; the new fixture was not retroactively included in
those figures. The current observer-inclusive primary fixture measures 334
declarations and 315 reference paths, as recorded in the final exit review. The [quality record](reviews/phase-10a-mod-grid-reference-import-quality-results.json)
records all 45 actual commands against 238 pinned Rust hashes and the limited
fresh independent review qualification. Runtime fidelity and final whole-phase acceptance remain
open; the development renderer continues to refuse unqualified Mod Grid execution.
