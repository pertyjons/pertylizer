# Phase 10A saved Mod Grid module parameters

Status: implemented. All eight focused controls pass in default, headless and
explicit float_roundtrip configurations, including 387 actual descriptor-emitted
numeric maps and eleven voice constructors. All 45 actual repository/conformance
commands pass without warnings or errors. The implementation read found no
defects under the standing branch-only waiver. The final source/evidence read
also found no defects and verified all command, hash and preservation receipts.
This is a prerequisite for full saved Mod Grid conversion, which remains required.

## Source law and implementation frame

V1 ModuleNode.params is a numeric f32 map keyed by exact descriptor type_id. The
actual mod_grid_build.rs path creates a voice module, applies the independent
host-derived seed, then looks up each exact type_id and invokes id.with_f32.
Patch lookup accepts normalized type IDs and display names; that is a different
key law from the exact Mod Grid comparison.
The numeric decoder also differs: ModuleNode uses direct f32 deserialization,
while Patch/GlobalEffect use buffered ParamValue decoding. Preserve this exact
difference before canonical assignment; a midpoint that differs by one ULP is a
falsifier. The existing GlobalEffect preparation has exact descriptor lookup but requires
an effect; a Mod Grid voice cannot impersonate that source context.

Add prepare_saved_mod_grid_parameters as an additive entry to the existing
bounded SavedNativeParameters parser, raw update ledger and complete constructor/
effective admission. Do not extend the public exhaustive LegacyParameterLookup
or SavedValueEncoding enums. Use a private lookup/decoder context shared by the old
Patch/GlobalEffect/sampler paths; their accepted input and behavior stay unchanged.
Reject nonnumeric Mod Grid values before the shared legacy value decoder can
accept boolean literals or choice IDs. Reject effects, unknown keys, unqualified
module/reference families and invalid canonical quantities. Keep exact source
lexemes and all defaulted fields in the existing preparation receipt.

Canonical discrete conversion follows the existing qualified value law: numeric
booleans use >0.5, integer encodings round where documented, choice indices must
be nonnegative, integral and declared. V1 with_f32 also truncates fractional
choice indices and defaults invalid choices. Those cases remain explicit source
refusals; this helper does not claim that their authored intent is represented.
They remain part of the complete value/conversion ledger audit. A broader valid
native value that V1 clamps remains in the draft and fails fidelity admission;
never silently replace it by V1's effective state.

A caller must supply real complete constructor and effective snapshots, including
all dormant MSEG slots, and separately invoke admit before publication. The
existing admission implementation is reused. This entry creates no identities,
root snapshot, preparation capability, host seed policy, route or audio source.
Stored seed intent and host decorrelation must be joined separately by the full
converter; constructor/effective data cannot substitute for that authored seed.

## Falsifier, evidence and stopping rule

An accepted alias, boolean/string in a numeric-only source, effect, invalid raw
quantity, lost lexeme/default, altered old lookup behavior, incomplete/foreign
snapshot admission, silent clamp or changed original source blocks acceptance.
Actual V1 ModuleNode serde and voice factory/set/get are the independent oracle.
Exercise defaults for every currently represented voice kind, nondefault physical,
boolean, integer and choice values, descriptor/static-key differences, dormant
MSEG, raw decimal boundaries, fidelity mismatch and retry. Check all existing
Patch/GlobalEffect/sampler consumers in the repository gate. Optional future
implementation detail does not block this prerequisite's acceptance.

This is reuse of the existing method with an explicit source lookup boundary;
there is no new unresolved measurement or publication method requiring a design
consultation. Final code and evidence review follow the repository rules.

## Whole-goal boundary

The saved project still refuses nonempty Mod Grid pools. Full pool reconstruction,
identity reservation, descriptors/ports, targets and host assignments, tap timing,
seed joins, ownership/value/default conversion and assigned S007/P07 fidelity
remain required. No field register, master checkbox or phase acceptance is promoted
by the parameter preparation witness alone.

## Verification record

The [quality record](reviews/phase-10a-mod-grid-parameters-quality-results.json)
retains the exact baseline/delta, all 230 Rust fingerprints, complete command/log
receipts, focused witnesses, initial test-only repairs and the review waiver.
The initial wrong descriptor test key and discarded admitted test value were
corrected before the implementation read and accepted complete gate. No existing
public exhaustive enum, serialized field, dependency, manifest or unsafe code
changes. All eight approved format scopes remain integrated and authorized.

This entry qualifies actual V1 voice-module preparation. Canonical storage can
retain intent beyond executable voice kinds; full source conversion must also
settle stored-only/unhostable and reference-family data without silently dropping
it or imposing a universal DSP execution requirement. The voice-only witness
neither waives those values nor establishes a new phase prerequisite.
