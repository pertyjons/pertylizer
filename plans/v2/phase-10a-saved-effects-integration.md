# Phase 10A saved channel and master effects

Status: bounded implementation and code review complete; full Work/S007/P07 remains required.

## Scope and falsifier

Extend the [owned patch compiler](phase-10a-owned-patch-integration.md) with
actual saved channel inserts and master effects using the existing Core laws:
SoftClip Distortion, free Mono Delay and Compressor. This is a prerequisite for
the full retained catalogue, not a smaller phase exit criterion. No production
schema, kernel, API, host ceiling, manifest or shipping dependency changes.

Actual raw ProjectFile modules/settings enter the original empty owner in one
import. Effects are real V1 AudioEffect instances rather than voice modules.
Instrument modules partition into voice and channel graphs; global effects use
their own full ModuleState array. Native IDs and full logical identities survive,
including identical legacy ID strings in different graph scopes. Saved explicit
order controls execution; declaration order alone does not override it. Each
native order must be an exact permutation; effect graph cables or output markers
refuse. No proxy node or replacement accepted graph manufactures a positive case.

A wrong identity, scope, order, parameter, resource charge, DSP result or retained
dormant value blocks acceptance. Unsupported laws must refuse the whole candidate.
Optional implementation detail does not block acceptance. Keep the existing
UnqualifiedWholePerformance disposition and every full Work/S007/P07 obligation.

## Execution and parameter contract

Execute voice, patch trim, independent velocity, track balance, voice sum,
instance trim, channel effects, channel fader/pan/mute, optional channel soft
clip, master effects, master fader and optional final hard clamp in that order.
Channel effects have Channel scope; master effects have Global scope. Stateful
history survives note-off and is admitted by the unchanged Core memory limits.
Aggregate caller node limits cover voice plus channel plus master source nodes;
edge limits include each effect's implicit chain input plus all source cables
and executable modulation routes. Count before traversal. Preserve the snapshot
and emitted edges in the cold development receipt for source/topology inspection.

Distortion executes drive/tone/mix and refuses other modes. Its bit depth remains
in the snapshot and has an explicit dormant-field disposition under SoftClip.
Delay requires free Mono, checks original times and feedback against Core domains
without clamping, and executes mix/high cut. Free-running sync division is
explicitly dormant. Compressor checks all settings; disabled sidechain filter is
explicitly dormant. Enabled external detection with no supplied sidechain uses
the existing V1 main-input fallback. An authored inter-instrument sidechain still
refuses; this does not implement that routing. Native values outside Core domains
refuse rather than adopting V1 setter clamping. Returns, sends, automation and
other effect algorithms retain their existing refusals.

## Independent reference and controls

The reference uses a dry, actual-import Core voice and independent real V1 effect
instances loaded from original raw parameters, processing stereo in 64-frame
quanta at 44.1 kHz. This qualifies effect processing and stage placement over a
shared dry voice, not independent whole-V1 voice or timing parity. Every dry
extraction uses FloatHeadroom and master gain one, regardless of the wet policy.
For channel extraction both authored output and channel pan are hard left and
channel gain is one, so extraction needs no inversion or division. The reference
then applies V1 channel effects, actual channel gain, channel clip when requested,
V1 master effects, actual master gain and final clamp when requested. Master-only
stereo controls extract post-channel/pre-clip input directly. Loud witnesses cross
the clipping knee so duplicate/missing clipping cannot hide below it. Require bit
identity; a mismatch requires diagnosis rather than a fitted tolerance or preroll.

Controls cover all three algorithms in both scopes/policies, noncommuting chains,
reversed explicit order versus reversed declaration order, distinct graph scopes
sharing legacy names, stereo master input, supported parameter counterfactuals,
retained dormant values, unpatched external fallback, actual delay echoes after
note-off, exact source caps and a reduced memory budget derived from the dry
plan's reported requirement. Every real callback remains allocation guarded.
Unsupported saved modes/sync and native out-of-Core values refuse atomically.
A whole-plan tail may remain unstated because the voice filter has no stated
tail; each delay's declared tail/history is inspected separately.

## Review and delivery boundary

The first design read found a reference asymmetry: saturated dry extraction
would clip before the reference effects and again afterward. The corrected rule
above requires FloatHeadroom extraction; a focused fresh read accepted it before
qualification. Review final code/evidence and run complete repository plus private
proposal checks. Existing pending patches apply only to private copies. The
established fresh-context same-family branch-only review waiver applies while
Claude quota and unavailable Gemini prevent a different-family reader. It cannot
qualify merge or release. All six serialized approvals remain pending. No stage,
commit, merge or push; full catalogue, source timing, voice/expression/stealing,
routing, live/coexistence/seek and remaining schema/fresh-opening work still bind.

## Recorded integration result

The [quality record](reviews/phase-10a-saved-effects-quality-results.json)
retains frozen sources and command results. Nine new bridge tests preserve all
60 earlier tests, for 69 passing tests. Independent real V1 effect references
match bitwise for the qualified laws, including combined order and clipping
controls; this does not qualify whole-performance voice or timing parity.
All 39 repository/conformance commands and 16 private proposal checks pass
without warnings. The design extraction asymmetry was repaired before final
qualification; the final code read found no consequential defects. Full 10A
acceptance remains open under the existing review and approval boundaries.
