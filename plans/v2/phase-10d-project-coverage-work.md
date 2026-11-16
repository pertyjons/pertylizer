# Phase 10D complete-project source disposition coverage

Status: Source disposition implementation reviewed and promoted; core gate running.
No serialized format or shipping dependency edge is changed. Earlier isolated
checkpoints below are chronological records, not the current source location.

## Requirement and current gap

The master-plan corpus exit requires no unexplained source loss and an exercised
source-field/capability matrix. The 28-project construction checkpoint proves
native validity, asset identity, retained source/report binding and round trips.
It does not prove that every captured source value has a disposition.

Before this implementation, complete project conversion finished a generic V5
ReportBuilder. Its finish checked rows, budgets and decoded sample evidence;
the complete producer then verified final candidate binding separately. Neither
step checked whole-project source coverage. The promoted implementation adds the
private stage/ownership/leaf gate before final candidate verification. The existing captured-standalone producer
has a private origin/stage/coverage mechanism. Reuse its explicit source addresses
for the complete project producer, without claiming that the standalone source
pair or its version-2 report is a project report.

The falsifier is a successfully validated complete conversion with an actual
captured JSON leaf or non-JSON member lacking a source-owned disposition.
Replacing a real row with an unrelated native-default/creation anchor, a global
Unqualified notice, a foreign capture or a different member at the same pointer
must not make that conversion complete. Source disposition is distinct from
source-law fidelity: the existing setter/catalogue/capability controls still
have to prove that each claimed transfer or omission is correct.

## Proposed ownership and checking

1. Only the complete producer's private builder constructor enables project
   completeness. Public V5 component builders keep their existing partial-report
   scope; they cannot mint the producer's sealed completion. No new wire tag,
   report version or persisted source-ownership field is introduced.
2. Bind the original SourceCapture by Arc identity. Index actual JSON scalar and
   empty-container locations from every captured JSON member; require an explicit
   whole-member disposition for blobs and directories. Source addresses include
   both the validated member label and JSON pointer. Implicit primary-source rows
   resolve to the capture's actual logical primary name.
3. Immutable stage emitters distinguish actual source interpretation from
   creation, absence/default and constructor anchors. Only source-owned rows
   contribute coverage. Unqualified notices contribute none. A generic public
   record/record_at call is not evidence of source ownership merely because its
   pointer happens to equal an existing leaf. Use a positive private ownership
   capability on the interpreted recording operation, not a whole-stage origin
   closure: even a public record call inside a source-owned stage must remain
   ineligible. This restriction applies to arbitrary public record/record_at,
   not to the separately typed record_sample_decode/record_sampler_resource
   operations: their checked immutable evidence owns its actual source
   coordinate. Explicitly admit their DecodedSample/SamplerResource rows after
   the normal evidence/target/capture checks, at that coordinate only.
   Standalone coverage currently admits untagged rows; copying that
   deny-list would violate this project contract. Classify by actual origin,
   never by normalization reason: a NativeDefault row may interpret a present
   invalid source value, whereas an absence anchor interprets no leaf.
4. Actual source-owned Exact/Normalized/value-change/SamplerResource/DecodedSample
   rows account only
   for their explicit source location. No generic ancestor Exact or Normalized
   row grants descendant coverage. A transferred compound needs explicit typed
   child dispositions from its interpreter; an unrelated root-default anchor
   cannot stand in for any input child.
5. In complete-project mode, record_interpreted/record_at_interpreted are direct
   operations: even an Omitted row covers only its explicit location. They never
   expand descendants. Add separate private omit_interpreted_value and
   omit_at_interpreted_value operations, taking a coordinate and omission reason,
   for an immutable interpreter's explicit whole-value omission. Only those
   operations expand actual indexed descendant leaves under that capture/member,
   charging every row normally. The trace must retain this whole-value decision
   separately from its direct-action rows; neither an action tag nor a reason
   selects expansion. Preserve existing standalone and generic component modes. Retain the ancestor reason on
   the ancestor row; use the existing DependentOmission meaning for descendants
   omitted because their enclosing value was omitted. This includes unknown,
   unsupported or ignored owners and missing assets, not only invalid owners. Do not apply an ancestor
   InvalidIdentity or UnknownField claim to unrelated scalar descendants. A
   generic Omitted ancestor does
   not grant a subtree capability. No blanket primary-project-root omission can
   replace conversion of an admitted supported V1 project. Enforce that guard
   in the interpreted recording operation before emitting any descendant rows.
   Do not infer a contradiction merely from co-located Omitted and Normalized
   rows. Original-value rejection plus a native fallback/absence is deliberate;
   retained Mod Grid script-knob intent plus ignored source execution is also
   deliberate. Both rows remain required. Ownership eligibility is determined
   by the private operation and actual source origin, not by action reasons.
   Whole-value omission expansion requires the interpreter to have omitted that
   value's contents; a runtime-only execution omission does not establish that
   retained authored contents were dropped. Test that distinction at the actual
   interpreter rather than introducing a blanket cross-action rejection rule.
   Optional supporting JSON rejected as a whole must come from the actual library interpretation,
   rather than an arbitrary public row or a constructor anchor.
