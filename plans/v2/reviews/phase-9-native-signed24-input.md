# Native signed-24 input

Status: implemented, integrated and verified. Independent fresh Codex
uncommitted review found no actionable defects; the complete repository gate
passed on 2026-10-21.
This closes a software-format prerequisite, not physical input qualification.

## Requirement and falsifiers

The observed built-in ALSA endpoint offered I24 as its default format, while the
native mixed adapter accepted only I16/F32. Accept the actual queried I24 default
without substituting a configuration, changing device selection or introducing
unsafe code. A wrong stream sample type, incorrect signed normalization,
callback allocation/destruction, changed original PCM or lost terminal custody
blocks acceptance. Optional implementation detail does not.

## Implementation

One `SampleKind` mapping selects the type passed to the real CPAL stream builder
and the test backend. I24 opens as `cpal::I24`; I16/F32 retain their existing
paths. One generic production data closure calls the shared PCM transport and
keeps the existing callback Drop/return-token path.

The resolved CPAL 0.18.2 ALSA implementation maps I24 to S24LE/S24BE, not the
packed three-byte formats. ALSA's format definition assigns the low three bytes
of that 32-bit container. Conversion therefore sign-extends bit 23 and divides
by `2^23`; it does not trust the high byte. Every signed 24-bit integer is exact
in f32, and the power-of-two normalization preserves that exact value. The
existing complete-frame validation, first-frame-only stamps and two-sample
frame storage remain in use without heap scratch.

The single default-config query, process-local device handle, one-second take,
native retention lease and capacity/error/shutdown rules remain unchanged.
Unsupported formats report the actual format name. There is no persisted,
wire, dependency, feature or unsafe change. The added conversion entry point is
an additive experimental Rust method, not a protocol change.

## Controls and verification

The native fake passes samples through the production type selector and data
closure, with allocation/free checks on delivery and closure destruction:

- Exact 24-bit endpoints, zero, signed one, midpoints and disagreeing high-byte
  patterns check sign extension and normalization. Stamps, raw samples, clean
  stop and matching returned custody are checked.
- Every accepted format must open the matching CPAL sample type. A mismatched
  host type faults visibly and preserves the earlier raw prefix.
- The default configuration is exercised at 44.1/48/96/192 kHz, Mono/Stereo and
  F32/I16/I24. Each run retains exactly one second of bit-exact original data
  through automatic closure and native join. An extra delivered frame retains
  the existing `Interrupted(CaptureGap)` at the first excluded frame; it is not
  relabelled Complete.
- Twelve unsupported formats and unsupported channel/rate configurations
  refuse explicitly.

Removing sign extension made two controls fail; selecting i16 for I24 made
three fail. Both mutations were restored before final author checks.
The author reports clean formatting and Clippy in mixed GUI, mixed headless
and ordinary lowering configurations, 1,092 passing application library tests
and 356 passing headless lowering tests. Fresh read-only Codex review inspected
the final four-file patch, including the resolved sample representation, and
found no actionable defects. Independent fresh Claude semantic review verified
this record, the current specification and the ADR-0098 implementation note.

The integrated run passed all 26 commands: the complete repository gate in
AGENTS.md, the 17-control qualification collector suite and GUI-enabled mixed
Clippy, without warnings or errors. The explicit GUI-enabled native selection
passed all 25 controls with none ignored. The headless mixed lowering selection
passed 356 with three ignored, and the GUI flow selection passed six with none
ignored. Ignored tests are not counted as passing. All four integrated native
source files were compared byte for byte with the independently reviewed author
files. Final status/documentation changes followed that gate; they do not alter
the verified runtime code.

No real endpoint was opened for this delivery. Physical ADC continuity,
clock mapping, native quiescence and latency retain ADR-0022/0098's gates.
