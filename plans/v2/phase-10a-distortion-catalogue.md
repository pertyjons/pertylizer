# Phase 10A complete saved Distortion laws

Status: bounded implementation and code review complete; full Work/S007/P07 remains required.

## Scope and falsifier

Extend the [saved effect integration](phase-10a-saved-effects-integration.md)
from SoftClip to every retained Distortion mode: HardClip, Tube, Foldback,
Bitcrush and VariableClip. Full catalogue, source, voice, routing and lifecycle
requirements still bind. The former HardClip refusal is superseded by actual
positive V1 comparisons; Delay mode/sync and unrelated refusals stay in force.
No serialized contract, manifest, dependency, shipping consumer or unsafe code
changes. Existing experimental Core approval covers the repository-local API
additions and updated development consumers.

A wrong processing law, algorithm selected through a runtime mode, lost active
bit depth, changed nonfinite policy, incorrect scope/order, uncharged state,
reference asymmetry or unresolved V1 mismatch blocks acceptance. Stop to diagnose
mismatch; do not fit a tolerance or add preroll. Optional implementation detail
does not block. The full Phase 10A exit remains unproven.

## Core representation and real-time boundary

Keep the existing SoftClip kind and kernel unchanged. Each added law has its own
IR kind, stable kind enum, declaration, prepared variant and fixed kernel entry.
The five new kernels use a statically monomorphized processing scaffold; its law
is a type parameter selected by the fixed entry, never an authored selector.
Each entry refuses another law's prepared variant. Shared state is the same two
per-channel tone filter values and cached coefficient. No heap allocation, lock,
I/O, panic or new dependency enters the checked hot region.

The shapers reproduce actual V1 evaluation order: common quadratic drive,
hard-clamp sanitization, at most sixteen foldback reflections, fractional-depth
quantization, piecewise exponential tube saturation and drive-dependent arctangent
hardness. Keep the original per-side one-pole tone/filter blend. Do not silently
sanitize laws where V1 propagates nonfinite input; direct controls distinguish
finite/sign/extreme behavior and nonfinite classification. Audible finite
comparisons require identical bits.

Core BitDepth is a private-field, checked finite continuous domain from one
through sixteen; fractional depths are preserved. Bitcrush carries this authored
value and its off-thread derived quantization coefficient in the prepared record.
The kernel uses that coefficient directly. The five other modes explicitly retain dormant
bit depth in the native snapshot. Drive/tone/mix expose the existing three
quantum controls. Bit depth has no dynamic control slot and changing it requires
a newly compiled plan; dynamic bit-depth execution remains unqualified. New
prepared variants are outside existing continuation/global-migration positive
lists. This increment qualifies fresh rendering, not a new state-transfer law.

Every new declaration owns its ports, controls, kernel, preparation, timing and
prepared/state byte attributions. Its tone tail uses the same qualified decay
law as SoftClip and owns no signal-history slab. Discovery and validation share
the declarations; register all five in the actual discovery catalogue and both
exhaustive IR censuses. Source caps and final Core admission remain unchanged.

## Source and independent controls

Each positive saved case starts with raw ProjectFile source, uses the original
empty-owner single import, and compiles that captured graph. Never edit an
accepted native graph to manufacture a positive voice. Saved mode strings are
actual descriptor choice IDs, obtained from the existing V1 mode ID accessor;
serializing the Rust enum itself is a different representation. The first draft
made that mistake, so the real V1 loader selected its fallback and the oracle
failed. Correcting the raw fixture restored the intended comparison without
changing DSP laws or tolerances.

Use the existing real V1 AudioEffect reference and FloatHeadroom-only extraction
rule. Six modes in both channel/master scopes and both mix policies compare
bitwise, with nonunity stage gains. Check actual kind identity, full logical
identity, three parameter slots, absent dynamic depth slot, per-node tail/history
and active/dormant depth disposition. Actual source parameter counterfactuals
cover every mode's drive/tone/mix, fractional Bitcrush depth and dormant values.
Three distinct distortion laws in one noncommuting chain and its reverse verify
saved order. Existing actual callbacks remain allocation guarded.

Direct stereo kernel controls use independent real V1 effects for ordinary,
positive/negative zero, tiny, large finite, overflow, infinite and NaN input.
Patched and in-place results agree; fresh unpatched input is silence. State
survives quanta; reset at frame seventeen agrees with V1 reset at that exact
stereo boundary. Every fixed kernel refuses all five foreign prepared variants.
The typed Core depth test rejects nonfinite/out-of-range input and preserves
fractional values. Existing declaration, channel-layout and real-time scans
must pass unchanged in strength.

## Review and delivery boundary

The fresh design consultation found no consequential safety or oracle asymmetry.
Review final code/evidence and run the complete repository/evidence gate plus
private proposal chains. No pending proposal enters the source worktree. The
established fresh-context same-family branch-only waiver applies while Claude
quota and unavailable Gemini prevent a different-family reader; it cannot qualify
merge or release. All six serialized approvals remain pending. No stage, commit,
merge or push. Independent whole-V1 voice/source-timing parity, dynamic depth,
continuation, full native catalogue and all Work/S007/P07 obligations remain open.

## Recorded integration result

The [quality record](reviews/phase-10a-distortion-quality-results.json)
retains frozen inputs, review receipts and command results. Five new bridge
functions preserve all 69 earlier functions, for 74 passing tests. The former
HardClip refusal is now a positive actual-source case. All six laws match real
V1 effect processing under the stated oracle, including fractional depth,
state/reset and extreme-input controls. The new typed Core depth test passes.
All 39 repository/conformance commands and 16 private proposal checks pass
without warnings. The hot-region scan caught per-sample exponentiation; moving
its constant coefficient to preparation preserves the unchanged check and V1
result. Focused reread accepted the repair. These results do not qualify dynamic
depth, continuation, whole-V1 voice/timing parity or complete Phase 10A.