6. Required whole-producer stages match the actual Traces fields: library,
   instruments, returns, tracks, sections, patterns, arrangement, metadata,
   transport, global controls/effects, sends, Mod Grids and root fields.
   Patterns include the actual automation composition through with_automation;
   do not invent a separate trace that the producer does not retain.
   A stage marker alone does not cover a leaf. Missing/duplicate
   stage completion or a failed source/row/budget check refuses the entire result.
7. Track only actual source addresses and stage markers. Additional explicit
   rows remain within existing entry/encoded-byte limits; any internal indexing
   metadata must also have an explicit finite bound and checked layout. State
   allocation/overflow failures must not produce a partial report or document.
   These are cold preparation bounds, not an allocator/RSS or real-time claim.
8. Finish the check before producing ValidatedProjectConversion. Preserve the
   normal native validation, exact asset closure, final report verification and
   all-or-none result. No file/open/publication authority is created here.
9. Completeness is an in-memory producer property only. into_parts and staged
   application retain an ordinary V5 ConversionReport with no serialized
   completeness witness. Do not claim that an exported or retained V5 report
   alone proves completeness. Keep scope None and never emit the standalone
   Captured action, source_scope or source_captures in V5.
10. Empty containers need an honest existing V5 disposition: Exact to an equal
    native empty container, Normalized to a concrete destination under a true
    existing policy, or Omitted only when genuinely not transferred. This
    includes empty module parameters, metadata.json pools, positional records
    and absent native array fields. A leaf requiring a new action or changed
    reason meaning requires specific report-contract approval before proceeding;
    do not repurpose a reason to make the checker pass.

## Consultation and verification scope

The [initial consultation](reviews/phase-10d-project-coverage-design-review.txt)
found the original method implementable subject to its listed conditions. The
[first focused read](reviews/phase-10d-project-coverage-design-focused-review.txt)
then exposed its false cross-action P5 premise. The author amendment preserves
both deliberate original-loss/fallback and retained-knob/execution-omission
pairs. The [amendment read](reviews/phase-10d-project-coverage-design-amendment-review.txt)
blocked that draft because it did not specify how an interpreter declares a
whole-value omission, and identified the typed-evidence ownership gap and
consultation/API-scope inaccuracies. Those findings influenced this author's
separate direct/whole-value operation design and its observable negative control.
The [operation reread](reviews/phase-10d-project-coverage-design-operation-review.txt)
closes all substantive amendment findings. It identifies only an incomplete
consultation history; this paragraph supplies that history by author self-audit.
Each reader made no edits and delegated nothing. None accepted implementation,
corpus completeness or phase exit.

The public prepare_project_conversion(...).validate() API is the admission
boundary. ImportOpenJob::convert and application integration tests already use
it. Consequently this check changes admission through that public model API: a previously admitted
input with an unexplained leaf must refuse rather than escape with a partial
report. The application currently has only a development dependency on the
model; its shipping open flow does not call this API. Admission and the public
API boundary require the core Rust gate and independent uncommitted review. The final phase exit
still requires the complete repository gate.

## Explicit whole-value operation controls

Maintain an exact source-path inventory for project whole-value operation calls,
including the report's central operation definitions. Fail a source-boundary
control when an unregistered call site is introduced. Add entries only with an
actual immutable trace decision and an exercised source case. The initial
project root owner must distinguish unknown fields (whole value omitted) from
scalar active-instrument omission/fallback pairs (direct dispositions). An actual
compound active-instrument value is rejected in full by the typed selection
decoder; its immutable trace records an explicit whole-value omission alongside
the native-absence row. Its descendants receive DependentOmission. This is a
shape decision on the actual source value, not a reason-based expansion rule.
A non-record Song value is likewise an explicit rejected whole owner. Shared
interpreters requiring migration include graph_parts/reporting.rs,
graph_parts/effect_chain.rs, parameter_object.rs, project/groups/reporting.rs,
project/{patch_metadata,patch_settings,outputs,template_metadata}.rs,
scripts/nodes/reporting.rs, matrix/nodes/reporting.rs, and
sample_library/reporting.rs. This list identifies migration inspection scope;
it does not assert that every call there needs expansion or is already migrated.

