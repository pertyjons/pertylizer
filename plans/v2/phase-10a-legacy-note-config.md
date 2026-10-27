# Phase 10A captured Note Grid configuration conversion

Status: bounded prerequisite verified; final documentation evidence is recorded below.
Full 10A Work, source-pool/timeline integration and P07 remain required.

Current reconciliation: all six model breaks are approved and integrated. The
[joined request-value trace](phase-10a-note-request-value-trace.md) supersedes the
historical Chord/octave refusal and pending-composition status below, and proves
every u8 request through actual V1 defaults, publication, reload and copy. Other
source/runtime limits and full-phase obligations remain unchanged.

## Falsifier and boundary

The [captured timeline](phase-10a-legacy-timeline-source.md) currently refuses
nonempty graph/rack references. Before binding those pools, convert the actual
V1 NoteModuleConfig tagged vocabulary to existing checked NoteGridConfig values.
A missing source/default field, invented alias, silently cropped bank/count,
rounded seed, changed source scalar, or constructor substituted for actual serde
falsifies this step. False claims and unfillable contract holes block acceptance;
optional detail does not. This is a prerequisite of whole source conversion,
not replacement of that goal or qualification of graph topology/audio.

Capture exact raw text off-thread with a typed byte cap before owning it. Close
the outer single variant, Processor's nested variant and every config object;
reject duplicate/unknown keys and malformed variants. Bound owned StepLfo levels
and custom offsets before each next owned element, including absent-field
defaults. Fixed Chord bank must have exactly eight signed source bytes. Every
source field has raw/default/projected disposition; raw seed u64 maps through
NoteRandomSeed, retaining every bit through u64MAX. Do not route seeds through
JSON floating-point values or native canonical string parsing of source input.

## Actual source and native reconstruction

Cover all twelve kinds: ScaleQuantize, Chord, Arpeggiator, Humanize, Euclidean,
ProbabilityGate, NoteLfo, StepLfo, NoteEnvelope, NoteScriptTransform, NoteDelay and
Ratchet. Configs have actual struct/member serde defaults; NoteScriptTransform
requires source text. Source named enums are PascalCase except where actual
serde explicitly says otherwise. ArpRate includes MilliHz, mapped deliberately
to native milli_hertz, plus exact u32 Ticks and every named division.

Finite source f32 values use native checked units. Legacy NormalizedValue and
Velocity explicitly own saturation; apply that law with raw values retained and
reported. Nonfinite/unrepresentable/nonzero-underflow values refuse. Negative
physical values refuse; no generic fallback. Preserve zero periods/steps/counts,
empty ordered arrays, pitch/mask domains, directions/shapes and all saved booleans.
Old StepLfo's runtime first64 cap is not authoring truncation: retain the stored
table under an explicit capture cap and require later source/runtime admission.
Raw custom arrays beyond V1 ArpOffsets' serialized16-element carrier refuse
rather than silently applying its transient Vec truncation. Delay uses accepted
LIMIT-0045 native domains; excess source delay/repeats refuse, not saturation.
Ratchet's wider authored count survives; this does not grant runtime capacity.

## Historical pending-composition baseline

The Main Chord model cannot retain a complete eight-value bank with a different
requested prefix. Admit source count8 exactly into its all-active eight-value
bank; refuse other counts with a named pending-contract diagnostic. Never crop
inactive intervals. The existing unchanged Chord proposal can represent all
source u8 counts as Prefix while retaining the bank. Add a separate Rust-only
consumer-integration patch for that private composition, leaving all original
six pending proposal bytes untouched. This does not approve any schema break.

Arpeggiator projects raw octave u8 into native decoding. Main's checked1..4
model refuses requests outside its domain explicitly. The unchanged pending
ArpOctaveRequest proposal preserves every raw u8 with a separate effective view;
the same raw projection can then admit all values without changing the converter.
Private proposal tests must verify all256 counts/requests against actual V1
serde and the proposed native payload. Main tests must prove clear refusal where
the current model cannot preserve input. No altered source bank is published.

## Required evidence and integration stopping rule

Use actual V1 serde controls for every default/enum/raw integer/normalized value,
not hand-authored expectations alone. Test every Arp named rate/mode/velocity,
all shapes/triggers/directions, complete Chord bank and requested-count cases,
exact seeds and tick widths, absent/default versus explicit values, bounded
arrays and invalid/duplicate/unknown/missing/nested fields. Negative tests must
insert at their intended parent and assert the target value before conversion.
Check native serialization/rejection/roundtrip independently.

