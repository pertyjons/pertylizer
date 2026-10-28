# Phase 10B transform execution material storage

Status: checked execution-storage component under fresh-reader waiver, 2026-10-28.
No phase exit.

Transform stages, Euclidean generation, Arpeggiator output and seeded merging
now build into fixed fallible ranked arrays. Sorting by onset and insertion
ordinal preserves stable ties without heap sort scratch; finalization moves
records into one exact output array. Material and work caps retain their
original emission/filter/merge laws. Stream rejections reserve their material
cap only when a stream domain exists and move occurrence paths into retention.
Ordinary branches append one exact path and copy only inline payloads; Delay's
first output uses the fallible exact source copy. No redundant prefix clone
remains. Chord uses an eight-tone stack array. Arpeggiator reserves sixteen
borrowed references and sorts them with a stable, bounded insertion sort.

NoteMaterialStorageQuote is allocation-free and checks all layouts and sums.
For material cap M and per-graph node cap G, P=2*G+1 bounds a path through one
note graph and one pattern graph, including one ornament step. Emission also
rejects paths beyond P. The peak quote counts two M-sized ranked arrays, two
M-sized record arrays, M rejection records, (5*M+2)*P EmissionStep slots and
sixteen borrowed references. The two extra paths conservatively cover current
source/output temporaries. Ranked and final arrays overlap during finalization;
an Arpeggiator input remains borrowed during that overlap. A retained seeded
builder can coexist with note-host execution. The actual type Layouts include
nested vector headers and charge nested path backings separately.

Input source/partition ownership is separately quoted; counting its host array
again is conservative. Topology/control/program metadata, Script compilation,
VM state, compiler diagnostics, ClockSamples and prepared clocks, lowering and
native preparation are outside this execution quote. It supplies no full native
runtime grant, host qualification, phase exit or performance result. There is
no persisted-format change, shipping dependency edge or new unsafe code.

Twelve new library tests compare complete outcomes and errors against frozen
986c83a8 execution, Euclidean, branch, ledger and Arpeggiator implementations.
The oracle audit checks unchanged executable bodies after whitespace,
visibility and caller/error-wrapper adaptations. Unchanged Script/control/
analysis and the previously qualified partition are shared seams; the changed
emission/filter/sort/branch/generator methods are not shared with the subject.
Tests cover shared note/pattern roles, tied onsets, Script, seeded decisions,
all eight Arpeggiator modes, integer and physical clocks, rejection ordering,
exact path-depth attainment, error cleanup and real allocation peaks with a
retained seeded builder. Separate witnesses prove one new branch path, path
moves during filtering/finalization, fixed capacity and layout/aggregate refusal.
Shared reservation/allocation/over-grant helper tests run in the same library.

The [initial code read](phase-10b-transform-material-code-review.txt) found a
coverage defect: selected fan-outs did not meet the frame's all-fan-out and
exact/short budget criterion. The repair changes tests only. It covers chord
counts 0–8, Delay repeats 0–16, Ratchet counts 0–16, held and custom widths 0–16,
every octave count 1–4 and every mode at sixteen held inputs. For each admitted
case it compares the generous result, exact work/material budgets and their
representable one-short neighbors with the frozen pipeline. Over-cap chord, Ratchet, held and custom inputs
must refuse; saturated stored octave/repeat requests keep their original law.
The [focused read](phase-10b-transform-material-focused-review.txt) records the
final review of that repaired coverage and these evidence conclusions.

The [quality receipt](phase-10b-transform-material-quality-results.json) retains
all 19 successful final core gate commands, frozen hashes for eight Rust paths,
log hashes, test summaries, oracle audit and reader provenance/dispositions.
The library has 135 passing tests, including twelve new ones. The prior gate
passed before the coverage repair; it is retained as prior scope and does not
establish repaired acceptance. The final gate covers the complete expanded test
set without warnings or errors. No feature, dependency, build configuration or
phase-exit change calls for the additional complete-gate configuration matrix.
The [final document gate](phase-10b-transform-material-document-gate.json) checks
these three final Markdown documents separately. Timings are not performance data.

The [design read](phase-10b-transform-material-design-review.txt) found no
concrete defect in bounds or ownership overlap. Reader model gpt-6.1-terra was
explicitly configured with fresh context; no independently attested provider
metadata is claimed. Completed tool FINAL_ANSWERs have no numeric CLI status.
Readers performed their reads without edits, tests, delegation or synth MCP.
These are fresh same-family reviews under AGENTS.md's approved waiver, not
different-family independent reviews. The
[restricted Claude attempt](phase-10b-transform-material-claude-unavailable.txt)
terminated with exit 1 because its OAuth session expired and could not be
refreshed. The user's session instruction selects Terra fallback and prohibits
Gemini/agy. No merge or release is performed. Full compiler counting and native
ledger integration, real combined-host/private PCM evidence, recording replace/
recovery, job consumers, adapters and all 10C–10E work remain required.
