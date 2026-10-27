# Phase 10A native parameter value reconstruction

Status: implementation frame under consultation. The complete Phase 10A Work
scope, ownership/value audit and P07 obligations remain required. Existing
field-address registers are not value or default reconstruction evidence.

## Falsifier and stopping rule

For every retained reference-free native configuration, converting a complete
materialized V1 parameter snapshot must preserve its typed values, including
inactive settings, physical units, enum choices, fixed segment/input roles and
negative zero where the domain preserves it. An independent typed read of the
canonical result must reconstruct the same parameters. One changed parameter
must not change another canonical field. A missing, duplicate, foreign or
unsupported parameter must refuse the entire configuration with its canonical
node owner and diagnostic path. No partial configuration is returned.

A wrong field, unit, choice, default, missing inactive value or successful
conversion of incomplete/foreign data blocks acceptance. Optional implementation
detail does not. This component is not a whole-project importer, raw V1 wire
reader, audio parity certificate or phase exit.

Existing canonical zero laws remain authoritative: signed cents and oscillator
semitone offsets preserve negative zero; the other supported zero-valued scalar
domains canonicalize it to positive zero. The reverse oracle must distinguish
these declared equivalences explicitly, never use ordinary float/JSON equality
to hide a sign change in a preserving domain. This adds no changed saved meaning.

## Actual source and conversion boundary

Add a provisional Application helper below authoring, separate from canonical
persisted DTOs. Its input is an explicit canonical NodeId, a shared typed V1
ModuleType and a complete slice of typed Param values. Its result is the actual
NodeDefinition, validated by the ordinary closed canonical configurations.
Shared synth_core parameter types carry units and choices; they do not carry
persistent canonical node identity. No identity comes from a type prefix, name,
parameter list position or execution slot.

Cover all eighteen retained reference-free kinds: Amplifier, AudioInput,
Chorus, Compressor, Delay, Distortion, Envelope, Eq, Filter, Lfo, Limiter, Mixer,
Mseg, Noise, Oscillator, Reverb, StereoOutput and WavetableOsc. Count this exact
list from the implemented catalogue rather than trusting the prose count.
Sampler requires explicit sample/map binding; ModMatrix requires typed source,
destination and Script binding; Script/AudioScript require source/state/history
handling. Those four retained kinds are not reference-free and must receive
named whole-capability refusals from this helper until their separate conversion
boundary is connected. Accepted deferred/observation dispositions are unchanged.

The helper invents no defaults and accepts no partial snapshot. A host obtains
constructor defaults and effective settings from the actual V1 module/effect
before conversion. Raw persisted missing fields, aliases, legacy normalization,
source/runtime divergence and loader ordering still need their own qualified
wire-import stage. In particular Delay Time is an update alias for both channels;
a materialized snapshot must contain separate TimeLeft and TimeRight values.
Reject the alias here rather than guessing precedence with channel values.

MSEG get_params emits only active segments, so it is not a complete input to
this helper. Its host materializer retains the six global parameters and queries
all sixteen segment Time/Level/Curve values through the same live MSEG's
get_param API, under one exclusive host borrow. Every query must succeed and
remain finite and bit-identical after reconstruction of its typed parameter.
No count change, descriptor default, temporary activation or new V1 serialization
behavior is used. Inactive edits must survive this read, while an unmaterialized
get_params slice must fail the ordinary missing-field check. This live-state
materialization cannot recover values already omitted by an old saved file;
raw wire import must separately qualify default reconstruction and that loss.

Use exhaustive typed parameter matches and explicit canonical field assignments.
Keep sampler IDs out of floating-point routes. Fixed mixer input and MSEG segment
selectors are schema roles with checked bounds; they are not stable entity IDs.
Preserve all sixteen MSEG segments regardless of active count. Do not silently
clamp an authored value to fit the canonical domain. Invalid numeric/enum values
must fail ordinary canonical decoding, including non-finite shared wrappers.

## Independent evidence and defaults

Use synth_modules only as a test dependency; add no normal dependency on V1 DSP
or engine objects. Exercise actual default constructors and actual set_param /
get_params implementations, with the explicit MSEG live-getter materializer
above. Match descriptors to typed parameters rather than
zipping two lists. The descriptor declaration is not the constructor state;
record and test differences rather than replacing actual defaults with it.

The forward helper and independent reverse oracle must not share a mapping
inventory or generated assignment table. The reverse oracle reads concrete
canonical fields and reconstructs typed Param values directly. Check complete
parameter sets by same-kind identity and exact value representation; use a
nonuniform corpus and independent one-field mutations so equal defaults cannot
hide swaps. Run every finite enum choice, boolean state, descriptor boundary and
an interior numeric control. Treat legacy clamping/rounding as observed effective
source behavior, not permission to clamp raw canonical input.

Test missing/duplicate/foreign values and unqualified kinds, array role bounds,
negative zero and non-finite values. Existing address inventories remain labeled
as addresses only until an explicit requirement-by-requirement reconciliation.
The normal-dependency serialization/GUI witnesses must remain free of V1 module
and engine dependencies. No saved consumer or shipping route is enabled here.
