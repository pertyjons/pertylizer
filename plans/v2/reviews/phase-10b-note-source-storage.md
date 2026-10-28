# Phase 10B authored source-body storage

Status: verified source-body component under fresh-reader waiver, 2026-10-28.
No phase exit.

Authored source preparation now computes its entire heap-backing requirement
before constructing raw notes, selected ornament expansion or logical paths.
The quote counts raw and expanded records and selected non-main ornament paths,
then applies checked layouts for raw/final arrays, a ranked builder and one
EmissionStep per non-main hit. Unselected notes retain raw intent and skip unused
ornament checks as before. Public all-source and internal selected-source quotes
share the same counter as preparation. Actual retained capacities include nested
path backings. These computed payload bytes grant no runtime credit.

Validated pattern pools are searched directly by stable ID. The separate
note_order still controls raw order and equal-onset expansion order. A bounded
builder stores insertion ordinals, sorts in place by signed onset and ordinal,
then moves records into the already reserved final vector. It replaces growing
tree lookup and hidden stable-sort scratch. A stack onset array follows the
existing 64-hit preparation policy and original rational rounding. Inline glide
and expression values remain unchanged; no authored value is saturated or lost.

Occurrence validation now checks borrowed prefix slices instead of cloning a
prefix path. Every path-sensitive check uses that prefix. Append still validates
namespace, source/host/node/kind, ordinal, staging and canonicality, then reserves
exactly its output path before copying. Main ornament hits still preserve the
original occurrence. The general constructor now reports explicit layout,
allocation and wrong-grant failures. Clones outside these methods require their
own accounting. No persisted identity meaning, shipping edge or unsafe code
changes are introduced.

Seven new tests cover 3,240 source preparation cases against a frozen original,
567 stack onset cases, exact successful peak/total/retention, complete failure
cleanup, empty inputs, unused seeds, exact/short source caps, ties and hidden
notes, source-pass extremes, injected allocation/grant/layout errors, and
borrowed-prefix/appended identity equivalence with a frozen original. Prefix
cases include main normalization, note-before-pattern staging, generated hosts,
stale namespace, removed/changed nodes and noncanonical paths. The source matrix
covers all spacing/dynamics/placement modes and hit counts 0/1/2/64/65, zero and
large spacing, MIDI/grace refusals, pending/zero duration and nonempty inline
intent. All 111 canonical library tests pass. The complete repository gate now passes
on nine frozen Rust paths under the recorded review waiver.

[Claude Code was unavailable](phase-10b-note-source-storage-claude-unavailable.txt): its CLI returned exit 1 with an expired OAuth
session that could not be refreshed. The user explicitly selected fresh
gpt-6.1-terra for that case. The [fresh design reader](phase-10b-note-source-storage-design-review.txt)
found no blocking defect or
unresolved asymmetry in the author-written
[construction frame](../phase-10b-audio-custody-frame.md#authored-source-body-storage-construction-and-falsifiers).
This is the AGENTS.md fresh same-family review waiver, not a different-family
independent review. The reader authored no constraints, edited nothing, ran no
tests and delegated nothing. Its model was explicitly configured in the agent
spawn request. The unavailable Claude attempt supplies no design acceptance.

This covers authored raw/ornament source-body heap backings and the path append
construction/validation changes. It excludes caller-owned selection sets,
graph/control caches, generator/VM execution, later transformations, snapshot/
assets, lowering, projected notes and native preparation, plus inline headers,
fixed stack storage and external clones. The full compiler/native grant, actual
native source authority and every whole-phase obligation remain open under the
[completion frame](../phase-10b-completion-frame.md).


The [fresh uncommitted code reader](phase-10b-note-source-storage-code-review.txt)
also found no defect. It inspected staged/unstaged diffs, untracked files, source,
oracles, tests and documentation without editing, testing or delegating. It was
configured as a new gpt-6.1-terra agent with no inherited session context. Model
configuration is recorded from the spawn request; no independently attested
per-message provider metadata or numeric CLI exit status is claimed for these
agent readers. Both delivered completed final answers. The waiver will be named
in the commit message; it is not usable for a merge to main or release.

Clippy subsequently found repeated loading of the existing test fixture. The
unchanged fixture now has one cfg(test) crate module shared by its three callers.
This repair changes test wiring only; the reviewed source/occurrence algorithms
and storage formulas are unchanged. Author audit, repeated Clippy and all 111
library tests pass after it. No focused production reread is required.

The [author-collected receipt](phase-10b-note-source-storage-quality-results.json)
records the exact 32 zero-exit commands, log/source hashes, named test target
headers and summaries, pinned-oracle comparisons and review provenance. It
retains the unavailable Claude diagnostic and reader task/model configuration
without relabeling the waiver as a different-family review. Source coverage is
limited to the nine listed Rust paths at command boundaries and receipt
construction. The gate includes 111 library tests, 334 document tests, 102 default
native-source tests and 106 mixed-source native tests. No warnings or errors
remain. Normal Cargo cache reuse is expected; durations are not performance
evidence.

The final [documentation gate](phase-10b-note-source-storage-document-gate.json)
binds exactly the current NOW, source-custody frame and this review's Markdown
hashes before/after both successful fast documentation commands. Those hashes
must match the committed files. The full compiler/native grant and phase exits
remain open.
