# Phase 10A one library and multiple graph roles

Status: implemented and verified for captured existing graph sets; full 10A Work
and P07 remain open.

## Falsifier and role asymmetry

The [single-graph import](phase-10a-library-graph-import.md) now stages a sealed
library with one captured graph. Separate plans would restart their allocation
from the same live floor and collide or require partial publication. This
continuation must stage one library and every requested graph before one
canonical preparation. A late graph failure leaving any earlier library/graph
published, colliding node/edge/layout IDs, wrong scope, lost requested order or
stale/foreign acceptance falsifies it. A consequential contradiction blocks
acceptance; optional implementation detail does not.

Actual V1 patch modules use descriptor aliases as well as type IDs. Global
master/return effects use descriptor type IDs only. Patch graphs have cables;
channel/master/return graph containers carry explicit effect order. Voice
connection validation explicitly refuses effect declarations, so repeating the
single-graph voice method is not a multi-role importer. Preserve these laws.

## Shared private staging

Extract the existing library staging body into a private helper retaining the
real destination ProjectSnapshot, allocation floor, sampling, assets, bindings
and report. Keep the single-graph public API and its existing behavior. Add a
central batch plan taking a bounded vector of SavedNativeModules for existing
empty canonical graph slots, plus the same metadata/sealed WAV inputs and
library limits. Capture destination once; require unique existing graph IDs and
empty nodes/edges/output in every selected slot. Preserve unrelated content.

Sort by typed GraphId for allocation; neither input order nor names are identity.
Stage the library once, then all module nodes sequentially from that floor.
Prepare every topology from the final all-node floor, advancing after each
sorted graph, and allocate each fresh layout ID from the latest floor. Retain
source tokens and the one real captured destination throughout. Private helpers
may accept the next staged allocation/sampling only from this service; expose no
public arbitrary floor or sampling override. No intermediate owner/publication.
Zero selected graphs is a valid library-only preparation; it must not require a
synthetic graph or silently discard unreferenced samples.

## Voice and ordered-effect preparation

The batch request for every captured graph supplies exact contexts, effective
snapshots and an empty graph-scoped native GraphLayout scaffold. Require exact
request coverage: no duplicate, missing or extra graph. Check owner/revision and
the typed layout target even for empty source. The Patch role consumes captured
SavedLegacyConnections and the existing checked voice topology. Other roles
consume an explicit list of saved source keys for effect order and refuse voice
modules. Channel values use Patch lookup; Master/Return use GlobalEffect lookup.
The existing strict GlobalEffect API continues rejecting unknown keys. Add a
separate explicitly reported preparation path: partition exact descriptor type-ID
keys from ignored keys, validate ignored values against the closed supported V1
ParamValue shapes, retain their exact key/raw text and call the existing strict
GlobalEffect decoder on the selected keys. Do not add variants to existing public
enums or change old API behavior. Unknown numeric values must remain finite and
representable; reference-shaped values keep exact u64 semantics. Malformed/unknown
object fields refuse as explicitly unqualified input rather than broadening a
clean-load claim. Actual V1 controls must show valid aliases are ignored there
and reported here. This path reuses the shared decoder and adds no serialization.

Requested effect order uses the existing law: retain every source row, qualify
its reference in the captured plan, place the first occurrence, report duplicate
rows and append unlisted declarations in original source order. Keep native
nodes with an explicit order, empty cable set and absent graph output in ordered
containers; this is the current canonical ordered-container representation, not
new synthetic audio wiring. Preserve empty chains. Missing/foreign references
or unsupported kinds refuse the whole batch. Refactor shared order projection
so embedded instrument order and this path cannot diverge.

Stage all graph definitions, orders, saved positions/layout scopes, allocation,
library/assets and retained reports in one captured candidate. Run ordinary
full canonical validation and owner.prepare once, then use existing owner.commit
for the final optimistic precondition. Return all role/topology/order reports
with the preparation. Retain admitted module batches in these reports as well,
including header defaults, raw parameter resolutions and ignored global values;
do not consume them into graph definitions and lose the ledger. New graph-set count limits bound selection only; existing
source/connection/library limits retain their scopes, without total cold-heap or
physical OOM claims.

