# Phase 10A saved performance integration

Status: reviewed implementation frame under the explicit fresh-context
same-family branch waiver. Capture-qualified full-pass source preparation and
bounded owned-source renderer integrations are implemented; complete lifecycle
and performance fidelity remain unqualified. No P07/10A completion is claimed.
All six listed model breaks are approved and integrated; the
[authorization record](phase-10a-approved-model-breaks.md) supersedes historical
pending conditions. The complete Phase 10A Work scope still binds. The
[fresh source/audio follow-up](phase-10a-fresh-source-audio.md) records current
coverage and the actual exact seek/activation/mixed boundary.

## Falsifier and stopping rule

A captured valid saved arrangement must either produce one completely admitted
program with explicit fidelity dispositions, or fail without a published plan,
stream or partial source set. A source event may not lose its full occurrence,
retarget to a different instrument after reorder, omit a contributing earlier
trigger, apply velocity twice accidentally, or silently drop voice intent.
Any counterexample, unexplained refusal of a required retained capability,
missing source/resource coverage, or unresolved contract hole blocks enabling
the consumer. Optional implementation detail does not block the design.

## Actual starting point

ProjectDocument prepares source, transformed/shaped material and musical interval
candidates. The caller still supplies GeneratorWindow and onset/release bounds;
containment is explicitly not prehistory proof. The existing document test's
frame/exact adapters preserve occurrences and interval dispositions but build a
synthetic voice and refuse legato/glide/vibrato. They do not lower the authored
instrument/track topology. The captured sampler bridge likewise prepares actual
map/tuning/PCM settings into a voice fixture, not the saved performance graph.
Neither is a full saved-input compiler or an enabling decision.

## One capture and explicit ownership

The compiler begins with one immutable ProjectSnapshot, including asset leases,
instance-qualified revision and validated canonical document. It resolves every
placement to its actual track and optional instrument binding, then the owned
patch/channel/performance settings, project-default or instance tuning, and
logical graph node identities. A missing binding or unsupported active field
refuses the complete candidate with its typed owner/path. Compact execution
addresses are compiler results and never canonical identity.

The canonical package remains free of a normal Sound Core dependency. Its
source-preparation API returns opaque capture-qualified musical candidates;
the existing development dependency can host the integrated conformance adapter.
The eventual application adapter may use that same boundary. This frame does
not authorize a new shipping dependency edge, manifest break or persisted format
change. A development adapter must execute the actual lowering, not substitute
an unrelated oscillator for the authored patch.

## Full-pass source coverage before selection

Separate source coverage from playback onset selection and release boundaries.
For an occupied placement pass, derive its origin/local end with the existing
placement clock binding. Enumerate the whole finite source pass and all active
processor stages before selecting playback onsets; a later requested onset
window cannot supply a smaller generator window and claim completeness.
The saved trigger domain starts at local zero and ends at the occupied local
pass end. V1's Euclidean input is PatternTick (nonnegative); arbitrary negative
GeneratorWindow support in the component API does not prove saved V1 behavior.

Earlier eligible onsets inside the full pass may feed delayed, strummed,
ratcheted or scripted output in a later playback selection. Saved playback
selects starts only in [0, local pass end), intersected with any requested
playback subwindow. For a 100-tick pass, a start at 90 may naturally release at
130, but a delayed new onset at 110 is suppressed. A longer freeze/bake walk is
a different consumer and cannot silently extend arrangement playback.
The initial full-pass request uses GeneratorWindow [0, end) and onset selection
[0, end), preserving the current interval API's containment rule. Seek uses the
already admitted full program: it cuts crossing notes and resumes future starts
under the existing activation law, rather than reinterpreting a smaller source
request as complete history.

Eligibility must apply before each stream-processing stage, not just at final
selection. The saved-source pipeline excludes negative/out-of-pass stream
onsets before any downstream timing node consumes them. A grace at -5 cannot
feed a 10-tick delay and create an otherwise in-range echo at 5. Out-of-domain
outputs may remain diagnostics, but cannot reenter a later stage. RawNotes
source context remains the complete undecorated source slice, including hidden
notes; it is not the playable stream and is not filtered by this rule. The
standalone component APIs retain their explicitly supplied signed windows.
Implement the saved eligibility mode explicitly and retain its full-pass context
through admission; a generic component interval is not that proof. Until this
mode and its V1 comparisons pass, negative/intermediate-history cases receive
an explicit whole-capability refusal, not a successful parity disposition. Explicit finite source/material/work/graph/tempo budgets apply to the
whole pass, not only to surviving events. Overflow, reservation failure or a
budget overrun refuses atomically. Full-pass preparation may be cached only
under the complete capture/request/limits identity, never by pattern ID alone.

