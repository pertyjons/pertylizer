# Phase 10A saved placement-pass execution corpus

Status: bounded pass corpus implemented and code-reviewed; no P07 or phase acceptance.

## Requirement and falsifier

Continue the full [Work/S007 requirements](phase-10a-work.md#p10a-s007-frame--saved-note-grid-and-event-compilation)
through the existing [saved Note Grid corpus](phase-10a-saved-note-corpus.md),
without replacing its source owner or saved DSP. The prior 41 configurations
exercise one pass; they do not establish repeated occupied passes, partial final
passes, pass-local phase reset or a stop cutting an audible natural tail.

Use actual ProjectFile1.1 Repeat placements with a nonzero song offset and a
length covering two complete pattern passes plus a partial third. Prepare every
occupied pass from the same unchanged original-owner publication, preserve its
placement/transport pass occurrence identities and project into one exact-note
program. Use the same real V1 local-tick evaluator for each pass. A shortened
pass admits only its own local onset window; it cannot inherit previous-pass
look-back history or bake extra onsets after its end.

For deterministic cases, compare the complete event stream per pass with that
actual V1 stream, then compare audio to a separate flattened song-timeline
reference using the same imported DSP, tuning and PCM. The reference has one
long plain-note pattern, fresh typed note identities and explicit chronological
order. It is a separate control, never the actual imported capture. Reusing the
ordinary renderer for the reference checks downstream integration; explicit
interval/end/release assertions independently establish the stop law.

Cover timing/generator/scalar phase roles and source notes near both pass
boundaries, not just a repeated constant pitch. Assert the actual final local
window, complete source contexts and disjoint occurrence identities for distinct
placement and transport passes. Where native identity-seeded randomness is
exercised, retain its existing qualified-domain classification and actual V1
contrast; a flattened native-intent reference proves audio coupling only.
Do not relabel such evidence as V1 RNG parity.

A reused local history, changed event payload/order, missing partial pass,
collapsed pass identity, onsets admitted outside the occupied pass, wrong song
offset, stop before occupied end accepted, or natural release not cut at the
explicit program stop falsifies the corresponding claim. Compare a later stop
with the same onset selection to expose an audible cut while PCM is still active.
An out-of-range pass and a one-tick-early stop must refuse without publishing a
partial program or altering the capture. Duplicate request refusals remain.

## Bounds and delivery

Keep all existing host/source/graph/voice limits and unsupported-field refusals.
This corpus does not qualify V1's 128-event dropping, depth-two history, 7680-tick
product/gain cutoffs or 960-tick stream-envelope window from below-limit cases.
Those full saved-path resource/fidelity obligations, complete retained DSP,
routing/voice/seek and source/schema joins still bind. The earlier native
full-window per-note timing classification remains unchanged.

No new persistence meaning, API break, unsafe code or shipping dependency is
part of this frame. Use the complete repository gate and fresh bounded review
for this scheduling/identity integration. The established fresh-context
same-family branch-only waiver is available while qualifying readers are
unavailable; it cannot qualify merge or release. A consequential false claim,
contract hole or invalid oracle blocks acceptance; optional detail does not.
No stage, commit, merge or push.

## Existing random draw policy

The first test draft incorrectly expected all node domains to reroll across
passes. The versioned native note-random v1 implementation and existing golden
controls instead omit placement/transport passes for Humanize and graph
probability, and include them for Script events and per-note probability.
Preserve that law: distinct occurrence identities need not imply different
draws. Integrated Humanize/graph-probability cases must repeat their payloads
across passes; Script random cases must reroll deterministically. Their native
values still use the existing qualified domain, not V1's weak random keys.
The new corpus does not claim to exercise per-note probability from those cases.

The phase-reset matrix evaluates fresh actual V1 graph/context/look-back state
for each complete or partial pass. The dedicated stop control uses a prefix of
the real V1 Delay stream plus independent prepared endpoint/release assertions;
that selected causal Delay configuration has no cross-pass VM state.
The existing silent per-note attack-envelope configuration is omitted from this
phase-reset matrix; its active suppression/Value-edge control remains in the
original saved corpus. No silent output is used as new phase-reset proof.

## Recorded integration result

The [quality record](reviews/phase-10a-saved-pass-quality-results.json) retains
three new tests and all 37 bridge tests passing, preserving the earlier 34.
Twenty-six saved source configurations produce 32 separate flattened audio
comparisons: seventeen deterministic V1 phase cases, two classified native
full-window note-timing cases, twelve native-random coupling comparisons across
two transport passes, and one V1-tail case with independent explicit-stop checks.
The later-stop audio is a separate audible omission control.

The pass matrix covers a nonzero song offset, two complete passes and a half
final pass. Periods that do not divide the pattern expose accidental global
phase; a late source note exposes leaked prior-pass echoes. Capture/revision,
namespace/placement/pattern/pass, semantic source/emission path and interval
window assertions accompany exact event/audio comparisons. The actual source
capture is unchanged; the long plain-note reference is separate.

All 39 complete-plus-conformance commands and sixteen private-proposal commands
pass without warnings. Both private source trees prove exact patch application,
reverse and reapplication. Pending serialized scopes remain pending and main
artifacts unchanged. Fresh design/code reads found no consequential defects under
the established same-family branch-only waiver; final evidence review is recorded
separately. No stage, commit, merge or push.

This qualifies the tested finite development path, not live publication, seek,
all possible pass/tempo combinations or complete V1 resource fidelity. Keep the
full Work, saved-performance and S007/P07 obligations, all unsupported-field
refusals and the whole-performance marker. Master five checked/three open and
six pending serialized approval scopes remain unchanged.
