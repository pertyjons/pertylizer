# Actual unhosted template runtime qualification

Status: implemented and independently reviewed, with scoped runtime controls
passing. This does not close Phase 10D. All 12 actual native packages have
already passed canonical round-trip, source-leaf accounting and digest controls.
The actual serialized packages, not a V1 project wrapper, are the runtime input.

## Host and source law

Use the existing development compiler through the existing nonshipping model
test target. The application supplies the actual encoded all-12 package corpus.
The closed test transport and independently reviewed exact outcome inventory
follow the preset method, but distinguish template probes and the exact host
case. Never infer runtime role/order/output from category, declaration order,
first interface or the name. The case name is only a curated corpus label; all
source bindings resolve the explicit package-local typed IDs below and must be
checked against the actual package digest, node kind and port. Remap through the
actual TemplateInsertionPlan.copy_plan() mappings.

Every host is explicitly native, with ordinary 12-TET, zero inherited glide,
120 BPM, seed 42, unity master, stereo 44.1 kHz/256-frame rendering and one A4
note. Prepare and commit actual native template insertion, with explicit role,
chain position/order and KeepDestination output policy. An unhosted package has
no root output to select. Only after insertion does ordinary native editing add
the declared boundary wiring and select the declared root output. Do not change
any copied node definition, source-internal edge, interface or layout membership.
Compare those typed values with the real prepared insertion baseline after host
wiring and again in the compiled snapshot. Keep the original package immutable.

Host-only nodes are native test infrastructure. Create a fresh native root with
prepare_fresh_project_root and import the qualified native
Sampler/Envelope/Amplifier fixture instrument with actual PCM leases, explicitly
following destination tuning/glide. The fixture itself has a different tuning;
never adopt it as the ordinary 12-TET root. Author each host before insertion. Remove unneeded host nodes and their editor
references before capture. Add a native Filter and host Matrix only where the
following table calls for them. These nodes are never represented as template
content or source-project provenance. All host edits, capacities, binding and
resource preparation failures fail the test.

## Explicit all-12 table

These IDs come from the actual namespace-99 native packages captured by the
standalone constructor test, not from V1 module instance numbers. They are
package-local identity, not positions in a collection.

| Corpus case | Destination and source bindings | Host wiring and output |
| --- | --- | --- |
| Basic Synth Voice | Empty native instrument Patch; no chain order | Output source Amplifier 6, port `out`; no added source input |
| Dual Oscillator Voice | Empty native instrument Patch; no chain order | Output source Amplifier 8, port `out`; no added source input |
| FM Pair | Empty native instrument Patch; no chain order | Output source Oscillator 6, port `out`; Carrier Env 8 remains unconnected and must be reported if inert |
| AM Synthesis | Empty native instrument Patch; no chain order | Output source Amplifier 7, port `out`; retain the already reported omitted RingMod/cables; never repair them to manufacture sound |
| Subtractive 101 | Empty native instrument Patch; no chain order | Explicit caller-selected mono output source Amplifier 6, `out`; retain StereoOutput 9 and all internal cables; no stereo-parity claim |
| Chorus + Reverb | Native instrument Channel, End; explicit source order [Chorus 4, Reverb 5] | Qualified native Sampler voice supplies the channel input; native chain execution defines serial routing |
| Delay + Reverb | Native instrument Channel, End; explicit source order [Delay 4, Reverb 5] | Same native voice/chain input; no invented exposed effect ports |
| Distortion + EQ | Native instrument Channel, End; explicit source order [Distortion 4, EQ 5] | Same native voice/chain input; no invented exposed effect ports |
| Filter Sweep | Native instrument Patch; no chain order | Host Sampler `out` -> source Filter 4 `in`; source Envelope 5/internal cable retained; output source Filter 4 `out`; no host Envelope |
| Vibrato LFO | Native instrument Patch; no chain order | Source LFO 4 `out` -> explicit host Matrix Signal source -> native host Filter cutoff; host Sampler -> Filter -> Amplifier, host Envelope -> Amplifier CV; output host Amplifier `out` |
| Slow Modulation | Native instrument Patch; no chain order | Same declared Matrix/Filter host, source LFO 4 `out`; no direct LFO cable |
| Dual Envelope | Native instrument Patch; no chain order | Host Sampler -> host Amplifier A -> host Amplifier B; source Envelope 4 `out` -> A CV and source Envelope 5 `out` -> B CV; output B `out`; no host Envelope |

The three effect packages actually have zero retained internal edges and no
retained exposed ports under their source-role conversion policy. The explicit
chain order above supplies execution context; it does not reinstate omitted V1
cables or ports. Subtractive 101 actually has no exposed interfaces. Its output
is a deliberate caller choice, not a discovered or captured template output.
AM Synthesis has two retained oscillators but only the Envelope-to-Amplifier
edge survives the documented RingMod omission. Zero audio is permissible for a
compiled actual converted package; it must not be reported as V1 sound parity.

## Qualification, attribution and stopping rule

