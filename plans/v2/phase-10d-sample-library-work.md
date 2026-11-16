# Best-effort V1 sample library conversion

Status: Component qualified by the [quality receipt](reviews/phase-10d-sample-library-quality-results.json)
and [focused implementation read](reviews/phase-10d-sample-library-focused-review.txt).
The [initial implementation read](reviews/phase-10d-sample-library-implementation-review.txt)
required source-sequence, report-presence, admission-order and leaf-diagnostic repairs.
The [final design read](reviews/phase-10d-sample-library-design-final.txt) accepted
the prior source-policy/STATE-0056 reconciliation after the initial and focused
consultations. No review waiver is used.

The full original 10D work and exit gate remain required. No archive I/O,
Sampler-node conversion, publication, recovery or phase exit is claimed here.

## Contract and falsifiers

Convert every unique supported valid WAV library member, including unreferenced
metadata-free members, into owned native Samples and canonical assets. Use the
qualified SourceCapture, SampleMappings and prepared decoded-sample witness.
Return a complete staged library, classified source bindings, allocation batch
and immutable report trace, or fail the operation. Publish nothing.

A lost valid native value, guessed identity, same-name byte substitution,
unreported repair/omission, alias winner, altered PCM, dangling binding, budget
bypass, retained native asset pin in a report or partial publication falsifies
this component. Actual V1 controls qualify stated source laws and differences;
they do not establish an importer-wide Faithful verdict.

## Source census and identities

The capture supplies the qualified primary version, complete inventory, ordinals
and lexical JSON. Census WAV IDs through LegacyWaveKey independently of metadata.
All filename aliases for one ID are InvalidAsset omissions, even with equal bytes;
resolve dependents as Omitted. Do not use the strict planner's last-wins filename
selection. Safe unrecognized members/directories get UnsupportedKind omissions.
Never read an external path or infer one from a member/display name.

Allocate retained Samples by ascending numeric source ID from the caller's central
owned AllocationBatch. Source numbers never become native ordinals. Equal PCM
assets may deduplicate; Sample entities remain distinct. Build the same qualified
SampleMappings consumed by the report and later metadata/Sampler reference traces.
No complete library result or candidate is returned after a fatal failure.

## Actual V1 metadata and deliberate structural repair

V1 deserializes the entire optional BundleMetadata and calls .ok(). Any invalid
row or required field rejects the whole file, and every WAV then uses imported
constructor defaults. Only a wholly valid file gets the last-foreign-ID lookup
law. V1's loader never applies metadata sample_rate/channels/frame_count, even
when they disagree with the WAV. These are observed source facts, not the new
importer's desired malformed-input policy.

The best-effort importer deliberately salvages otherwise valid metadata leaves
instead of throwing away the complete table. Determine whether the original file
would pass V1's typed decoder, under the frozen source schema; record a single
Document-owned v1_metadata_table_repair unqualified diagnostic at metadata root
when it would not. Every native-mapped leaf of a selected row in such a table
receives source_repair normalization, including null, missing and default-equal
values; it never claims Exact or SourceDefault solely for that salvage. V4 allows
this tag on a missing JSON member with an existing object parent; missing archive
members retain V3's default/absence-only rules. Source constructor-only fields
with no metadata counterpart retain their separate constructor-default treatment.
Preserve the raw authored value where native construction permits it. Type/numeric/setter changes receive
their separate diagnostics as well. This expressly reports the difference from
V1 instead of describing salvaged values as V1-applied values.

Absent metadata uses the actual source constructor defaults. A root or row that
is neither an object nor a struct sequence, or a missing/non-array samples member,
is an omitted optional metadata container/row with InvalidValue; WAV assets still use no-metadata defaults.
A missing/invalid positive u64 id omits that row as InvalidIdentity without guessing
its WAV. Valid ID rows remain eligible for per-leaf repair despite other defects.
V1's derived struct decoder also accepts positional sequences: a one-element
metadata root, eight-element sample row in declared field order, two-element crop
and three-element loop. Preserve those supported forms with their actual numeric
source coordinates. Exact sequence arity participates in whole-table validity;
partial or excess sequences follow the declared salvage/report policy. A missing
sequence element has no object-member absence witness: attribute its repair to
the existing smallest sequence owner rather than inventing a missing coordinate.

