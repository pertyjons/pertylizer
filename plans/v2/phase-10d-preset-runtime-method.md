# Standalone native preset runtime qualification method

Scope: the 68 actual standalone native preset packages already built and
source-audited by native_builtin_projects. All 12 unhosted templates retain their
separate explicit-insertion/wiring requirement; this work does not close that.

Use the existing owned_patch development compiler through its existing
sampler_runtime_bridge test target. A named ignored probe is invoked explicitly
by a new always-running application corpus test, with one bounded versioned JSON
request containing the actual encoded packages and a temporary outcome path.
Use a separate Cargo target directory to avoid parent/child artifact locks. No
new shipping edge, manifest or compiler clone is introduced.

For each actual decoded/validated native package, create a fresh NATIVE
destination root (not a V1 source project wrapper), ordinary 12-TET, zero glide,
120 BPM, explicit project seed 42, unity master, stereo 44.1 kHz / 256-frame host. Import the COMPLETE
instrument and layouts/resources through plan_package_copy and guarded native
instrument import; choose follow-destination tuning/glide explicitly. Keep every
copied authored DSP field unchanged. Add one explicit native A4 note/track/clip
using the destination allocation book. Compile exactly one placement request
through owned_patch::compile with FloatHeadroom and the existing native limits.

A successful result must retain the actual destination snapshot, have exactly
one source context and note occurrence, and lower an authored node belonging to
the copied package. Run the real Core renderer and require finite output and a
nonempty post-latency block. No V1 sound parity or production integration claim.

Only a semantically reviewed Fault::Unsupported with a destination owner from
the actual copy mappings can become an intentional named first-refusal exclusion. Decode/validation, copy,
scaffold, budget/resource, project/host, Core-admission and I/O failures FAIL the
probe. Pin every source-case outcome in an independently reviewed inventory:
case name, original package digest in the actual receipt, compiled or the exact
unsupported owner kind/node-definition kind/field. New or changed cases/results
must fail rather than auto-approve all observed exclusions.

Positive control: export an actual native sampler preset from the existing
known-renderable owned_patch_cases fixture, then use the SAME host/import/note/
compile/render route with its actual resource leases. Require audible finite
output. It is explicitly a native control, not one of the V1 corpus packages.

Falsifiers: no-op compile with no selected imported instrument; exceptions turned
into exclusions outside the copied source; all cases excluded because host
scaffolding is wrong; changed authored fields to make the compiler accept them;
missing/duplicate cases; namespace/remap provenance substituted for source data;
error-bearing/partial receipts accepted as success; source package mutation.

Unresolved asymmetry for design consultation: this bounded compiler can reject
many valid native fields, so exclusions prove current development-host scope,
not inherent unplayability. Is the strict source-owned Unsupported rule plus a
same-route positive control and pinned inventory sufficient to report that
scope honestly? Identify blocking holes; do not author a replacement frame.

## Repairs after the first independent consultation

The owner-only classification rule above is superseded. It is necessary but not
sufficient. Membership uses ONLY destination identities from plan.mappings(),
never source closure identities. Assert all mappings preserve kind and have an
ordinal beyond the cold destination high-water mark. The harness allocates its
track, pattern, placement and note AFTER the import, from the advanced allocation
book; assert their identities are disjoint from the mapped destination identities.
An adversarial membership control must assert an actual same-kind/ordinal
collision between a source node and a foreign destination node. Its intrinsic
Delay refusal must be eligible by definition but rejected by destination
membership. A source-closure membership check must fail that control.
The fresh root used here is prepare_fresh_project_root, whose master graph is
currently ordinal 4; the test must inspect actual identities rather than rely on
that constructor order or confuse it with other root constructors.

Admissible refusals are deliberately narrower than Fault::Unsupported:
- No Instrument or resource/host/binding failure is admitted by default.
- Only a reviewed (native node-definition kind, field) allowlist whose compiler
  checks read the copied definition alone is admitted. Host layout, effective
  glide, tuning binding, source track, sample map, empty runtime map, duplicate
  identity and missing prepared/binding cases are hard failures.
