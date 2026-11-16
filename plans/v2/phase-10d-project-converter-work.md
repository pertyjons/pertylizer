# Standalone best-effort whole-project conversion

Status: The model producer/validation and protected model import composition are
implemented. Production application integration, complete source-disposition
qualification and the original phase exit remain open. Design was accepted by the
[final bounded reread](reviews/phase-10d-project-converter-design-final.txt),
following the [initial](reviews/phase-10d-project-converter-design-review.txt) and
[focused](reviews/phase-10d-project-converter-design-focused.txt) findings and their
repairs. The [implementation work record](phase-10d-work.md#private-v1-import-through-the-managed-replacement-cut)
and [current requirement audit](phase-10d-exit-audit.md) distinguish actual
implementation from its remaining proof and product scope.
The qualified [Sampler component](phase-10d-sampler-work.md)
is already committed separately.
The original [10D master gate](master-plan.md#phase-10d-project-format-v2-assets-and-conversion)
remains authoritative. This scope includes the V1 Application import/open handler;
native-format load/recovery handlers, archive/recovery, patch/template corpus and
phase exit remain other required parts of 10D.

## Inputs, result and falsifier

Use [ADR-0102](decisions/ADR-0102-best-effort-v1-project-import.md), the current
native model, existing qualified adapters and actual pinned V1 controls. Input
is one bounded immutable SourceCapture, a fresh central namespace/allocation batch,
the source-version-qualified catalogue and trusted operation limits. Produce one
complete validated native candidate, canonical asset ownership and immutable
report, or an error with no publication. Never use the source path as a save path.

A supported source value without a destination or approved omission, an unexplained
field, guessed native identity, dangling reference, truncated report, false source
claim or partial publication falsifies conversion. An unqualified execution law
must not cause a supported authored value to disappear. A source declaration
position/name is never native identity. An explicit ordinal source domain is
interpreted under its own pinned rule before resolving a temporary source address.

## Census, interpretation and construction

1. Retain immutable raw source observations before best-effort omission. Census
   every source identity domain and classify invalid/ambiguous required identity,
   discriminator and topology. Omit all colliding declarations and their dependent
   references; never keep the first by position. Keep declared-but-omitted distinct
   from undeclared. Raw observations used by a source migration never shrink when
   a later native conversion omits an owner.
2. Classify source kinds against actual native support. Unfinished supported
   consumers are implementation errors, not UnsupportedKind losses. Known kinds
   without native representation are reported omissions with dependent references.
3. Reserve retained native owners centrally. Each instrument owns its patch and
   channel. Each source track becomes an InstrumentTrack with optional typed
   instance binding; preserve shared instances, separate track/instance mix stages
   and differing sends as authored editing-only data with execution diagnostics.
4. Prepare scalar/resource contexts and Script logical name reservations before
   binding any dynamic knob target. Resolve graph/module/effect/send/bus/sample/
   layout targets by source-scoped bindings, then materialize canonical values.
5. Construct the remaining root, notes/graphs, Mod Grid, patterns, automation,
   placements, tracks, sends, buses, metadata and editor owners under the policies
   below. Reuse qualified canonical constructors and source adapters; their strict
   failures are controls, not an excuse to skip a supported best-effort mapping.
6. Validate the complete candidate and asset closure, then emit all diagnostics
   against that canonical candidate. Resolve destinations by stable identity after
   sorting. Every report/budget/validation failure aborts the complete result.
7. Execute the protected Application handoff described below. A converter result
   or bare registry constructor does not establish an opening handler.

## Matrix prepass: raw source before retained native bindings

Root Project load calls Session.apply_patch, which invokes
`patch::upgrade_legacy_mod_matrix` before module admission. Its positional map:

- examines every raw ModuleState ID using rsplit_once('-'), known ID prefix and
  u16 parsing, independently of the declared module type;
- includes duplicates, visualizers and declarations later omitted; sorts numeric
  instances without deduplication;
- rewrites only Choice strings on ModMatrix keys ending `_source` or `_dest`;
  strings containing '-' bypass the upgrade;
- resolves a recognized legacy enum position through that raw map when possible;
  otherwise leaves the string unchanged, after which Choice-string SrcAddr/DestAddr parsing
  applies its normal legacy-role fallback described below.

Numeric Int/Float and Bool leaves bypass the string upgrade and string parser:
ParamValue first supplies binary32 (bool -> 0/1), then with_f32 casts to usize
with Rust's saturating/truncating law, indexes ModSource/ModDestination's pinned
ALL table, falls back to the default None role for an out-of-range index, and
uses SrcAddr::from_mod_source or DestAddr::from_mod_destination: positional
roles map to position-plus-one, macros remain macros, Kinetic roles use their
fixed instance 1, and None stays absent. Report numeric/type/role
normalizations and defaults. Never resolve these numeric indices through the raw
instance map. A valid SampleId object takes the foreign Sampler-param route,
which ModMatrix ignores without changing the previous routing. Malformed leaves
follow the declared best-effort leaf repair rather than an invented ordinal.

For a retained supported Matrix owner whose scalar/structural source relationship
has no equivalent native projection, record NativeAbsence and its named capability.
Do not call the module kind unsupported. Undeclared/invalid reference identities,
omitted owners, cross-graph topology and unsupported Kinetic outputs have distinct
dispositions.

Capture both stages and report each changed selector. Qualify stale prefixes,
duplicates, noncanonical instances, unavailable positions and fallback collisions
against actual Session.apply_patch. Never recompute positions from retained nodes.
Mod Grid instead uses exact type IDs and f32 values with its own matrix decoder;
there is no assumed Patch upgrade there. Matrix child owners are slot Control
Scripts, not nested Samplers.

## Script source, domains, names and binding categories

V1 stores source strings in ModuleState.scripts, not explicit binding tables.
Root Script/AudioScript uses every key whose u8 parse is one, in sorted source
key order. The [slot-alias correction](phase-10d-script-slot-aliases.md) selects
the final successful program, replays surviving defaults, and retains a final
invalid authored String only when no program succeeded. Successful replaced
entries are shadowed; failed alternatives have invalid-program dispositions.
Keys that parse to other slots get explicit ignored source dispositions matching
Session's diagnostic. Matrix has its sixteen slot
scripts. Scripts on kinds that do not consume them are reported as source-ignored.
A malformed string gets only a declared native default/absence or the smallest
owning-object omission; never install a fabricated compiled program.

Map control Script to Control. Propose AudioScript -> AudioStereo based on its
fixed stereo source ports, independent of whether the source compiles or uses
scalar `out`. Retain original source text. Native layout/compile mismatches,
including V1 scalar-output duplication differences, remain explicit editing-only
execution diagnostics. Do not infer AudioMono from a successful parse and then
lose authored right-channel cables. Actual source/native controls must qualify
this structural-domain policy before activation.

Reserve valid logical names from source param declarations and saved knob keys
before resolving any Script/Matrix/automation knob target. Keep inactive saved
knobs in native parameter history; report their source inactivity separately.
Use the existing ScriptParameterState/history and logical destinations; compiler
ordinals and display labels never identify knobs. Duplicate/invalid declarations
remain source compile diagnostics; invalid saved keys/values get their prescribed
leaf dispositions. Frozen descriptors supply static roles, never dynamic knobs.

Explicitly distinguish these reference categories; no blanket V1 binding rule:

| Source category | Proposed native authored mapping and required control |
|---|---|
| A real output port in the same native graph | Signal; qualify source port-first lookup and retain a timing diagnostic for V1 previous-block first-sample reads versus native signal timing |
| Audio output consumed per sample | AudioSignal only with qualified concrete layout/channel; never infer it from the spelling alone |
| Static parameter read | Parameter with NormalizedDescriptor, using the layer demonstrated by actual getter/automation/override controls for that kind; Base for the fourteen statically controlled voice kinds, whose actual module getter controls exclude transient overrides and modulation offsets; SignalMonitor is included, while the separate project-loader observation omission remains explicit; other kinds/dynamic knobs require their own layer control |
| Script knob read | Logical Script parameter address after reservation, with the same explicit value/layer controls; no static-key fallback |
| Recognized descriptor without a scalar getter/native scalar projection (including sample identity or structural routing) | Named unsupported scalar-read category; preserve the Script text and emit the missing-binding diagnostic, never reinterpret identity/structure as f32 |
| Kinetic special vel/acc outputs | Named unsupported source category while their native owner is unsupported; never invent ordinary parameter normalization |
| Target in the other owned graph after voice/effect split | Explicit unsupported graph-local reference disposition; retain Script text and valid other bindings with a missing-binding compile diagnostic where native validity allows |
| Matrix parameter source requiring descriptor normalization | No direct substitution of native physical ModulationSource::Parameter; require a qualified normalization representation or report the smallest unsupported source/slot owner |

A parameter binding's normalization metadata must come from checked source
range/curve knowledge and match the selected native authoring representation.
The current component retains explicit Base/NormalizedDescriptor authored bindings
with v1_script_descriptor_normalization_unqualified diagnostics. Native descriptor
range/curve equivalence is not qualified: the existing requested-graph conformance provider refuses that authored
representation during preparation, but is not a production lowerer. Neither frozen source metadata nor a renamed
native key proves an equivalent transform. This limitation must remain explicit
until checked native normalization metadata exists.
No layer is accepted merely because its name sounds like V1's live value. A
category without a demonstrated mapping gets a named refusal/omission, not zero,
a guessed layer, a different signal point or a same-named replacement. Preserve
all other supported content. This is a boundary to qualify, not a claim that
current Core already executes NormalizedDescriptor or every authored layer.

## Field register and remaining owner rules

Use [project-source-fields.json](inventories/project-source-fields.json) and the
[state ownership ledger](inventories/state-ownership.md) as required inputs.
The register's 231 paths outside the parameter/graph registers include 35 named
gaps and 162 component addresses; field_address is
component-address evidence only. Record every source field as a checked native
transfer, named normalization/default/absence, approved field-level omission,
unknown additive field, or approved smallest-owner omission. Keep the ten
existing approved field omissions, including solo/octave_offset/canvas_size;
never recreate them as native controls. Dynamic Script and bundle fields need
additional explicit coverage outside the generated-schema register.

The gap-code policies to qualify are:

| Register gap | Conversion policy |
|---|---|
| native_envelope_10d | Existing strict 1.0/1.1 dispatch and fresh native envelope; no version guessing |
| focus_sentinel_and_fallback | Match the source ID including real zero; otherwise select V1's first source declaration or none. If that declaration is omitted, use native absence with a dependent omission, never the first retained substitute |
| script_slot_dispatch | Kind/slot dispatch above, with original ignored slots retained in the report |
| instrument_category_code | Explicit source-code mapping from actual V1 controls; preserve the documented unknown-code fallback and report it, never cast ordinals |
| hex_color_intent | Checked source color parsing into RGBA; report spelling/alpha normalization. Invalid Some uses permitted native absence with the original string reported |
| sidechain_source_tap | Source instrument -> stable Channel/PreFader, matching post-effects/pre-fader source capture; report V1 previous-callback timing separately. Missing/ambiguous targets are not replacement taps |
| legacy_allocation_floor | Capture and report all seven raw cursors; none grants native allocation authority. Build the fresh native floor solely from the central batch and source identity map |
| per_note_track_disposition | Approved vestigial per-note track omission; placement/preview owns routing, never reinterpret Note.track as lane/source identity |
| constant_track_mode | Polyphonic source mode maps to the native InstrumentTrack structure; do not turn it into instance voice-allocation mode |
| pattern_automation_owner_dispatch | Explicit target/time construction below; no tick-coordinate guess from a shared JSON path |

Retain cross-graph patch groups on the existing EditorLayoutScope::Instrument,
which already spans that instance's patch and channel inserts. Reuse the qualified
instrument-group converter; no new partition or single-graph restriction is
needed. The older 10A narrative's open-group claim predates this actual model. The
position.x/y register constraints are reconciled to that same existing instrument
scope; they do not impose a contradictory single-graph restriction.

Reject duplicate send-target ambiguity without keeping the first by position;
report all colliding send entries and preserve unrelated sends. Retain valid
native active return-send cycles with compile diagnostics rather than inheriting
the strict adapter's refusal. Keep V1 Project's absent native seed as None, with
explicit diagnostics for seeded native transforms that cannot execute yet.

## Notes, racks, Mod Grid and automation clocks

Do not silently run V1's rack migration. Preserve authored rack stages/seed values
in a derived native Note Grid, with fresh IDs and reported structural conversion.
Retain every supported stage within trusted budgets; unlike V1's MAX_NOTE_GRID_NODES
truncation, budget exhaustion fails the operation. Report the source host-salt XOR
and reseeding execution differences without overwriting native-representable
source seed requests. When a valid pooled note graph is bound, keep it active and
preserve a dormant rack as an unreferenced derived graph; report the absence of
V1's future-deletion fallback relation. When the source graph is missing, qualify
V1's actual fallback-to-rack behavior before using that derived graph. Unsupported
stages and their incident edges get explicit omissions; do not silently bridge
removed stages. Include note graph pools and Mod Grid pools, not only note rows.

Qualify Mod Grid rebuild/admission against the actual loader: invalid/cyclic
source cables that it drops get individual topology dispositions in source order,
without hidden truncation or guessed endpoints. Reuse the separate Mod Grid
Sampler profile: f32-only, exact lookup, no root-project hydration.

Host Track(None) pattern automation stays in Pattern.automation as ClipTick
relative lanes. Proposed pinned-target representation: retain source points in
an AutomationClip using ThisTarget/ClipTick, bind a derived AutomationTrack to the
concrete track/instance/channel/bus/node owner, and pair AutomationPlacements with
the source pattern placements, preserving start, repeat mode and length window.
Keep source lane identity distinct from host/placement occurrences and qualify
all Global/Instrument/Module/Track(Some) dispatch paths. Do not simply reinterpret
local ticks as SongTick. Track/project absolute lanes are used only when an
explicit placement-to-song-time law proves their positions; otherwise retain the
relative authored representation. Unplaced source curves still retain their clip.

The proposed derived automation relation must report source host-gating, overlap,
repeat and precedence differences that native authoring cannot encode; execution
remains editing-only where those laws are unavailable. It may not discard target,
point, curve or placement values that the native model can hold. Invalid curve
Exponential(-128) must follow the declared source/native invalid-leaf policy;
never introduce a new silent clamp. These pinned-target clock/owner rules require
independent semantic acceptance and actual source controls before publication.

## Protected Application import/open

Before replacing the incumbent, capture its exact OpenInstanceId, revision,
history/saved-marker state and explicit close disposition. Clean close must pass
the existing clean-state guard; a dirty/protected incumbent requires explicit
host/user discard or successful save. An outstanding gesture, stale revision,
changed saved authority, mismatched instance or failed storage/close preflight
refuses before touching runtime. Reuse SaveHost's protected replacement guard.

Reserve the new namespace against all open documents and pending imports before
conversion. Recheck under exclusive publication authority; a collision aborts the
candidate/report/allocation batch, never rewrites its IDs during publication.
Prepare all fallible content, assets, new instance/session tokens, report ownership
and lifecycle state before requesting old runtime retirement. Failure before that
point preserves the incumbent. Failed retirement publishes no new document and
reports any actual interruption. After successful retirement, commit the prepared
replacement by a no-fail state swap, with no token mint/allocation left to do.

The new file session is untitled, unsaved, dirty, with no active path or inherited
saved marker and no inherited runtime plan. Result diagnostics include conversion
losses/unqualified capabilities, editing-only compilation results and actual
post-commit notification failures. Never promise rollback for a committed result.

A pending conversion job owns its immutable source capture and asset leases.
The successful opened import session owns an immutable Arc report/capture for
inspection/export until that opened lifetime is closed/replaced; outstanding
jobs/explicit report readers keep their own ownership until release. Native saves
exclude it. Failure/cancellation drops the pending owners. Old-lifetime jobs never
retarget to the new document; source/report retention is separate from native
history/runtime asset ownership. This handler is part of this scope, not evidence
supplied merely by OpenInstanceRegistry.open_legacy_project* constructors.

## Corpus, evidence and stopping rule

The named [conversion corpus](inventories/project-conversion-corpus.json) records
all 28 V1 project inputs under assets/examples/projects and corpus/v2-reference/projects,
with exact source container/version and content hashes. The second root's ten
reference projects are required, including shared-instance tracks, Matrix, YAMS
and sends/returns/master. Discover newly bundled inputs before exit; 28 is not a
cap. Negative/synthetic source-field fixtures form a separate required matrix.

Every successful conversion must validate and round-trip native digest, identities,
metadata and exact asset closure. Every field/capability and omitted dependency
must have the prescribed explanation. Test both source versions, all source
categories and table policies, source/target ambiguity, late failure, cancellation,
namespace collision, protected stale open, runtime retirement and source/report/
asset lifetimes. Run source controls under all eight JSON feature unions and the
complete repository gate. An empty report is never audio parity evidence.

A false source claim, unsupported approximation, supported-field loss, identity/
report hole or invalid Complete-or-None boundary blocks adoption. Optional detail
does not. Independent readers review these frames; they do not author them.