Unknown additive fields retain their exact paths/original values. Leaf validity
uses the frozen V1 JSON field types, checked per leaf: strings remain strings,
id is an integer u64 (including zero in V1 typing), root_note is null or an integer u8, and region frame
members are nonnegative integer u64 under the qualified 64-bit V1 wire meaning.
Reject decimal/exponent forms and numeric strings where that source integer
field rejects them; do not coerce 5.0, 1e2 or "60". Malformed/duplicate-key/non-UTF-8
metadata refuses capture/import under ADR-0102. V1 also fails on a UTF-8 read
error, but silently discards malformed JSON; it can ignore duplicate unknown
keys or reject duplicate recognized keys. The importer refuses every duplicate
key regardless of V1's treatment. Valid JSON with typed defects follows the explicitly tagged salvage
policy above.

A metadata id is a foreign reference, not an owned library declaration. The
best-effort repaired table explicitly selects the last valid-ID row in source
array order; this agrees with V1 only for wholly valid tables. Earlier rows are
source_shadowed omissions of the whole row, including original JSON. They are
never projected into hypothetical native assignments and cannot invalidate the
chosen resource. Thus no invented before_json is needed. Present metadata
references without a retained WAV get MissingAsset or the classified resource
omission; missing rows create no placeholder sound.

sample_rate/channels/frame_count are known source-unused informational fields.
Report every present one as source_ignored, whether matching, conflicting or
ill-typed. Their absence needs no invented field/default: the WAV is authoritative
and the decoded_sample witness binds its actual physical shape and PCM. Wrong
informational values do not make the asset mismatched and never drop playable
audio. A real missing/corrupt/ambiguous/invalid-WAV resource still follows ADR-0102's
asset-owner/dependent omission rule. This distinguishes ignored metadata from a
source that actually identifies/consumes an external resource.

## Native seed and metadata leaves

Declare the existing typed imported-sample construction seed as the fallback for
this conversion: name imported, empty description, root_key/crop/loop_region None,
Imported { path_hint: None }, original bytes retained, physical PCM from the WAV.
It is obtained from LegacyBundleMetadata::absent().prepare_sample; it is not a new
Serde default or reinterpretation of a native file. Missing required name uses
this declared native seed; invalid present leaves use the seed before absence.
Missing optional fields use source None only when the source table is wholly
valid; structural repairs are tagged as such rather than V1 source defaults.

Preserve valid strings, including empty strings. A u8 root_note uses the actual
MidiNote::new law (above 127 becomes 127), with source-type numeric evidence when
needed. Other invalid root values use declared native None. Null remains None;
when salvaged from a V1-rejected table its interpretation is source_repair.

Crop/loop use u64 frame coordinates with exclusive ends. Preserve a valid native
raw region first. A crossfade longer than its loop remains valid authored native
metadata: preserve it, and do not silently activate a new rendering effect.
Unknown nested fields are separate omissions. Missing/invalid required region
members default the smallest optional region owner to None, not the sample.
When that owner is None, diagnostics for known child leaves target the actual
nullable crop/loop owner field, never nonexistent native start/end/crossfade
children. Source coordinates stay exact; source_repair describes the selected
owner repair, not a surviving child value.

When raw region data cannot satisfy native source bounds or the crop/loop joint
invariant, apply the frozen V1 SamplePlayer::new boundary law before fallback:

1. Resolve crop: start stays unchanged; end is min(source end, physical frames).
   Keep a native-valid raw crop unchanged. Use the source-bounded replacement
   only when raw crop is invalid and that replacement is a valid nonempty region;
   otherwise use the declared None default. Never clamp crop start or invent a
   positive interval.
2. Resolve loop against the resulting effective crop, or the whole physical
   interval when crop is None. Keep a valid raw loop unchanged. Otherwise apply
   start=max(source start,crop start), end=min(source end,crop end). Keep that
   replacement only if nonempty and native-valid; otherwise default loop to None.
   Preserve crossfade duration on every retained loop.

This is the actual source law applied when raw native preservation fails, not a
claim that the native constructor picks an arbitrary crop winner. If crop itself
needed fallback, loop resolution uses that valid resulting native context; report
the repair and any behavioral difference. Do not reproduce V1 invalid-window
panics. These defaults are retained authoring intent; no zone/playback execution
is activated by retaining them. Later Sampler adaptation owns execution gates.
Source-bound repairs use normalized/source_setter with policy
v1_sample_player_region_bounds_v1 and evidence None: frame counts are u64 and
binary32 NumericEvidence must not round them. Defaulted owners separately use
native_default and the imported-sample fallback policy. Playback.rs is explicitly
required in frozen provenance (it is already included by the sampler inventory).

## Additional report format 4

Keep report V1/V2/V3 and native format 2 meanings unchanged. Select new_v4 with
V3's header, source/member rules, logical Script and decoded-sample witnesses.
V4 additionally permits source_repair at missing JSON object members (never
fabricated missing archive members). Its only additional wire tags are:

- normalized reason source_repair, with a named policy, for retained values whose
  structural interpretation deliberately bypasses V1's whole-table rejection;
