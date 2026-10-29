# Phase 10B compiler report envelope and latency copies

Status: core/release gates and independent design/code/repair/evidence reads pass,
2026-10-29. No phase exit.

Compiler reports now keep their 62 rows inline and select each one through an
exhaustive ResourceField match in the existing field order. The script and
capture row arrays are fixed too. Each original row formula, quantity,
contributor and evaluation order is preserved. The compiler's carry and optional
audio-path latency contributors also remain inline. Fixed report construction
allocates no row/contributor backing. ResourceReport and LatencyAccounting's
public builders still support arbitrary caller row/contributor sequences,
including empty/partial rows and duplicate contributors. Optional caller arrays
coexist with unused inline slots in the fixed header to avoid an allocating box
or a large-enum allowance. Equality compares observable slices and path contents,
not representation or unused slots. Debug also shows only observable rows and
contributors, preserving meaningful diagnostics for equal custom/fixed reports.
The larger owning headers are inline bytes,
separate from heap backing; future complete native composition must count them.

Each compiler report's PathLatencies copy now checks all three Layouts and their
sum before exact fallible feedback/path/edge reservations, then copies those
arrays and every scalar. Report-stage errors are distinct from analysis-stage
errors. ReportStorageQuote prices one report copy using graph metadata; the
actual-capacity report accessor includes caller row/contributor backing if any.
The old length-based prepared_bytes field retains its meaning. Original analysis,
analysed preflight copy and exact copy can coexist: complete compiler composition
must charge all three owners and their inline headers. One copy's quote is not
a whole-compiler peak.

If the first report copy fails, compilation returns the original unanalysed
estimated preflight, its matching advisories and the typed storage cause. It
retains AudioScriptWork and excludes validation warnings at this site, matching
the adjacent analysis-failure/preflight-refusal branches. paths None now explicitly
means unavailable to that report, including report-copy refusal after analysis
succeeded. Adequately reserved preflights retain their paths and compensation
charges. Failure of the later exact-report copy returns the analysed preflight
with its paths and charges, rebuilding Script/validation/advisory findings and
dropping incomplete conversion findings. An existing lowered.fault takes priority
over this storage error, preserving the semantic-fault authority. Neither path
publishes a partial exact report.

Seven controls cover the component. The row-formula matrix compares complete
reports against frozen parent ea57896e formulas over 432 generated rate/layout/
profile/graph/analysis/scenario combinations,
including capture configured/unconfigured, sampler payload, script capacity peaks
and ties, voice compensation, feedback, malformed-layout initial preflights,
zero and saturation inputs. Some combinations repeat the same unanalysed input
when analysis is unavailable; this is not a claim of 432 distinct inputs. All
50 static row expressions match ast-grep captures
modulo whitespace; oracle comparisons also check each observable slice directly
and negative equality controls detect changed rows, contributors and paths. The
complete original row/script function bodies match the
parent after only import/caller renames and rustfmt. The capture loop becomes
an array map with its original expressions. Actual safe-counter observations
show zero fixed-envelope allocations and exact net/peak backing within the
per-copy quote; a quote over exact copied lengths equals actual retained backing.
Scalar equality also covers nonzero voice groups, compensation
records and history. Every positive copy reservation fails without retained
allocations/bytes and the next rank succeeds. Compiler controls cover all six
copy reservations through success, both fallback reports and complete warning
sets, and three post-lowering storage faults competing with NodeNotPreparable.
Custom rows beyond 62 and seven repeated contributors preserve order, first
lookup and total. Each quote dimension rejects overflowing layouts.

The [initial design read](phase-10b-report-envelope-design-initial-review.txt)
found three authority holes: first-copy fallback/warnings, three-owner peak and
semantic-fault precedence. The frame now specifies each rule; the
[focused design read](phase-10b-report-envelope-design-review.txt) completed with
exit 0 and found no design blockers. Its two minor suggestions, an explicit
precedence falsifier and spacing, are incorporated. Both readers were fresh
restricted Claude CLI processes with Read/Grep/Glob only; no edits, tests, synth,
constraint authoring or delegation. No model-version/provider attestation is
inferred. The stale compiler comment recorded by the prior component is narrowed to the
structural and latency branches; forbidden-trigger warning behavior stays as in
the parent. The first code read rejected an overly broad version of that comment
and requested clearer Debug output, direct slice comparisons/negative equality
controls and exact copied-shape quote reconciliation. Those four repairs are
implemented; the [focused code reread](phase-10b-report-envelope-code-review.txt)
completed with terminal exit 0 and found no blocking defects. The
[initial code read](phase-10b-report-envelope-code-initial-review.txt) and its
findings remain retained.

The [quality receipt](phase-10b-report-envelope-quality-results.json) retains
all 19 successful final core commands and their UTC times, seven frozen Rust
hashes, log hashes and scans, parent audit and exact review outputs/dispositions.
Default engine library: 1191 passing tests and one pre-existing ignored test;
mixed feature library: 1336 passing and two pre-existing ignored tests. All 18
boundary tests pass; native integrations remain 121 default and 127 mixed tests.
The seven controls also pass in release, with a successful non-test release
library check. No command warning/error is accepted. The
[document gate](phase-10b-report-envelope-document-gate.json) checks exactly the
final NOW/frame/report Markdown bytes and 52 documentation-checker tests. The
restricted evidence reader can inspect recorded hashes and logs; mechanical
author SHA-256 comparisons supply the cryptographic comparisons its allowlist
cannot perform. The [final evidence read](phase-10b-report-envelope-evidence-review.txt)
completed with terminal exit 0 and found no blocking defects. Its nonblocking
matrix wording note is resolved above. AudioScriptWork retention is confirmed
by source inspection; the fixtures do not produce that warning. No Rust changes
followed the focused code read.

The existing forbidden-FirstMatch-trigger refusal skips its initial advisory scan;
next Core compiler work owns that report/warning consistency gap. This component
preserves that branch. Topology/resource-arithmetic scratch, warning arrays, lowerer/prepared-kernel/
producer storage, caller report clones, complete native grant and the rest of
Phase 10B remain required. No whole report-construction allocation-free claim,
shipping dependency/build configuration, persisted/wire meaning or phase exit
changes. Complete all 10B and stop; do not begin 10C-E.
