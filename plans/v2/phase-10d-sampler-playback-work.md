# Canonical sampler playback controls

Status: implemented and independently reviewed with scoped verification.
Full core/repository gates and Phase 10D acceptance remain open.

Close the directional/loop waveform obligation left by host-profile preparation.
Use the canonical eight-frame mono fixture at its unchanged 44.1 kHz source
rate and a matching Core host, with key/root A4 and unity gains. Reopen every
authored profile through the native envelope before preparing and rendering it.
Keep the source bytes, identities and semantic digest unchanged by execution.
This is native authored playback qualification, not V1 project hydration or a
ZIP/filesystem/recovery result. Differing-rate geometry has its separate tests.

Assert explicit sample sequences for Forward and Reverse OneShot, exclusive
crops, normalized half offsets and offset one (exclusive end). OneShot ignores
the off edge. Sustain and Loop use the existing ADR-0026 linear 512-frame release
law, with an off edge at frame two. Loop controls use a three-frame loop inside
a larger crop, so direction, prefix/suffix and wrap order are distinguishable.
Include offset-one loop normalization before the first read. Half-frame positions
from exact binary offsets exercise both crop-end neighbor clamping and loop-end
neighbor wrapping in Forward and Reverse. Goldens use the
authored PCM and explicit index cycles, not output captured from the kernel.

PingPong must preserve its authored value through reopening and refuse with
Core DirectionNotBuilt, naming the declared direction/node. Loop without a loop
region must refuse with LoopWithoutRegion. Nonzero authored crossfade remains
retained but refuses the bridge's named loop-crossfade law. These are explicit
editing-only limitations; do not change values, play silence, or admit unrelated
budget/host failures as these refusals.

Falsifiers: an out-of-crop frame enters playback or interpolation;
direction/offset/loop/release silently
changes; an unsupported profile is rewritten or accepted; an unrelated failure
passes as the named refusal; native round trips lose authored fields; or
execution mutates canonical data/assets. Optional implementation detail does
not block acceptance. Independent final review and affected gates are required.
Full Phase 10D and repository qualification remain separate.


## Review repair under qualification

The [initial review](reviews/phase-10d-sampler-playback-review.txt) confirms the
integer-position traces, release and callback behavior, native round trips and
actual named refusals. It blocks an overbroad crop-sentinel claim: integral
positions give the second interpolation point zero weight. Findings were read
and reported before adding half-frame controls at 5.5 for crop clamping and
4.5 for loop neighbor wrapping, in both directions. Expected values come from
the declared PCM and half blends, not captured output. The Sustain test name
now describes its own coverage; OneShot's off-edge check remains in its own test.
A focused reread and affected tests must qualify this repair.


## Scoped qualification

The [focused reread](reviews/phase-10d-sampler-playback-focused-review.txt)
confirms the repaired crop/interpolation falsifier. It independently traces the
half-frame goldens and shows that removing either crop-neighbor clamping or
loop-neighbor wrapping changes the observed output in both directions. The
old integer-position/release goldens retain their values. The earlier read
accepts callback bounds, latency, codec preservation and typed refusals.

All five controls pass, covering 18 supported authored profiles and three named
editing-only refusals after native envelope reopening. These controls use the
existing resource-bank/direct Core conformance route. The exact crop/offset/loop
law is qualified at an identical source/renderer rate; differing-rate preparation
and projection keep their separately reviewed controls. This is no whole-project
or product-handler qualification.

The final mixed-source model regression passes 1,942 tests across 106 suites
with four ignored. All nine application builtin controls, all-target mixed-source
model Clippy, evidence and 52 documentation-checker tests pass. Final mechanical
status updates receive another documentation/format/diff gate. No production
algorithm, format, manifest, feature or shipping dependency is changed. Full
core/repository gates remain due before commit/phase exit; full Phase 10D and
its remaining original requirements/approvals stay open.