The decisive negative control is a compound value marked only with a direct
SourceIgnored row while its children have no rows. Completion must return
ProjectCoverage naming an actual missing child, even when every mandatory stage
is marked. A positive control on the same captured structure explicitly omits
the whole value and must emit the ancestor's honest reason plus one
DependentOmission per indexed child. Test an actual complete producer trace
whose whole-value decision is replaced with a direct execution-only action:
validate must return a Report-stage error and no validated conversion. Preserve
the paired knob and fallback rows in actual complete conversion fixtures.
This discriminates operations rather than reasons, so identical SourceIgnored
reasons in the direct and whole-value controls cannot select expansion.

## Required controls and stopping rule

Use actual complete conversion, not synthetic positive rows, for both source
versions and the full 28-file inventory, including all ZIP JSON/blob members.
Keep original source bytes, stable native identities and native round-trip
digest/asset equality. A source field that needs another interpreter or report
row must be repaired there; do not remove the input or weaken the coverage gate.

Negative controls must isolate a public record call inside and outside an
interpreted stage, a removed real leaf, a source row relabelled as
an anchor, root-default/Unqualified/blanket-omission shortcuts, an equal-byte
foreign capture, same-pointer foreign members, missing stage completion and
exact/one-below report/index limits. Include a present invalid song scalar
(such as song: 5), deliberate paired Mod Grid knob dispositions, invalid
sidechain and active-instrument fallback/omission pairs, and a source-owned
transfer beneath a purported whole-value omission. Descendant-reason controls
must expose a reason true of the ancestor but false of the descendant. Include empty containers, escaped paths and
raw large/underflow numeric lexemes; never erase those through a JSON Value
conversion used only to count coverage. The existing standalone producer and
generic V1-V5 component-report controls must retain their declared scopes.

The initial reader's suggestions influenced the descendant-reason and empty-
container conditions, and the amendment read influenced the explicit-operation
repair. The fresh operation reader did not author these amendments and reviewed
their final substance. Implementation still needs its independent uncommitted
review. An unfillable ownership/budget hole, a false source premise,
an implicit subtree shortcut or an unauthorized report-contract change blocks
acceptance. Optional API details do not. Complete source-law/capability fidelity,
product integration, durable recovery and all original phase requirements remain
part of the goal after this structural completeness work.


## Isolated implementation checkpoint

The isolated source snapshot is
/home/per/.cache/pertylizer-10d-coverage-85t_36s_. No Rust patch from it has yet
been applied to the main worktree while the earlier feature matrix is live.
The private builder/stage/leaf gate and direct/whole-value operations compile.
Nine gate controls pass, including a direct execution-only compound omission
that refuses with the missing child and a deliberate omission/absence pair that
passes. A real complete-producer control also passes for both source versions:
it replaces the root trace's whole-value omission with a direct execution-only
row and proves Report-stage refusal with no validated product. These are fault
controls and one small producer fixture, not full source-law or corpus proof.
The initial rich complete-producer probe refused at the unadapted
active-instrument row, then at global scalar ownership. Those root/scalar traces
now distinguish source input from creation/absence anchors; all seven existing
global-controls tests pass. An actual empty parameter map is separately retained
in ParameterTrace from the decoded empty input map. Complete-project mode emits
explicit per-native-field source-default dispositions at that actual container,
using the existing constructor-default policy; the original creation rows stay
unowned. Unhosted fields keep their existing native-default policy. Generic
component reports do not emit these additional project-only rows. A new control
uses the actual parameter interpreter under both V1 versions, then deletes those
real source rows and proves the remaining creation rows cannot complete coverage.
All ten private gate controls and eleven existing parameter-object tests pass.

Global effect traces now retain actual list-field presence separately from
missing-field anchors. Successful carrier IDs are direct source interpretations;
private OmittedValue decisions on discarded carriers/unknown fields use only the
explicit whole-value operation. All seven existing global-effect tests pass.
The reference inventory includes the central definitions, root fields, global
controls and global-effect reporting. It is a conservative lexical guard, not a
Rust resolver or source-law proof.

