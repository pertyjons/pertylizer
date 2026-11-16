# Bundled sampler resampled PCM reference method

Status: Corrected implementation/read, promotion and complete 32-command gate pass.

## Scope and source law

Strengthen the existing actual-native-map development host for the 28 frozen
projects, 37 maps, nine zones and two host rates. Before this method, the host
bound nine source-rate prepared images exactly to canonical PCM IDs; the nine
resampled images carried document-sourced ID/rate metadata and checked output
rate/dimensions only. This method adds a payload comparison for the existing
`LinearClampedV1` preparation profile.
No new source/native/V1 execution equivalence is claimed. The actual compiled
plan's prepared sample remains the observed object, not a directly called
production preparer. Original document/assets/digest checks stay in place.

No production code, dependency, native format or private V2 transport changes
are needed. Existing `SourcePcmCheck::Resampled` fields remain source metadata;
the extra numerical evidence is a harness assertion and its frozen receipt.
Historical metadata-only results do not acquire this stronger conclusion.

## Independent input and reference

Resolve the zone's exact canonical sample and PCM asset as the existing host
does. Decode that asset's frame-major little-endian f32 payload, using its
validated shape. The existing asset encoding has a 24-byte header; reject shape,
length or finite-value disagreement. Current bundled regions must still be the
whole source, with exactly one zone per nonempty map. Do not use the production
preparer, geometry, quote, cached image or observed output length to calculate
the expected signal or frame count.

Walk the source phase with an integer accumulator: start source frame and
remainder at zero. For each output frame while source frame is below the source
length, add source rate to the remainder, advance by quotient over target rate,
and retain the modulus. Emit before advancing and use a u64 accumulator so the
sum of two u32 rates cannot overflow. This is independent control flow from the production
per-output-index multiplication/division. Count outputs from that walk. Decode
each channel independently and clamp the right read to the final source frame.

At remainder zero, or when the two source scalar bit patterns are identical,
require exact original bits (including signed zero). Otherwise compute the
reference as a weighted binary64 sum:

`(left * (target_rate - remainder) + right * remainder) / target_rate`.

The implementation computes `left + (right - left) * fraction`; the reference
must not call or copy that interpolation expression. Rates and phase are integer
quantities, not a floating-point clock. Existing domain types are retained at
interfaces; plain counters and arithmetic are local test intermediates.

## Numerical acceptance and falsifier

Require every observed scalar to be finite. Let `M = max(abs(left), abs(right))`
and `E = 16 * f64::EPSILON * M`. Promote observed f32 and its adjacent finite f32
neighbors to binary64 and form their rounding-cell midpoints. The weighted
reference must lie in that cell expanded by E. At finite f32 extremes, use the
finite neighbor's spacing for the outer midpoint instead of an infinite bound.
The endpoint/matching-bit cases above bypass this tolerance and require bits.

This deliberately permits a rounding-boundary ambiguity away from the source
grid; it is not a resampled byte-digest proof. Binary32 inputs and u32 integer
weights stay far inside binary64's normal range, even at f32 extremes. For the
production subtract/divide/multiply/add expression and the alternative reference,
a conservative absolute envelope of 16 binary64 epsilons times M covers their
arithmetic rounding before the final f32 quantization. The independent reader
must check that bound, including cancellation, zero and extreme values; an
uncontrolled numerical asymmetry blocks this method. Do not adjust the envelope
merely to make corpus observations pass.

A differing frame count, channel order, source-grid bit pattern, wrong canonical
input or any scalar outside this stated cell/envelope falsifies the claim.
Metadata agreement alone cannot satisfy it. The claim is bounded numerical
agreement with the canonical source and the declared linear/clamped profile,
not cryptographic identification of distinct sources with equal derived images.

## Required controls and stopping rule

Before corpus acceptance, exercise hand-written mono upsampling and downsampling
results, interleaved stereo, signed-zero grid preservation, subnormal/extreme
finite inputs, near cancellation with a small residual, and the final clamped tail. Mutation controls must reject an
interpolated-value corruption that leaves source-grid values unchanged, a wrong
same-shape source/image, channel permutation and wrong output length. Positive
cases must include nontrivial fractions, not only zero/constant data. The
reference must be the same one used against actual compiled plan images.

Run the actual 28-project corpus and explicitly count both nine source-rate and
nine resampled outcomes. Preserve the existing bound/unbound empty-map refusals,
source/asset ID checks and before/after bytes/digest equality. No V2 protocol tag
or field is reinterpreted. Record the new source hashes, outputs and method
independently from the earlier metadata-only receipt.

A false numerical bound, shared implementation result used as its own expected
value, uncontrolled input selection, missing mutation falsifier or claim broader
than the observed compiled host blocks acceptance. Optional helper layout or
future production integration detail does not. An independent design read is
required before building because the two floating-point evaluation orders need
an explicit checked comparison envelope. Full method/implementation review and
affected evidence/Rust gates remain due; this work does not close all 10D.


The [independent design read](reviews/phase-10d-resampled-reference-design-review.txt)
found no blocking defect. It bounds the two evaluation errors and comparison
rounding below the chosen 16-epsilon envelope, and confirms the existing bridge's
full-region linear profile and canonical format. Implementation clarifies the
u64 accumulator and emit-before-advance order. Original source IDs in resampled
outcomes remain document metadata, while the new payload relation is a separate
assertion bound to new harness hashes. An implementation read and actual corpus
results remain required; the design verdict alone accepts no data or phase exit.


The first [implementation read](reviews/phase-10d-resampled-reference-implementation-review.txt)
found that the over-long control failed on content before reaching its length
guard. The corrected image extends an otherwise correct stereo prefix. A fifth
control now exercises the arithmetic envelope and finite extreme outer cells.
The [corrected receipt](reviews/phase-10d-resampled-reference-tests.txt) records
1931 default Model passes (five ignored), 261 mixed bridge passes (three ignored),
clean default/mixed Clippy/formatting and six actual corpus controls. Actual
stdout postprocessing explicitly verifies all 18 compiled outcomes split 9/9;
the frozen V2 metadata JSON remains equal to the earlier result. No protocol
field is reinterpreted. The [focused reread](reviews/phase-10d-resampled-reference-focused-review.txt)
has no blocking defect, verifies the repaired upper-length and numerical
falsifiers, and independently counts the metadata artifact. The
[promotion receipt](reviews/phase-10d-resampled-reference-promotion.txt) records
two guarded test paths, frozen hashes and backup. The [complete 32-command gate](reviews/phase-10d-resampled-reference-complete-result.txt)
now passes for this snapshot; the isolated placement-loop repair is excluded.
Original phase acceptance remains open.
