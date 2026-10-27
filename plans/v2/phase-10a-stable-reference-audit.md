# Phase 10A canonical stable-reference audit

Status: current-source stable-reference criterion accepted, 2026-10-25.
Other Phase 10A ownership/value and assigned source obligations remain open.

## Scope and falsifier

This audit follows ProjectDocument's transparent ProjectCandidate root through
every persisted carrier, its scalar leaves, declaration/reference traversal and
central copy implementation. It also follows every currently enabled canonical
development consumer to its logical identity and random-seed inputs. A canonical
reference inferred from a primitive, prefix, display name, vector position or
execution slot; an unclassified accepted reference; a missing copy rewrite; or
compacted identity before a canonical consumer blocks acceptance.

This is the stable-reference exit, not the ownership/value exit, a complete V1
converter, a shipping consumer, full S007/P07 lifecycle acceptance or Phase 10A
acceptance. V1 source identifiers are deliberately interpreted at the converter
boundary; their source syntax is not the native identity law. All eight approved
API/format scopes remain approved and integrated. This audit update introduces
no additional API or serialized shape change.

The [source inventory](inventories/canonical-reference-domains.json) pins the
initial inspected snapshot and locates its type declarations. Its source hashes
and line positions are historical navigation after subsequent qualified changes;
the later quality records pin their exact deltas and complete code inputs. AST
navigation includes helper/error/decoder types; its count is not a persisted-type count or
automatic semantic proof. Identity/newtype/native-definition macros were read
separately. The classification below, current code and executed controls supply
the argument, rather than the presence of an identifier-like string in JSON.

## Closed persisted carrier classification

Field names below are relative to the named Rust carrier. Owned declarations
and references are deliberately separate. All ordinary reference values use
the indicated opaque identity type; the document namespace qualifies them.

