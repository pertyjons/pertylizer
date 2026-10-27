# Phase 10A captured song metadata and transport interpretation

Status: bounded implementation verified; final documentation evidence is recorded
below. Full 10A Work and P07 bind.

## Falsifier and scope

The [captured mixer](phase-10a-legacy-mixer-joins.md) joins instruments, tracks,
returns and explicit native placements in one private root. Add the actual song
metadata/default clock/maps/sections/loop/row-grid fragments to that same private
preparation. A raw source field silently dropped/defaulted, a BPM ramp passed as
V1 timing, a guessed/reused section identity, lost existing section, publication
before all graph/clock checks, or consumed live floor on failure falsifies this
step. Consequential false claims and contract holes block; optional detail does
not. No schema/serialized meaning, dependency, unsafe code or shipping edge
changes. Existing six proposal artifacts and editor supplement stay unchanged.

This is the song-header/transport portion of full conversion. Pattern/note/
arrangement/automation/Note/Mod source joins, full editor/catalogue/runtime and
remaining Work/P07/sampler qualification remain required. It is not a whole
ProjectFile reader, a native file codec, or a phase exit.

## Exact source fragments and complete field dispositions

Use a bounded off-thread capture object with actual song fields name, author,
description, default_tempo, default_time_signature, row_resolution, tempo_changes,
time_signature_changes, sections and transport_loop, plus separately named
project_author carrying ProjectFile.author. The wrapper is a capture API, not a
persisted format or a substitute Song envelope. Require fields that current
Song serde requires: name, author, default_tempo, default_time_signature,
tempo_changes and time_signature_changes. Match actual defaults for optional
description, row_resolution, sections, transport_loop and project_author.
Distinguish absence and explicit null in retained raw/field reports.

Close root and nested source shapes, reject duplicate/unknown keys and invalid
field types. Bound total bytes and owned tempo/meter/section entries before the
next owned array entry. Retain every exact source fragment/entry and original
source index. Keep free-form song author independent of structured project
credit; preserve all four Author strings with actual legacy member defaults.
Some(empty Author) stays distinct from no Author; missing versus explicit null
remains visible in the report. Reuse existing checked native fields and raw
capture infrastructure where practical; never manufacture an InstrumentId merely
to use an instrument-scoped metadata parser for root credit.

Read tempo as finite representable source f32, then use its exact f64 promotion
for native TempoBpm. Reject nonpositive tempo as unqualified invalid input rather
than copying Bpm::new's legacy fallback to120. Report that boundary explicitly:
actual Bpm serde calls its fallback constructor, while native canonical tempo
requires a positive authored value. Reject nonfinite/unrepresentable numbers
before any legacy constructor. Do not clamp to a typical BPM range.

Meter numerator/denominator are actual source u8 values. Require positive values
before checked native meter construction; do not silently apply the runtime
zero fallback to4. Preserve arbitrary positive denominators allowed by the
native model; broader clock/meter execution qualification still binds.

RowResolution serde directly deserializes RowCount(u16) and TicksPerRow(u16),
bypassing their new() convenience constructors. Consequently preserve positive
source values exactly, including ticks_per_row below40; reject zero rather than
silently applying constructor floors1/40. Missing whole row_resolution uses
actual RowResolution::default:64 rows and240 ticks per row. Preserve its editor
role; it does not overwrite any pattern's length or note timing.

Tempo/meter entries retain exact u64 ticks and source order. Require strictly
increasing ticks independently in each map, matching native admission; do not
sort/deduplicate malformed captured maps that V1 serde itself leaves untouched.
The default tempo/meter remain explicit baselines before the first change.
Loop bounds/flags map to the saved transport region; null/absence means none.
Refuse end<=start even for disabled regions, as native Transport requires; do not
silently erase malformed bounds. Runtime cursor/pass/play state is not imported.

## Explicit accepted ramp interpretation

Inspect ADR-0049 and the existing lowerer, not only current V1 math. V1 ramps BPM
linearly in tick space; native ramps explicitly interpolate period. ADR-0049
already accepts the audible change and requires an explicit comparison category.
No new tempo law or contract approval is requested here.

