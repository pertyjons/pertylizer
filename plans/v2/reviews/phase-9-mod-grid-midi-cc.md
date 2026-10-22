# Mod Grid MIDI CC through the mixed application

Status: accepted software delivery; implemented, independently reviewed and verified.
This does not close Phase 9, a physical MIDI adapter or production qualification.

## Requirement and falsifiers

Saved Mod Grid MIDI CC sources must be driven through the actual mixed
application owner, alongside compiled playback and held software notes. V1's
cell defaults/scaling, channel and target isolation, retained input and reset
seeding must be observable in audio. A standalone live-only stream is useful
as a control but does not finish the application requirement.

Wrong channel/controller/target, wrong scale, shared-omni reordering, an input
applied before its nominal stamp, permanent credit wait, displaced key-up/lift/
Panic, unsettled packets, lost raw note data, stale reset binding/seeding,
refused-edit sound/metadata changes or callback heap/lock activity block
acceptance. Optional implementation detail does not.

## Candidate implementation

Lowering interns one global native controller for each used MIDI CC/channel or
omni cell, using reserved protocol addresses and V1 target scaling. Sources
naming one cell share state; instrument MIDI-channel selection does not filter
Mod Grid cells. Invalid saved fields refuse. The host retains 128 controllers
on 16 channels and omni, initially unseen/zero, with values data-byte / 127.
CC1 also feeds its own MIDI CC cell.

SongSwitch owns the retained state. Its explicit software CC entry stages source
packets through the actual mixed bridge into controller requests resolved by
the audio owner against the current immutable route table. The route table is
validated/sorted cold. Parameter input stays separate from normalized raw note
capture. Its split/refusal is surfaced; a retained input value is not a claim
that the callback applied it.

Current continuation proofs refuse Controller nodes. The explicit table check
also refuses old or prospective controller cells; an edit uses whole-owner
reset, with a successor seeded cold before it renders. Input staged during a
sealed reset must reach that successor; refused reset preserves old sound,
values and rendered metadata.

## Independent review and repairs

The first fresh read-only Codex review inspected a frozen 30-file candidate
whose final author files matched every SHA-256. It rejected two defects despite
all 17 baseline author checks passing:

1. A/B/C writes across channels of one controller could coalesce into the wrong
   omni value and carry a later value at an earlier timestamp.
2. A minimal admitted owner could have one available controller credit while
   every request demanded two, permanently blocking its following key-up.

Both findings were read and reported before repair. The same Claude author
added three rendered bridge regressions and one saved-application interleaving
control. All four fail behaviourally against the initial candidate. The repaired
source received the focused independent reread described below. Passing an
exit-zero reviewer process alone never established acceptance.

The first focused reread confirmed a further cross-source contradiction:
retention used API arrival order while equal-stamp rendering used source order,
so a reset could change the omni value without new input. It also found two
old tests still asserting the removed fixed two-credit rule. Both findings were
read and reported. The two stale tests are now corrected, and all 17 affected
author checks pass. Their final production code is identical to the focused
candidate; only the two test files changed. The cross-source retention/reset
contradiction required the separate repair and focused reread described below.

## Actual GUI consumer

Codex added a feature-gated MIDI CC menu to the existing mixed top bar. A typed
channel/controller selection reads the selected cell's retained input; changing
selection sends nothing. Changing the seven-bit input value or pressing Send
uses SongSwitch's actual OnScreenKeyboard source. Notices are surfaced through
the existing GUI path. CC123 is excluded because it is a command, not a Mod
Grid cell. No project edit, native endpoint or physical timestamp is invented.
All-target Clippy with GUI-enabled `v2-mixed-app` passes without warnings on
the integrated candidate. Fresh independent Claude review found no GUI defect; its requested refusal
comment repairs passed a focused documentation reread.

The first integrated workspace test rejected a direct experimental-crate import
in the GUI. The repair stores the existing `synth_core::MidiCcNumber` and converts
through the lowerer's existing validated selector API. No dependency scanner,
allowlist, re-export or manifest changed. All twelve crate-boundary controls
pass, and a fresh focused Claude read found no actionable defect. The complete
integrated gate now passes on that final GUI source.

## Bounded scope and remaining qualifications