A richer actual producer fixture now lists all uncovered source addresses through
opt-in test-only inspection. It refuses at 203 still-unadapted leaves, grouped in
instrument/track/return controls, arrangement, transport, patterns, note graphs
and Mod Grids. The next unadapted field is instruments/0/channel; no coverage or
full-corpus acceptance is implied. The new helper initially failed on an unused
fixture function; using the real focus fixture removes that warning. All-target
Clippy initially could not find two inventory files omitted from the isolated
snapshot. Existing fixture/inventory assets are now copied there, and model
Clippy for all targets is clean. The actual whole-producer negative control also
passes again after these changes.

The [scoped implementation review](reviews/phase-10d-project-coverage-core-review.txt)
is running against the private gate, source/default distinction, empty-map rows,
root enforcement and migrated global controls/effects. It is not final acceptance
of the unmigrated emitters, full corpus, core gate or original phase exit.


## Scoped review findings and repair checkpoint

The [first implementation read](reviews/phase-10d-project-coverage-core-review.txt)
found no false completeness grant, budget hole, V1-V5 component wire change, new
format/dependency edge or unsafe code in its declared scope. It did find a root
code/frame disagreement, absent empty-global dispositions, actual invalid inputs
misclassified as creation defaults, a weak empty-parameter negative control and
missing required controls. Findings were read and reported before repair.

The root frame and trace now distinguish direct scalar focus omissions from
complete rejection of a compound focus value. Empty admitted global records
have actual source-default rows at their container. Invalid parameter containers
retain a private decision separate from missing-input creation, with explicit
project-only omission of their original contents and honest native-default rows.
Invalid global fallback origins follow actual root-field presence rather than
relying on another component to cover them. These repairs preserve generic
component row sets.

Twelve private gate tests pass, including member-plus-pointer binding and a real
parameter interpreter that keeps its known sibling while omitting only an
unknown compound's contents. The real empty-map fault control now moves actual
creation rows to the exact missing container coordinate before checking refusal.
Five complete-producer controls pass, including actual root-anchor deletion,
both-version scalar/compound focus pairs, empty/invalid globals, song:5, and
hosted parameter-container cases. A fresh focused implementation reread remains
required before accepting these boundary-sensitive repairs.

The next emitter migration adds a private provenance tag to the shared scalar
Transfer: actual field, absent/default anchor, explicit project-only child
projection, or unproven partial-component row. Metadata, instrument, mixer, track
and return scalar origins are captured from actual field presence. RGB children
are projected explicitly to their concrete native components in complete mode;
existing partial report row sets remain unchanged. All shared internal consumers
are updated. The 22 existing partial pattern transfer constructors remain
explicitly unproven; they cannot contribute coverage until their own
interpreters establish provenance. This is open migration work, not a
completeness claim. The rich producer and full corpus still require qualification.


The repaired scalar-owner checkpoint passes 45 existing tests across instrument,
parameter-object, global-control/effect, track and return targets. The richer
producer's uncovered-leaf inventory falls from 203 to 149; its first remaining
address is song/arrangement/0/gain. It still refuses, as required while those
emitters remain unadapted. Model all-target Clippy passes after the combined
repairs and scalar migration. The focused implementation reread is live; these
component results do not accept the outstanding review findings or the full
corpus/phase exit.


## Further shape and retained-intent controls

The [focused read](reviews/phase-10d-project-coverage-core-focused-review.txt)
confirms the original five repairs and finds no false completeness grant, but
keeps the root-anchor and retained-content controls open and identifies more
missing input shapes and complete-mode call-site controls. Findings were read
and reported before the next repairs. No acceptance of those repairs is inferred
from the earlier scoped read.

The root-anchor fault now places actual root default rows on /file_type; changing
the anchor loop to source-owned recording changes the required first refusal.
Shared Transfer provenance separately retains actual rejected input, so complete
mode can omit its contents alongside its native fallback without inferring loss
from a normalization reason. Actual empty text/credit records have project-only
source projections at the container; generic component rows remain unchanged.
Typed key-range children target low/high according to the constructor's actual
ordering. RGB projections select object member names or positional indices from
the actual input shape. Unknown credit values and rejected tag elements use
explicit whole-value operations.

A real Mod Grid Script trace now reports its inactive saved request map as a
direct execution-only disposition in complete mode, with canonical child values
retained. Its missing/map/rejected input status follows the parser outcome. An
actual-interpreter both-ways control passes: the normal trace retains Amount=0.75
and has no DependentOmission at that child; injecting a whole-value claim on the
same map produces that false descendant claim, and the control detects it. A
mutation of the real aggregate call from direct to whole-value recording fails
the normal side's assertion. This adds a truthful complete-mode diagnostic using
the existing source_ignored execution facet, not a new tag or a global cross-
action rejection rule. The former known-plus-unknown sibling control remains a
separate narrower control, not evidence for this retained-content distinction.

