# Phase 10A sampler module and graph conversion

Status: bounded module/graph conversion implemented and verified; full 10A Work
and P07 acceptance remain open.

## Falsifier and scope

Extend the [saved sampler boundary](phase-10a-saved-sampler-conversion.md)
through whole saved ModuleState declarations and the existing legacy voice
topology service. A sampler definition prepared from a different parameter
object, destination snapshot or node allocation plan must never be attached to
this graph. A wrong sample/map, dropped module metadata or cable, changed old
eighteen-module behavior, stale/foreign proof acceptance or partial result after
any later failure falsifies the change. An unresolved contract hole blocks
acceptance; optional implementation detail does not.

This is an additive source-qualified development conversion capability. Existing
public entry points keep their sampler refusal and signatures. No persisted
format, shipping dependency, unsafe code or new runtime law is needed. Complete
library provenance, Script/Mod Matrix conversion, full performance policy and
P07 fidelity remain required. None of the six pending contract scopes is approved
or applied by this work.

## One captured source and destination

The central LegacyModuleIdentityPlan owns the raw module array, planned fresh
node IDs, captured destination and allocation floor. Its new bound-module
operation must extract each parameter object from that exact source, validate
the context against its planned node/kind, and construct the sampler binding
service from that same destination capture. Never recapture a live owner's newer
snapshot while preparing an old module plan. Module ordering and legacy address
normalization remain the existing central service's laws.

Refactor the existing bounded ModuleState header/default/script validation into
one private callback walk used by old and new preparation. Invoke the callback
in source order so the old path retains first-failure behavior. Preserve required
position, description/parameters/scripts omission distinctions, closed objects,
literal duplicate rejection, exact bindings and empty-script refusal. Sort the
finished result by planned typed node identity as before. The old path still
prepares only the eighteen reference-free native kinds. The new path composes
those same drafts with saved sampler drafts, without a second scalar decoder.

Both new draft and admitted batches retain the module plan's opaque source token
and destination snapshot, plus their exact node allocation floor. Admission
requires exactly one actual host effective snapshot per expected node and no
missing, duplicate or foreign entry. Invoke each existing native/sampler
admission law. One later value/reference failure returns no admitted batch.
Host-supplied constructor/descriptor/effective snapshots and source-library
declarations remain trusted inputs, not PCM provenance or a total-memory proof.

## Compose actual topology and materialize together

Share the existing checked voice topology implementation after value preparation.
The old public topology operation keeps its old guard. A new combined operation
prepares the bound modules first, then that same topology against the same
contexts and module plan. Port validation, migrations, duplicate dispositions,
cycle rejection, deterministic edge IDs and output/order decisions remain the
existing laws. No unchecked topology entry point becomes public.

Combined preparation/admission returns one wrapper. Materialization returns a
GraphDefinition with the admitted nodes and checked edges/output, the matching
NodeLayouts, and the retained topology proof carrying the final edge-inclusive
allocation floor and source/output dispositions. Check source and current
destination before publication, stage graph/layout/allocation together, and run
complete canonical candidate/asset/revision validation. This object has no
publication or engine authority. The topology's low-level mono projection and
separate V1 stereo voice-terminal evidence keep their existing explicit scopes;
this work does not declare a mono projection to be complete stereo voice fidelity.

## Required evidence and stopping rule

Use actual V1 constructors/descriptors/setters/getters and the real raw module
decoder in the existing sole application conformance file. Cover mixed native
and multiple sampler modules, equal names, noncanonical source spelling, exact
large sample IDs, source reordering, defaults, source/destination token mismatch,
missing/extra contexts and effective snapshots, invalid later modules/references,
missing sample bindings, malformed headers/scripts, malformed/cyclic cables and
one-over limits. Failed preparation or admission must leave revision/allocation
and the old immutable capture unchanged. Preserve every exposed source ledger.

Publish a real owned patch graph through this combined path, strict save/reload
and central duplication. In the existing project development rendering fixture,
feed a converted sampler/envelope/amplifier graph through the captured owned
patch/source compiler and common Core player. Compare its actual audio to the
already authored equivalent graph and inspect full logical identity; changing
the saved sampler field must affect that same captured graph. Guard rendering
with the existing allocation harness. This is a connected subset witness, not
full-catalogue or whole-performance acceptance.

