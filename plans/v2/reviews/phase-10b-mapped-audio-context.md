# Phase 10B mapped canonical audio context

Status: verified canonical consumer component, 2026-10-28. This component
is the canonical consumer of a fixed host evidence type, not qualification of a
native audio producer or acceptance of a complete recording feature or phase.

AudioArmContext<E> implements the sealed recording policy. Its non-Clone
ImportRecordedAudio draft fixes the arm's source selection, quantization and
complete sampler material. The first attempt also fixes its actual canonical
base, destination and absence of recovery/tempo acknowledgement. A successor
can change base, unbound track, explicit origin and acknowledgement/recovery
selection; supported material settings remain fixed. Replace and recovery
currently refuse and still require implementation.

OwnedAudioProjection<E> owns only the fixed evidence object, with borrowed
getters and no mutation or extraction API. The evidence's original source
snapshot must share the arm's actual open lifetime and transport; its confirmed
revision must match that source snapshot. Shape, nominal frame count, selection
and closed musical endpoint bounds are checked before metadata copying.
Private actual native creation, adopted owner/session/sequence verification and
complete backend retention remain the host's obligations. A generic trait
implementation is not a source qualification.

Positive PCM windows may project both endpoints onto the same tick, including
the closed selection end. The onset is quantized once using nearest-grid,
ties-down note rules, refused outside the closed selection, then mapped with
checked destination-origin arithmetic. The authored positive trigger duration
and both original signed residuals are preserved. No crop, resampling, repeated
finalization or end quantization is introduced by this consumer.

Arm/draft retention quotes count complete metadata capacities and independent
snapshot pins. Attempt construction quotes exact metadata before fallible
copies. Preparation admits the retained evidence plus operation/counting peak
before copying material, and uses the existing shared native material builder
for encoded growth. Four candidate-base pins, twice native growth, four full PCM
lease charges and three conservative receipt bounds precede ordinary candidate
preparation. Post-build retention and receipt checks remain mandatory. These
are logical encoded-data budgets, not arbitrary allocator/RSS certification.

The [design consultation](phase-10b-mapped-audio-context-design-review.txt)
found a real retry overlap: failed ordinary admission retained the old evidence
while a replacement was built under one projection grant. The owner now drops
the old projection before invoking the backend again. A synthetic live-owner
adversary checks two failed admissions followed by successful publication,
never more than one live projection and release on owner destruction.

The [uncommitted read](phase-10b-mapped-audio-context-claude-review.txt)
confirmed that repair and found no blocking production-code defect. It blocked
on old plan status contradicting the implemented consumer/bounds, and identified
missing revision/transport and owner-level audio witnesses plus a misplaced
metadata quote comment. The author updated all stale status passages, restored
the exact-copy/retained-capacity comments and added focused synthetic witnesses.
The [focused reread](phase-10b-mapped-audio-context-focused-review.txt) confirmed
the isolated revision/transport witnesses, owner-level audio behavior and comment
repair, and found one more stale "future audio context" phrase. The author
removed that tense and self-audited the remaining status text. This was a
mechanical documentation repair; production behavior remained unchanged.
A confirmation-revision adversary was added while the uncommitted code read was in flight;
the transport and owner witnesses were added in response to its findings.

The canonical-consumer tests exercise whole PCM publication and all twelve
created/thirteen affected identities, explicit duration, collapsed endpoints,
quantization, one-byte-short allocation-free refusal, evidence minimum/shape/
window/revision/lifetime checks, same-lifetime transport relabel refusal,
checked mapping overflow, immutable successor settings, actual prepared
retention versus its bound, and audio owner preparation/final source loan/
historical exactly-once replay. They use coordinator-only synthetic evidence
and a synthetic backend. They do not prove actual native rendering/adoption,
production service integration, mixed note/audio retention or arbitrary host
resource accounting.

No persisted/wire contract, manifest, shipping dependency or unsafe code changes.
The private native source, complete native compiler/runtime grants, mixed-kind
registry, replace/recovery and every remaining requirement in the
[completion frame](../phase-10b-completion-frame.md) remain open. The construction
[falsifiers](../phase-10b-audio-custody-frame.md#mapped-audio-context-construction-and-falsifiers)
remain binding; no whole-phase exit is claimed.

All 32 commands in the complete repository gate pass without warnings/errors on
the final ten Rust source hashes. The final runner checked those hashes before
and after every command, and they match the current files. The workspace run
contains 91 canonical library tests, including all nine audio consumer tests and
the projection-lifetime adversary. Source-state coverage is limited to these ten recorded paths at command
boundaries. The [author-annotated receipt](phase-10b-mapped-audio-context-quality-results.json)
records exact commands, terminal outcomes, test summaries, log hashes and the
source-state basis.

Earlier author checks and an earlier successful 32-command run included test
and comment repairs in the same worktree/normal Cargo target directory. They
are excluded from final-source qualification. The final run reused normal Cargo
cache; recorded durations are observations, not performance evidence.

Local per-message reader metadata identifies claude-opus-5-5; the author is
OpenAI Codex GPT-6, so no review waiver is used. Each Claude invocation was
restricted to Read/Grep/Glob, with slash commands disabled and strict empty MCP
configuration. The readers ran no tests/shell commands, made no edits and
delegated nothing. The zero reader exit statuses are author-transcribed from the execution tool
results, explicitly distinguished from values measured by the receipt generator.

Final documentation qualifies only when the receipt's fast-gate record matches
both current Markdown hashes captured before and checked after its commands.
The generator refuses stale document results or a mismatch in any final source
hash. The final documentation gate follows the last documentation repair.


The [artifact read](phase-10b-mapped-audio-context-artifact-review.txt) found no
blocking defect and confirmed the final code/test scope, ten-source coverage,
32-command list and synthetic/native boundary. The author repaired four record
precisions: the revision adversary predated the uncommitted code read's completion; reader
exit codes are manually transcribed tool observations; source-state coverage is
limited to the ten recorded paths at command boundaries; and the receipt
generator now requires exactly both Markdown paths and both expected fast-gate
commands, including successful exits and matching current hashes. Missing paths,
empty/wrong command lists, nonzero exits and stale hashes must refuse. These
record/validation repairs change no production behavior, budget law or evidence
conclusion.


The [focused artifact reread](phase-10b-mapped-audio-context-artifact-rereview.txt)
confirmed those four repairs. The author then completed per-message model
metadata for both artifact readers and replaced ambiguous "first read" wording
with "uncommitted code read". All five distinct reader session logs identify
claude-opus-5-5. The evidence gate was repeated after strengthening the receipt
validator, and its five invalid-input cases were checked separately. The final
fast documentation gate remains bound to the last Markdown content.