Configuration conversion does not rebuild a NoteGraph, select a source terminal,
validate edges/layouts, bind pattern/note scopes, replace a retired rack, compile
Script or publish a root. Those are the next consuming integration and remain
mandatory for full 10A. No V1 random/event/audio parity or P07 exit follows from
field reconstruction; existing comparison refusals remain unchanged.

Obtain a fresh design consultation before implementing the differing count/bank,
source saturation and pending-model projection. Final code review, complete
repository and normal-consumer controls, both full-tree proposal compositions,
fast documentation gate and final semantic read are required. The existing fresh
same-family branch-only waiver applies while qualifying readers are unavailable;
it cannot qualify merge/release. No unsafe, dependency, manifest, existing public
API or serialized-contract change in Main. Work remains uncommitted, with five
master criteria checked and three open.


## Implementation and final review scope

The new saved_note_config authoring module owns exact input text, including outer
whitespace, plus closed tagged fields and bounded array fragments. Projection
returns the checked native config and a detachable raw/default/projection receipt.
The source count has its own LegacyChordCount newtype, including in diagnostics;
all u64 seeds cross directly into NoteRandomSeed without float conversion.
Default StepLfo child rows are marked Defaulted with no invented raw source.

The initial eight normal application tests passed. They use actual V1 serde for all twelve
kinds, all named arp modes/rates/velocities, shapes/triggers/directions, exact
source widths/seeds, raw normalized saturation, arrays/default caps and closed
shape refusals. Every u8 Chord count and octave request is checked under the
currently compiled native model, with clear refusal where Main cannot preserve
input. A separate Rust-only
[consumer integration patch](reviews/phase-10a-note-config-contract-integration.patch)
adds Prefix construction only after the original Chord proposal in the isolated
all-proposals tree. It does not alter the original serialized proposal or Main.

Development compile failures are excluded: the new typed count diagnostic's
initializer was corrected after replacing its primitive, and test helper calls
retain the checked projection to satisfy must_use. No allowance was added.
Both application and Project all-target Clippy pass without warnings. Final
code review, all35 complete-plus-extra Main commands, both complete private
proposal compositions with eight checks each, final documentation checks and a
fresh semantic evidence read remain required. The original122-test application
and25-test Core bridge regressions are retained; this component adds no audio
consumer or shipping dependency.


## Source-scalar repair from the uncommitted review

The first fresh code reader found P2 at raw decimal midpoint boundaries: direct
Rust binary32 parsing need not match V1 serde. Verification showed why a fixed
binary64 assertion alone is insufficient: serde_json's float_roundtrip feature
selects a direct f32 decoder, while the plain independent Project consumer uses
its binary64 path. Untagged ParamValue buffers numeric content separately and
narrows from that buffer even when float_roundtrip is enabled.

Keep canonical parse_scalar and strict native decimal-domain rules unchanged.
Add a private source-f32 helper using the active serde f32 decoder after strict
overflow/underflow checks, and a separate buffered-parameter helper matching
actual ParamValue. A binary32 native-value helper first validates the original
native field lexeme, then applies source rounding only to atomic float payloads;
integers, booleans, null, text and composite values retain typed decoding.

Audit and repair consumed scalars in captured instrument headers, mixer, song,
and timeline note/glide/vibrato/ornament/placement fields. Saved parameter bool/
integer/choice interpretation uses buffered rounding. Continuous replacements
must pass their original native lexical-domain checks before rewriting numeric
leaves with the source-rounded f32; source raw/alias receipts remain untouched.
This preserves rejection of out-of-domain decimals even when source narrowing
would round them into range. Effects' scalar use validates only, so it keeps the
original strict validator. No canonical scalar decoder or native wire meaning
changes. A focused fresh review must cover the expanded repair scope.

New raw-text controls compare all affected root fields with actual V1 typed
serde, then admit boolean/integer/continuous parameter midpoints against real
module installation. An independent normal consumer without float_roundtrip
observes source0.5 versus native0.50000006 at the reviewed midpoint and checks
that original strict boundary refusals survive. The Core boundary requires that
named control to execute. The application also compares its actual feature-
selected V1 decoder; it does not assume all builds share one rounding path.

The first complete/proposal attempts are excluded. The first Main run had already terminated on the single-application-oracle
boundary failure. The paused driver was the private composition; its active
bridge command reached terminal state before that driver was killed. Both
attempts are excluded, and no active compiler/test was interrupted. Repeat all35 Main commands and
both full-tree compositions after repair. Final configuration suite now has9
tests and existing application suite124; the Core bridge remains25. Full source
pool/graph/rack integration, runtime admission and all Work/P07 still bind.