Run the complete repository/evidence gate for the new capability, preserve all
pending proposal bytes and verify their application with the new common source.
One fresh bounded final design/code review covers the declared identity,
reference and topology scope. The existing laws supply the design; any newly
discovered unresolved asymmetry requires consultation before changing it.
Use the documented same-family branch-only waiver if the qualifying reader is
still unavailable; it cannot qualify a merge or release.


## Named development consumer extension

The initial complete-gate attempt rejected the connected rendering fixture under
the existing one-file V1 oracle allowlist. This connected witness requires real
V1 constructor/getter inputs and the actual Core renderer in the same existing
project development test. Add exactly `tests/support/owned_patch_cases.rs` to the
named source allowlist and verify it is included only by the named
`tests/sampler_runtime_bridge.rs` integration root. Keep the unchanged manifest
assertion that the V1 package is a development dependency, and all normal/build/
feature/target dependency-closure prohibitions. No manifest or package dependency
edge changes. The application still has its sole named physical conformance file.

This extends the declared test-only evidence seam, so obtain a focused fresh read
of that boundary change and rerun the complete gate on final hashes. Do not
replace the actual constructor/rendering witness with synthetic values merely
to satisfy the old allowlist. The failed initial attempt is not passing evidence.


## Verification evidence

The [quality record](reviews/phase-10a-sampler-module-graph-quality-results.json)
retains 32 final complete-gate results, 132 Rust source hashes and 69 other
frozen input hashes. The final run passed without warnings or errors, including
all configurations, Rust 1.98, the evidence simulator, normal consumers and the
full dependency-boundary tests. Six new application tests run in the existing
62-test conformance suite; one new connected render test runs in the existing
19-test sampler integration suite.

The source controls cover all eighteen old native kinds plus two sampler
modules, full metadata/defaults, shared checked topology, source reorder and fresh
IDs, late/missing/foreign/duplicate failures, scripts/closed headers and one-over
bounds. A changed live destination removes an assigned map: the old module plan
still resolves its retained old map and refuses current-destination publication,
while a new plan sees the missing binding. Whole-batch failures leave the owner
unchanged, and the old API retains its sampler refusal and first-error behavior.

The real converted sampler/envelope/amplifier graph is admitted, staged with its
positions/final floor, published and strict-reloaded before entering the existing
captured owned-patch/full-pass source compiler and common Core sampler. Its audio
is bit-exact with the equivalent authored patch; saved level 0.5 gives exact half
output. Central instrument duplication produces new owned node identities and
retains that audio. The existing allocation harness guards actual rendering.
This is the three-kind connected subset, with original PCM/library declarations
still trusted; no whole-performance or complete stereo-voice fidelity claim is
made.

The [patch record](reviews/phase-10a-sampler-module-graph-patch-application-results.json)
checks exact actual-Git forward/reverse/reapplication over the 1756 then-intended
files. Standalone editor changes 19 paths and adds one file; four earlier
proposals plus the alternative compound editor delta change 47 paths and add
eight files. Each resulting tree passes all 62 application tests, application
Clippy, the new connected renderer test, its Clippy, and the exact named-oracle
boundary test. The first four checks used identical production and test sources;
only the common boundary guard and frame changed afterward. The fifth check and
full byte-manifest/patch round trip verify that final arrangement without
repeating unchanged tests. All six proposal patch artifacts remain byte-identical
and all six approval scopes stay pending.

A fresh bounded final code/design read found no blocking defects. The focused
read of the exact named development seam extension found no defects and retained
all shipping-closure controls. Both use the established fresh same-family
branch-only waiver: Claude quota and Gemini client/auth remain unavailable.
This cannot qualify a merge or release. The failed initial gate is explicitly
excluded from passing evidence; final source hashes belong to the complete rerun.

Full native catalogue, whole Patch/project/library conversion, original external
PCM provenance, performance/voice/expression/P07 fidelity and remaining sampler
service/aggregate failure work remain required. No master exit criterion changed,
no persisted format changed and no shipping dependency edge was added. The
cumulative worktree remains uncommitted with an empty index.