The arrangement migration also records actual field/list input separately from
creation and absent-field anchors. Fully omitted occurrences/unknown fields use
whole-value decisions; invalid retained fields have separate project-only
rejection decisions. Nine existing arrangement tests pass. The rich producer
advances from 149 to 135 gaps, now first at song/default_tempo; subsequent Script
changes have not yet been included in that rich-inventory receipt. Source pool
empty projections now retain actual pool disposition independently of absent
input, permitting honest coverage of an explicitly empty source pool.

Eight complete-producer controls pass after the shape repairs, including empty
root/patch credit, empty object/positional Song, actual first-source focus
fallback, broken fallback, missing/empty source pools, retained key-range
ordering, both RGB forms and nested discarded owner fields. The latest extended
controls additionally pin the focus policies/dependent omissions and nested tag
rejections; that rerun and affected target/Clippy checks are in progress. A fresh
scoped independent read remains due before accepting this larger repair scope.


The extended admitted-shape checkpoint now passes 72 existing tests across seven
affected targets, twelve private gate controls, eight actual complete-producer
controls and the inactive-Script two-way control. Model all-target Clippy is
clean. The current rich-source probe still refuses, with 134 uncovered leaves;
the first is song/default_tempo. This receipt includes the Script changes, so it
replaces the older 135-leaf component observation only for this fixture. It does
not qualify the full 28-project corpus.

The [shape-focused implementation read](reviews/phase-10d-project-coverage-shape-focused-review.txt)
is live against the latest refusal/control repairs, actual ignored-execution
Script facet, arrangement and empty-pool provenance. Its acceptance and the
remaining transport, pattern/note, Mod Grid and other emitter migration remain
open, as do all original product, durable-recovery, format and final-gate
requirements.


## Transport, Mod Grid and send emitter checkpoint

The shape-focused read completed with no false completeness grant found. It
accepted the Script execution-only facet and actual provenance repairs, but
identified insufficient focus/key-range/RGB controls, invalid compound tag and
pool refusals, and missing actual-interpreter controls for several whole-value
callers. This checkpoint repairs the tag/pool cases and strengthens focus and
RGB/key-range assertions; it does not close the deferred arrangement/Script
rejection caller controls.

All implementation in this checkpoint remains in the isolated coverage source
copy described above, not promoted to the main worktree. Transport now retains
actual field input separately from missing/default anchors, and actual rejected
compound decisions separately from normalization. Empty meter/grid records have
explicit project-only constructor projections. The twelve existing transport
tests and two complete-producer controls pass.

Mod Grid fields now retain source/default identity and input provenance. Typed
resolved targets and taps add explicit complete-mode child projections to their
concrete native owner/selector coordinates. Parent rows do not cover descendants.
The 31 existing Mod Grid tests pass. The rich fixture progressed from 134 to 129
uncovered leaves after transport, to 46 after Mod Grid row migration, and to 33
after typed target/tap child projections.

Sends now retain field presence independently of fallback reason. Actual invalid
list/flag/level inputs retain separate complete-mode rejection decisions, while
fully omitted routes and unknown values use explicit whole-value omissions.
Source/default rows use their corresponding ownership paths. All nine existing
send tests and a complete-producer control pass. The current rich fixture refuses
with 29 uncovered leaves, all in pattern/note/pooled-note-graph data. This is one
fixture's structural coverage observation, not source-law or whole-corpus
qualification.

The latest isolated checkpoint passes thirteen complete-producer controls and
twelve private report-gate controls; Model all-target Clippy is clean. The rich
fixture remains an active failing test, not skipped in a full acceptance gate.
The scoped independent [emitter review](reviews/phase-10d-project-coverage-emitter-review.txt)
is running against frozen implementation inputs. Final acceptance, promotion,
all 28 source projects, product native routes, durable recovery, dependency and
format approvals, and the complete delivery gate remain open.


The subsequent nine-target regression run passes 93 tests, including the prior
72 plus transport and sends. The [test receipt](reviews/phase-10d-project-coverage-emitter-tests.txt)
records the thirteen complete-producer controls, twelve private gate controls,
Clippy, integration run and the still-failing 29-leaf rich probe separately.
The main fast documentation gate, all 52 checker controls and diff whitespace
validation also pass. None of these receipts replaces the final repository gate.


## Emitter review findings and shape repairs