A compiled case must retain the actual snapshot, one context and note occurrence,
and at least one Core authored node mapped from the actual template. Render the
real program; require nonempty post-latency finite samples. Pin all source-node
inert/Matrix/dormant-field dispositions after inverse mapping, and the entire
compilation scope. Audio peak is an observation, not an audio golden value.

The one host Matrix is allowed exactly one HostModulationContainer disposition:
assert its actual native ID, its exact native routing, and its absence from copy
mappings. The unity harness placement qualifier follows the preset method.
Version 2 uses the preset probe's shared compiler disposition vocabulary.
The instrument belongs to the host. An oldest-eligible stealing disposition
therefore fails source qualification, and the complete template receipt reader
rejects a claim that the template owns that instrument. Probe format v1 fails decoding.
Every other unmapped-node or unrecognized disposition fails. Never discard a
host disposition by a blanket non-source filter.

The Matrix family renders 8,192 frames at the same 256-frame callback profile,
using an explicitly authored native mono 4,096-frame PCM host stimulus at
44.1 kHz: 0.125*sin(2*pi*100*n/44100) +
0.125*sin(2*pi*1800*n/44100). This replaces only host stimulus before native
host import, never a template resource or definition. It avoids DC-only input
whose steady-state low-pass output hides cutoff modulation. Other hosts may use
the same stimulus; the source Sampler control retains its own genuine assets.
The note duration remains 240 ticks and the one request stops at tick 1000.

Check the actual sole NativeProgram modulation record: mapped source LFO,
actual host Filter, FILTER_CUTOFF, the host Matrix/slot-0 identity, and nonzero
semitone depth derived from the explicitly pinned +0.25 amount. Then compile a
counterfactual snapshot differing ONLY in the host Matrix slot amount set to
zero. The actual template nodes, IDs, definitions, source-internal edges and
source package remain unchanged in both programs. Render both through fresh
real Core instances with the same note/timing and stimulus. Require equal frame
counts and maximum absolute sample difference > 0.000001, for each actual LFO
case and its positive control. Pin source identity, slot amount, derived depth
and compared-frame count; report the observed difference without making it an
audio golden value. A zero-depth, absent or ineffective route fails this check.
Counterfactual edits are confined to the declared host Matrix and cannot make
an excluded case compile by changing copied content.

Node Unsupported may become an intentional first-refusal exclusion only when
owned by an actual destination mapping and the source-intrinsic definition or
reference predicate from the reviewed preset method holds. A copied Edge Unsupported may additionally qualify ONLY for the exact
`target port/domain` refusal where the unchanged mapped source edge is
Envelope `out` -> Filter `cutoff_cv`. Verify both endpoint nodes are copied,
their exact native kinds and ports, the edge's copied identity and its equality
with the prepared insertion baseline. This is a closed source-edge predicate,
not a general port/host error allowance. Missing endpoints, unmapped/host edges,
other fields and other edge shapes fail. Pin the original source EdgeId and
both original source endpoints in the first-refusal receipt.
All host-owned node, Instrument, tuning, storage, resource, import, identity,
Core and I/O errors fail.

The graph refusal is reported as conditional on these exact caller bindings,
never as an intrinsic property of the unhosted package alone.

Template root graphs are NOT mapped: insertion copies nodes/edges/groups into a
preexisting destination graph. The one additional admissible graph refusal is
`multiple playable targets`, owned by that exact destination Patch graph, ONLY
when independent connected-component analysis in the DECLARED HOST BINDING finds
at least two active
Envelope nodes that both came from this actual template. No host Envelope may
contribute to that count. Other graph refusals (missing output/playable target,
wrong output port, topology or order) fail this explicit host. This attribution
rule must not admit a failure caused by a host-only node.

Each host family needs an actual native unhosted template positive control on
the same insertion/wiring/compile/render route, with real assets as needed:
Sampler/Envelope/Amplifier for the empty Patch host; Distortion for the Channel
host; Filter/Envelope/Amplifier for the external-Sampler host; LFO for the Matrix host;
one Envelope driving both CV bindings for the two-Amplifier host. Controls must compile and render finite audible audio. The external-Sampler
control owns its Amplifier, connects Filter `out` -> Amplifier `in` and Envelope
`out` -> Amplifier `cv`, and explicitly selects the Amplifier output. It does
not copy the unsupported Filter-cutoff CV edge. Host input is still Sampler ->
template Filter; the plain Sampler plus source Envelope gate follows the same
compiler route as Filter Sweep until its authored unsupported edge is reached.
The difference is the authored native control's supported internal wiring and
output binding, not a repair to the actual corpus template. Controls qualify
the declared host/import/render route; they do not claim identical source
features or identical IR for different authored template controls. The last control has one actual source
Envelope with two caller bindings; the actual Dual Envelope package has two.
This deliberate source difference tests the compiler's single playable-target
limit without changing host policy or dropping one actual template envelope.
Controls are authored native packages, not V1 corpus members. No template case
is dropped if its control fails.

Pin actual digest, explicit host bindings, complete compiled scope or exact
first-refusal owner/node-kind/field for every case. New or changed outcomes
require investigation and independent review. Exclusions describe the bounded
development compiler's FIRST refusal, not native unplayability or an exhaustive
diagnostic. No result qualifies production integration or full V1 performance.