| Carrier | Declarations, ownership and references | Validation and copy path |
|---|---|---|
| ProjectCandidate | Allocation namespace/high-water; default_tuning:TuningId; all remaining root collections delegate to the carriers below | document::walk/validate and identity_table; copy::composite::root_intent/materialize |
| TuningDefinition / KeyboardMapping | id:TuningId is a root; mapping.id:KeyboardMappingId is owned by it; ProjectDefault is symbolic, Definition carries TuningId | tuning identity_declarations and TuningSelection; copy::tuning plus explicit per-instrument default choice |
| SampleAsset / SampleSource | id:SampleId root; pcm:AssetId and optional original_bytes:AssetId are content references; names/descriptions/path_hint are literal metadata | sampling asset validation and snapshot asset closure; copy::sampling and copied_with_identity retain exact content digests/bytes |
| SampleMap / SampleZone | map.id:SampleMapId root; zone.id:SampleZoneId owned by map; zone.sample:SampleId ordinary reference | sampling identity_declarations plus document::walk; copy::sampling remaps every zone/sample reference |
| InstrumentInstance / PatchDefinition / ChannelStrip | InstrumentId root owns PatchId and ChannelId; those own their GraphId graphs; channel.insert_order references owned graph NodeIds | document and graph walks; copy::instrument/graph and explicit authored order |
| PerformanceSettings / AudioTapOwner | Definition tuning references TuningId; sidechain references ChannelId or BusId; ProjectDefault remains explicit symbolic intent | document reference validation; copy::model explicit tuning/sidechain policies and typed reference bindings |
| GraphDefinition / GraphNode / GraphEdge | GraphId, owned NodeId/EdgeId; endpoints/output carry NodeId plus semantic PortKey | graph walk checks exact graph ownership; copy::graph remaps endpoints/output; child nodes cannot masquerade as graph roots |
| NodeDefinition | Script owns ScriptStateId; Sampler references SampleMapId; ModMatrix delegates below; other eighteen reference-free kinds are scalar data | exhaustive enum match in graph walk/copy; sixteen native definitions use PlainNativeValue, Oscillator/Amplifier use explicit field classification |
| ScriptDefinition | state:ScriptStateId owned by its actual NodeId; parameter_state and bindings delegate below; source/domain/version are data | graph/mod_matrix walks and Script floor handling; with_copied_state remaps global state and binding targets, retains local state/history |
| ScriptParameterState / ScriptParameterHistory | ScriptParameterId is owner-local, including zero; history.next/entries and sparse values remain in that owner's separate namespace | checked history/value constructors and concrete owner checks; local IDs/history/value bits copy unchanged |
| ScriptBindingTable / ScriptBindingTarget | Signal/AudioSignal carry NodeId; Native parameter address carries NodeId+ParameterKey; Script address carries NodeId+local ScriptParameterId; Constant has no reference | all retained targets validate in the actual containing DSP graph, including hidden children and unused bindings; remap_targets rewrites explicit NodeIds |
| ModMatrixDefinition / ControlScriptNode | signal source/destination parameter addresses carry NodeId; each child NodeId is owned by the matrix's NodeId and owns ScriptStateId | mod_matrix walk/rewrite visits all sixteen cells including disabled/unused data; ordinary and owned callbacks remain separate |
| InstrumentTrack / AutomationTrack | TrackId root; optional InstrumentId binding; send.target:BusId; optional explicit TargetOwner; lanes owned by track | document walk and structure/parameter checks; copy::timeline retains explicit bindings and rewrites typed targets/sends |
| ProjectAutomationLane / TrackAutomationLane | AutomationLaneId root or track-owned; AbsoluteTarget carries TargetOwner; ThisTarget borrows an automation track's explicit owner | automation::TargetOwner walk, contextual parameter validation; copy::timeline copies owners deliberately, never guesses one |
| TargetOwner / ParameterSelector | TrackId, ChannelId, InstrumentId, PatchId, BusId or NodeId; Native(ParameterKey) and Script(ScriptParameterId) are disjoint | target kind/role checks precede parameter checks; nine selector families validate explicit Script history and preserve permitted unbound editing intent |
| Pattern / Note | PatternId root owns NoteIds; note_order is owned NoteId references; pattern/note note_graph references GraphId with Note Grid role | patterns walk/structure and note validation; copy::timeline::relative copies all note fields/order and binds external graph references explicitly |
| NodeBindingSlot / ClipLane / RelativeTarget | owned NodeBindingSlotId and AutomationLaneId; Node target references its source-owned slot; other relative variants carry fixed roles or a local selector | timeline::walk_relative requires exact source owner; relative copy remaps slots while preserving relative intent |
| AutomationClip | ClipId root owns its slots and lanes; it contains no concrete track/instrument dependency | timeline validation; central relative copy uses the same slot/lane rules as patterns |
| PatternPlacement / AutomationPlacement | PlacementId root references PatternId or ClipId and TrackId; bindings carry source-owned NodeBindingSlotId and optional concrete NodeId | timeline walk plus role/parameter resolution; central placement copy binds source/track/node refs explicitly; no replacement node is found by label/order |
| NoteGrid / NoteGridNode / NoteGridEdge | GraphId root owns NodeId/EdgeId; from/to/output reference its own nodes; NoteInput control is a semantic PortKey | note_grid walk/analysis and graph-role checks; copy::note_grid remaps endpoints/output and explicitly classifies every configuration |
| ModGridDefinition / ModGridNode / ModGridEdge | GraphId root owns NodeId/EdgeId; hosted Script owns ScriptStateId; Matrix owns real child Script nodes/states; assigned_tracks:TrackId; Sampler map:SampleMapId; taps reference TrackId/ChannelId/BusId; absolute targets delegate TargetOwner | mod_grid local/root checks and copy::mod_grid; separate module roles and borrowed Script binding views enforce local Matrix/Script references; root/nested history visitors retain floors; Audio Script and unsupported relative forms refuse |
| EditorMetadata / GraphLayout | focused_instrument:InstrumentId; note_lanes.note:NoteId; EditorLayoutId root references GraphId or InstrumentId scope | editor walk validates allowed graphs and unique covered surfaces; copy::editor remaps scopes/focus/note refs without persisting transient selection |
| ModuleGroup / NodeLayout / ExposedPort | GroupId owned by layout; members, node layouts and exposed ports reference NodeIds within allowed scope graphs; labels and PortKey remain distinct | editor_node_reference validates the scope; associated_layout/exposed_port copy rewrites IDs and retains authored labels/geometry/order |
| Transport / Section | section.id:SectionId root; tempo/meter changes and loop bounds are typed musical coordinates, not entity references | transport walk/structure and copy::transport; no transport cursor or execution note handle is persisted |

Every other reachable field is a typed musical/numeric/choice value, a fixed
schema role or literal text. The relevant scalar surfaces are values.rs,
native.rs/native::values, note_grid configurations, notes.rs, sampling settings,
tuning scale/degree data and transport/editor quantities. PlainNativeValue is
a closed whitelist: a persistent ID cannot enter the native scalar-copy macro
without an explicit new classification. Other copy carriers use exhaustive
destructuring/enum matches. This establishes the current source classification;
a future model change requires renewed review, not automatic acceptance from an
old fixture or inventory fingerprint.

ScaleDegree denotes a mathematical musical degree in the explicitly ordered
scale, not identity inferred from a collection slot. MIDI channel/controller,
fixed mixer/MSEG inputs, ModMatrixPosition, voice-lane presentation and enum
choices likewise have their own declared domains. Generic MappingId is reserved
by the allocator and has no current persisted carrier; SampleMapId and
KeyboardMappingId identify the mappings that actually exist.