The [emitter read](reviews/phase-10d-project-coverage-emitter-review.txt) completed
successfully. It found no false completeness grants, false descendant loss,
changed generic rows/native values or unbounded new paths in its scope. It
identified six remaining issues: Mod Grid RGB child projections; object-encoded
unit variants; missing actual rejection decisions in several scalar/collection
interpreters and transport ramp; empty Mod Grid records; insufficient default-
anchor fault controls; and insufficient negative rejection/whole-caller inventory
controls. Findings were read and reported before repairs.

The isolated implementation now adds actual rejection decisions at the named
Mod Grid scalar/scope/color/transport/combine, position-map and assignment-list
sites and the transport ramp parser. RGB has explicit component projections.
Admitted empty Macro/Transport/MidiCc bodies and node positions have project-only
projections to their concrete default fields; ordinary missing-field anchors
remain unowned. A complete-producer control across both source versions passes
for RGB object/positional values, empty bodies/positions, rejected scalar/list
values and ramp. Object-encoded unit variants now have typed, single-tag/null-
payload source projections; their targeted verification is in progress.

The default-anchor faults, negative rejection controls and transitive producer
inventory issue remain open. The existing lexical inventory counts forwarding
whole-value calls, not all producers that feed those calls. It must not be cited
as proof that every whole-value producer has a reviewed control. These repairs
need affected checks and a focused reread before acceptance. The rich fixture
still has 29 previously measured pattern/note leaves pending; no new rich probe
has yet qualified the post-review repair inputs.


The subsequent [repair checkpoint](reviews/phase-10d-project-coverage-emitter-repair-tests.txt)
passes seventeen complete-producer controls, thirteen private gate controls and
Model all-target Clippy without warnings. The affected existing Mod Grid and
transport targets pass 43 tests. Object-encoded scope/transport/tap/target/combine
unit variants have actual child-coordinate/native-value assertions. The bounded
unit visitor requires successful interpretation by the source enum before
selecting its single null-payload child; it does not project arbitrary objects.

Default-anchor fault controls now operate on actual prepared traces. They remove
the real project-only projection for a positional empty meter and Macro body,
and separately remove the real send-target disposition while moving the actual
missing level/flag anchors onto that coordinate. Each must refuse at the exact
uncovered source. Negative controls also assert that an all-invalid tag array,
an InvalidParent Song and absent send level do not gain a whole InvalidValue
rejection merely because their native output defaults. A new conservative lexical
inventory includes dispatcher inputs (omitted calls and omission/rejection enum
references) as well as the old forwarding-call inventory. Adding one of these
known producer references now changes the gate. This is still not a resolver or
a general helper-chain proof; semantic review and actual-interpreter controls
remain mandatory.

The review's six reported repair areas now have implementation/control changes,
but focused independent reread is still due before accepting them. Deferred
arrangement/Script caller controls and pattern/note migration remain open. A
post-production-repair rich probe still refuses with 29 pattern/note leaves;
the later test-only controls do not change production behavior. No Rust code
has been promoted and no phase exit or final delivery gate is complete.


## Pattern and structural-row source coverage checkpoint

The isolated pattern emitters now share one private row dispatcher. Field rows
retain actual field presence; reserved source identities use source ownership,
while fresh graph/node identities remain unowned. Unknown values and fully
omitted notes/patterns/stages/edges use explicit whole-value decisions. Actual
scalar/parser rejection has a separate project-only decision and is not inferred
from a normalization label. Unit-object variants and typed interval/rate payloads
have explicit child projections. Empty typed configuration records and empty
pooled node positions have actual interpretations, separate from missing-field
anchors.

The representative rich-source test now passes without excluding it. The
subsequent [checkpoint receipt](reviews/phase-10d-project-coverage-pattern-tests.txt)
records 24 passing complete-producer controls, 13 private gate controls, 70 tests
across six affected existing integration targets, and clean Model all-target
Clippy. The controls include an expression collapsed to native absence with its
actual default-valued fields preserved without false loss; rejected glide,
ornament and note-pool values; empty configuration/layout records; and invalid
interval elements beside retained siblings. This is structural coverage for
those inputs, not complete source-law or runtime-equivalence evidence.

The exact 28-project inventory and byte hashes pass in the isolated headless App
harness after copying only its enumerated frozen fixtures. The full conversion
loop is still failing, and therefore cannot qualify the corpus. It first exposed
unreported canvas-size descendants, then discarded unsupported module/effect
bodies, then interval elements. Patch settings now preserve actual source/default
provenance, explicit whole omissions, actual rejection decisions and project-only
empty-record defaults. Structural graph and global effect-chain rows now share
one dispatcher that handles actual whole-value discards and separates default
anchors from source; their generic/captured-mode behavior remains the intended
baseline and needs its broader qualification before promotion. Controls cover
unsupported module/effect bodies and a partially repaired position whose valid
coordinate remains retained.