Release behavior is a separate binding, not inferred from the trigger end.
Natural finite note ends must not be clipped merely because the placement's
onset window ended. The complete compilation request carries an explicit
program/transport stop coordinate at or after every selected placement's onset
window. That intentional stop may shorten a natural release, recorded distinctly
as ReleaseBoundary; it is not inferred from placement end. Until-boundary input
resolves against that same explicit stop. A full-song render must derive or
request a stop covering natural tails rather than equating song onset extent
with its last audible release. Repeated placement passes retain distinct full occurrences;
same-key tie/release and mono held-key semantics need actual V1 oracles before a
fidelity claim. Negative absolute song coordinates, unrepresentable frame times
and invalid generated history refuse explicitly; they are not clamped to zero.

## Composition, projection and admission

Combine every selected track/placement/pass under one retained source context.
Reject duplicate full occurrences across inputs before assigning compact note
references. Aggregate source material, work, generated edges, held identities
and preparation memory across the complete program; per-source success is not a
combined admission proof. Two sources that individually fit must still refuse
when their combined event burst, holds or memory exceeds the admitted bound.

Project absolute song time once through the authored tempo map, retaining source
interval dispositions and distinct positive/zero frame outcomes. Stable ordering
must identify same-frame releases and starts explicitly. Use exact occurrence
references; key identity alone cannot pair overlapping same-key releases.

Voice intent remains attached through final admission: legato, mono held-key
priority, glide, vibrato/bend, sustain/release and steal policy must execute or
receive a whole-capability fidelity refusal. Existing velocity composition,
track mix/send equality restrictions, trim/channel stages, sampler policy,
logical random seeds and typed parameter target laws remain authoritative.
No source is declared supported solely because its neutral interval projects.

## Required implementation and evidence

- A production model-side full-pass source context with typed bounds and complete
  occurrence/diagnostic retention, then its actual integrated development adapter.
- Actual owned patch/instrument/track/tuning/sample lowering and target resolution
  from that capture; no synthetic replacement for an authored sound graph.
- Full saved processor vocabulary, active-graph/rack order, generators and timing
  output, with explicit retained capability/fidelity dispositions and atomic refusal.
- Multi-placement/pass and shared-instance track composition; absolute tempo
  projection, exact overlap pairing and combined source/renderer admission.
- V1 comparison cases for timing tails, same-key ties, mono/polyphony/stealing,
  velocity, legato, glide and expression, including seek/transport behavior.
- Counterexamples for reordered data, namespace collisions, stale/foreign capture,
  omitted prehistory, one-over aggregate limits, failed allocation and no partial
  publication. Required independent review/waiver and risk-selected gates precede
  any commit; shipping enabling remains blocked until every required item passes.

## Consultation scope

The unresolved asymmetry is source-trigger coverage versus transformed output
selection and natural/until-boundary release. Review this complete frame against
actual component APIs, V1's tick/lookback code and existing exact/frame adapters.
Identify contradictions or missing contracts; do not author substitute frames.
In particular, full-pass coverage must not silently redefine V1's output-tail or
seek law, and a pure model context must not pretend to certify Core resources.


## Consulted source-domain repairs and current implementation

The initial read identified output-tail selection and negative intermediate
history holes. The repaired law separates [0, pass end) onset eligibility from
natural release and explicit program stop, and filters stream material before
each downstream stage while retaining RawNotes context. The focused read finds
no remaining defect in those repairs; active Script transforms cannot move onset.
Both reads are fresh-context same-family branch waivers because Claude is quota
blocked and Gemini client/authentication failed, not independent merge/release
reviews. Logs and their terminal results are retained in the
[consultation record](reviews/phase-10a-saved-performance-design-results.json).

The working source API retains ProjectSnapshot and request context, applies the
explicit domain through the real transform/shape/interval chain, and retains
excluded full occurrences as diagnostics. Direct V1 per-tick controls distinguish
arrangement playback from the bake walk: delayed onset110 is excluded while a
start90/release130 remains; negative grace-5 cannot echo at5. Standalone signed
material still exposes both counterexamples. Other controls cover partial
repeat-pass origin, until-boundary release, work/stop refusal and old capture
retention after a committed revision. These are source-domain controls, not
complete owned-patch lowering, combined renderer admission or audio fidelity.

The full-pass Euclidean/Delay control also retains trigger60 for echo80; the
standalone 80..100 trigger window demonstrably lacks that contributing history.
