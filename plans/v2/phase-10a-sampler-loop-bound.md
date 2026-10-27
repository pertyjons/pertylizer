# Phase 10A sampler loop work bound

Status: implemented and verified real-time repair of the active singleton player. Multizone
selection and the sampler phase exit remain open. No persisted contract, wire
format, public Rust signature, direction policy or shipping dependency changes.

## Counterexample and falsifier

Frequency and ParameterValue admit every finite binary32 value. A compiled
SetParameter addresses the sampler's sample-rate pitch destination, and its
Hertz domain imposes no narrower clamp. A positive finite frequency near
f32::MAX produces a finite binary64 playback rate whose subtraction by a short
loop span does not change the value. The current repeated subtraction then
never terminates. Even smaller rates can require arbitrarily many iterations
relative to the admitted frame count. Test admission separately, and run the
old renderer regression in a subprocess with a deadline rather than hanging
the verification runner.

The repair is wrong if a reachable positive rate can still cause a
rate-proportional loop, if the wrapped position escapes the half-open loop
region, if the established single-wrap renders change bits, or if reset,
release, sample-positioned pitch composition or allocation safety changes.

## Bounded law

Keep V1's frequency ratio, interpolation, start, fade and control composition.
After advancing position, when it reaches the loop end, subtract the loop span
once, exactly as before. If it still reaches the end, reduce the remaining
distance from loop start by one floating-point remainder and add loop start.
If that addition rounds to the exclusive end, use loop start. A validated loop
has positive integer span; prepared roots and the bounded fine-tune factor
keep rates finite in binary64 for every finite binary32 pitch. This adds no
rate-dependent iteration, allocation, I/O, lock or mutable ownership.

The unchanged fast path includes no wrap and one subtraction. Multiple wraps
now use the explicitly specified remainder law; they do not promise the same
rounding as an arbitrarily long sequence of subtractions. The real-time
requirement takes precedence over that old computational accident. This is
an explicit amendment to ADR-0026's V1 parity boundary, subject to review.
Negative frequency behavior and the refusal of Reverse/PingPong remain as
they were; this repair does not qualify reverse playback.

## Required verification and stopping rule

Hold the old sampler oracle suite bit-exact. Add real compiled SetParameter
renders for extreme positive values, a one-frame loop, a nonzero loop start,
multi-wrap fractional rate, release and a later ordinary pitch write. Assert
the old algebra's non-progress without executing its loop in-process. Exercise
the repaired render under the allocation guard. Check the source purity scan
and core repository gate. A false admission premise, unbounded reachable work,
or an unspecified rounding/ownership change blocks acceptance. Optional
multizone implementation detail does not belong to this repair.

## Qualification record

The admission/algebra witness passes against the old code; the actual old renderer
regression exceeds a three-second subprocess deadline. The repaired player passes
all twenty legacy sampler tests and both new regressions. Four compiled render
cases cover one-frame/nonzero loops, fine-tune endpoints, fractional multiple
wraps, pitch writes inside a quantum, recovery, release and zero render allocations.

All 31 Main checks and eleven focused checks in each of four pending-model
compositions pass. Both patch orders match and standalone sources are restored.
Design and final-code readers report no defects under the explicit fresh-context
same-family waiver (Claude quota; Gemini client/authentication failure). These
reads cannot qualify merge to main or release. See the
[verification record](reviews/phase-10a-sampler-loop-quality-results.json).
Master status remains five checked/three open and all Phase 10A Work obligations
remain binding; no pending contract approval is inferred or applied.