## Evidence and limits

Use one root containing an owned patch, channel inserts, master and return
slots. Actual V1 constructor/set/getter snapshots must cover a sampler voice and
native effects across all roles, shared sample references, duplicate and omitted
order entries, empty graph and empty chain. Verify new IDs are globally disjoint,
input reordering preserves identities, every order/position/default remains
visible, library stages once and one commit advances one revision. Strict reload
and central independent instrument copy retain the same data. Check actual V1
global-effect type-ID versus alias behavior, not only the new lookup enum.

Late effective mismatch in the last graph, bad voice cable, bad effect order,
wrong role/kind, missing/extra/duplicate request/source, wrong/empty-source layout,
foreign/stale destination, count/one-over and node/edge/layout exhaustion must
leave the original snapshot, assets and live floor untouched. Test valid zero
selected graphs with library content, and existing single-graph regressions.
Use the existing named project development audio consumer to connect multiple
imported patch graphs sharing the sealed library to the common Core player;
change one saved source to demonstrate independent owned behavior.

This fills existing canonical graph slots. Root/instrument/track shell creation,
full current-format field conversion, global legacy ID-repair ambiguities, full
native effect DSP/stereo/performance/source-rate and P07 remain required. It is
not full project conversion or phase exit. All six serialized approvals remain
pending; original proposal artifacts and the existing editor predicate supplement
stay unchanged. Add no dependency, persisted field/version or unsafe code.

Consult the role/lookup asymmetry and private allocation continuation before
implementation. Obtain final uncommitted review, complete repository/evidence/
configuration/MSRV gate, full-tree proposal round-trip/regressions and final
semantic evidence review. Use the documented fresh same-family branch-only
waiver when the qualifying reader is still unavailable; never merge or release.


## Design repair before implementation

The first consultation found that the strict GlobalEffect adapter rejects
unknown keys while V1 skips them; the initial frame incorrectly attributed
ignored-alias support to that adapter. The separate reported path above preserves
the old strict API and makes the new disposition observable without silently
relaxing it. Validate its partitioning/value-shape boundary and retained reports
on a focused fresh consultation before production code. Existing global legacy
ID-repair ambiguities remain a separate explicit unqualified boundary.


## Independent alias control

The actual V1 global-loader control uses an alias targeting Time Right and a
valid type-ID update targeting Mix. Assert Time Right remains at its measured
constructor value and differs from the alias request, while Mix takes its known
update. Do not put a later valid Time Right update in that control: it would
hide an incorrectly applied alias. Then apply the same value through its real
type ID and assert the actual saved result changes to that value; this positive
control shows that the observer can detect the alias effect if it were applied.
The code review found no production defect;
this author evidence repair strengthens the falsifier and requires a focused
reread and complete final gate/proposal rerun on the final test bytes.


## Recorded result

The [quality record](reviews/phase-10a-library-graph-set-quality-results.json)
records 32 complete-gate commands on final hashes and ten private proposal
checks, without warnings or errors. Ten new application tests bring that suite
to 88; one new two-owned-patch audio test brings the bridge suite to 21.
Library, all requested graph roles, orders, positions and assets prepare for
one revision, including a valid library-only request with zero graphs. All
admitted module, default, parameter, ignored-global and order ledgers survive
materialization. Typed exhaustion tests cover library, node, edge and last
layout allocation without consuming the live floor.

Actual V1 global-loader controls distinguish ignored Time Right alias input
from an independent valid Mix update, and positively detect the same Time Right
value applied through its true type ID. The initial masked control is excluded.
Primary code review found no defects; the strengthened evidence method was
accepted on a focused fresh reread. Full final code/proposal gates include the
final test bytes. Two imported owned patch graphs share sealed WAV content and
render independent saved levels through the same common Core source/player.

This fills existing graph slots. Full root/instrument/track shell creation,
current-format field conversion and global ID-repair qualification, full native
effect DSP/stereo/performance/source-rate and P07 remain open. Original six
proposal artifacts and the existing editor accessor supplement are unchanged;
private regression evidence confers no approval. No master checkbox changes.