The current corpus attempt converts and exactly round-trips the first four
inventory projects, then refuses Karu Sydän at
/song/patterns/1/automation/0/points/0/curve. Inline/extracted automation-point
provenance is the next concrete source-coverage frontier. No claim is made that
all 28 convert, that unexplained losses are eliminated, or that the later ZIP
sample case passed this stricter gate. The new dispatcher-input inventory spans
conversion-wide producers as well as forwarding calls; it remains a conservative
lexical change detector, not a resolver or proof for arbitrary helper chains.

Focused independent reread remains due for the preceding emitter repairs and
this pattern/settings/structural scope before acceptance. Deferred arrangement
and Script whole-caller controls also remain open. All Rust changes stay in the
isolated copy. Product native handlers, durable recovery, shipping dependencies,
format approval, example resave and all original final-gate requirements remain
open; no phase-exit item is closed by this checkpoint.


## Frozen complete-corpus checkpoint

The isolated App harness now passes both the exact inventory check and complete
conversion/native round-trip control for all 28 frozen projects. Every converted
report passes the private actual-leaf gate before the result escapes; the native
envelope, asset bytes, semantic digest and report-candidate binding survive the
fresh read. The ZIP project echoing.ptz.zip includes 18 checked canonical assets.
This is source disposition and native data round-trip evidence. It does not
prove full V1 runtime equivalence, absence of every possible misleading loss,
production App native load/save integration or phase acceptance.

The latest [test receipt](reviews/phase-10d-project-coverage-corpus-checkpoint-tests.txt)
records a frozen full Model package run: 1908 passed, zero failed and four
intentionally ignored tests across 106 suites. The ignored tests are the
EVD-0029 allocation experiment, explicit catalogue regeneration and two native
package probes invoked separately by the App builtin corpus harness. All 32
complete-producer controls are included. The 13 private report controls, Model
all-target Clippy and formatting also pass against the frozen inputs. A prior
run read an old test-inventory binary after a source edit overlapped compilation;
that failed receipt is not reused. The frozen rerun succeeds, and all source/test
hashes still match the recorded [input receipt](reviews/phase-10d-project-coverage-frozen-source.sha256).

The concrete migrations since the earlier four-project checkpoint are:

- Automation points retain actual source/default provenance, including their
  public transient origin and project-only unit-curve child coordinates. Inline
  and extracted targets name their actual native owner and parameter fields.
  Fresh IDs/defaults remain unowned. Derived occurrence omission remains direct
  when the original sound occurrence may be retained; wholly dropped lanes,
  values and points have explicit whole-value decisions. The actual point-anchor
  fault and object/positional controls pass.
- Sidechain fields retain their actual input origin and fully rejected values
  report explicit child loss. Existing cycle/retention behavior is unchanged.
- Explicitly empty patch module/connection arrays project to native collections
  only while those collections are checked empty. Created graph IDs do not
  provide the source disposition.
- Root Script census retains the actual parsed empty parameter map. Its report
  uses logical parameter identities for defaults/absence. With no declarations,
  that empty request container adds no native values and is explicitly ignored;
  no parameter identity is invented. The existing structural Script-state path
  exclusion remains unchanged. Control and AudioScript controls cover both cases.
- Sampler object-reference members receive project-only projections after the
  existing intrinsic resource checks. Intermediate writes retain their actual
  before/after evidence, and final members name the actual native map. Selection
  zero is a canonical empty map identity, not JSON null. Fully omitted nodes and
  discarded additive fields have explicit whole-value loss decisions. Missing
  positive resources retain their named diagnostics.

Actual complete-producer controls now cover the formerly deferred arrangement
rejection/retained-sibling and Script rejected-map/name/value call sites. Those
are executed controls, not independent semantic acceptance. The dispatcher-input
inventory includes local omitted helpers and the new sampler helper, and still
has its explicit lexical-detector limitation.

The [final emitter read](reviews/phase-10d-project-coverage-final-emitter-review.txt)
completed against frozen code. Its three findings and explicit structural
scope exclusions are recorded below; it did not accept the entire scope.
All Rust remains isolated.
Source-law completeness beyond the exercised inputs, production product routing,
durable recovery, shipping dependency/format decisions, example resave, final
repository gates and every remaining original 10D requirement remain open.

## Three findings from the final emitter read

