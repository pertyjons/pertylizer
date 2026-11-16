# Canonical builtin tuning definitions

Status: implemented and independently reviewed with scoped verification.
Full core/repository gates and Phase 10D acceptance remain open.

Phase 10D requires every builtin tuning definition to validate, round-trip and
compile or have an intentional named exclusion. The shared TuningPreset::ALL
registry has five entries. Provide an explicit canonical constructor for all
five using the existing TuningDefinition/ScaleDefinition/KeyboardMapping schema.
Do not persist prepared frequency tables or introduce a new serialized variant.
The existing fresh-root writer and its allocation order stay unchanged.

Equal temperaments use octave-period cents and one scale step per MIDI key,
referenced to A4 at 440 Hz. Just and Pythagorean intervals use exact positive
ratios relative to C, with the reference anchored at A4. Their keyboard degrees
therefore retain C-relative pitch classes rather than shifting the tonic to A.
Caller-supplied distinct tuning/mapping identities go through normal validation.

Falsifiers: a registry entry is missing; a degree, period or keyboard reference
is wrong; a prepared table is serialized as authored data; any of 128 keys
differs from the shared builtin formula by more than 0.000002 relative frequency;
the native codec loses identities/definitions; or the actual sampler/Core route
cannot compile and render the resulting definition. The numeric tolerance
covers binary32 evaluation of the shared formulas versus canonical exact-ratio/
fixed-math derivation; it is not an audio-parity claim. Check all five definitions
and preserve the existing default-root representation exactly. Optional
implementation detail does not block acceptance. Independent final review and
affected gates remain required; full Phase 10D is not completed by this work.


## Scoped qualification

TuningDefinition::from_builtin now constructs every entry in the shared five-case
registry as ordinary authored data. Fifteen tuning tests pass, including the new
all-preset/all-key control and exact existing-default/overlapping-ID control.
The added Core bridge test passes: each definition validates and survives native
envelope encode/decode with unchanged identities, semantic digest and asset IDs;
all 128 prepared pitches match the canonical derivation. Actual playback of key
60 is finite/audible and differs for every pair of the five presets, preventing
a fallback to one common runtime table from passing.

The [independent read](reviews/phase-10d-builtin-tuning-review.txt) finds no blocker.
It independently derives the rational intervals and C-relative mapping, verifies
equal-temperament mapping and the unchanged fresh-root representation, and reads
the actual Core/render route. Its non-blocking note concerns generic error labels
on unreachable zero-valued builtin constants; all constants are nonzero and are
still checked before becoming intervals. No repair changes the reviewed code.

The final mixed-source model regression passes 1,937 tests across 106 suites with
four ignored. All nine application builtin controls and all-target mixed-source
model Clippy pass. Evidence and 52 documentation-checker tests pass; the final
mechanical status updates receive another fast documentation/format/diff gate.
No existing default writer, format meaning, manifest, feature, shipping edge or
source-project conversion policy changes. Full core/repository checks remain
due before commit/phase exit; other original Phase 10D requirements stay open.