The Mod Grid source's block-versus-quantum timing remains marked unrepresented.
This is neither sample-level V1 parity nor a universal MIDI adapter. The separate
Mod Matrix ModWheel macro is not wired by this CC-cell router. CC123 at the
application API maps to the declared host Panic, whose pedal-preserving policy
differs from V1's pedal-clearing All Notes Off; it is not stored as CC state or
exposed by this GUI. CC64 feeds only its controller cells; sustain uses the
separate normalized note-input lane. Refused/split parameter input remains retained and reported,
but is not automatically replayed until another input or a fresh-owner seed.

SourceTransfer CPU remains unmodelled, including controller service. Retained
CC state is excluded SwitchInfrastructure memory, separately from compiler
sound bytes; no production qualification is inferred from those exclusions.
The historical software qualification bundle keeps its frozen source and does
not become a measurement of this new path. Physical clock mapping, native MIDI,
unsafe instrumentation approval and representative capacity/endurance remain
with their existing gates. Raw note takes keep their existing schema/meaning;
parameter automation recording and project insertion are not added here.

## Final verification

The first coalescing/credit repair passes all 17 affected author commands,
including five Clippy configurations, default and mixed engine selections,
actual application lowering/GUI selections, purity and rustdoc. Raw final
results are in `/tmp/phase9-modcc-repair-logs/gate/summary.txt`; its quota-failed
and stale-test attempts are preserved separately. Before/after raw controls
prove three bridge failures, one actual application failure and two unbound
merger failures on the old candidate, with successful final selections after
repair. Production expressions match the focused candidate; the final two
changed files are test-only repairs.

A separate Claude author repaired ordinary cross-source retention/reset
ordering in an isolated tree, preserving the first runtime repair. Its ordinary
positive selection passes 20 controls; three actual saved-application
regressions fail against the previous candidate. A focused independent reread
confirmed that ordinary trigger but found a new pre-consumption-refusal defect:
packet exhaustion or a halted bridge could fabricate a stamp and suppress the
newest valid unstamped intent. The finding was read/reported and repaired by the active author. A fresh focused
Codex reread of the frozen repair found no actionable defect in ordering,
seeding, custody, credit or real-time behavior; its 31 source hashes matched.
The five-file repair is integrated, preserving Codex documentation comments.
Fresh Claude review found no GUI defect and requested precise refusal comments,
a CC64 scope clarification and wording repairs. Those repairs are integrated and the focused documentation reread found no
blocking defect. Its two stale review-status lines were corrected by author
self-audit, as the reader explicitly permitted without another reread. Final
author/source confirmation and the complete repository gate have since passed
as recorded below. The repeated autonomous audit remains pending.

The cross-source author's final 22 affected commands now all pass without
warnings. Its 31 final files match the frozen, independently reviewed P2
snapshot. The final mixed lowering selection passes 373 controls with three
ignored on that author's older base; it is not the integrated arrangement/native
selection's count. Gate 2 reused the before-copy audio-only test executable:
its aggregate failure text did not exist in the final source. Gate 3 compiled
the current source and verifies the stale marker is absent and the current
regression marker present. The failed attempt and both raw before variants
remain retained; their output is not relabelled as a current-source failure.

## Integrated verification

All 27 final commands pass without warnings: the complete repository gate,
collector controls, GUI-enabled mixed Clippy and feature-specific application
Rustdoc. The deterministic evidence gate and all 42 documentation-checker and
17 collector controls pass. Mixed engine library tests pass 1,161 with two
ignored; mixed source-bridge tests pass 120 with two ignored, and the transfer
integration passes 14. Integrated mixed application lowering passes 402 with
three ignored, including the previously delivered arrangement/native changes.
The GUI selections pass three and six controls. Rust 1.98 and all required
workspace/feature configurations pass. Ignored controls do not count as passing.

Exact commands, exits and raw results are retained in
`/tmp/phase9-cc-final2-integrated-gate/results.json`. The strict final comparison
checks all 35 changed Rust files against the run's source snapshot and confirms
successful output for all sixteen named audit/follow-up controls, including
the new refusal, cross-source reset and placement-order controls. The earlier
failed integrated attempt and the author's stale-binary attempt remain separate.
Post-gate edits update delivery/decision/status documentation only.

Fresh Codex read the Claude-authored runtime and its focused repairs. Fresh
Claude read the Codex GUI/contracts, their focused refusal-comment repair and
the GUI dependency-boundary repair. Each read used fresh context and the other
model family, with no delegation; findings were reported before repair. The final independent semantic read verified the raw results and accepted
these verification/status conclusions, with mechanical status promotion and
final source-hash/documentation checks. The full autonomous audit must still assess every original exit
requirement, Work clause, register row and follow-up against committed code.