## Names, local IDs, content and execution addresses

ScriptModuleSelector's module/member strings and ScriptModuleInstance are lexical
query tokens. resolve_compiled_modules searches only the checked explicit
binding table and returns its typed target; it never searches project nodes by
type prefix, module instance number or display label. Copy preserves the query
and rewrites that target. Native ParameterKey and PortKey are fixed semantic
descriptor/interface keys; user display labels are separate fields. Dynamic
Script targets require retained owner-local IDs and cannot fall back to a name.

AssetId is a content digest, not an entity ordinal or file path. The immutable
asset bank checks encoding/shape and leases by that digest. Sample path hints,
Scala/KBM source text, source code and descriptive strings grant no identity or
I/O authority. ProjectSeed and note-local salts are musical values. JSON numeric
identity input, zero global ordinals and malformed namespace/ordinal text refuse.

Central copy constructs one source-qualified injective identity plan from a
captured validated snapshot. owned references use that plan; same-document
external references retain validated targets; cross-document external references
require typed explicit bindings or an explicitly permitted omission/default
choice. Usage auditing rejects unused choices. prepare_copy materializes the
complete candidate, verifies the exact identity delta, admits assets/resources
and prepares against the captured destination revision before commit. Independent
copy reuses the same materializer, selects the entire census and mints its final
instance only after admission. Namespace exclusions remain privileged Application
input as documented; these preparation primitives are not the future 10B facade.

## Current canonical consumer and seed trace

Normal/build dependency guards keep the canonical model free of Sound Core,
V1 engine and GUI ownership. Core-facing canonical consumers are nonshipping
conformance adapters named by crate_boundary.rs; legacy V1 lowering is a separate
input boundary. The name guard itself proves direct imports, not reachability.
The actual attached integration modules and their constructors were inspected.

| Consumer | Full input and resolution law | Seed/execution-address separation |
|---|---|---|
| Project note transformations and Note Script | occurrence.rs retains namespace, placement/pattern, pass coordinates, authored/generated origin and complete emission path; source/exact admission uses the complete logical key | note_random.rs hashes full typed inputs under explicit domains and project seed; ScriptEvent includes its declared pass law; a VM draw hash is never used as logical identity |
| Saved root/hidden Control and Audio Script probes | document.rs compile_saved_script_probe, saved_logical_parameter_sources and saved_graph_logical_bindings restore actual ScriptStateId, local history/values and explicit binding targets | Core CanonicalScriptIdentity carries full namespace+u64 node+state; project seed is explicit; ScriptProgram::seed uses that canonical branch before experimental compact-node seeding; voice selection is mixed separately |
| Canonical Script/LFO graph adapter | saved_graph_logical_bindings builds an explicit NodeId-to-CoreNode table, checks complete/unique associations and uses LogicalNodeMap for actual binding/parameter resolution | compact associations may change without changing canonical seeds; only deterministic nonrandom LFO forms are enabled; random/retrigger/sync/unqualified kinds refuse |
| Owned-patch/source/effect/modulation adapter | owned_patch.rs and its attached modules find authored nodes/assets/tuning by typed IDs in one capture; every active authored IR node receives full LogicalNodeIdentity; derived stages use typed full-owner DerivedNodeIdentity | Core node/map/parameter addresses are temporary checked associations, never persisted IDs; supported nonrandom native kinds need no invented seed; unsupported random/native/voice capabilities retain explicit refusal |
| Sampler resource bridge | sampler_core_bridge resolves SampleMapId, SampleId and AssetId only in the captured root/bank; its synthetic-player probe is separate from the actual owned-patch path | SampleRef/SampleMapRef are admitted prepared resource addresses; they never replace canonical references or namespace; no sampler random seed is invented |

Core logical.rs preserves all sixteen namespace bytes and the full positive
u64 node ordinal. derived.rs separates typed graph/patch/instrument/track/channel/
bus owners and derived roles; it does not invent persistent IDs for compiler
stages. LogicalNodeMap validates installed associations and Script canonical
identity before resolving signals/parameters. CanonicalScriptIdentity::seed
mixes project seed, both namespace words, complete node ordinal and state ID;
ScriptSeed::for_voice adds the voice coordinate. The compact-node experimental
seed branch remains available for experimental consumers and is not selected
by canonical programs. Canonical Note programs refuse the Control/Audio entry
point and require the authored occurrence law.

## Executed controls and evidence reuse

The [joined copy record](reviews/phase-10a-reference-copy-quality-results.json)
contains the current complete 42-command gate and frozen Rust inputs. This audit
changes no Rust. Reuse requires checking every recorded source hash against
the actual worktree, not assuming that a prior green run covers new source.

