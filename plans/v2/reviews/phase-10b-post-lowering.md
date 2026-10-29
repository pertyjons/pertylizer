# Phase 10B post-lowering and producer storage

Status: core/release gates and independent design/code/repair/placement/evidence
reads pass, 2026-10-29. No phase exit.

The non-warning compiler tail now uses checked exact reservations for producer
note/hold ranges, authored-source declarations, prepared Script records and their
input/code/constant backings. Script installation moves its exact outer array.
The copied bytecode preserves source/state counts, identity, domain, seed, inputs,
span-bearing first binding error, initial sources and mono-output meaning. A
read-only synth_core cold storage accessor returns actual code/constant capacity
layouts.
The existing exact report survives a typed preparation refusal; earlier lowering
faults and profile refusals still win before this tail. Warnings remain separate.

Producer preparation borrows and sorts declaration references instead of cloning
all nested programs upfront. Accepted entries are copied fallibly without
revalidating or changing their order, ID, period or bound. Slots, claimed targets,
target scratch and an always-separate exact retained target copy are bounded.
All successful Box conversions already have length equal to capacity. Sorting
uses unique keys or refuses duplicates before processing. Two reusable Node-step
workspaces retain the original reverse last-preceding-writer influence proof and
affected-membership law. Semantic restrictions still precede materialization;
empty producer sets remain allocation-free.

Producer runtime preparation checks and reserves its authored event tallies and
internal event arena, preserving all initial flags/counters. Mixed renderer
preparation propagates the typed error and destroys earlier partial owners.
Other renderer backings remain outside this component.

PostLoweringStorageQuote checks each Layout and sum without allocation, composing
metadata, nested Scripts and producer retained/scratch overlap. The caller's
PreparationEntries must bound scheduled Node steps, including inserted steps.
The compiler uses its already-built operations; a future complete native quote
must supply a valid bound without executing musical sources. Producer runtime has
a separate count-based quote. Actual accessors inspect Vec capacities, Box
lengths and real bytecode capacity layouts. These are requested Rust backings;
inline owner headers, allocator overhead/RSS, original IR/lowering/report/path
owners, nested source leases and caller clones remain separate. Historical
resource-report payloads and producer declaration_bytes keep their meaning.

Parent 2dbf3658 supplies six frozen complete functions and the complete final
None arm: plan transfer, Script binding, producer preparation, downstream proof,
producer runtime, old Script installation and the nested-match tail. Only names,
test visibility, enclosing wrappers, redirected original-helper calls and rustfmt
layout/optional trailing commas are adapted. The mechanical author audit compares
all seven full bodies to that parent. The old tail calls the old shrinking Script
installation; neither parent parity nor its input uses the new quote to compute
expected values.

Controls compare full plans, warnings, Script/program/runtime records and first
errors. The graph fixtures exercise nonempty note/hold/source metadata, changed
compiled-producer position, two programs with repeated target entries (one with
multiple targets), internal Delay events, reversed declaration order and several
Scripts. Separate stateful
Script controls retain nonzero source/state counts beside surplus source code/
constant capacity. The all-form binding control supplies twelve synthetic input
metadata records (including Local and all four NoteField forms) to compare the
binding map; that synthetic artifact is never rendered. Safe-counter observations
bound construction peak and inspect retained backing. Exact named reservation sequences run through every refusal
and first success. Tail failures free inherited candidates and all new partial
owners; producer/runtime failures retain no backing. The real mixed renderer
propagates either runtime allocation fault, frees all partial owners and preserves
its input Arc. Impossible layouts and quotes allocate nothing.

Parent comparisons cover duplicate program/emitter identity, unresolved/negative/
shared runtime targets, missing Global scope, influence into voice/shared work,
missing schedule target, missing/non-global/wrong/duplicate internal targets and
Script-plus-producer restrictions. The existing admitted global-Trim-to-voice
influence graph now compares both preparation algorithms. Additional deliberately
altered cold plan inputs are never rendered. The missing-schedule case tests the
proof directly because ordinary producer preparation resolves its native record
through the schedule before reaching that proof. The non-native-Trim condition is
source-inspected unchanged from the parent; it has no dedicated resolvable wrong-
control witness. The Constant control case is an additional unresolved-target
control because Constant declares no controls.

The [design read](phase-10b-post-lowering-design-review.txt) found no blockers.
The [initial code read](phase-10b-post-lowering-code-initial-review.txt) found no
production correctness defect, but found missing nonempty metadata and semantic
error controls, contradictory target-copy wording, vacuous fault assertions and
undeclared original-tail/install adapters. Each is repaired as described above.
The initial gate was deliberately interrupted for witness repairs; a second early
run was interrupted for a test-only Clippy formatting repair. The next run failed
at workspace-test linking with undefined hidden symbols in a pertylizer archive.
Selective `cargo clean -p pertylizer` removed only generated package artifacts.
The next run reached the static real-time call check and exposed cold `capacity`
inspection in the scanned bytecode file. The new accessor moved verbatim into a
private synth_core Script storage module; bytecode/eval code and the scanner/
allowlist are unchanged. Only cold engine preparation calls the accessor. A
fresh [placement read](phase-10b-post-lowering-placement-review.txt) confirms
that placement/call boundary and found one missing Op import after the move.
The import is repaired; the final evidence read and gates inspect the final
module. All 15 unchanged static real-time checks pass after the repair. Earlier
interrupted/failing core runs are not acceptance gates.
The first [focused read](phase-10b-post-lowering-code-focused-review.txt) caught a
text replacement that had not applied and required an exact parent influence
error assertion. Both defects and its two minor test/comment nits were repaired.
The final [focused read](phase-10b-post-lowering-code-review.txt)
and [evidence read](phase-10b-post-lowering-evidence-review.txt) inspect the final
scope. Restricted fresh Claude CLI readers have Read/Grep/Glob only, no edits,
tests, Bash, delegation, MCP or synth. No model-version attestation is inferred.
Root supplies mechanical cryptographic recomputation; readers inspect recorded
provenance because their allowlist cannot run hash tools.

The [initial evidence read](phase-10b-post-lowering-evidence-initial-review.txt)
found the unsupported wrong-target coverage phrase and NOW's exact-quote claim.
The report now distinguishes the source-inspected non-native-Trim branch from
its unresolved-target control; NOW names exact reservations and conservative
quotes. The final focused evidence read checks those wording repairs. No Rust
changes follow the successful core/release gates.

The [quality receipt](phase-10b-post-lowering-quality-results.json) records
all 19 final core and five supplemental release commands on eighteen frozen Rust
sources, terminal status, source/log hashes, warnings/errors and test summaries. The thirteen new component
controls are included in the 1212 passing default library tests (one pre-existing
ignored) and 1357 passing mixed-library tests (two pre-existing ignored). The [document gate](phase-10b-post-lowering-document-gate.json)
checks final NOW/frame/report Markdown and all 52 checker tests. Remaining warning
and lowering storage, other renderer/shared/nested owners, complete native grant,
actual combined-host/private PCM qualification, recording replace/recovery and
concrete jobs/adapters remain required 10B work. Complete all 10B then stop before
10C-E. No shipping dependency, manifest, persisted/wire meaning, unsafe, feature/
build configuration, merge, release or phase-exit change.
