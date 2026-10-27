# Phase 10A owned patch and source integration

Status: development implementation under qualification. The entire Phase 10A Work
scope and [saved performance frame](phase-10a-saved-performance-integration.md)
still bind. This first connected development path is not completion of the full
catalogue, multi-instrument renderer, P07 fidelity or any phase exit. It adds no
shipping dependency or persisted representation and leaves existing refusals.

## Falsifier and stopping rule

An admitted development program must render the actual captured graph reached
through each placement's track/instrument binding. Changing a connected authored
node, cable, graph output, trim or track/channel control must change the matching
stage or produce a named whole-candidate refusal. A synthetic substitute voice,
ignored active field, name/position binding, mixed capture, double-projected time,
mispaired same-key release or exceeded combined limit blocks acceptance.
Optional implementation detail does not block; missing required full-10A work
continues to block enabling after this connected path is built.

## Resolve the real graph and preserve ownership

Compile from one ProjectSnapshot plus explicit full-pass source requests. Resolve
placement -> InstrumentTrack -> InstrumentInstance -> owned patch graph, channel
and performance/tuning settings by typed IDs. Missing bindings refuse. All
requests must currently bind the same instance and explicit program stop;
different instruments refuse rather than flattening their scope tuning or voice
policies into today's single-plan Voice/InstrumentInstance scopes. Multiple
tracks bound to that instance must satisfy the existing LOWER equal-control/
equal-send execution subset; differing saved controls remain valid editing data.

Translate actual nodes/cables/output endpoints. Never add an envelope as a
replacement for missing authored note routing. The first catalogue executes
Sampler, Envelope and Amplifier using their actual fields; other active kinds
and unqualified parameters refuse by owner/field before publication. A patch
must have one unambiguous playable target; multiple separate playable gates
need a later compound-target law and cannot bind by lowest ordinal/name.

Authored nodes carry full LogicalNodeIdentity(namespace, ordinal). Derived
stages carry the appropriate full owner/role, including a distinct instrument
velocity role; execution node numbers and channel tags remain local addresses.
Reorder, duplicate display names, high ordinals and namespaces must not alias.
Shared PCM decoding uses a capture-qualified, bounded asset bank; sample-table
positions are never treated as canonical sample or map IDs.

The active graph is the undirected cable component containing the authored
output, preserving side branches that establish Core's note-routing island.
Disconnected nodes receive explicit inert dispositions. Source node and edge
caps bound this component analysis before resource preparation. The development
program retains the actual lowered IR node metadata, including full authored
and derived identities and scopes, beside its compact-address lookup tables.
When several tracks share an instance, an instance-owned SharedInstanceTrackMix
role identifies the common equal-control stage. A single track uses its own
TrackPerformanceMix role. Request and declaration order cannot choose a shared
stage's identity.

## Exact processing chain and explicit policy

The connected path uses existing declared Core kernels and conversions. Its
order is authored voice graph -> patch output trim -> independent voice-output
velocity -> track performance balance -> voice sum -> instance trim -> channel
strip -> optional channel clip -> master fader -> optional final clamp -> output.
Patch trim, velocity and track balance run per voice; instance trim runs on the
sum, and channel/master stages each run once. Never fold trims together or move
them across the sum merely because gains commute in real arithmetic. Authored
channel inserts, master effects, returns, sends and automation remain named
whole-capability refusals until their complete lowering is qualified.

The development request explicitly chooses float headroom or the existing V1
mix saturation policy. Parity policy inserts Core SoftClip after the channel
and HardClamp at the output; headroom inserts neither. This is not a new saved
field or an assertion that a whole native performance matches V1.

Envelope curves/time-scale and amplifier level/CV mode must execute or receive
specific refusals; they cannot disappear under a descriptor default. The first
mapping requires the Core's currently qualified linear envelope/time-scale-one
and unity-level, nonnegative-CV amplifier subset, carrying every nonneutral
unsupported field as an error. Sampler metadata/settings lower through the
common map player and checked resource bank. No canonical values are clamped
to fit Core's supported ranges.

Performance polyphony, tuning, key range and transpose must be read from the
actual instance. Use the supported polyphonic/no-steal policy first; mono,
legato/unison, other stealing, oversampling, nonneutral filter sensitivity,
glide and sidechain each require their own implemented law/fidelity proof.
Offline MIDI channel and preview intent are retained non-rendering context.
The independent voice-output velocity sensitivity is a real stage, not folded
into sampler/envelope velocity. Core's existing voiced target composition holds.

For the V1-compatible transpose subset, validate placement offset within +/-127
and instance offset within its supported +/-24 before invoking the shared typed
MidiNote transpose primitive. Apply rounded placement transpose first, retaining
the source pitch if that move leaves MIDI range (V1 arrangement fallback); then
check instance key range and apply instance transpose, omitting out-of-range
instance notes with explicit retained source disposition. Placement gain is
explicitly classified as V1-inert, matching the existing lowerer's measured law;
it must not become an unrequested audible multiplication. Future native gain
execution needs its own disposition/qualification rather than silent activation.

## Source composition, time and admission

Prepare all requested passes from that capture with the new full-pass source
API. Move complete interval context beside owned projection payloads; do not
clone the note body into a second independent identity header. Preserve excluded
and zero-length outcomes, full occurrence keys, source diagnostics and explicit
voice-filter reasons. Unexecuted legato/glide/vibrato refuses the complete
candidate before exact note admission, rather than stripping intent.

Bound request count, aggregate raw/ornamented material, interval/diagnostic
material, work, unique decoded PCM, projection work and final edges. Respect the
caller's host profile; never increase selector limits to make the graph fit.
Graph/source/preflight failures produce no returned plan/stream/program. Source
success does not license a combined burst or hold overrun. Project absolute time
once through the captured tempo map, then build the ordinary exact stream,
retaining logical occurrence -> exact reference/input mapping. Duplicate full
occurrences across requests refuse. Core performs final graph/voice/event/hold/
prepared-memory admission before the program is usable.

The source-count cap covers raw plus ornamented records, matching the underlying
source API. The aggregate material cap also counts retained script diagnostics,
stream rejections and interval dispositions. These are logical preparation
bounds. The PCM byte cap covers unique decoded sample payloads; allocator,
container and retained diagnostic/capture metadata are outside that cap. This
development adapter does not claim a total cold-memory or allocation-failure
certificate. No returned program is usable after a failed step.

## Required controls and limits

Render actual one/two-zone owned patches with saved notes/processors through
this connected path. Assert authored edge/output/envelope changes, nonunity
separate gains, velocity stages, captured tuning and transposes, shared-instance
source composition, overlap pairing, one-over combined limits and atomic
unsupported-field refusal. Reorder/namespace/high-ID, foreign/stale capture and
old-snapshot controls must inspect real compiled identity and audio, not only a
mapping table. Guard actual rendering against allocation. Existing synthetic
voice probes stay controls and cannot stand in for these cases.

Phase 10A still requires exhaustive canonical value/default/reference/copy
coverage and the specifically assigned saved Note Grid source, admission,
publication and fidelity witnesses. The [requirement trace](phase-10a-exit-evidence-trace.md)
distinguishes those obligations from universal DSP execution. Unsupported
algorithms, routing and voice policies retain named whole-capability refusals
under LOWER; those refusals do not prove the missing canonical or assigned
saved-source work. No shipping consumer is enabled by this adapter alone.