- The joined current-root copy/import tests cover 318 declarations, 303 reference
  positions and 606 missing/wrong-kind mutations, exact literal/local-ID retention,
  real publication, assets, strict reload and relative Script lookup.
- document.rs also executes missing/wrong-owner graph/timeline/editor controls,
  explicit optional absence, source-qualified copy custody, missing/unused
  external bindings, allocation/namespace failures and old-capture controls.
  The nine-family parameter_reference_audit normal consumer covers active and
  retired local IDs, explicit later binding, wrong-owner history and old shape
  refusal without enabling an engine dependency.
- Core's canonical_full_width_seed_and_voice_golden and experimental_seed_golden
  controls distinguish full namespace/node/state/voice inputs and preserve the
  experimental branch. The actual saved graph tests vary compact addresses,
  reorder/reload source graphs, retain retired IDs and render real bindings.
- Project tests exercise complete logical note occurrences, namespace changes,
  high ordinals, explicit project-seed requirement, note-random domain/pass laws
  and old captures. Owned-patch tests inspect actual high-ID/namespace metadata,
  shared-instance occurrence identity and derived-stage ownership during audio.

Hashing full inputs for a random draw is permitted by PID-INV-005; it does not
compact the identity used for equality, binding or admission. Independent copies
intentionally get new namespace/IDs and may sound different. This audit makes
no V1 random-stream or full-performance fidelity claim.

## Acceptance stopping rule

A missing accepted carrier/field/consumer, implicit identity fallback, copied
reference hole or false seed assertion blocks the reference conclusion. Review
the full declared source boundary and actual command evidence before changing
the master checkbox. The established fresh-context same-family branch-only
waiver applies while a qualifying different-family reader is unavailable; it
cannot qualify main merge or release. Other 10A exits and assigned Work/S007/P07
remain binding regardless of this reference result.


## Recorded acceptance

The [verification record](reviews/phase-10a-stable-reference-quality-results.json)
retains the exact source inventory, 207 unchanged Rust inputs, explicit reuse of
42 passing repository/conformance/focused commands, the local evidence/docs gate
and 52 unit controls. The fresh source/consumer read found no consequential defect
and verified all 81 inventory fingerprints and relevant executed test logs under
the documented branch-only waiver. The master reference checkbox is accepted
for this source: seven exits are checked and ownership/value coverage remains
open. Full Work/S007/P07 and whole-phase acceptance are not inferred.

## Fresh-opening producer follow-up

The supported V1 source-opening entry adds no canonical field, identity kind,
reference carrier or consumer seed rule. It mints a fresh excluded namespace,
allocates a typed empty master/tuning foundation and reuses the checked source
joins, then validates the entire candidate before opening at revision zero.
Source cursors remain historical data. Its independent-copy test exercises the
result using the existing central rewrite kernel.

The source inventory now also pins the changed source-opening producer/receipt
and oracle files; the development-consumer guard fingerprint is refreshed. The
original 27 model sources and central copy/seed paths are unchanged. The original
acceptance record describes its captured source; this new producer and its
capability-free receipts passed the focused source-opening review and current
repository gate, recorded in the [fresh-opening verification record](reviews/phase-10a-fresh-project-open-quality-results.json). Neither new callback nor result may expose the staging owner,
revision, snapshot or preparation capability. This follow-up does not promote
remaining ownership/value or S007/P07 acceptance.

## Fresh source consumer follow-up

The [fresh source/audio frame](phase-10a-fresh-source-audio.md) changes only the
three pinned non-shipping consumer witnesses. It constructs module contexts from
typed source bindings and determines graph lookup policy through typed instrument
membership. The source inventory refreshes those three fingerprints; all
canonical model, central copy and production logical identity/seed sources remain
unchanged. The focused source/evidence read and targeted gate qualify this
consumer extension in its [verification record](reviews/phase-10a-fresh-source-audio-quality-results.json);
earlier captured gate hashes remain historical evidence.

## Subsequent Mod Grid reference qualification

The [Script/Matrix data adapter](phase-10a-mod-grid-reference-import.md) extends
this current-source census without changing existing serialized shapes. Four
native controls and four actual V1 source controls qualify local root/nested
references, state/copy ownership, retained history and inactive Script values.
All 329 document controls pass, including unchanged external NodeRole refusals;
the exact-code complete gate passes all 45 commands. The
[quality record](reviews/phase-10a-mod-grid-reference-import-quality-results.json)
records the bounded extension's fresh Claude independent review and historical
waivers for earlier reads. These are reference/data claims;
actual Mod Grid execution and whole Phase 10A acceptance remain open.
