# Phase 10A static master Mod Grid execution

Status: bounded execution accepted after independent focused review and all 49
current-worktree repository/conformance commands passing without warnings.
Whole Phase 10A remains open. Changes are uncommitted.

## Selected execution boundary

The existing owned-patch development compiler admits exactly one Global Mod
Grid with one Macro, one Target and their single `out` to `in` edge. The Target
must name the captured root's actual master BusId and its native `volume`
parameter, with Add combination. Assigned tracks, additional grids, nodes or
edges, other sources, other owners and other parameters retain the existing
`Mod Grid execution` refusal. Node identities resolve the cable; collection
position never selects its source or destination.

Only a captured base master gain in 0 through 2 is qualified. V1 first bounds
the fader when installing it, then composes the grid offset; folding an
out-of-domain raw base directly would produce a different result. Other native
base values remain authored data and refuse this execution scope. Empty-pool
compilation retains its previous gain behavior.

The captured Macro is constant. Its value times target depth contributes to an
offset initially equal to positive zero, skipping zero contributions as V1 does.
The compiler adds that offset to the captured base and clamps the resulting
gain to 0 through 2. Nonzero subnormal inputs and tiny exact nonzero products
or sums refuse before f32 evaluation, so admission does not depend on the
calling thread's flush-to-zero flags. Cold f64 range checks precede the actual
f32 multiply and add; no widened or fused coefficient is used. The input types
and qualified base domain already prevent nonfinite derived values. The checked Amplitude
feeds the existing master-fader stage after master effects and before the
selected output policy's final clamp. No decibel modulation law, callback DSP
state, new Core node or execution dependency is introduced. A program disposition
records the static fold's grid and target identities. The destination's 0-through-2
law is V1-derived under both output policies; FloatHeadroom changes the final
audio clamp, not this bounded destination law.

This is constant folding of one closed immutable shape in an existing
development consumer. It changes no model API, serialized format, manifest,
shipping dependency or production renderer. Dynamic editing requires a new
captured program; this slice introduces no live-update promise.

## Falsifier and stopping rule

Admission of an additional shape, resolution to the wrong owner or endpoint,
different finite f32 gain composition, gain applied before master effects,
silent loss of stored intent, snapshot mutation, failed verification or a
consequential review defect blocks this slice. Optional future implementation
detail does not. Compilation against a modified ordinary fader is a native
compositor control, not an independent V1 voice/timing oracle.

## Independent V1 witnesses

The actual application offline renderer executes Macro-to-master routing with
a nonlinear SoftClip master effect and compares complete sample buffers to
independently selected ordinary faders. A literal shared control table is used
by both the V1 and native tests, including a coefficient whose f32 multiply and
add differ from fused rounding by one ULP. The V1 renderer distinguishes the
adjacent coefficient, and the native program exposes the exact expected bits.
The explicit controls cover positive
and negative offsets, lower and upper saturation, zero source, repeated
rendering and removal restoring the original base audio. A deliberately
out-of-range captured base demonstrates the initial V1 fader clamp. Earlier
attenuation produces different audio, making effect ordering observable.

Separate raw Song deserialization controls exercise the actual V1 grid builder.
Assignments B,A,B produce three independently advancing seeded DSP instances in
that order; the UI's assignment method instead deduplicates to B,A. Reverse
graph IDs retain pool order, and numeric target-node order wins over both node
insertion order and cable order. These are V1 observations; they do not qualify
native order or multiplicity preservation.

## Native controls and remaining work

The native controls exercise allocation-guarded audio under both existing mix
policies, finite extreme depths, zero and negative-zero contributions, saturation,
immutable captures, strict reload, an independent namespace copy, a nonlinear
master chain and valid but
unqualified shapes. They compare the bounded compositor to explicit expected
fader controls. V1 and native tests establish their respective stage behavior;
they do not assert whole-engine sample parity between different voice programs.
Tiny-value refusals run with ordinary and existing DenormalGuard float modes.

Full dynamic Mod Grid execution, hosted modules, seeds, taps, MIDI, transport,
stored-only intent and ordered execution of repeated invocations remain required.
The later approved [version-2 integration](phase-10a-mod-grid-order-integration.md)
preserves ordered collections and duplicate assignments as authored data. This
single-contribution execution slice still qualifies no dynamic invocation or
continuation law. Whole ownership/value/default conversion,
assigned S007/P07 fidelity and final Phase 10A acceptance remain open. All eight
previously approved format scopes stay integrated, together with the ninth
order/multiplicity scope. No master checkbox closes.

## Verification receipt

The [quality record](reviews/phase-10a-static-master-quality-results.json) retains
the exact [incremental delta](reviews/phase-10a-static-master-code.patch), reviewed
repairs, current hashes of 538 Rust inputs, all 49 command/log receipts and
preservation checks. Five focused native controls and actual V1 audio/build
controls pass; default and headless paths are covered. Initial consultation found
the tiny-float and weak effect-order issues; the focused Claude reread accepted
their repair with no consequential defects. The source consumer fence remains
unchanged. This receipt captures the pre-order code snapshot. The later approved
order integration owns verification of the combined current worktree.