- The source voice-graph refusals missing graph output, output port not named `out`,
  multiple playable envelope targets, and missing authored playable target may
  be admitted only after checking that exact property in the unchanged imported
  source graph. This includes recomputing its connected component independently.
- A refusal outside this semantic whitelist fails, even when its owner is copied.
  Unexpected fields must be investigated; the list is never learned dynamically.
- A Matrix modulation-source-kind refusal is admitted only after independently
  finding an enabled, destination-bearing, script-free slot with a non-Signal
  source or a Signal referencing an actual non-LFO node in the copied voice graph.
  A missing source binding is never admitted as this refusal. This checks the
  definition/reference condition read by owned_patch_modulation::routes.

Capture the exact typed instrument immediately from the actual native import
preparation and retain it as the reported-remap baseline. No scalar-binding API
is used: only explicit destination tuning/glide choices. Assert equality with
that complete baseline after scaffolding and inside NativeProgram.snapshot().
Assert the original immutable package encoding is unchanged. The already-tested
native copy component supplies remap semantics; this test checks that the host
scaffold/compiler route does not alter those copied authored fields.

A compiled receipt pins the entire normalized disposition list, not just a
compiled label: unqualified whole-performance/native note-resource qualifiers,
source-qualified inert node identities, Matrix containers, and dormant effect
fields. Normalize destination node identities back through the actual mapping
before writing the receipt. Version 2 also records the source instrument and
authored Quietest or LowestPriority choice under the oldest-eligible rule.
The inverse copy mapping must resolve to an instrument. Both the input and
receipt reject probe format v1. The reader checks the single reported choice
against the original package instrument and its authored policy. V1InertPlacementGain must refer to the one harness
placement, whose gain is asserted unity and whose identity is outside the copy
mappings. Normalize it to HarnessUnityPlacementGainNotApplied: an explicit host
limitation that loses no imported field. NativeNoteScopeTiming and
StaticMasterModGrid cannot be normalized as source-node-only dispositions; they
and any other unrecognized disposition fail this host qualification until a
separate reviewed scope is defined. They must never be silently discarded.
Pin the original source package digest and all compiled/exclusion scope data in
the reviewed inventory. Audio peak is an observation, not a parity golden value.

Each exclusion is explicitly the FIRST unsupported-field refusal of this
particular development compiler, not an exhaustive diagnostic or proof that the
native package cannot run in another host. A compiler traversal-order change
requires review of the inventory update. No assertion upgrades that result to
production or complete V1 performance support.


## Observed inventory and acceptance

The checked-in application test fixture
`crates/pertylizer/tests/fixtures/native_preset_runtime_inventory.json` pins all
68 actual package digests, first-refusal outcomes and the positive control's
normalized compilation scope. The application test decodes it through the same
closed protocol as the child receipt. It compares the complete serialized scope
with only audio peaks removed from comparison. The positive control must still
produce a strictly positive peak in the actual run. No fixture regeneration
happens during a test.

The initial run finds zero compiled corpus packages and 68 named first refusals:
21 Reverb, 12 Chorus, eight Oscilloscope, three EQ and two Limiter effect kinds;
eight oscillator unison-phase-random fields, five Delay modes, five Matrix source
kinds, two missing authored playable targets, one oscillator detune and one
Filter mode. These are limitations of this development compiler. The same-route
native Sampler control compiles three authored nodes and renders 192 post-latency
stereo frames, with finite audible output. No source field is changed to bypass
a refusal. All 12 unhosted template runtime hosts remain outstanding.

Acceptance is blocked by a changed or incomplete case/digest/outcome inventory,
a source-external or context-dependent error admitted as an exclusion, a hidden
compiled disposition, source mutation, altered imported instrument fields, or a
failed same-route positive control. Optional implementation detail does not block
acceptance. This method does not close archive, application, recovery, sampler
resource-capture or Phase 10D exit requirements.