Require an explicit LegacySongTempoInterpretation in the new import request:
RequireV1Timing refuses a ramp with a following change before publication, using
its source index/tick in the diagnostic. This conservatively matches existing
lowerer categorization, including equal endpoints; do not claim a newly proved
all-domain V1 equivalence. A trailing ramp with no following change holds in
both engines and is admitted. UseAcceptedPeriodLaw maps all source ramp flags
to explicit native LinearPeriod and retains a TempoLawChanged disposition for
every ramp with a next change, with ADR-0049 as authority. Step flags map toStep.
Retain raw endpoints/flags; do not silently rename a V1 bool as a native curve.

The preparation exposes an aggregate timing disposition plus per-field reports.
The accepted policy makes the difference explicit before publication; a caller
cannot request V1 timing and obtain an altered ramp. Native Shape serialization
remains its existing explicit vocabulary; no source fallback, libm integration,
new Shape variant or changed field meaning is added. The report does not grant a
V1 parity verdict over the changed timing. Existing lowerer/renderer comparison
refusals remain unchanged.

## Fresh section identity and explicit merge behavior

LegacySectionKey is its own exact u32 source domain, including zero; reject
duplicate source declarations. Allocate fresh native SectionIds from the same
private authority in sorted typed-source-key order. Keep source index/binding
reports, all name/kind/start/length/color fields and explicit opaque RGBA color.
Source SectionColor uses red/green/blue, independently of track RGB r/g/b.
SectionKind's nine snake_case values retain meaning. Required section fields
have no invented defaults. Refuse zero length or end overflow; do not silently
copy constructor max(1) or saturating end arithmetic as authored intent.

The named operation replaces metadata, tempo/meter baselines/maps, saved loop
and editor row grid, while appending freshly identified sections and preserving
existing destination sections. Native canonical stable sorting by start applies;
retain equal-start ordering/multiplicity and every source ID binding. All other
destination content is preserved except the already explicit mixer/placement
import effects. This is merge behavior of an additive import, not a claim that
all old destination content belongs to the imported legacy Song.

## One real owner and one publication

Extract only private mixer candidate staging/final graph-set capture helpers.
Keep all existing public instrument/mixer/graph-set APIs, behavior and error
order. The new additive Song import request contains the existing mixer request,
captured song fields and required tempo interpretation; it cannot accept an
arbitrary native candidate or allocation floor.

Capture the real original snapshot once. Stage instrument/mixer joins, append
song/section state and allocation, then one library and the complete graph-set
capture. Header reports join the existing mixer/instrument/library/module/order
reports. Prepare all graph contexts through the same trusted host observation
boundary and existing master-layout preservation, then perform whole-root
validation with the actual imported transport. Final commit repeats real owner/
revision authorization. No temporary DocumentRevisionOwner or intermediate
metadata/clock/section publication. Late header, graph, layout, allocation,
foreign/stale or canonical validation failures leave the live root/assets/floor
unchanged. Explicit native placement/node-scope checks remain intact.

## Required evidence and stopping rule

Use actual V1 Song/TempoChange/TimeSignatureChange/RowResolution/ArrangementSection/
LoopRegion/Author serde controls. Verify defaults, absent/null/partial structured
credit, exact text, f32 promotion, all kind/color meanings, positive unusual grid
values, default/first-change independence and u64 tick precision. Required,
unknown/duplicate/invalid shapes, exact/one-over byte/array caps, zero/negative/
nonfinite values, malformed map order/loop/section arithmetic must fail clearly.

Compare actual V1 tick_to_seconds to the common Core/native tempo map for steps
and trailing ramps. For the corpus-style90-to180 ramp, observe V1 log-integral
versus native period-law timing; assert RequireV1Timing refuses and accepted
policy produces the native law with ADR-0049 timing disposition. The observer
must detect changed timing rather than compare the new path to itself. Preserve
both baselines, later meter changes and raw flags across strict reload/copy.

Create new section identities including source0/sparse/u32MAX with equal names,
source reordering and equal-start overlap; preserve existing destination sections.
Test typed allocations at every smaller remaining budget and exact capacity,
late failure, foreign/stale prepare/commit, metadata independence and one final
publication. The actual common Core audio witness must immediately consume the
song's imported clock together with the created instrument/track/placement join,
not a post-publication native timing edit. Full legacy timeline conversion and
full DSP/fidelity still remain open.