The first repaired private composition found a mechanical context collision:
the new required normal-consumer test name was inserted in the original editor
proposal's three-line context. Move that name inside the unchanged assertion
list, outside both editor and parameter-reference patch contexts. Its assertion
and meaning are unchanged; original proposal bytes stay untouched. The failed
composition and partial second Main run are excluded. The scoped scalar reread
accepted the behavioral repair; the list-position-only repair uses author audit
and affected checks. Final complete-final-3/full-tree-final-3 runs follow.


The third complete gate correctly rejected a second Project-consuming application
test target, and required formatting of the independent fixture (outside the
workspace). Preserve the single allowed application oracle: move the nine config
tests unchanged into its own module in native_project_parameters. Do not broaden
the dependency allowlist. Move the plain-serde test into the existing strict_json
fixture module so lib.rs stays byte-identical to the baseline and original
proposal EOF context survives. Format the isolated fixture explicitly. These are
test organization/format repairs, with unchanged assertions and production code;
author audit and affected tests apply. The failed third run/composition are
excluded. Final fourth runs cover133 application tests (124 prior/cross-source
plus9 config), the nine-test named subset, and25 bridge tests. The original
proposal artifacts remain unchanged.


## Recorded result

One mixed-source cadence run failed Unprepared at callback18 while other builds
were active; Core production source and that cadence harness are unchanged.
The same complete cadence test passes in isolation; the full mixed-source suite
and remaining commands are rerun on the identical frozen source. Scheduling
sensitivity is consistent with the observation but its cause is not established.
The failed log is retained separately. This result does not qualify wall-clock
schedulability, physical capacity or a phase exit; the strict guard is unchanged.

A later no-default check exposed stale Project metadata: Cargo marked it fresh
while its dep-info omitted the unconditionally exported new module. Rebuilding
that package's build artifacts restored module metadata and the configuration
check passed without source changes. The failed diagnostic and cache evidence
are retained. Successful prefixes1..10 and11..16 plus same-source17..35 complete
the35-command gate; this does not attribute an unproved cache origin.

The nine-test configuration module now lives in the single existing normal
application oracle, whose full suite contains133 tests (the prior124 plus9).
The25-test Core bridge remains unchanged. All35 complete repository/evidence/
configuration/MSRV and normal-consumer/isolated-Core commands pass on final
frozen source, including548 Core library tests with one ignored. Both complete
private proposal compositions pass eight checks each, including133 application
tests, nine named configuration controls, isolated fixture formatting, full
Project document tests, bridge25, Project Clippy and named Core consumer checks.

All twelve configuration kinds have actual V1 serde controls and explicit native
projection/refusal. Main preserves complete Chord banks only for count8 and
refuses other requests; the unchanged pending model plus separate Rust-only
consumer patch retains all256 requested counts with their inactive bank. Arp
requests likewise retain all256 values only in the private proposed model.
Original six serialized proposal artifacts and editor supplement remain byte-
identical and unapplied to Main. The new consumer patch changes no native schema.

Raw-text midpoint controls distinguish active direct serde from buffered
ParamValue and from canonical native decimal parsing. The original native raw
bounds still reject before alias shadowing and continuous normalization. Actual
module installation and captured original-owner header/mixer/song/timeline
controls confirm the repaired source values. The independent plain consumer
observes the binary64-narrowed source versus direct native value and is required
by the Core boundary. Native parse_scalar and serialized native meaning remain
unchanged. Source raw/default/alias receipts remain available.

The initial code reader's P2 was reported, repaired across all affected scalar
callers, and accepted by a focused fresh reread. Later test-placement/format and
patch-context repairs change no production behavior or assertions and use author
audit plus affected final checks. Every partial/failed earlier run is excluded;
only final fourth proposal runs and same-source Main prefixes1..10/11..16 plus17..35
retry support delivery. The first cadence failure is retained explicitly. Final fast documentation
checks and fresh semantic outcome are recorded in the
[quality results](reviews/phase-10a-note-config-quality-results.json) and
[full-tree proposal proof](reviews/phase-10a-note-config-patch-application-results.json).
The documented fresh same-family branch-only waiver cannot qualify merge/release.

This is configuration reconstruction, not a bound source Note Grid pool or an
admitted renderer. Source graph/rack references still refuse; topology/output/
layout, graph-pool and pattern/note binding, script diagnostics, full automation/
editor/root/cursor conversion, sampler/compiler/service qualification and full
Work/P07 remain required. Five master exits stay checked and three open. No
phase exit, staging, commit, merge or new shipping dependency is claimed.