- omitted reason source_ignored for fields the qualified source loader does not
  consume, and source_shadowed for earlier foreign-reference metadata rows.

Older profiles refuse these tags before emission. There is no new sample_shape
or source_sequence_order destination/reason: V3 evidence does not contain a
PcmShape, native snapshots expose only PCM AssetIds, and shadowed rows never
became native assignments. V2 source_key_order retains its parameter-BTreeMap
meaning. This avoids both invented physical projections and invented before values.

Each retained Sample gets its prepared decoded row and same-source Sample-owned
pcm_decoding disclaimer. Selected metadata IDs map to the same Sample. An `exact` identity row is the
producer's declared identity mapping under the existing report contract, not
JSON-number equality or reuse of a source ordinal (see
[report semantics](phase-10d-report-export.md)). Structural repair of that mapping
likewise does not claim that the source integer becomes a native allocation. Name and
default rows resolve actual native snapshot fields by stable SampleId after
canonicalization; source array positions identify only source coordinates.
Check each complete expected Sample record and PCM/original IDs against the
candidate before emitting any trace. Any mismatch/emission failure poisons the
report. Trace holds source/scalar diagnostics, not native assets or authority.

## Resource limits and corruption precedence

Trusted limits bound metadata rows, per-WAV source bytes/PCM allocation, total
PCM construction/work bytes and retained assets. Process WAVs by ascending numeric
source ID; for ambiguous IDs report all names in exact-key order without decoding.
Enforce per-WAV source-byte admission before header parsing: even garbage beyond
that trusted input limit is a fatal budget refusal, not a free corruption skip.
Before charging PCM work or
allocating, inspect the pinned Hound header and verify that its declared data
chunk physically fits in the captured member. Hound len derives from declared
chunk length; it is not proof the samples exist. The reader's underlying Cursor
position is the data start, whose preceding data header gives the original byte
length, including container padding width. Do not infer that width solely from
valid bits_per_sample (24 valid bits may occupy 32-bit containers).

A header/data extent already provably corrupt is InvalidAsset and consumes no
PCM construction grant. It cannot exhaust the project merely by claiming absent
sample bytes. Unsupported headers, empty/partial frames and invalid physical
shapes are likewise asset omissions before construction. Native-invalid empty
or non-finite PCM and zero source rate can be accepted by V1 but cannot enter
native assets; their omissions are intentional, reported differences. Partial
inter-channel frames already fail Hound/V1, rather than being a native-only
rejection. Do not claim channel counts above two are invalid native storage:
the canonical physical shape can retain them even when a renderer is unavailable. Quotes use checked
count*4+24 canonical PCM bytes and must agree with the later decoder's actual
shape/size. The physical-span check/quote is header inspection, not another full
sample decode.

For a structurally plausible physically complete payload, check remaining trusted
budgets and charge the admitted work before allocation. Exhaustion then aborts
the job, even if later sample decoding might reveal corruption/non-finite data:
that work has not yet been performed and cannot be admitted outside the budget.
A later corrupt stream is omitted without refunding its admitted work grant;
subsequent work can still hit the explicit total limit. Allocation/arithmetic or
quote/decoder inconsistencies are fatal, not missing-asset substitutions. Decode
samples once, prepare evidence, and stage PCM/original assets atomically.

## Verification and stopping rule

Freeze bundle.rs and all used source definitions. Actual V1 bundle controls must
show whole-file rejection, last-ID order only for valid tables, ignored metadata
shape, root-note construction, crop/loop boundary behavior, PCM edge numerics and
filename alias overwrite order. The new importer intentionally differs for typed metadata repair, malformed-JSON
refusal, alias refusal and native-invalid empty/non-finite/zero-rate asset rejection;
its tests assert those differences explicitly.
No normal application/V1 engine/module dependency is introduced.

Exercise both source versions, Echoing's nine WAVs, absent/malformed/additive and
shadowed metadata, unsupported/info-only shape claims, region clamps/defaults,
oversized crossfade, large source IDs, no JSON reference, aliases and dependent
omissions. Test forged/truncated huge data chunks alongside a valid WAV before
and after the corrupt member; valid over-budget complete data must fail instead.
Check source/native lifetimes, exact report tags/budgets, V1/V2/V3 goldens, all
JSON feature unions, whole-candidate asset closure and native round trips. Later
execution consumers retain their renderer-rate and application publication gates.

A false claim, silent loss/retargeting, invalid native output, budget escape or
unfillable contract hole blocks acceptance; optional detail does not. A focused
independent design reread precedes implementation of the repaired policies.
Final stable code needs independent semantic review and the complete repo gate.