Obtain a fresh consultation for ramp/fallback/merge/private-root asymmetries before
implementation. Final uncommitted review, all34 complete-plus-extra checks, both
full-tree pending-proposal compositions, final fast documentation gate and fresh
semantic evidence read are required. The documented fresh same-family branch
waiver applies if qualifying readers remain unavailable, excluding merge/release.


## Timing witness and receipt boundary

The accepted-ramp witness compares actual V1 tick_to_seconds against native
project-clock seconds and an independently constructed common Core TempoMap at
interior and boundary ticks. A query only at1920 would be too weak: an erroneous
constant120-BPM map would also last1 second there. Interior points prevent that
coincidence from hiding a lost ramp. Equal-endpoint followed ramps retain the
existing lowerer's conservative explicit-policy requirement; report a changed
law, not a claim that every such segment changes elapsed time.

The new preparation returns one checked snapshot plus a typed receipt collection
for song, mixer, instrument, library and graph reports. Existing public import
interfaces remain unchanged. This keeps all ledgers available without nested
snapshot extraction; no runtime report is smuggled into canonical serialization.


## Named consumer repair from the complete gate

The first complete workspace gate rejected the application test's direct Core
TempoMap reference under the existing measurement-only dependency boundary.
Keep that boundary and allowlist unchanged. The application oracle compares V1
with the native Project clock only; the existing named Project/Core bridge owns
the independent Core interior/boundary comparison. Its audio witness now imports
the explicitly accepted90-to180 period ramp and compares against an independently
authored native reference, immediately after one publication. The destination
started at120 with no changes. This strengthens the clock witness while keeping
the Project-only application consumer independent of experimental Core.

Exclude the failed workspace run and preliminary proposal passes. Run the exact
boundary regression and app/bridge witnesses, obtain a focused fresh read of the
consumer/timing repair, then rerun all34 commands and both full-tree compositions
on final bytes. No production API, dependency, manifest, native law, model patch
or allowlist changes.

The final ramp audio note starts at tick960 in a3840-tick native pattern; the
explicit whole-pass request stops at4000 and renders44100 frames. The old
1000-tick fixture request correctly failed StopBeforeEnd after the longer pattern
was introduced; it is excluded rather than weakening the source-stop guard.
The source note lies inside the ramp, while independent Core comparisons query
interior and boundary ticks. Both actual nonzero audio and the exact named
measurement-boundary regression pass before the final full rerun.


## Recorded result

Eight new application tests bring that suite to114; one new named Project/Core
witness brings the bridge suite to24. The final frozen source passes all34
complete repository/evidence/configuration/MSRV and isolated Core commands,
including548 isolated Core library tests with one ignored, plus ten checks in
the two full-tree private proposal compositions. The application remains
Project-only. Original six proposal patches and the existing editor supplement
remain byte-identical and unapplied to Main.

Actual V1 serde controls establish defaults, credit absence/null, source f32
promotion, raw positive u16 grid values below40, all nine section kinds and exact
u64 positions. Invalid source values, strict map/loop/span admission, private
allocation failures, foreign/stale owners and late graph failure preserve the
live root. Strict reload and central independent copy preserve the imported
metadata, clock and sections. The independent V1 ramp observer measures about
0.924196 seconds versus native1 second; required explicit policy records the
accepted ADR-0049 difference and never grants timing parity over it.

The nonzero audio witness publishes the accepted ramp with its new instrument,
track and native placement once. Its note starts inside the ramp at960, its
pattern lasts3840 ticks, its explicit stop is4000, and44100 rendered frames
match the independently authored half-amplitude reference. Independent Core
clock checks cover interior and boundary ticks. The first workspace failure and
the earlier proposal runs are excluded; after moving the Core check to its
existing named oracle, the unchanged boundary regression, focused consumer
review and complete final reruns pass. No allowlist or manifest was broadened.

Fresh design, code and focused consumer readers report no defects under the
same-family branch-only waiver: Claude quota and Gemini client/auth are
unavailable. This waiver cannot qualify a merge or release. The final fast
documentation gate and fresh semantic read are recorded with the
[quality results](reviews/phase-10a-song-source-quality-results.json) and
[full-tree proposal proof](reviews/phase-10a-song-source-patch-application-results.json).
Full source-root/pattern/note/arrangement/automation/Note/Mod/editor conversion,
full runtime/sampler qualification and Work/P07 still bind. Five master exits
remain checked and three open; no phase exit, commit or merge is claimed.
