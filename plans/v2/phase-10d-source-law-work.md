# Phase 10D complete-producer source-law conformance

The original source-law controls and reread below were promoted at the November checkpoint. The [December exit audit](phase-10d-exit-audit.md#december-exit-evidence) records the independent assessment of the complete conversion and all 28 frozen source projects, including corrupt and aliased WAVs in both supported versions.

The 231-path generated-schema address register is intentionally limited to
component routes. Exact-leaf source coverage is now enforced by the complete
producer, but neither mechanism proves value/default/repair meaning. Preserve
the original register. Add semantic controls against the actual complete
prepare/validate/report path under both supported V1 versions.

The first slice covers eleven previously named gap paths in four families:
instrument category codes, instrument/patch hex color, six song allocation
counters plus the pattern note counter, and vestigial per-note track ownership.
This does not close other paths, graph/module routes, source-shape variants or
runtime capability laws.

Category expectations follow the actual V1 `InstrumentCategory::from_u8` in
`synth_osc_protocol/src/lib.rs` and its use in `pertylizer/src/project_apply.rs`:
0 and 8..255 load as Uncategorized; 1..7 have named meanings. Native closed
enums must receive those meanings without an ordinal cast. Invalid non-u8 input
must retain its rejection plus native fallback disposition.

Six/eight-digit hex values have explicit RGBA results, including alpha and
normalization of spelling. Null and absence are distinct source cases. An invalid
present color must retain the raw source and report rejection/native absence,
not an apparently preserved color.

The discarded source allocation counters must not determine native allocation,
identities or any other native data. Vestigial note.track must not become an
editor lane, note identity or event-source binding. Keep a nonzero explicit lane
while changing/removing that discarded field. Include two distinct bound
instruments, two actual candidate owner tracks and a placement on the first
track; mutation to the alternative source track must not change routing. Assert
the native lane positively. Compare whole native documents, semantic digests,
output bindings and assets as well as actual omission reasons and originals.

Falsifiers: a wrong category/alpha/native value; a missing or false rejection;
a counter/track mutation changing native data, identities, allocation or editor
lanes; an absent field falsely reported discarded; a wrong original/raw source
or descendant loss reason; or a case bypassing the real complete producer.
No new timing method, production boundary or unresolved comparison asymmetry is
introduced. Run affected controls/Clippy and obtain an independent semantic read
before promotion or acceptance. Keep implementation isolated until its independent semantic read accepts the
repair; do not mutate Rust inputs during a running gate.


The [targeted receipt](reviews/phase-10d-source-law-tests.txt) records 39 passing
complete-producer controls, clean all-target Model Clippy and formatting. The
[frozen source list](reviews/phase-10d-source-law-source.sha256) covers one new
test-only module and its parent declaration. The
[first independent read](reviews/phase-10d-source-law-review.txt) accepted
category/color/counter scopes but found no competing owner in the track fixture.
The repair adds actual routing and positively checks lane 3; the
[focused reread](reviews/phase-10d-source-law-focused-review.txt) found no
blocking defect. The [promotion receipt](reviews/phase-10d-source-law-promotion.txt)
records the two copied test paths. No converter behavior changed, and these eleven old gap paths are
not the full value/shape/capability matrix. Other source-law work remains open.


## Track-mode repair reviewed and promoted

The next control targets `constant_track_mode`: both V1 object and positional
track records, string and externally tagged unit mode shapes, must produce an
InstrumentTrack without changing the bound instance's authored Polyphonic,
Mono, Legato or Unison allocation. A valid source mode refusal, changed instance
allocation, false transfer destination/value or silently defaulted invalid
required mode falsifies this rule. Invalid required modes must omit only their
own track with explicit original/descendant loss, preserving valid siblings.

The first isolated complete-producer control exposed a real report failure for
`{"Polyphonic":null}`: `/song/tracks/0/mode/Polyphonic` had no interpreted source
row. The checked parser accepts that V1 unit form. A narrow transfer projection
for its null payload now passes the initial positive control. The test also
corrected an author assertion that compared raw object key order; native JSON is
now compared as parsed values. Expanded positive controls pass for both record shapes. The invalid-owner
control exposed a second real report gap: a missing/invalid required mode omits
the whole source track, but its trace used an unproven generic report row. The
repair now emits that existing whole-track omission explicitly with dependent
leaf losses; retained sibling tracks keep their own field transfers. The first
complete run passed 40/41 controls because the new negative assertion wrongly
expected an intermediate-object row. The independent read accepted both narrow
production changes and identified that test defect. The repaired assertion now
checks the actual dependent leaf paths/values. A third control proves both
duplicate track owners are omitted while a valid sibling remains. All 42
complete controls, seven existing track component controls, all-target Model
Clippy and formatting pass. The focused independent reread has no blocking defect. The additional
regression pipeline passed 11 track-set, 26 root-composition, six actual corpus
and nine builtin controls. The [test receipt](reviews/phase-10d-track-mode-tests.txt)
and [promotion receipt](reviews/phase-10d-track-mode-promotion.txt) record four
reviewed copied paths, hashes and backups. This repair is now promoted; the
earlier 19-command core receipt excludes it. Current core delivery verification
remains due. No native meaning/schema, dependency or
source load law changes.


## Return-owner and unknown-field loss repair reviewed and promoted

Falsifiers: a discarded bus leaves unexplained source leaves, a duplicate gets
a winner, an additive unknown field refuses the whole conversion, or a valid
sibling/native value is lost. Exercise the actual complete producer under both
source versions. Duplicate/invalid return owners must retain whole-owner raw
values and identity/topology reasons plus dependent leaf losses. Unknown
instrument/patch members must preserve native document data and report their
actual raw subtree with UnknownField and dependent scalar/null/empty leaves.

Two controls exposed actual Report/ProjectCoverage failures at
`/song/return_busses/0/id` and `/instruments/0/future_field/nested/0`; the
[before-repair output](reviews/phase-10d-owner-loss-before.txt) preserves both.
The same immutable traces already record these whole-value decisions. The
isolated repair changes only their emission to explicit whole-value omissions,
not census/admission, native state, source semantics, schema or dependencies.
The [targeted receipt](reviews/phase-10d-owner-loss-tests.txt) records all 44
complete controls, 27 component controls, six corpus controls and clean
Clippy/formatting. The [independent read](reviews/phase-10d-owner-loss-review.txt)
found no blocking defect. The full isolated Model run then exposed the explicit whole-value source
inventory: the earlier track repair omitted its track_set registration, and the
new return/unknown operations need two additional registered references. A
direct main control confirmed the old missing track_set entry. The expensive
main core attempt was [deliberately stopped](reviews/phase-10d-track-mode-core-stopped.txt)
after that proof; six commands passed, but no core pass is claimed. The isolated
inventory now adds exactly track_set and return_set once each and increases
instruments from one to two. The focused registration read has no blocking defect. The full Model rerun
passes 1923 controls across 106 result suites with five ignored and zero failed;
Clippy and formatting pass. The [promotion receipt](reviews/phase-10d-owner-loss-promotion.txt)
records five guarded copied paths, frozen hashes and backups. The subsequent
[19-command main core gate](reviews/phase-10d-owner-loss-core-result.txt) passed
in full. These results do not close the original phase.


## Typed instrument enum payload repair reviewed and promoted

Falsifier: equivalent V1 string/tagged-unit encodings refuse or change native
allocation/stealing intent; a rejected payload receives a false transfer; or an
escaped valid tag cannot bind its real decoded source coordinate. Cover all four
allocation modes and five stealing strategies against a hand-written table,
plus malformed/unknown enum and numeric-object rejection under both versions.
The initial control [actually failed](reviews/phase-10d-instrument-unit-before.txt)
at `/instruments/0/allocation_mode/Polyphonic`; the negative control passed.

The checked mapped source type is one of the existing u8 inputs or two closed
unit enums. For a successfully decoded object-form unit, the existing typed
`SourceRecordField::unit_variant_path` identifies its actual decoded source
payload coordinate. Emit that one SourceType projection against the existing
native field. Never derive a projection from a rejected value or fallback.
Partial V4 output remains unchanged. The final [pipeline](reviews/phase-10d-instrument-unit-tests.txt) and
[focused read](reviews/phase-10d-instrument-unit-focused-review.txt) pass.


The first candidate used serialization of the two private source enums to find
the tag. Its independent read had no blocker; full Model, Clippy/format, the actual
V1 oracle and six corpus controls passed. The final candidate now reuses the
existing typed unit-path helper, removing that extra serialization bound/derive.
Its controls and declared source policy are unchanged. The focused reread has no blocking defect, and the rerun passes all 1926 Model
tests (106 result suites, five ignored), Clippy/formatting, the actual V1 oracle
and all six corpus controls. The [promotion receipt](reviews/phase-10d-instrument-unit-promotion.txt)
records three guarded copied paths and backups. The prior 19-command core run
excludes this repair. Its subsequent
[19-command core gate](reviews/phase-10d-instrument-unit-core-result.txt) now
passes. The isolated resampled reference harness is excluded. The earlier candidate's
source/delta snapshots retain `-serialization-candidate` in their names.


## Placement loop-mode unit payloads

The actual V1 `PlacementLoopMode` accepts the two snake-case unit variants
`clip` and `repeat`, in either string or single-null-payload object form.
The [initial control](reviews/phase-10d-placement-unit-before.txt) reproduces a
complete-project report failure at `/song/arrangement/0/loop_mode/clip`; the
malformed/unknown payload control already passes.

Falsifier: a valid object form refuses or changes native authored intent relative
to its string form; an invalid object acquires a transfer; or a component report
emits the complete-project-only payload projection. Cover both source versions,
object and positional arrangement records, both modes, and rejected payloads.

The repair reuses the existing typed unit-path helper. A checked unit payload
gets one SourceType projection to its actual native placement field, only in a
complete-project report. Existing parent transfer/default and partial component
report behavior are preserved. No persisted schema or dependency edge changes.
The [independent read](reviews/phase-10d-placement-unit-review.txt) finds no
blocking defect; its nonblocking parent classification observation was reported
and the existing behavior retained. The [validation](reviews/phase-10d-placement-unit-tests.txt)
passes 1935 Model tests (106 result suites, five ignored), Clippy/format and all
six controls for the 28-project corpus. The [six-path promotion](reviews/phase-10d-placement-unit-promotion.txt)
is complete. The [first main core attempt](reviews/phase-10d-placement-unit-core-initial-result.txt)
failed because the feature-union register still expected nine arrangement tests,
although all ten actual tests passed. The new control name and ten-test summary
are now registered. Their [focused independent read](reviews/phase-10d-placement-unit-boundary-review.txt)
has no defect; the [targeted rerun](reviews/phase-10d-placement-unit-boundary-tests.txt)
passes all eight JSON feature combinations. The fresh
[19-command core run](reviews/phase-10d-placement-unit-core-result.txt) now passes;
it excludes the new isolated discriminator findings below. The completed
32-command resampled reference checkpoint explicitly excludes this repair.


## Wider semantic read: additional unit discriminator sites

The [author frame](reviews/phase-10d-source-law-wide-frame.txt) asks a fresh
reader to inspect the remaining actual V1 source laws rather than infer them
from the 231-path schema locator or complete-report coverage. The
[static read](reviews/phase-10d-source-law-wide-review.txt) identifies one defect
class at four sites: section kind, patch/effect module type, pooled note-graph
port, and modulation-grid Module type. Accepted tagged unit forms appear to
lack their exact child source transfer and thus refuse the whole conversion.
These are code-derived findings pending runtime reproduction, not accepted fixes.

The reader checked several other scalar/identity laws, but explicitly did not
exhaust parameter/catalogue conversion, samplers/library, automation joins, or
modulation topology/scripts. The wider read does not close W16/E02. Its CLI
exited zero and all 166 frozen locator/source hashes still matched afterward.
No Rust source was changed during the read. Reproduce each site independently,
then batch related repairs and their positive/rejection/ownership controls before
requesting a focused read. Keep partial component report behavior explicit.


The [six isolated runtime reproductions](reviews/phase-10d-unit-discriminators-before.txt)
now confirm every reported site: section kind, patch module, master effect,
return effect, note port and modulation Module type. Each string baseline
completes; replacing only its admitted discriminator with the corresponding
single-null unit object fails at stage Report with the exact child coordinate.
The tests also decode each unit through the actual V1 enum before conversion.
These new controls and their repair remain isolated and excluded from the main
placement-loop core run. No source-law completeness or repair acceptance follows
from the static read or the six failing controls.


The isolated implementation passes the original six positive controls after
reusing the typed unit-path helper for all four sites. The
[expanded checkpoint](reviews/phase-10d-unit-discriminators-status.txt) is not
accepted: malformed section kind exposes missing whole-owner leaf losses, and
an empty modulation-module parameter map refuses even in its string baseline.
Five expanded controls pass; these two fail. Keep both falsifiers and qualify
the entire batch before promotion. The passing main placement-loop core gate
excludes all ten isolated candidate paths.


The subsequent fourteen-path candidate now passes all eleven focused controls,
including all 36 rejected discriminator cases and the retained section sibling.
Splitting the modulation cases establishes that empty LFO/Script maps already
work; the missing empty-map disposition belongs to Mod Matrix. The Matrix trace
now retains an actual parsed-empty coordinate and emits its checked frozen
constructor grid-size default there, after binding the full native definition.
The section trace emits its existing whole-owner omission with explicit child
loss only in complete-project mode, with its source operation registered.
Two strengthened effect-value assertions were corrected to parse actual native
JSON serialization, avoiding the f32-to-f64 representation from `to_value`.
No production numeric or native data meaning changed.

The [isolated validation](reviews/phase-10d-unit-discriminators-tests.txt) passes
1946 Model tests (106 result suites, five ignored), both Clippy configurations,
formatting and all six 28-project corpus controls. Existing sampler inventory
outputs, including native digests, match the prior placement checkpoint exactly.
The fourteen-path repair and remaining source-family semantic reads are still
in progress. No candidate path is promoted, and the earlier main core gate
excludes this entire batch.


The [focused reread](reviews/phase-10d-unit-discriminators-focused-review.txt)
accepts the expanded section-loss controls, direct unit-coordinate helper
controls, exact Matrix destination/value/policy checks, and partial V4 controls.
All fifteen focused controls pass. The source-oracle boundary preflight then
caught two direct V1 references in a test-only library module. Those enum probes
now live in the existing named section/note-graph integration suites, retaining
all assertions and test counts without weakening the boundary. Its actual check
passes; the final Model run passes 1950 tests (106 result suites, five ignored),
both Clippy modes and formatting. No reviewed production source changed during
these test-only repairs.

The [sixteen-path promotion](reviews/phase-10d-unit-discriminators-promotion.txt)
is complete, with guarded hashes/delta and backups. Its main core gate is now
pending. The [remaining-family read](reviews/phase-10d-source-law-remainder-review.txt)
reports two further code-derived findings: foreign SampleId compound losses
and Mod Grid cable type compatibility. Neither is reproduced or repaired by
this batch. Their runtime controls and policy assessment remain required; that
reader also records unexhausted families. No full source-law or phase exit is
accepted.


The remaining-family findings are now
[reproduced](reviews/phase-10d-remaining-findings-status.txt) in six isolated
controls. Five foreign SampleId cases fail complete source coverage at the
actual child leaf; their scalar baselines pass. The cable's frozen source port
pair fails the shared compatibility rule, but validates as native authoring data
without its own omission or qualification. This does not prove native execution
failure. Preserve the distinction between authored data and V1 DSP rejection
while deciding its precise report policy. No production repair for either
finding is implemented or accepted; the main discriminator core gate excludes
both new test modules.


## Foreign compound losses and cable qualification frame

The five foreign-identity controls now pass an initial isolated repair: existing
losses expand their actual discarded value only in complete-project reports.
Matrix shadowed/unknown/invalid values and Script shadowed/invalid-name values
share those omission paths; their broader controls and independent read remain
required. Preserve partial report behaviour and register each whole-value call.

For hosted cable types, retain authored data and add a precise complete-project
edge qualification. The Phase 10A data-import policy preserves cable intent;
`mod_grid_build.rs` borrows that graph and logs a failed DSP connection without
mutating its authored cables. Native authoring validation already accepts the
pair. Do not change native admission, serialized meaning, source first-writer
claims, cycle history, endpoints, order or semantic data digest to obtain a V1
runtime-parity claim. Resolve both hosted port types through the frozen source
catalogue and the shared `can_drive` rule, then bind the known V1 rejection to
the retained native edge. Cheap-source injection and Target routing do not use
that hosted-to-hosted DSP check. Unqualified rows never provide leaf coverage;
existing exact endpoint/port rows must still stand on their own.

Falsifiers: a false/missing warning for the actual descriptor pair; wrong edge
ownership; a warning on compatible or non-hosted pairs; dropped/reordered data;
changed writer/cycle replay; changed partial reports; or a fabricated source loss
for ignored parameter payloads. This is a diagnostic refinement of admitted
authoring data, with no new native admission or runtime authority. The initial
controls and all proposed repairs remain isolated and unaccepted.


The promoted discriminator family's
[19-command main core gate](reviews/phase-10d-unit-discriminators-core-result.txt)
now passes with all sixteen source hashes intact. This closes that scoped
verification, not the full source-law audit. It excludes the following foreign
compound-loss and cable qualification batch, whose production code remains
isolated and not independently reviewed.


The [isolated compound/cable pipeline](reviews/phase-10d-remaining-losses-tests.txt)
now passes 1965 Model tests (106 result suites, five ignored), both Clippy modes,
formatting and six controls for all 28 frozen projects. Native/resource inventory
JSON and semantic digests match the discriminator checkpoint exactly. Fifteen
focused controls cover actual ignored payloads, constructors/assets, Script
carried defaults, unknown/invalid/shadowed compounds, partial reports and cable
qualification/ownership/compatibility/replay. The additional alias comparison
holds raw names constant because name history is intentionally reserved even
when a value is overwritten. Source-code default origins are kept outside the
whole-request loss path.

The ten-path candidate is frozen, unpromoted and awaiting its independent
semantic read. The passing main discriminator gate excludes it. None of these
scoped results closes the remaining source-law families, product import/save,
durable recovery or pending dependency/native-format decisions.


The [first compound/cable read](reviews/phase-10d-remaining-losses-review.txt)
blocked a false hosted-type claim: an unhostable effect Module has descriptor
ports but V1 never creates that DSP endpoint. Its
[counterexample](reviews/phase-10d-remaining-losses-review-counterexample-1.txt)
reproduces the warning on Compressor out_l to Envelope gate. The predicate now
requires both module kinds to be V1 voice-hostable. The existing permitted App
source oracle additionally checks actual voice-factory availability against that
classification for every ModuleType; its targeted run passes. Native authoring
data and all old routing/admission rules stay unchanged.

The reader also identified an open sibling loss family: unshadowed invalid
Script compounds on active and inactive names. The second
[counterexample](reviews/phase-10d-remaining-losses-review-counterexample-2.txt)
reproduces the missing child disposition. The complete-only checked invalid
request loss now precedes its unchanged fallback/ignored actions; its source
operation is registered. All seventeen focused controls pass: twelve loss/alias
controls and five cable controls. The full pipeline and focused reread of the
repaired eleven-path candidate are pending. No candidate path is promoted, and
the previous ten-path green pipeline is historical evidence rather than final
qualification for these repairs.


The [focused reread](reviews/phase-10d-remaining-losses-focused-review.txt)
found a false test claim: Oscillator Audio to Compressor Audio cannot detect
removal of the target-hosting guard. The proposed replacement uses RandomGates
or Euclidean, but neither belongs to the frozen 26-module import catalogue.
The repaired control explicitly checks the source-side Audio-to-Gate
incompatibility, and exhaustively checks every hosted output against every
unhostable input in that catalogue for both versions. All such target-side
pairs must be compatible; the test does not claim mutation sensitivity for an
unreachable target-side mismatch. The old reverse cable remains only an
authoring/report sanity check. Both hosting guards remain in production.
The repaired evidence is awaiting execution and a focused independent reread.


The [final focused read](reviews/phase-10d-remaining-losses-target-domain-review.txt)
clears the evidence blocker without changing the frozen catalogue. The actual
[source-guard mutation](reviews/phase-10d-remaining-losses-source-guard-mutation.txt)
fails at the warning assertion; after exact restoration all five cable controls
pass. The [eleven-path promotion](reviews/phase-10d-remaining-losses-promotion.txt)
checks the reviewed delta and hashes and preserves backups. Full isolated Model
passes 1967 controls across 106 suites, five ignored, before the final test-only
strengthening; both Clippy modes and all six corpus controls pass with all28
native/resource inventory values unchanged. The main19-command core gate is
next; no pass or phase exit is claimed yet.


The [bounded automation read](reviews/phase-10d-automation-source-law-review.txt)
checks Track/Global target and point/occurrence branches and identifies a
V1-invalid clock-policy inconsistency. The
[shared occurrence-window repair](phase-10d-automation-window-work.md) is now
reviewed and validated in isolation, with a current failing-before control and
exact report assertions. It is unpromoted and excluded from the running main
compound/cable gate. The separate value/resource/Mod Grid family read remains
in progress; neither read establishes complete source-law or phase exit.


The promoted compound-loss/hosted-cable repair now passes its
[complete19-command main core gate](reviews/phase-10d-remaining-losses-core-result.txt)
without warnings or errors. All eleven promoted source hashes still match after
the terminal run. This checkpoint excludes the isolated occurrence-window
repair and does not establish full source-law, production App/recovery or phase
exit. The value/resource read was still pending at this checkpoint; its later result
is recorded below.


The [remaining value/resource read](reviews/phase-10d-remaining-value-resource-review.txt)
returns no blocker, with its finite inspected/uninspected matrix preserved. The
current catalogue source/build hashes match, and its required byte-capture
oracle passed in the preceding main core gate. The
[shared occurrence-window repair](reviews/phase-10d-automation-windows-promotion.txt)
is now promoted with checked hashes and backups. Its separate
[main core gate](reviews/phase-10d-automation-windows-core-result.txt) now passes
all 19 commands; the earlier compound/cable result excludes it. The production
application/dependency/native-format decisions and full10D remain open.

## Further sample-resource read — reproduced and under repair

The [bounded sample-resource read](reviews/phase-10d-sample-metadata-source-review.txt)
inspects the earlier matrix's metadata, sample-decode reporting, map construction
and sampler scalar-route gaps. It reports two static counterexample families:
compound metadata omissions and invalid compound sampler references can leave
JSON child leaves without interpreted disposition in complete projects. These
need actual complete-producer reproduction before repair or acceptance. The
reader found no false Exact/Qualified claim or wrong resource identity in its
inspected routes; its remaining uninspected matrix is retained. The current
repository gate runs against unchanged Rust sources and does not test these new
counterexamples. No source-law completeness or phase exit is inferred.

Both static findings are now [reproduced](reviews/phase-10d-sample-metadata-before.txt)
in an isolated current-source worktree. The first repair exposes a further
[empty-table gap](reviews/phase-10d-sample-metadata-empty-table-finding.txt): the
valid empty metadata samples array also needs an explicit disposition. The
isolated repair records whole-value omissions through the existing descendant
mechanism, records rejected compound native defaults, and treats empty metadata
tables as contributing no authored fields while retaining independent WAV assets.
The [expanded controls](reviews/phase-10d-sample-metadata-expanded.txt) cover both
V1 versions, exact child originals/actions, root and Mod Grid sampler defaults,
and unchanged native values/assets for equivalent omission cases. All
[92 scoped regression tests](reviews/phase-10d-sample-metadata-checks.json),
formatting and model all-target Clippy passed for that first draft. The
[independent repair read](reviews/phase-10d-sample-metadata-first-repair-review.txt)
then rejected its reporting semantics: typed but unrepresentable V1 regions were
labeled invalid, and captured empty tables gained contradictory dispositions.
Those results do not accept the draft.

The second isolated repair carries the metadata decoder's actual compound
rejection decision into both emitters and gives complete-project empty pools
Exact or SourceType evidence according to whether decoded WAV assets populate
the native pool. Captured reports retain their existing empty-container evidence.
All 132 tests across six affected suites, formatting and model all-target Clippy
pass. A focused reread is pending. The five changed files remain unpromoted;
the running main gate excludes them.

The separate [captured-resource read](reviews/phase-10d-captured-resource-source-review.txt)
finds no strict falsifier in its bounded routes, but identifies missing named
Sampler playback-difference diagnostics in captured standalone reports. Generic
V1 execution remains unqualified there. The detailed diagnostic asymmetry and
the reader's uninspected routes remain open; this is not source-law completion.


The [second focused read](reviews/phase-10d-sample-metadata-second-repair-review.txt)
found two positional-array residuals. Both were reproduced through the complete
project producer before correction: excess-arity region arrays received a false
InvalidValue label, and a rejected root containing an empty pool claimed Exact.
The next repair records actual salvage decoding and root typing separately.
The [third read](reviews/phase-10d-sample-metadata-third-repair-review.txt)
accepts those project conclusions and the six new JSON-feature matrix entries.
It leaves a captured empty-container interpretation question and evidence wording
open. The before run demonstrates only the project path at its pre-format test
revision; it is not a captured-path reproduction. The subsequent scoped run
passes all 132 affected tests, formatting and Clippy. Its source receipt and
focused documentation/test follow-up are still pending. No promotion has occurred.


The captured empty-container interpretation is now accepted under the explicit
[fresh same-family waiver](reviews/phase-10d-sample-metadata-review-waiver.txt):
this is structural source evidence, not a native transfer or V1-table acceptance.
The [read](reviews/phase-10d-sample-metadata-empty-clarification-waiver-review.txt)
and [captured controls](reviews/phase-10d-sample-metadata-empty-clarification-tests.txt)
retain that distinction for a rejected positional root. Shared captured Sampler
warnings also have a [bounded waiver read](reviews/phase-10d-captured-capabilities-waiver-review.txt)
and [134 passing affected controls](reviews/phase-10d-captured-capabilities-checks.json).
All these changes remain unpromoted in the
[stop checkpoint](phase-10d-recovery-work.md#stop-before-native-format-app-integration--2026-11-13).
Source-law completeness and phase acceptance remain open.