Falsifiers: a compiled program with only host authored nodes; a copied node
changed to pass; source-internal cables changed to fit the host; an inferred
role/order/output; omitted source fields quietly reinstated; disconnected LFOs
accepted without a visible disposition; source-closure ID collision admitted;
an ineffective Matrix route passing because host audio is audible;
unmapped host failures accepted as source; two-target rejection caused by one
host Envelope; incomplete or changed inventory; muted/partial/error-bearing
receipts accepted as successful controls. Any such defect blocks acceptance.
Optional implementation detail does not.

## Independent design question

The unresolved asymmetry is the graph-owned two-target refusal and its native
one-Envelope positive control: does the source-only active-Envelope count make
that refusal honestly attributable to the actual template under this explicit
host, even though the graph itself is destination-owned? Also inspect the fixed
host wiring and disposition rules for a route that could appear to qualify a
template while only exercising host audio. Identify blocking holes against the
actual compiler/insertion code; do not author a replacement frame.


## Consultation repairs

The first independent design consultation found two blockers: the copied
Envelope-to-Filter CV edge was outside the refusal method, and audible host
samples plus a lowered LFO did not prove any actual template influence. Findings
were read and reported before the repairs above. The edge-specific predicate,
supported native Filter/Envelope/Amplifier control, exact Matrix route/depth
checks and paired real-Core audio comparison are now explicit. The graph-owned
two-Envelope refusal was accepted only as conditional on the pinned host wiring;
that condition is now explicit in the report law. A focused reread must verify
these method repairs before their runtime acceptance.


## Observed runtime results and transport control

The actual all-12 run compiles Vibrato LFO, Slow Modulation and AM Synthesis.
The two LFO cases each compile one template node plus four host nodes and
render 8,128 post-latency stereo frames. Their actual zero-host-amount comparison
has maximum absolute sample differences 0.01686645 and 0.0016462654 respectively,
both above 0.000001. These measured values are observations, not golden audio.
AM Synthesis compiles two template nodes and no host nodes, renders 192 frames
with zero peak, and reports its two source oscillators (4 and 5) as inert. This
makes the previously reported RingMod/cable loss visible at runtime.

The nine first refusals are four oscillator unison-phase-random fields; Chorus
and EQ effect kinds; Delay mode; the exact Filter Sweep Envelope-to-Filter edge;
and Dual Envelope's two-target condition under both declared CV bindings. The
checked-in `native_template_runtime_inventory.json` pins the source digests,
all host choices, source-owned refusal identities/endpoints and complete compiled
scope. The five native host controls all compile and render finite audible audio.
The same application target also reruns all 68 preset cases unchanged.

The first real application receipt read found that internally tagged Serde enums
buffered the native BipolarAmount scalar and lost its raw JSON token interface.
The nonshipping TemplateRuntimeOutcome and TemplateInfluence transport enums
now use external tagging, preserving the native type and exact numeric admission.
This changes no native package/project format and adds no production API.
A regression test round-trips the actual receipt and rejects an exact token just
above one, a missing amount and an unknown influence field. Parent-side checks
also enforce finite observations, nonzero template authored-node count, matching
compared/rendered frame count, +0.25 slot amount, 12-semitone depth and observed
Matrix influence above the threshold. Only peaks and observed difference values
are removed from golden comparison; all scope fields remain pinned.

An isolated mutation renders the actual modulated program for both comparison
arms, leaving the zero-amount counterfactual construction present. The real probe
fails at the intended zero-difference assertion. The mutated source is restored
byte-for-byte in finally; no primary Rust is changed. This falsifies an always
positive or host-audibility-only modulation measurement.


## Uncommitted review repair

The independent uncommitted review found that endpoint existence and the pinned
digest did not actually enforce the table's stated node kinds or native ports.
An earlier source Oscillator refusal could hide an invalid output binding.
Findings were read and reported before repair. A pre-insertion validator now
checks every endpoint against its declared kind and the exact native `in`/`out`
port contract, and every chain order against its declared ordered node kinds.
The expected kinds come from the explicit corpus/control policy, not from
reading a kind and accepting it as its own expectation. Unknown policies fail.
The actual Basic Synth Voice package supplies negative controls: its early
Oscillator refusal must not hide either an Oscillator substituted for the
Amplifier output or a nonexistent output port. Both are rejected before host
creation. A focused independent reread is required before acceptance.


The focused binding reread resolves the reported defect and finds no remaining
problem. It confirms the actual module/compiler port names, fixed expected kinds
for every endpoint and chain, and the two single-variable negative controls.
The only suggestion is a nonblocking additional name/host cross-check for LFO
and dual-Envelope rows; the exact inventory already pins those assignments.
All eight application controls pass after the repair, including both actual
corpus probes and exact numeric rejection. Model and application Clippy pass;
the 243-test mixed-source runtime bridge, evidence gate and 52 documentation
checker tests also pass. The source inventory/caller pins pass their three
focused boundary tests. Final integration reruns affected checks in primary.
The completed primary eight-way Serde matrix covers unchanged model/consumer
code; these new helpers are outside that matrix's selected target closure.
