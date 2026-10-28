# Phase 10B retained PCM mathematical projection

Status: verified mathematical component, 2026-10-28, with the complete gate and
fresh-reader waiver recorded below. Application compile/activation authority,
canonical audio insertion, audio replace and all remaining phase work stay open.

`SessionControl::prepare_projected_pcm_capture` owns the supplied immutable
`TempoMap` and finite `ProjectionInterval` before the first source emission.
It requires the original source rate and uses the same certified finite forward
law and nearest-frame lookup as note recording. The request's original nominal
start/end and stream anchor are retained. Endpoint views report the original
frame, selected tick and signed forward-frame residual independently. Equal
ticks do not truncate the original PCM or invent a positive musical duration.
The finite table's earliest-tick tie/plateau policy is shared with note capture.

The map, actual retained tempo capacity, table, headers, original source and
capture storage all share the existing aggregate session recording-byte grant.
Tick admission uses `max_projection_ticks`. Preparation refuses an inadequate
byte grant, invalid rate or uncovered endpoint without accepting a new owner.
The immutable projection has no post-arm setter. Cold projection access first
validates the Complete original descriptor chain and returns an allocation-free
borrow; it cannot finalize an unfinished take. All projection storage is freed
before the inline owner's entitlement returns to session custody.

Six new tests exercise every selected frame against an exhaustive independent
nearest-tick oracle through step/ramp tempo changes, callback partitions
1/37/64/512, nonzero play anchor, signed residuals, collapsed musical endpoints,
exact PCM preservation, missing projection, mismatched rate, finite-table/tick
refusals and exact versus one-byte-short aggregate grants. Allocation guards
cover the actual callbacks and the completed borrowed projection access.

This API establishes mathematical evidence only. An arbitrary equal-looking
caller map cannot establish a canonical project revision or the tempo used by
an installed program. The Application host must derive the map from its retained
actual compilation/activation source and preserve that authority through commit.
No canonical audio transaction is implemented by this component.

All 32 complete repository gate commands passed without compiler warnings on
unchanged source hashes. The [author-annotated receipt](phase-10b-pcm-mapping-quality-results.json)
records terminal results, log hashes and the exact gate-start/after-run source.
A [documentation read](phase-10b-pcm-mapping-doc-review.txt) caught a premature
reference to recorded verification while the gate was still running; pending
status replaced it before the actual completed outcomes were recorded.

The [fresh review](phase-10b-pcm-mapping-terra-review.txt) found no concrete
defects in this declared scope. Claude was [unavailable](phase-10b-pcm-mapping-claude-unavailable.txt)
because of its five-hour usage limit. The user's requested GPT-6.1 Terra
fallback authored no change and delegated nothing. Both author and reader are
in the GPT family: this is the repository's explicit same-family waiver,
not a qualifying independent-family review. This is neither a merge nor release.

The [consulted producer frame](../phase-10b-pcm-producer-frame.md) and
[10B completion frame](../phase-10b-completion-frame.md) retain Application
mapping authority, mapped canonical insertion, audio replace and their
witnesses. All Phase 10B exits and all 10C–10E obligations remain required.