The final emitter read completed successfully and its findings were read before
repairs. It accepted the six earlier emitter repairs but found three remaining
issues: unowned pooled Note Grid annotation rows and malformed annotation maps,
an unhandled empty Mod Grid description map without retained nodes, and a
contradictory whole-value loss claim for a string `Exponential` curve whose tag
still determines the native curve kind. It did not independently audit the
structural module, edge, position and effect-chain branches beyond the common
reporting and empty-array paths.

Repairs and complete-producer controls are being checked in the isolated source
copy. They do not change native values, manifests, persisted tags or formats.
The curve repair changes the diagnostic: its retained tag is a source repair,
while the absent strength is an unowned native default. A fault control removes
the true curve row and requires completion to refuse despite the remaining
strength default. No repair is accepted merely because it was written; test
results and a focused independent reread remain required.


The [repair test receipt](reviews/phase-10d-project-coverage-three-findings-tests.txt)
records 34 complete-producer controls, the full Model package (1910 passed,
zero failed, four intentional ignored controls across 106 suites), clean
all-target Model Clippy, all 28 frozen corpus projects with exact native
round trips, and formatting checks. The sequential pipeline exited zero and
every [frozen Rust hash](reviews/phase-10d-project-coverage-three-findings-source.sha256)
was checked afterwards. The main fast documentation gate, its 52 tests and
`git diff --check` also passed before this receipt update. The
[focused reread](reviews/phase-10d-project-coverage-three-findings-review.txt)
completed with exit zero and no blocking defect in its declared scope. Its two
nonblocking scalar rejection control gaps have since received a real complete-
producer test for both ordinary modules and effect-chain modules. The additional programmatic patch/template application run
terminated with eight passes and one failure: `Chorus + Reverb` has an omitted
exposed-input label without a child disposition. Group-port omission reporting
needs repair; this is not an intentional runtime-host exclusion. These results do not close a phase exit
or authorize any pending shipping dependency or native format proposal.


## Group-port consumer follow-up

The extra builtin consumer run exposed a distinct omission dispatcher gap:
`groups/reporting.rs` emitted a direct omission for an entire discarded exposed
port, leaving its label and other descendants unexplained. The isolated repair
uses the explicit whole-value loss operation and admits the existing actual
rejection rows in complete-project mode. Generic and captured modes keep their
existing direct rows. Every affected producer is included in the
[bounded group-port read](reviews/phase-10d-project-coverage-group-port-review.txt),
which completed with exit zero against
[frozen inputs](reviews/phase-10d-project-coverage-group-port-source.sha256).

All 35 complete-producer controls pass, including the newly added scalar
rejection/retained-sibling control. The
[Model rerun receipt](reviews/phase-10d-project-coverage-group-port-tests.txt)
records 1911 passing tests, four intentional ignored controls, clean Model
Clippy, exact native round trips for all 28 corpus projects and formatting.
The group-port read found no defect in the production change, but correctly
blocked its old application test oracles: the exact loss set assumed root rows
only, and the retained-port helper mistook dependent child losses for mappings.

Both test consumers now separately require the exact root and dependent-child
losses. Skipping a dependent port-node row requires its actual discarded parent;
retained ports still require Exact native node/port/label mappings and the same
checked-vs-actual cardinality. The actual `native_builtin_projects` consumer now
passes all nine controls. A [focused oracle read](reviews/phase-10d-project-coverage-group-oracle-review.txt)
is running against [frozen test inputs](reviews/phase-10d-project-coverage-group-oracle-source.sha256),
and application-test Clippy is pending. All Rust still remains isolated and
full 10D remains open.


## Reviewed implementation promoted to the main worktree

The [oracle reread](reviews/phase-10d-project-coverage-group-oracle-review.txt)
completed with exit zero and no blocking defect. Its optional duplicate-row
observation remains recorded; the test does not claim multiset uniqueness.
No Model production code changed after the accepted group-port read. All nine
builtin controls and all 251 application project integration controls pass;
application-test Clippy and formatting are clean.

The [promotion receipt](reviews/phase-10d-project-coverage-promotion.txt) records
70 explicit Rust paths copied with source/destination hash guards and backups of
all existing destinations. No source path outside that inventory, manifest,
lockfile, native format tag or `.codex` file was changed. No file was staged or
committed. The required 19-command core Rust gate is now running in the main
worktree. Its documentation/evidence gate, 52 Python controls and formatting
check passed; the workspace build has actually started recompiling the promoted
Model crate. The gate is not yet accepted. Production application/archive/recovery
integration, outstanding approvals, full source-law qualification, example resave
and the rest of the original 10D scope remain open.
