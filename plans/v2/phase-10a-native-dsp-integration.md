# Phase 10A saved native DSP integration

Status: bounded implementation and code review complete; full Work/S007/P07 remains required.

## Scope and falsifier

Extend the actual saved-project path of the [owned patch compiler](phase-10a-owned-patch-integration.md)
with sine/saw oscillators, static Standard lowpass filters and terminating stereo
outputs. This is a prerequisite for the complete retained native catalogue, not
a smaller exit criterion. No shipping dependency, schema, API or host limit changes.

The actual branch starts with raw ProjectFile source modules and connections,
uses descriptor-based real V1 setters/getters for effective source parameters,
imports once into the original empty owner and compiles that captured graph.
Never replace or post-edit the imported graph to manufacture an accepted voice.
Preserve full authored logical identity and the sole authored envelope gate.
The additional fixture budgets admit five modules and four connections; ordinary
three-module fixtures and all host admission limits keep their existing bounds.

Wrong identity/topology/parameter, a supported parameter counterfactual that
cannot reach audio, a dropped active field or route, or non-atomic refusal blocks
acceptance. Optional detail does not. Keep UnqualifiedWholePerformance. Explicit
typed IR assertions, source-order controls, audio counterfactuals and known
captured tuning frequencies qualify saved-to-Core integration only. They do not
constitute independent full V1 DSP parity evidence; inspecting the existing
application lowerer is semantic precedent rather than a second running oracle.

## Deliberate executable subset

Oscillator waveform and level execute. Initial frequency is 440 Hz; actual note
pitch uses the captured tuning table. Other frequency values, detune, octave,
phase, glide, multiple voices, random phase and cross modulation refuse by field.
Require the deterministic constructor subset for pulse width 0.5, exponential
FM with amount one, unison detune ten/spread 0.5 and PolyBlep. Other oscillator constructor values refuse even when their inputs are idle.

Filter cutoff lowers without clamping. Normalized resonance through 0.99 maps
to Q = 1 / (2 - 2r); higher native values refuse. Require Standard lowpass,
key tracking zero, drive one and morph zero. The saved envelope amount scales
the direct cutoff CV cable in V1. It has no effect on this static filter because
all filter control input cables refuse. The qualified subset retains the prior
cutoff modulation amount restriction of one. Output master,
pan, mute and hard-clamp/soft-knee choice execute; dither refuses. Only audio cables to the named in port extend the existing amplifier
connection law. A stereo
output is terminal: outgoing cables refuse rather than misrepresent its V1 mono
output as Core stereo. Alternate source and destination ports refuse.

After source node/edge caps bound component analysis, inspect all matrix slots.
An enabled source-or-script plus destination refuses even if its matrix has no
cable. Disabled or incomplete routes remain inert. Do not introduce a proxy DSP
node or silently discard sideband modulation. This native candidate guard is
separate from qualification of saved matrix import or modulation execution.

## Verification and remaining scope

Use actual source parameter changes for both waveforms, levels, cutoff,
resonance, output controls, pitch and unsupported-field/port refusals. Inspect
full identity and exact typed IR values. Reverse source modules/connections and
require equal audio. The existing fixture tuning maps adjacent keys to octaves;
verify 440/880 Hz behavior from that retained table rather than assuming 12-TET.
Drive the limiter above its knee, and require muted output to be silent. Actual
callbacks remain allocation-guarded. Existing source, sampler and join cases stay.

Review the final diff and evidence and run repository plus private proposal
checks. The established fresh-context same-family branch-only waiver applies
while qualifying readers are unavailable; it cannot qualify merge or release.
Complete native catalogue, modulation identity/execution, multi-instrument voice
and routing, saved expression/stealing, live publication/coexistence/seek and
remaining source/schema/fresh-opening joins still bind. All six serialized
approval scopes remain pending; no stage, commit, merge or push.

## Recorded integration result

The [quality record](reviews/phase-10a-native-dsp-quality-results.json) retains
the frozen sources, complete gate and private proposal checks. Six new tests
preserve all 47 prior bridge tests, for 53 passing tests. Supported raw-source
parameter and pitch changes reach actual audio; source reorder preserves it.
Twenty-two unsupported field and three port changes refuse, as does an outgoing
terminal output cable. A separate native candidate proves cable-free active
matrix refusal and disabled-route audio invariance. All 39 repository/conformance
commands and 16 private proposal checks pass without warnings. Full 10A and
independent whole-performance/V1 DSP parity remain unqualified.
