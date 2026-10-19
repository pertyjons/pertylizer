# Phase 9 mixed PCM recovery controls

## Scope and falsifiers

This slice checks the existing software attachment after a bounded delivery interruption.
It introduces no new admission, ownership, DSP, storage or native-device contract and does not
qualify physical or post-stall latency. It is an internal software control, not a new phase exit
gate. ADR-0097's arbitrary-jitter and recovery-time exclusions remain in force. The controls
must distinguish pre-interruption stale monitoring, fresh-marker monitoring and dry-only
output; unchanged original recording is a separate check.

All sixteen selected nominal input/output pairs and Mono/Stereo layouts receive the saved
subtractive project through an actual application switch and a paired dry-only mixed owner.
The input supplies constant but asymmetric old/new markers. Each normal output callback has
256 frames; a rational remainder generates the corresponding nominal input count, splitting
source calls at 4096 frames and servicing the recording worker between calls.

After 96 warmup callbacks, two separately prepared cases interrupt delivery:

- Output stall: deliver `ceil(monitor_ring_frames / 4096) + 2` source blocks of 4096 frames
  without output, servicing recording after each block. The returned producer report must
  show real monitor loss; the original recorder must still have no gap.
- Input stall: deliver 96 output callbacks of 4096 frames without source input. The final
  output must equal paired dry output bit for bit and the silence counter must increase.
  The original source position and recorder must not acquire a synthetic input gap.
  The source index intentionally stays fixed without input calls; this does not reconstruct
  physically missing input or establish uninterrupted real capture.

Resume nominal delivery with a distinct fresh asymmetric marker for 160 callbacks. After
128 recovery callbacks every sample in the remaining 32 callbacks must equal dry output plus
that fresh marker under the declared Gain 0.1 finite mixer law. Neither monitor silence nor
producer/consumer drops may increase during those 32 callbacks. This is a finite synthetic
callback schedule, not a measured recovery deadline. At least one fresh source frame must lie
inside the retained original take; all retained sample bits, source positions and format must
match the independently accumulated original prefix. If the one-input-second take fills,
its first missing source frame and interrupted outcome must be exact.

Failures include no actual warmup wet sound, a missing deliberate loss/starvation condition,
pre-interruption stale or dry-only output passing the fresh checkpoint, callback allocation/reclamation,
changed original data, invented gaps and unstable settled monitoring. Runtime changes are
needed only if these controls expose a defect. A false conclusion, safety hole or incapable
control blocks acceptance; optional implementation detail does not.

## Verification

The new [application control](../../../crates/pertylizer/src/lowering/tests/mixed_pcm_recovery.rs)
passed all 64 cases without a runtime change. All source and output callbacks are checked for
zero allocations and deallocations. Original PCM checks include a fresh segment within every
retained prefix and distinguish a complete take from exact one-second exhaustion. Separate
counters require both actual outcomes to occur, with exactly 64 completed cases.

The [retained negative control](phase-9-mixed-pcm-recovery-negative-control.txt) suppresses
negative wet samples only in the actual host mixer. The positive old Mono warmup still sounds,
but the fresh checkpoint fails at 44.1/44.1 kHz, callback 128, sample 0. The failure is an audible
bit mismatch rather than a build, admission, original-recording or warmup failure. The source
was restored byte for byte with SHA-256
`7327ab9038033136d5890720f12680a03430321d97a48cbeee3f8eeef54ff86c`.
The complete 24-command repository gate passed without warnings, including 41 documentation
checker controls, 306 mixed lowering tests, workspace and feature checks, GUI flow and Rust 1.98.
The restored-source gate executed the new recovery test successfully with both outcome counters
required. Author verification confirmed the restored source hash and absence of a runtime diff.

A fresh read-only Claude review found no blocking defect in coverage, the paired dry comparison,
callback purity, original-prefix checks, the negative control or the bounded conclusions. Its
non-blocking suggestion to require both actual take outcomes was added and verified. Author
self-audit also kept fixture sample rates in the existing `DeviceSampleRate` type; affected
feature/Clippy/test checks ran after that repair. No runtime repair or new phase acceptance is
implied by this result.
