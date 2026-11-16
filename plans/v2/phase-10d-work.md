# Phase 10D implementation and qualification

Status: Active, authorized by the maintainer's request to implement 10D on 2026-11-06.
The complete [master-plan gate](master-plan.md#phase-10d-project-format-v2-assets-and-conversion)
defines completion. This work record does not narrow that gate or claim phase exit.

## Contract and falsifier

Implement the accepted [FORMAT contract](specs/spec-project-format-envelope.md)
and [ADR-0102 import policy](decisions/ADR-0102-best-effort-v1-project-import.md).
Wrong-version interpretation, silent native loss, dangling references, unreported
conversion loss, stale recovery supersession/deletion, or a false clean state for
an active file replaced without confirmed durability falsifies the implementation. Compilation or a JSON-only
round trip cannot establish container, recovery, conversion or platform behavior.

Existing accepted envelope/asset rules are implementation inputs, not new design
choices. A new recovery sidecar contract needs a concrete reviewed decision before
adoption. New shipping dependency edges require the repository's specific approval.

## Delivery sequence

1. Strict envelope dispatch and semantic digest over the closed canonical model.
   Check duplicate/unknown/missing/null fields, versions before model decode,
   canonical manifest paths/order, exact referenced asset closure, identity and
   metadata round trips, and formatting-independent digest behavior.
2. Bounded ZIP reader/writer and trusted read profiles. Check exact entry sets,
   DEFLATE, fixed metadata, traversal/alias/duplicate refusal, streaming limits,
   checked PCM sizes and source identity at two renderer rates. Preserve original
   bytes and keep all decoding off the audio thread.
3. Atomic filesystem saves and concrete versioned recovery association records.
   Resolve the current SaveBackend assumption that every error preserves old bytes:
   post-replacement sync failure needs an explicit outcome with no saved-marker
   advancement. Qualify P10C-R003 with crash/reopen, failed cleanup, repeated states,
   stale-head and stale-delete tests. Durable ordering must not use timestamps,
   transient host capabilities, an ID log or a hidden close/discard checkpoint.
4. Native load/recovery handlers through Application authority. Test protected
   lifetime replacement, failure preservation and editing-only opens under
   APP-INV-005. Recovery support remains disabled until step 3 qualifies it.
5. Standalone best-effort V1 project converter. Pin the current V1 catalogue and
   qualify its defaults, value interpretation/setter laws, choices and ports using
   development-only V1 controls. Transfer every supported field; retain immutable
   source/report data, report every normalization/omission/unqualified behavior,
   and publish one fresh untitled unsaved document or none. No shipping V1 engine
   or module dependency is introduced.
6. Align closed versioned standalone native patch/template envelopes with canonical
   types. Round-trip and compile every built-in patch/group template, sample
   map/zone and tuning, or record an intentional named exclusion. Preserve the
   separate strict V1 patch/template import policy.
7. Convert every bundled project, update examples/schema fixtures, exercise the
   full source-field/capability matrix and verify report inspection/export.
   Check portable provenance/redaction and embedded/external asset behavior,
   history/recovery/runtime/job asset retention and orphan collection.
8. Run the complete repository gate and independent uncommitted review, repair
   findings under PROCESS, and audit every original work/exit clause. P05-R002's
   observation/digest obligation and P10C-R003 must have actual executable evidence.

## Verification and review

Persistence changes use the core gate; feature/dependency/build changes and phase
exit use the complete repository gate. All required commands remain those in
[AGENTS.md](../../AGENTS.md). The independent reader is a fresh Claude Code process
using the read-only inline invocation prescribed there, with MCP and delegation
disabled. Read and report findings before repairs. A contract hole, false claim
or correctness defect blocks acceptance; optional implementation detail does not.

Initial envelope checks live in
[`tests/format.rs`](../../crates/synth_project_v2/tests/format.rs).
They do not qualify ZIP I/O, native recovery, conversion or phase exit.

The save outcome candidate adds `ProjectWriteOutcome` to the experimental backend
API. An ordinary error still means no replacement; `ReplacedWithoutDurability`
reports the actual destination and error after replacement. Application leaves
the active path, historical saved marker and recovery cleanup unchanged on that
outcome. If the target aliases the active file, it invalidates that marker's
authority for dirty/clean-close decisions until a successful save or explicit
validated load. Undo cannot make the old marker current again.
The injected outcome test covers Save, Save As and Export Copy, including actual
new test-backend bytes and a subsequent explicit successful save. The existing
filesystem development fixture adopts the outcome API without becoming a native
codec or evidence of platform crash durability. Concrete recovery writes retain
their existing fail-before-replacement contract until their durable head protocol
is designed and qualified.

On the initial `c90bae1c` source, an ad hoc normal-dependency probe compares direct envelope/digest serialization
with default Serde JSON features, `preserve_order`, `arbitrary_precision`, and
both. All four produce identical bytes/digest for a document containing a
nonexact binary32 glide value. Default and `preserve_order` also round-trip.
The arbitrary-precision builds refuse an existing internally tagged tuning cents
value at `tunings[0].scale.degrees[0]`; the preexisting canonical JSON admission
path reproduces the same refusal. That historical slice did not qualify arbitrary-precision
reader support and is not successful round-trip evidence. The limitation is now
repaired and separately qualified in the [tagged reader](#tagged-tuning-numeric-reader);
the old probe is retained unchanged and remains no evidence of native phase exit.

## Reading the implementation record

The implementation entries below record successive checkpoints. Counts, pending
consumers and verification statements describe the checkpoint where they were
written; later checkpoints supersede them. They are not simultaneous current
status claims. The full master-plan scope and delivery sequence above remain
active. The latest native Matrix component sections describe the current draft.

## Initial slice review record

The independent read-only Claude Code
[initial envelope read](reviews/phase-10d-envelope-review.txt) caught positional
array admission; its [focused read](reviews/phase-10d-envelope-focused-review.txt)
checked strict dispatch, typed paths and limits. The
[numeric serialization read](reviews/phase-10d-envelope-final-review.txt) caught
feature-dependent Value conversion. The
[combined persistence read](reviews/phase-10d-initial-persistence-review.txt)
accepted direct serialization and caught false clean state after Undo following
a replaced-but-unsynced active file. The
[marker reread](reviews/phase-10d-marker-focused-review.txt) finds no blocking
defects after explicit validity fencing. Its optional FORMAT wording clarification
now names manual Save/Save As and excludes Export Copy/autosave explicitly.

All reads disable MCP, shell, slash commands and delegation. Non-Unix directory
durability remains unqualified by the development fixture; the native filesystem
adapter and its platform tests remain due. Keeping the cause in both Display and
Error::source follows the existing error-reporting pattern and is not a blocker.

The [initial quality receipt](reviews/phase-10d-initial-quality-results.json)
records all 32 complete-repository gate commands plus the independent serialization
consumer test passing on unchanged final Rust hashes. The targeted envelope suite
has 13 passing tests, and all 27 save-host tests pass. The
[feature probe receipt](reviews/phase-10d-serde-feature-probe.json) preserves its
source, configurations, equal output hashes and explicit read limitations.
Subsequent documentation-only receipt/status updates receive the fast documentation
gate and author diff audit. This qualifies the initial slice only; P10C-R003 and
every remaining master-plan 10D work/exit item remain due.

## Bounded member admission

Implemented and qualified as a decoded-member component. The
[quality receipt](reviews/phase-10d-member-admission-quality-results.json) records
all 32 complete-repository commands plus the standalone serialization-consumer
test passing on unchanged final Rust hashes. The 16 member-admission tests, 13
existing envelope tests and seven canonical asset controls pass.
This slice implements FORMAT-INV-005's trusted host profile and decoded-member
admission without adding the pending ZIP dependency. It is not archive structure,
DEFLATE, central-directory, filesystem or native recovery qualification.

`FormatReadLimits` owns the specified initial maxima. Envelope dispatch, manifest
admission, asset validation and encoding require that profile. Manifest records
are admitted incrementally before their owned collection grows: entry count,
per-asset length, checked aggregate decoded bytes and canonical ID order must fit.
The source JSON byte/depth preflight still precedes typed document parsing.

`FormatReadBudget` shares entry/decoded-byte quotas across JSON and asset members.
It checks declared sizes and contiguous-buffer addressability before reading or
reserving buffers. Lengths beyond `isize::MAX` are refused even when they fit
`usize`; a platform cannot allocate such a `Vec<u8>`. PCM header parsing reuses
the existing canonical parser; rate, channels,
checked frame products and exact declared size must pass after at most 24 bytes,
before payload buffering. Incremental buffers use fallible geometric reservation
bounded by the admitted member length. Successful asset conversion requires exact
capacity before `into_boxed_slice`, avoiding an infallible shrink allocation.

Exact-length reads include one EOF probe: extra data is refused after at most one
additional decoded member byte, never admitted or appended. Short reads, I/O/UTF-8 errors,
limits and invalid asset data poison the operation. A caller must start an explicit
new operation rather than continue publishing a partial package. Asset errors
retain the affected digest identity, including manifest and owned-bank limit
refusals once the identity is known. Impossible `Read` return counts are refused
before buffer indexing. Header and payload truncation share the typed length
diagnostic. Profile entry limits and running remaining-entry counts use distinct
newtypes. Canonical constructors still validate every
finite sample bit and the claimed source digest before returning an asset.

Falsifiers: a forged length bypasses a trusted limit; an over-budget member reads
source data or reserves its payload; invalid PCM metadata reads beyond its header;
size arithmetic wraps; corrupt bytes enter a validated asset; or a refused budget
can continue. The profile bounds decoded content and requested member backing,
not allocator bookkeeping or a compiler's heap/time requirements.

[`format_read.rs`](../../crates/synth_project_v2/tests/format_read.rs) exercises
fragmented/interrupted input, zero-read admission refusals, shared quotas, header
refusal, missing/extra bytes, corrupt digest/nonfinite PCM, poisoned budgets,
manifest admission, writer/profile consistency, empty source bytes and irregular
buffer growth. The existing envelope and canonical asset suites remain controls.
No persisted field, PCM byte meaning or package version changes. ZIP approval,
container checks and the rest of the full 10D gate remain required.

The independent [initial read](reviews/phase-10d-member-admission-review.txt)
found no blockers and identified missing asset context, inconsistent PCM truncation
diagnostics, a broken-reader count guard and count/limit naming. The
[focused reread](reviews/phase-10d-member-admission-focused-review.txt) finds no
defects after those repairs. Author audit then found the contiguous-layout ceiling
not covered by a plain `usize` conversion; its
[narrow reread](reviews/phase-10d-member-admission-layout-review.txt) finds no
defects in the `isize::MAX` guard, named refusals, poisoning or overflow tests.
All readers use the same fresh, read-only, nondelegating Claude invocation as the
initial slice. The two added layout tests run using the host word width; this is
not a claim that the complete suite was executed on a separate 32-bit machine.

## Next archive consumer

Production integration requires explicit approval for `synth_project_v2` shipping
edges to `zip`, `flate2` and `crc32fast`; the earlier ZIP-only request is insufficient.
The qualified prototype below runs in the application's development-host test
closure, using existing ZIP and dev-only flate2/CRC dependencies. It adds no
shipping edge and cannot count as production I/O or native recovery qualification.
Production placement remains due after approval.

## Native archive development host

Qualified as a non-shipping container/data development host in
[`native_archive`](../../crates/pertylizer/tests/native_archive.rs).
It uses the application's existing ZIP dependency and dev-only flate2/CRC readers;
no shipping edge, native container version, project field or asset byte meaning changes. It returns either
one validated native document/asset bank or an explicit V1 dispatch result. The
caller retains the immutable input; dispatch is not conversion or product open.

### Method and falsifiers

The host admits the directory itself before any decompressor exists. It checks
ZIP32/ZIP64 footer counts, offsets, checked lengths and trusted entry/metadata/input
limits. Central records and local header names, flags, sizes and CRC declarations
must agree, subject to explicit data-descriptor placeholders. Directory metadata
is scanned incrementally with fallible buffers. This avoids constructing the
pinned ZIP library's eager, input-sized archive index.

After bounded `project.json` dispatch, native checks require DEFLATE, safe unique
names, regular files, no encryption/multipart archive and complete physical/member
closure. Local members cannot overlap or hide before/between declared files.
Signed/unsigned 32/64-bit descriptors are checked against directory values.
V1 dispatch occurs before native method/path/member-closure checks.

Each admitted compressed span uses a lazy low-level DEFLATE decoder after the
shared decoded-member budget admits it. StreamEnd must consume exactly the
declared compressed span, including bytes prefetched into the fixed input buffer;
truncation, trailing compressed bytes, decoded length and CRC mismatches refuse.
The reader owns no destructor that reads its source, including on errors and
unwinding. Canonical asset hashing/PCM validation still apply. No member is
extracted to a filesystem path. Unicode Path overrides follow the pinned reader
for V1 root selection; native names additionally require raw/local/effective
agreement. Input comments and benign extra fields are not writer metadata policy.

The host's extra trusted maxima are 64 MiB metadata and 40 GiB container input;
these are development-host resource settings, never fields supplied by a file.
The existing FORMAT decoded-member profile remains authoritative for JSON/assets.
The writer emits canonical path order, method 8, fixed DOS time, empty comments
and no source permission bits. The only library-added mode is regular-file kind.

Falsifiers: forged directory counts cause unbounded allocation; a metadata region
or compressed span escapes the input; a refused decoder drains input on drop;
an undeclared/overlapping member passes native validation; V1 receives native
member-policy checks before dispatch; or a native result loses authored data,
source bits, stable identity, reference validity or semantic digest. The host
can qualify container/data behavior only, not filesystem replacement/durability,
APP-INV-005 runtime opening, native recovery or conversion.

The workspace test gate executes this standalone integration test. Run it directly
with `cargo test -p pertylizer --no-default-features --test native_archive`.
Targeted tests additionally exercise actual native ZIP round trips,
malformed member metadata, ZIP64, descriptors, quota/drop behavior and the bundled
V1 ZIP dispatch. The full original 10D work and P10C-R003 remain open.

The direct flate2 test declaration selects zlib-rs explicitly, matching the locked
ZIP dependency's backend. Conflicting full ZIP64 member overrides refuse rather
than dispatching different source bytes from the pinned reader. Ambiguous trailing
EOCD candidates refuse. NTFS/timestamp extras use the pinned validators; Unicode
Comment and AES extras explicitly refuse until their semantics are implemented.
The writer borrows its output, so the caller retains the staging handle on every
error and must discard it; archive completion is not publication or durability.

Every central entry also refuses AES method 99, including non-root V1 members;
this prevents pinned-reader directory failure from selecting an embedded older
archive after the host has already selected another root. ZIP writer Drop may
attempt extra writes after an early failure and may report a finishing failure to
stderr. Staging output remains owned by the caller and must be discarded after
any refusal; the host promises neither rollback nor publication of that output.

### Archive host review record

The [quality receipt](reviews/phase-10d-archive-host-quality-results.json) records
all 32 complete-repository commands plus standalone serialization-consumer tests
passing on the final code, with no compiler warnings/errors and matching source
hashes. The targeted archive suite passes all 24 tests.

Fresh, read-only, nondelegating Claude readers independently reviewed this scope:
[initial review](reviews/phase-10d-archive-host-review.txt),
[codec/metadata reread](reviews/phase-10d-archive-host-focused-review.txt),
[directory reread](reviews/phase-10d-archive-host-directory-review.txt), and
[final focused reread](reviews/phase-10d-archive-host-final-review.txt).
All code findings are repaired; the final reread's remaining receipt finding is
resolved by regenerating the receipt from the final complete gate and recounting
the 24 tests. The final receipt hashes match all eight code/build inputs.
Documentation status and retained review/receipt links receive the fast docs gate.
This is a component qualification; the full original 10D gate remains open.

## Tagged tuning numeric reader

Implemented and qualified: ScaleInterval's reader uses explicit object admission
in place of internally tagged Deserialize buffering, preserving its serialized shape
and the prior reader's integer-versus-binary64-to-binary32 rounding. It does not
silently adopt the distinct native scalar lexeme policy or normalize signed zero.
The production archive dependency request remains pending.

Falsifiers: a previously accepted tuning token changes its f32 bits; an emitted
interval changes keys/tag/value bytes; field order affects admission; duplicate,
unknown, missing, null, positional or synthetic-number object inputs become valid;
or a validated native document loses fields, source identities or semantic digest
under all eight unions of preserve_order, arbitrary_precision and float_roundtrip.
The independent normal-dependency serialization fixture exercises the public
canonical/envelope boundaries; old derived-reader witnesses check unchanged
numeric meaning where that prior reader accepts input. No native phase exit or
production archive integration is claimed by this repair.

The direct named-JSON reader deliberately refuses numeric variant identifiers,
positional enum sequences, non-JSON deserializers and outer Serde content buffers.
The prior pinned JSON reader already rejects numeric variant identifiers, as the
old-derived-reader witness verifies. Generic Serde composition is outside this
direct JSON reader's supported surface; no emitted shape, native field or
previously supported canonical numeric meaning changes. Bare `-0` retains the old
feature-selected result: negative zero without
arbitrary_precision, positive zero with it. Serialized `-0.0` retains negative
zero in every mode. This is not a promise that every hand-written raw token has
feature-independent meaning. The prior-reader oracle explicitly covers both.
The serialization fixture declares the three JSON test features so its own lock
resolves the preserve_order indexmap dependency reproducibly. No production
feature, dependency edge or separately supported external consumer is changed.

The numeric oracle also runs inside the independent consumer under every declared
feature union, including bare `-0`. The second reader's claim that
arbitrary_precision rejects every integer contradicts both executed oracle tests
and pinned serde_json 1.0.151 `parse_any_number`: representable positive/negative
integers dispatch as U64/I64 before the private Number map fallback. Its lock
version finding is valid: the consumer now pins workspace indexmap 2.14.0 and
equivalent 1.0.2, with hashbrown 0.17.1. The final gate results
and independent focused reread below verify both the repair and adjudication.

### Tagged reader qualification record

The [quality receipt](reviews/phase-10d-tagged-tuning-quality-results.json) records
all 33 complete-gate/standalone-consumer commands, 16 matrix commands and three
extra checks passing without compiler warnings/errors. All eight frozen code/build
hashes match. The matrix executes three numeric-oracle tests and two independent
consumer tests per configuration, across all eight unions of the three JSON
features. Every consumer produces the same semantic digest and envelope length.
The permanent boundary witness also passes with one test thread; the consumer's
all-features Clippy and Rust 1.98 checks pass.

The [initial independent read](reviews/phase-10d-tagged-tuning-review.txt),
[repair reread](reviews/phase-10d-tagged-tuning-focused-review.txt) and
[final focused reread](reviews/phase-10d-tagged-tuning-final-review.txt) use fresh,
read-only, nondelegating Claude readers. The final reread finds no defects and
confirms the source/log adjudication of the earlier integer claim. The numeric
JSON-tag rejection was also present in the pinned previous JSON reader; its
explicit old-reader assertion passes. No shipping edge or emitted native shape
changes. The full original 10D gate remains open.

## Observation-independent semantic digest

Qualified method for P05-R002: construct one valid canonical global sine/monitor
graph, capture it through the real revision owner, and project that declared
fixture into one compiled Core sine/monitor/output plan. The fixture projection
reads authored source frequency/level and stable graph endpoints; it is not a
whole native-performance lowerer. Subscription settings remain host-owned.

Use the same compiled plan at each rate for an unobserved baseline and an equal
render partition with actual ObservationSubscriptions. Check the owner's fresh
snapshot and canonical JSON/digest before and after opening, consuming, overflow,
closing and reopening; assert nonzero tap data and reported ring eviction so the
exercise cannot pass without observing anything. A changed authored monitor
setting must change the semantic digest, distinguishing it from runtime state.

The current no-mutation basis is structural: Core subscriptions hold only compiled
plan/tap state and have no path to the document owner; the digest hashes only the
typed serialization. The lifecycle assertions demonstrate that boundary and meet
the residual's requested check; they do not pretend a mutable-owner race exists.
The existing native shape corpus pins authored settings and closed JSON admission.
The new no-`..` patterns additionally pin all four analyzer structs at compile time,
including fields a future serializer might skip or default. Exact saved-body
comparisons and correctly typed runtime-field probes enforce the serialized side.

Structural falsifiers: any new analyzer struct field breaks the compile pin;
serialized shape drift or runtime-key admission breaks the schema assertions.
Dynamic discriminators: missing or wrong tap data, wrong eviction or any changed
audio bit fail against the unobserved control; an authored-setting control without
a digest delta fails against its same-path unchanged revalidation. All source
parameters outside the fixed sine projection are explicitly guarded as neutral.
Literal owner JSON/revision/digest assertions still run at every lifecycle stage.

Accepted: the canonical digest guard supplies P05-R002's previously
missing evidence. ADR-0027's entire requirement stays binding: Phase 10E must
qualify opening, consuming, saturating and closing OSC/visualizer/facade
subscriptions before enabling them; Phase 11 must qualify the same lifecycle
through each migrated GUI observer. Both require unchanged semantic digest,
document/revision, plan and audio absent an explicit authored edit. Their named
master-plan gates and Part III classification tests carry these obligations;
there is no product/facade claim or deletion of a lifecycle case here.
[REV-P05](reviews/phase-05-exit-review.md) already reserves actual GUI/OSC
integration for later migration; the missing 10D item is the digest guard over
the canonical model and shared subscription surface.
The initial digest-only round-trip component tests preceded this guard and missed
the required ordering. Their receipts do not discharge this residual or become
migration evidence retroactively. The guard must qualify before the digest is
used for any further round-trip, migration/conversion or production checks; this
ordering requirement remains binding rather than being removed from NOW.md.
P05-R002's digest guard is discharged by the strengthened tests, complete gate and
focused independent acceptance read below; its successor consumer gates remain binding.

### Observation digest qualification record

The [quality receipt](reviews/phase-10d-observation-digest-quality-results.json)
records all 33 complete-repository/standalone-consumer commands passing without
compiler warnings/errors; both frozen code hashes match. The targeted suite
passes its two schema/lifecycle tests; the actual lifecycle runs at both rates.
The [initial independent review](reviews/phase-10d-observation-digest-review.txt)
required structural proof and explicit successor ownership. The
[focused code/method reread](reviews/phase-10d-observation-digest-focused-review.txt)
accepts those repairs and requires restoring the missed ordering condition. The
[final documentation reread](reviews/phase-10d-observation-digest-final-review.txt)
finds no defects and confirms the original invariant and stopping rule remain
intact. All readers are fresh read-only, nondelegating Claude invocations.
P05-R002's missing digest evidence is now qualified; actual GUI/OSC/facade
consumers remain gated before activation. The full original 10D work remains open.

## Frozen V1 constructor and descriptor catalogue

Candidate converter component: freeze the actual eighteen retained reference-free
V1 constructors (including dormant MSEG getter materialization), parameter IDs,
display-name lookup precedence, ordered choices, advertised ranges and port
contracts. Source 1.0 and 1.1 use the same pinned current loader knowledge under
ADR-0102, not historical loader reconstruction. Record the source revision and
source-file hashes; validate against actual constructors in development only.

Advertised ranges are descriptive metadata, never inferred setter laws. This
component must not claim a standalone converter, source normalization, setter
qualification, resource-bearing modules, unknown-kind disposition or audio parity.
Those remain part of the full converter work. The production table contains only
plain frozen data and pure lookup; no shipping V1 module/engine edge is added.

Falsifiers: any constructor f32 bits or indexed dormant state differ from the
actual getter; any lookup spelling/precedence, choice ordinal or port contract
differs from the pinned descriptor; the closed table accepts unknown/missing
fields or duplicate IDs; source hashes drift silently; or the producer reuses
advertised defaults/ranges as actual constructor/setter behavior. Identical input
must regenerate identical catalogue bytes. Independent review and the complete
gate precede acceptance; the full 10D goal is unchanged.

The candidate now contains 168 effective constructor assignments, 169 ordered
parameter descriptors and 59 port contracts. Advertised range numbers use an
internal exact binary32-bit encoding; source numeric interpretation is still
unqualified. The source inventory pins tracked Rust files and manifests in Core,
V1 modules, DSP and sampler. A historical build snapshot separately records the
root manifest and lockfile hashes; these are context, not a freeze on unrelated
workspace dependencies or application version bumps.

Explicit ignored-test regeneration enumerates tracked paths using Git and refuses
untracked Rust/manifests in those packages. It captures current file contents and
records their content-addressed revision, including the historical build snapshot.
It does not assert an association with a Git commit that a squash merge can lose.
Ordinary conformance checks the committed source inventory and actual constructors
without Git; it ignores unrelated local files and keeps portable slash-separated
keys. It retains the historical build context rather than asserting that the
entire current workspace still has those bytes. Regeneration is a reviewed
provenance operation, not an implicit update performed by ordinary tests.

The [initial review](reviews/phase-10d-catalogue-review.txt) found a shallow-checkout
Git lookup, platform-dependent path keys, weak provenance and table-validation
holes. The [focused review](reviews/phase-10d-catalogue-focused-review.txt) then
caught release lockfile coupling, branch-revision lifetime and public deserialization
bypasses. These findings were repaired with content-addressed provenance, historical
build context, private DTOs with immutable validated views, duplicate-key preflight,
explicit module/parameter ownership and constructor/port identity checks.
The [content-addressed reread](reviews/phase-10d-catalogue-content-review.txt)
found no blocking defect. Its remaining negative-test strength finding received
an unmodified compact-JSON positive control; the unreachable filter branch was
removed. Arbitrary hand-written inventory paths remain outside this trusted
embedded-table generator's supported input contract.

The component passes the [complete gate receipt](reviews/phase-10d-catalogue-quality-results.json):
all 32 required commands and the standalone serialization-consumer tests. The
final workspace executable also passes explicit byte-identical regeneration and
constructor/descriptor conformance with Git absent from PATH. This qualifies only
the stated constructor/descriptor component. Source numeric decoding, setter
normalization, reference-bearing kinds and the full project converter remain due;
the full original 10D gate remains open.

## V1 explicit parameter interpretation and effective setter state

Candidate converter component: interpret explicit reference-free assignments with
frozen descriptor identity/choices and reproduce the current-loader constructor
plus setter/getter state without V1 execution dependencies. Keep the source
lexeme, interpreted request, typed request and effective value distinct. The later
native field policy must still preserve authored requests where the native schema
represents them under ADR-0102; effective setter values are not blanket permission
to discard such requests. This component does not publish a project or claim audio
parity, a complete report, or coverage of resource-bearing modules.

Falsifiers: actual V1 ParamValue interpretation or any complete effective getter
snapshot differs for an admitted sequence; Delay's link-both alias changes only
one side; dormant MSEG fields disappear; metadata bounds replace inspected setter
laws; an unsupported assignment or a still-nonfinite effective result partially changes the state; or a
source/typed/setter normalization is hidden. Probe choice ordinals, integer and
boolean conversion, signed zero, boundary neighbors, large finite values and
ordered/repeated assignments against actual development-only V1 controls. A
structural source audit accompanies probes; samples alone cannot establish setter
laws. Independent review and the complete repository gate precede acceptance.

The source inventory also pins `patch.rs`, `project_apply.rs`, `session.rs` and
`gui/patch_bridge.rs` for the actual value decoder and application sites. Numeric
reading bypasses untagged Serde Content to preserve ordinary V1 integer and
binary64-to-binary32 interpretation under arbitrary-precision feature unions. The
existing V1 untagged reader rejects some otherwise-valid numeric leaves under
that union; that rejection is not adopted as a converter policy. Bare `-0` keeps
the ordinary source decoder's negative zero. Source numeric rounding, underflow
and overflow are reported separately from typed and setter changes. Nonfinite
intermediates are confined to interpretation and documented saturation; only a
finite effective snapshot may be published by this component.

The [initial parameter review](reviews/phase-10d-parameters-review.txt) found
premature nonfinite refusal, foreign sample-identity misclassification, missing
source numeric-change reporting and feature-dependent untagged decoding. It also
requested explicit MSEG index normalization, Delay fan-out and application-site
source pins. These were repaired. The
[focused parameter read](reviews/phase-10d-parameters-focused-review.txt) confirms
the source laws and repairs but blocks acceptance until the JSON controls are
part of the persistent gate.

The existing eight-union boundary test now selects two independent normal-consumer
parameter witnesses and the actual V1 catalogue/setter integration control for
each union, alongside the existing tuning witnesses. The integration selector is
exactly `--test legacy_catalogue`; it cannot recursively run the Core boundary
suite through the model's development dependency. Its artifact directory is
separate from the parent Cargo process and shared with the normal-consumer probes.
The normal consumer has no V1 factory dependency; real V1 controls remain in the
separate model integration target. The generator stays explicitly ignored.

The [persistent-coverage reread](reviews/phase-10d-parameters-gate-review.txt)
finds no remaining defects. It confirms exact test selectors/counts, all eight
feature mappings, separate artifact locks, no recursive boundary invocation and
unchanged dependency edges. The optional binary64 hardening note does not apply
to the inspected reference-free field set; short binary32 decimals emitted under
arbitrary precision legitimately differ from their parsed binary64 value before
explicit widening. Source drift remains a reviewed catalogue change.

The component passes the [complete parameter gate](reviews/phase-10d-parameters-quality-results.json):
all 32 required commands plus the standalone serialization-consumer tests, with
the persistent eight-union controls included in workspace tests. The direct
eight-union model matrix also passes. The ordinary app oracle includes positive
and negative binary32 overflow, full sample identities and explicit refusal of
still-nonfinite effective snapshots without partial candidate mutation. The old
app reader's arbitrary-precision rejection is a diagnosed control limitation,
not a claimed supported converter policy or a passing legacy-app AP test.

This qualifies the explicit parameter component only. Native authored-raw versus
effective-field selection, complete typed reports and budgets, resource-bearing
module kinds, source-object recovery/default/omission policy, whole-project
conversion/publication, and every remaining original 10D work/exit clause remain
due. The original phase scope is unchanged.

## Bounded source locations and immutable conversion diagnostics

Candidate: retain one immutable recognized V1 JSON source with a bounded index of
RFC 6901 value locations and exact lexical slices, then construct an immutable
report separately from the native document. Source bytes, depth, indexed values
and total stored pointer bytes have independent trusted bounds. Index insertion
checks budgets before retaining paths; duplicate decoded keys fail. Source and
report coordinates are not persistent native identities.

Report rows distinguish exact authored-value mappings, named source/native
normalizations/defaults, omissions and execution-unqualified capabilities. Missing
source fields differ from present null. Native entity/field destinations must
resolve against the final validated candidate. The report retains source data but
not the native document or runtime/assets. An explicit export is versioned JSON;
raw lexical values are encoded as text so private JSON Number maps, large numbers
and signed zero cannot be reinterpreted by feature unions. No report is persisted
implicitly in native saves.

Falsifiers: a source location yields different bytes, duplicate/invalid source or
an exceeded trusted source budget is admitted, a missing field is reported as
null, a destination names another owner/absent field, encoded report bytes exceed
the declared limit, budget failure still permits report completion, or a repeated
capability/owner creates duplicate unqualified rows. A failed builder cannot
complete; the producer must treat every source/report error as import failure
rather than restarting with fewer diagnostics. This is not a complete
conversion report producer, native field-selection policy or project converter;
all remaining original 10D work and exit clauses remain due. Independent semantic
review and the complete repository gate precede acceptance.

The [initial report read](reviews/phase-10d-report-review.txt) confirms the scoped
source/report invariants and requests more precise completeness claims, a native
candidate witness, distinct coordinate types, documented export schema and
stronger refusal/feature controls. The builder records the candidate semantic digest and the report offers an
explicit producer-side verification method; direct JSON hashing streams identical bytes without
a native-document-sized hash buffer. Typed source, node-field and full-snapshot
coordinates stay distinct. Snapshot coordinates are tied to the digest and are
never persistent identities or live-document routing authority; producers also
report stable entity mappings where applicable. Unqualified ownership includes
document-wide behavior and is deduplicated by native owner/capability.

Entity/node lookup is indexed. Bounded cached native JSON is released on report
completion; its total retained bytes have a separate limit from export bytes.
Numerical evidence preserves NaN bits and cannot be forged through public fields.
The [version 1 export contract](phase-10d-report-export.md) and golden/refusal
witnesses pin the schema. Each JSON-union child integration binary now has a
separate invocation and its own exact names/counts, preventing swapped summaries.
The complete report producer and native field-selection policy remain due.

The [focused report read](reviews/phase-10d-report-focused-review.txt) accepts the
repaired invariants and identifies remaining lookup cost, capture wording and
wire/refusal test gaps. Native JSON now uses the same bounded lexical index as
source text, with separate total native value/pointer budgets. Entity and field
lookups are indexed, and candidate/definition captures are released at completion.
The full export byte golden masks only three independently validated digest
values; namespace and native IDs are literal strings, and all five rows are pinned.
Snapshot root/missing paths, capture/index exhaustion and document-owner dedupe
also have witnesses. No complete-producer or phase-exit claim is made.

The [final report read](reviews/phase-10d-report-final-review.txt) finds no
blocking defects. Its two low-severity validation gaps now have controls: one
node capture serves repeated rows within exactly one capture/index allowance,
and a subsequent snapshot must consume the remaining cumulative byte, value and
pointer budgets. These test-only repairs use author self-audit and affected
checks; the reviewed production contract is unchanged.

The [report quality receipt](reviews/phase-10d-report-quality-results.json)
records all 33 complete-repository/consumer checks and the affected workspace
Clippy/test reruns passing. The rerun includes the final cumulative/cache controls
in all eight JSON feature unions. Documentation-only status and receipt updates
receive the fast documentation gate and author diff audit. This qualifies the
bounded source/report framework only; the complete producer, native field policy
and every remaining original 10D work/exit clause remain due.

## Reference-free native value selection

Candidate: construct each covered native node from the frozen V1 constructor,
then interpret recognized typed assignments in source order. Keep a request when
the actual native field type accepts it. Otherwise try the inspected source
setter outcome, then the explicitly declared frozen-constructor native default
for that field. The latter is a conversion policy, not a new native schema
default. Missing source assignments retain the frozen source constructor.

Delay's Time assignment addresses both channels; MSEG's inspected slot clamp
addresses its fixed local parameter role. Neither creates a persistent identity.
Report each address normalization, chosen value origin, native zero
canonicalization and ignored foreign sample identity. Preserve typed source
effective state separately from selected authored native state. These nodes
carry no execution-equivalence claim; the complete report producer and all
resource-bearing kinds remain due.

Falsifiers: a native-representable authored request is replaced by a setter
value, an invalid leaf changes an unrelated field, a fallback uses the preceding
edit rather than its declared constructor default, an alias loses a target,
native canonicalization is hidden, or a failed conversion can finish. Use
all eighteen frozen constructors, out-of-setter-range representable values,
invalid/nonfinite leaves, alias/slot addresses and actual canonical field reads
as controls. Independent semantic review and the applicable gate precede
qualification. No persisted native meaning changes.

The [initial native-selection read](reviews/phase-10d-native-values-review.txt)
finds feature-dependent decimal spelling and rewritten request addresses, plus
constructor/alias/slot test gaps. A failing 0.1 control independently reproduces
the spelling defect. Field text now comes from direct typed native serialization
through the shared bounded index. Refusals carry stable typed reasons rather than
parser offsets inside synthesized JSON. Each field retains the original source
request and its projected target separately; the assignment declares the address
rule. Controls now pin constructor canonicalization, distinct Delay defaults
after a failed alias, and both in-range and clamped MSEG slots. A complete
constructor-address extreme-value corpus supplements these examples.

The [focused read](reviews/phase-10d-native-values-focused-review.txt) finds no
blocking repair defect, but identifies weak assertions
in the broad typed probe corpus. That corpus now checks raw typed native
admissibility independently through the complete-snapshot constructor, requires
authored origin exactly when admissible, checks refusal presence, compares field
text with the finished node and pins every unrelated field to its constructor.
Its probe scalars pass through V1 type construction first; it is not evidence of
raw-source preservation before that step. The original source scalar/lexeme must
also enter native selection before lossy V1 type construction: for example,
TimeScale 20 is native-representable although the V1 type constructor limits it
to 10. This bridge and its falsifying controls remain due before the complete
reference-free raw-field policy can be qualified.

The [typed native-selection quality receipt](reviews/phase-10d-native-values-quality-results.json)
records all 33 complete-repository/consumer checks plus final workspace Clippy
and test reruns passing. The rerun includes the strengthened seven-test controls
and all 1,680 post-type-construction requests under each JSON feature union.
This qualifies the typed selector only. The pre-type-construction source bridge,
complete report producer and every remaining original 10D work/exit clause remain
due. Documentation-only receipt/status updates use the fast documentation gate
and author diff audit.

## Source scalar before V1 type construction

Candidate: feed the interpreted V1 numeric scalar and exact source lexeme into
native value selection before the V1 parameter type can clamp, wrap or round it.
The qualified source numeric interpretation still comes first; this does not
replace it with direct native decimal decoding. Preserve every resulting scalar
that the actual native field domain represents, including exact integral counts.
Otherwise use the complete source type and setter law before the declared native
default. Native integer construction must not round a fractional request.

Recognized boolean/choice representations remain typed; unknown choices and
representation coercions are explicit source-type dispositions. Each assignment
retains the original source lexeme, scalar and typed request; each selected field
identifies its typed target and actual selected input. A wide authored native
value does not imply renderer admission or execution equivalence. Native readers and their persisted invariants do not
change. Malformed source leaves and the complete report producer remain their
own conversion work, not implicit success paths through this component.

Falsifiers: source TimeScale 20 becomes 10 despite native acceptance of 20;
Oscillator phase 1 wraps to 0 despite native acceptance of 1; Delay feedback 2
becomes the type-only value 1 instead of the full setter result 0.95; a fractional
count is called an exact authored integer; an unknown choice is classified exact;
or the original source text disappears. Use direct field reads and pinned
examples under every JSON feature union. Independent semantic review and the
complete gate precede qualification. The entire original 10D gate remains due.

The [source-bridge read](reviews/phase-10d-source-values-review.txt) accepts the
selection order and identifies ambiguous input capture, unknown-choice reasons,
integer zero diagnostics, missing provenance and ignored-source retention, plus
missing controls. The result now separates one original request capture from
each field's selected scalar/typed/default input and stable selected JSON. The
original capture also survives ignored foreign identities. Provenance binds
interpreted parameters to their module, source version and catalogue revision;
mismatches poison completion. Unknown choices have a distinct typed refusal.
Integer zero uses its one native representation and reports removal of a source
negative sign as canonicalization. New controls read every result back from the
finished native node, including aliases, fixed slots, defaults, context failures,
integer boundaries and signed zero. The first gate run was cancelled for these
reviewed repairs; it is not qualification evidence for the repaired code.

The [focused source read](reviews/phase-10d-source-values-focused-review.txt)
accepts all repaired contracts and identifies two low-severity control gaps.
The source path now also reads back `seg15_time` through its fixed native segment
address. A string on a numeric parameter with no choice list explicitly pins
V1's string-as-choice lookup and unknown-choice-to-zero behavior; it is reported
as a source-type normalization, not a native default or exact authored value.
These test-only additions use author audit and affected workspace/union reruns.

The [source-selection quality receipt](reviews/phase-10d-source-values-quality-results.json)
records all 33 complete-repository/consumer checks and final workspace Clippy/test
reruns passing. All eight source controls and seven typed controls run under
every JSON feature union, including the final fixed-slot/no-choice additions.
Source numeric interpretation and native wire meaning remain unchanged. This
qualifies the interpreted-scalar bridge only; malformed source leaves, the
complete producer and every remaining original 10D work/exit clause remain due.
Documentation-only receipt/status updates use the fast documentation gate and
author diff audit.

## Complete reference-free parameter objects and report production

Candidate: convert a bounded recognized module's `parameters` object using the
frozen catalogue and a trusted graph/node binding from its parent converter.
Replay decoded keys in V1's BTreeMap order, independently of JSON member order.
Unknown keys retain exact source paths/values. Missing assignments retain source
constructor defaults. Wrong-shaped parameter objects and uninterpretable known
leaves use the declared native constructor defaults, including all targets of an
alias; they never retain a preceding edit as the default. The eighteen covered
kinds have no parameter-owned native identities or asset references. Module
headers, identity/topology omission, scripts/resources and the whole project
converter remain separate work; this component does not weaken those rules.

Produce complete parameter dispositions against the final validated native
node: numeric/type/setter/default/canonicalization changes, overwritten targets,
unknown/ignored values, missing source defaults and one execution-unqualified
capability per native node. Additional fields in recognized sample-id values
receive their own unknown-field rows. Bind emission to the same immutable source
capture and graph-owned final node. Any emission error poisons report completion;
report-budget exhaustion cannot publish a shortened result. Existing report
version 1 and native persisted meanings remain unchanged.

Falsifiers: malformed input keeps an earlier edited value instead of its declared
default, JSON key order changes the result, an alias loses a default target, an
unknown or additive value disappears, a shadowed assignment is called an exact
final value, a default is unreported, a trace is paired with another source/node,
or a failed emission can finish. Direct native reads, exact report paths/actions
and bounded failure controls precede independent semantic review and the complete
gate. This is parameter-object coverage, not a complete project report or exit.

The [parameter-object read](reviews/phase-10d-parameter-object-review.txt) accepts
conversion/binding behavior but finds that boolean/choice default replacements
can disappear after later overwrites, and that key-order changes need their own
typed classification. A separate report version 2 adds explicit native JSON
before/after evidence and typed native-default/source-key-order changes. The
existing version 1 constructor, byte shape, meaning and golden remain unchanged;
version 1 refuses the new action instead of silently emitting it. New producers
select version 2 explicitly. This introduces an additional report format under
the 10D report task and does not change the existing wire or native contracts.
The cancelled initial gate is not acceptance evidence for these repairs.

The [additional version 2 report contract](phase-10d-report-export-v2.md) makes
intermediate replacements explicit for every JSON value kind and gives key-order
changes their own typed reason. The producer selects this additional format.
Version 1 is still byte-pinned and rejects the new action. Native-default and
key-order rows now retain boolean/choice replacement values independently of the
final node. Controls exercise true-to-false and Mono-to-Stereo replacements and
clear refusal of the additional action by a version 1 builder.

The [focused report read](reviews/phase-10d-parameter-object-focused-review.txt)
accepts the explicit version 2 evidence and unchanged version 1, but finds that
value equality with the final node cannot identify shadowed assignments. The
producer now indexes the immediate successor write to each field in decoded key
order. Every superseded assignment has a key-order row, including equal writes;
A-to-B-to-A histories retain both transitions and cannot label the first A exact.
Controls cover equal boolean writes, boolean/choice return-to-default histories
and multi-target Delay aliases. The cancelled intermediate gate is not evidence
for the successor repair. A focused independent reread and fresh complete gate
are required before acceptance.

The [successor reread](reviews/phase-10d-parameter-object-successors-review.txt)
accepts the repaired history and contracts. Its sole low-severity finding is a
control gap: the alias history checked only its first target. Test-only additions
now assert both targets, partly superseded aliases, final native values and final
exact rows for each three-key case. These additions use author audit and final
workspace Clippy/test reruns, including every JSON feature union; they do not
change the reviewed producer or contracts.

The [parameter-object quality receipt](reviews/phase-10d-parameter-object-quality-results.json)
records all 33 complete-repository/consumer commands passing, followed by final
formatting, workspace Clippy and workspace test reruns for the coverage additions.
Every one of the nine parameter-object controls runs under each of the eight JSON
feature unions. Existing version 1 and additional version 2 exact-byte goldens
pass. Both alias targets and partly superseded aliases retain complete histories;
final values and final exact dispositions are pinned. Independent review accepts
the repaired producer and report contracts, with the final test-only gap closed
by author audit and affected checks. This qualifies complete parameter-object
handling for the eighteen reference-free kinds only. Module headers, identities,
topology, scripts/resources, whole-project conversion and the remaining original
10D work and exit gates remain due. Final receipt/status documentation uses the
fast documentation gate and author diff audit.

## Reference-free module and connection pools

Candidate: extend the frozen parameter producer to complete ModuleState headers,
scoped identity census and ConnectionState rows. This produces graph parts for
the parent project converter, not an output-selection or effect-order decision.
Use the immutable source graph object as scope. Parse every declaration address
before filtering kinds, reject every member of a canonical-address collision,
and allocate fresh typed IDs only for retained nodes and unique valid edges.
No spelling, index, display order or name becomes native identity. A binding from
another source capture or graph scope must refuse resolution.

Missing/wrong-shaped required pools omit the source graph owner. Malformed
module identity/discriminator omits its owner; dependent connections are omitted
with source values retained. Known position/description leaves use declared zero
coordinates/empty description on invalid input; absent description uses V1's
source default. Direct f32 position decoding precedes checked native construction,
including source underflow and explicit zero canonicalization. Retained module
and position additive fields have separate unknown-field rows. Script fields on
these non-script kinds are explicitly omitted; resource-bearing kinds remain due.

Validate connection tuple structure, retained scoped addresses, frozen descriptor
ports, direction and signal compatibility. Apply the inspected V1 source-output
port rename, set-valued duplicate law and source-array-order cycle refusal. The
cycle-closing row is omitted; preceding valid edges remain. Duplicate rows map to
the existing edge with a named source-setter normalization. All nodes/edges/layout
positions and reports must match the final validated candidate. Parent metadata,
groups, output selection, chain order and all other project fields remain due.

Falsifiers: a collision picks a winner, a malformed declaration fabricates an ID,
a reference crosses scopes, a connection survives an omitted node, valid ports or
source numeric values disappear, a duplicate doubles the native edge, a closing
cycle is silently retained, a header/edge/layout changes after trace construction
without refusal, or any omitted/defaulted/additive value escapes reporting.
Direct native reads and V1 graph/position controls must test these claims before
independent semantic review. Complete/None project publication remains the parent
Application conversion/open handler's obligation, not a graph-part API claim.

Initial controls pass for all eighteen kinds under both recognized source
versions, including zero/plus/leading-zero source-address forms, complete header
and parameter reports, omitted identities/dependencies, position defaults,
underflow/negative zero, malformed pools and poisoned report completion. Present
arrays exceed their trusted limits even when a sibling pool is malformed. Initially, three
actual V1 development controls compared all descriptor-port pairs for eleven
voice kinds, set/cycle source order and direct Position f32 decoding. These are
component controls, not whole-project or graph-output qualification.

The frozen inventory now also records `synth_engine`'s `graph.rs` and `commands.rs`
and the application module factory, and requires those entries in conformance.
The existing inventory encoding remains unchanged; its content-addressed revision
changes to include these additional source files. No constructor/descriptor data,
native persisted meaning, report schema or shipping dependency edge changes.
Initially, seven graph controls joined the persistent eight-way JSON feature-union suite.

The [initial graph-part read](reviews/phase-10d-graph-parts-review.txt) rejects
adoption. Author self-audit independently identified its two high-severity
findings before the read returned: one destination graph incorrectly fixes effect
ownership, and rejecting stale ID-prefix/type disagreement discards content the
current V1 loader explicitly keeps. The same read finds missing dual reporting
for negative underflow, insufficient parent reference-resolution states, an
undocumented existing-owner precondition, premature unsupported-kind claims and
incomplete provenance/controls for connections involving effects.

Repair frame before adoption: route voice and effect nodes to distinct graph
IDs owned by the same native instrument, retain the declared type under a valid
unique stale-prefix address, and key the legacy source-port rename by the address
prefix as the V1 loader does. A binding must expose native graph/node/kind and
separate retained, declared-but-omitted, undeclared and malformed addresses.
Report source numeric underflow and subsequent signed-zero canonicalization
separately. Missing owners need a documented recoverable containing-owner
omission handoff, not an accidental whole-import refusal. Known kinds whose
converter is still pending must not be exported as permanent unsupported loss;
keep that implementation obligation explicit. Freeze the actual engine's effect
placement/connection rules and add an actual effect-versus-voice control.

The repaired trace must accept the correct split and refuse a foreign instrument
pair or moved node. Parent source metadata, effect order, graph outputs, resource
classes and full project publication remain due. No complete gate is started for
the rejected initial candidate. A fresh focused semantic read and affected/full
verification are required after all repairs; passing component tests above do
not qualify the rejected ownership or omission behavior.

### Repaired graph-part candidate

The candidate now takes checked distinct voice/effect graph targets. It returns
both canonical graph DTOs and shared source bindings. Declared types determine
node kind and voice/effect placement; a unique stale ID prefix no longer discards
the module. The ID remains the scoped source address, and the source-port rename
uses that prefix exactly as the loader does. A named unqualified capability
retains the prefix/type disagreement as a visible warning without pretending the
preserved declared type was changed. The final trace requires both graphs to be
owned by the same native instrument, checks each node in its assigned graph and
rejects a pair assembled from different instruments.

Bindings return typed retained graph/node/kind, omitted, undeclared or malformed
states. Missing owners have their own successful handoff outcome with the batch
returned unchanged: the parent must omit/report the smallest existing required
owner and its dependencies. They cannot accidentally propagate as a fatal graph
error. Present invalid owners still have an exact-source omission trace; that
trace refuses a candidate which kept either destination graph. Fatal known-kind
`PendingKind` errors explicitly stop incomplete conversion instead of exporting
natively supported but unimplemented classes as permanent unsupported loss.
All remaining class implementations still belong to the original 10D scope.

Negative underflow now emits both source-numeric and zero-canonicalization rows;
the latter retains decoded negative-zero and native positive-zero evidence.
The provenance inventory additionally freezes the actual engine handler,
instrument and effect-chain implementation. Five actual V1 controls now include
effect placement/connection refusal and declared-type modules under stale IDs.
Nine graph integration controls pass, covering both source versions, the split,
foreign instrument pairs, missing-owner handoff, pending classes and every
resolution state. Package/application Clippy and the actual V1 controls pass on
the repaired code. All nine integration controls join every JSON feature union.
A focused independent reread and complete gate remain required before adoption.

The [focused graph read](reviews/phase-10d-graph-parts-focused-review.txt) accepts
all seven repairs and finds no blocking defect. Its low-severity gaps receive
controls for an acyclic negative rename case, actual loader-sent port names,
a node moved within the correct instrument pair and a candidate keeping graphs
whose source owner was omitted. Historical initial counts now use past tense.
These are test/documentation-only repairs; producer and contracts are unchanged.
Author audit and final formatting/workspace Clippy/workspace test reruns cover
the additions, including every JSON feature union, without another broad review.

The first complete gate stops at the named development-consumer register: the
new graph-oracle support file was not yet declared in the application's allowed
test-source list. The repaired register explicitly names that test file and
checks that only `native_project_parameters.rs` includes it. This changes no
shipping edge. The failed run and its skipped final-recheck queue are not
acceptance evidence. A fresh complete gate runs after the final low-severity
controls and this test-boundary registration are stable.


The [graph-part quality receipt](reviews/phase-10d-graph-parts-quality-results.json)
records all 33 complete-repository/consumer commands passing on the final code,
including the nine graph controls under all eight JSON feature unions and five
actual V1 controls. Final low-severity tests and the consumer-source register
were stable before this fresh run. The actual loader-sent port names, acyclic
negative rename case, moved-node refusal and omitted-owner refusal all pass.
Existing report versions and native persisted meanings remain unchanged. This
qualifies the eighteen-kind graph-pool component and its source/report bindings;
resource/observation classes, owner metadata, groups, graph output/effect order,
whole-project conversion/publication and all remaining original 10D work/exit
clauses remain due. Final receipt/status documentation uses the fast documentation
gate and author diff audit. No native recovery or phase exit is claimed.

## Supporting source capture and report version 3 — active

The [additional report design](phase-10d-report-export-v3.md) addresses the
remaining converter's metadata/WAV sources and sparse Script values. An initial
independent consultation rejected the frame: source inventory/declaration binding,
metadata failure/missing-member rules, blob action restrictions, positional Script
attribution and sparse-value action constraints were incomplete. Further findings
covered original-byte ingress, cumulative bounds, exact wire details and failure
poisoning. The revised frame stated those boundaries explicitly and received the focused
independent design acceptance recorded below before capture implementation. It does
not adopt a persisted native change or qualify archive reads or sample conversion.

A preliminary source ingress change admits an exact byte slice with strict UTF-8,
without BOM stripping, replacement decoding or newline normalization. Trusted
payload limits are checked before conversion/copy, while callers still own bounded
I/O and decompression. The new control mutates the caller's buffer after admission,
pins retained CRLF/non-ASCII/negative-zero lexemes, refuses invalid UTF-8 and BOM,
and checks byte/index exhaustion. All eight `conversion_report` controls and
package all-target Clippy pass locally. The control is registered in the existing
eight JSON feature unions; execution of those unions and the required final gate
and independent implementation review remain due. Fast documentation checks and
all 52 checker unit controls pass before this work-record addition. Nothing in
this active record claims Phase 10D completion.

The [focused independent consultation](reviews/phase-10d-report-v3-design-focused.txt)
returns no blocking defect and accepts repairs of all nine initial findings.
Its optional clarifications are resolved in the frame: wire field types,
pinned effective ZIP names, canonical missing-WAV spelling, explicit blob-to-Sample
export witnesses, nonabsorbing capability deduplication, unsafe-container outcomes,
the shared source-name parser, strict future readers and the absence glossary.
The [initial rejection](reviews/phase-10d-report-v3-design-review.txt) remains
available. No design acceptance is claimed as implementation acceptance.

The source capture implementation now owns plain or complete supplied-bundle
payloads, original ordinals, safe logical names, exact digests and strict primary/
metadata indexes. It charges both original and logical primary name bytes; other
keys are charged once. Unknown entries remain opaque observations. Cumulative
limits apply before payload copies/index growth; failed admission, incomplete
inventory and explicit host abort prevent completion. Capture-issued coordinates
bind the exact Arc instance, distinguish JSON-field absence from missing layout
members, and refuse a missing canonical WAV when another spelling supplies its
ID. Capture completeness does not certify host reads or conversion coverage.
Six new controls cover these boundaries and are registered under all eight JSON
feature unions. At this initial capture stage, final capture checks, report V3
integration, logical Script resolution and final review/gates were still due.
The subsequent report implementation below supersedes that status; this initial
stage claimed no component adoption or phase exit.

The six source-capture controls and all eight existing report controls now pass
on the implementation, as does package all-target Clippy. A fresh read-only
independent implementation review ran separately from the accepted design
consultation. The initial JSON feature matrix additionally ran source capture,
report V1 and parameter-object/report V2 controls together under each of the eight
feature unions. Their terminal results are recorded below; these earlier running
processes were not themselves acceptance evidence. The complete required gate remains due before
commit/adoption.

The [source-capture implementation read](reviews/phase-10d-source-capture-implementation-review.txt)
returns no blocking defect. Its optional findings cover stale status prose, exact
error assertions, two exhaustion error forms, payload-bearing Debug output, the
trusted admission-order obligation and must-use annotations. Repairs below do
not treat this scoped read as acceptance of the unfinished V3 report integration.

### Multi-member export and logical Script destinations

The initial source-only feature matrix completed successfully for all eight
JSON unions before V3 report integration. This is pre-integration evidence, not
final evidence for the subsequent report changes. Source-read optional repairs
now redact derived Debug output, add must-use builder annotations and pin the
individual duplicate/directory and quota error cases. Cumulative name/payload
exhaustion returns CaptureError::Budget; JSON index exhaustion retains the nested
SourceError::Index cause. Both poison capture completion. Archive admission order
remains an explicit host obligation and needs archive-consumer tests.

The additional ReportBuilder::new_v3 now retains an immutable SourceCapture,
streams the exact member header and selects capture-issued coordinates. Primary
record remains convenient; record_at refuses a coordinate from another capture.
JSON, opaque blob and absent-member rows have the specified wire forms and action
restrictions. Source-specific capability deduplication refuses retargeting rather
than silently absorbing a different source. Version 1/2 goldens remain unchanged.

Logical Script destinations census DSP roots, ModMatrix children, Mod Grid roots
and their Matrix children. Reserved sparse values resolve directly to binary32
or, only for NativeAbsence, null; unreserved/non-Script destinations refuse.
Positional NodeField/SnapshotField subtrees that intersect actual Script
parameter_state coordinates refuse in V3. Existing older profiles retain their
path policy and reject all new coordinate/destination forms. Validating public
intermediate evidence preserves lexical JSON and poisons V3 on every failure.

Eight V3 controls add an independently assembled exact-byte golden, original
member lexemes, header escaping/budget edges, source lifetime/candidate witnesses,
all four Script ownership cases, null/action restrictions, protected containers,
source mismatches, nonabsorbing deduplication and once-per-key native capture
budgets. All 31 focused source/report/parameter-object controls pass locally;
these new controls join the required eight-union workspace feature matrix.
At this integration stage, final all-target Clippy, the complete required gate
and the full-scope independent review were still due; later results below
supersede this status. This is report infrastructure,
not the complete sample/Script converter, archive consumer, recovery or 10D exit.


The [full capture/report uncommitted read](reviews/phase-10d-report-v3-uncommitted-review.txt)
returns no blocking defect. Its optional status findings are corrected above.
The golden's Document-owned pcm_decoding row tests generic wire shape only; the
future retained-sample converter must emit the prescribed Sample-owned blob
witness. Source and candidate mismatches, action restrictions, sparse values,
protected Script coordinates, and exact V1/V2/V3 wire behavior are accepted by
the read. The index-path overlap scan's possible cold-path cost remains a named
first-complete-converter performance concern, not an execution or parity claim.
Package all-target Clippy and all 31 targeted controls pass. The complete
33-command repository/consumer gate is running on a recorded unchanged code
hash set; terminal command results and final receipt remain due before adoption.

### Metadata-free WAV witness — adoption prerequisite

The original capture/V3 implementation completed all 33 repository/consumer gate
commands successfully, on unchanged recorded code hashes. Before adopting that
component, the first sample-consumer audit found a missing case: valid V1 bundles
may have WAV library members with no metadata or referencing Sampler, so there is
no JSON declaration coordinate for their native PCM mapping. The full converter
cannot invent one or omit the valid unreferenced asset. That gate validates the
original prototype only; it is not evidence for the subsequent extension.

The [decoded-sample witness frame](phase-10d-decoded-sample-report.md) adds an
explicit source-member/native-Sample/PCM action. Its
[initial independent consultation](reviews/phase-10d-decoded-sample-design-review.txt)
confirmed the consumer gap but rejected missing alias, bijection, frozen-policy
and main-contract rules. The revised frame binds an explicit one-to-one intended
identity map, prepares immutable scalar evidence before consuming decoded assets,
rejects ambiguous aliases and contradictory full-blob dispositions, and requires
same-source Sample-owned decoding disclaimers and finish coverage. It fixes the
AssetId wording and integrates the proposed changes into the main V3 design.
At that revised-frame stage the focused independent design reread was running;
its accepted result and the subsequent implementation are recorded below. No
component adoption was claimed by that design stage. The
required final gate and implementation review must cover the stable extended
code before commit. The full original 10D objective remains unchanged.


The [focused decoded-sample design read](reviews/phase-10d-decoded-sample-design-focused.txt)
accepts all four blocking repairs and finds no remaining blocking defect. Its
optional clarifications make the action carry opaque prepared evidence, fix
path_hint: None explicitly, separate generic metadata/reference obligations,
and state that profile refusal applies to builder operations. A regression
control pins hound 3.5.1 through Cargo.lock; no shipping dependency edit is added.

The extension implementation now exposes immutable SampleMappings and opaque
SampleDecodeEvidence, prepared before decoder assets are consumed. SourceCapture
indexes unique WAV identities once and refuses alias resolution without a winner.
The report binds one intended map to source/namespace/owned Samples, verifies the
actual PCM/original IDs and imported origin, charges PCM JSON once per Sample,
and rejects retargeted clones, contradictory blob omissions and mismatched
same-Sample disclaimers in either order. Finish requires every bound mapping's
same-source decode/disclaimer pair. No native asset or decoder is kept in rows.

Nine new controls pass with all 31 prior focused controls (40 total), including
an independently assembled canonical PCM digest and exact new action spelling,
metadata-free unreferenced input, numeric edge/signed-zero/parser-version controls,
equal-content distinct identities, alias/mapping/source/candidate failures,
origin/original-byte checks, both record orders, repeat/rebind rules and budget
edges. They are registered under the persistent eight-union feature gate. The
extended code still needs its independent implementation reread and a fresh
complete gate; the earlier 33-command result is only the pre-extension baseline.
This is not complete resource conversion or Phase 10D exit.

The [decoded-sample implementation read](reviews/phase-10d-decoded-sample-uncommitted-review.txt)
finds no blocking defect. It accepts opaque evidence, unique/bijective intended
mapping, source/candidate checks, pair/omission ordering, lifetime, exact output
and budgets, old-profile refusal and the nine feature-control registrations.
Its optional multi-hound observation receives a test-only repair: the lockfile
control now requires exactly one hound package as well as version 3.5.1. All nine
decoded controls pass after that change. No production or contract code changed.
The final receipt must separately record affected post-repair feature checks;
the complete gate began before this last test-only assertion was tightened.
The generic unqualified-row caveat remains an explicit complete-converter trace
obligation, rather than a claimed property of every arbitrary report producer.


The [final capture/report quality receipt](reviews/phase-10d-report-v3-quality-results.json)
records all 33 complete-repository/consumer commands passing on the extended
implementation. Only the parser-version test assertion changed after that run
began; final formatting, package all-target Clippy and all nine decoded controls
under all eight JSON feature unions passed on the final test. All twelve final
code/test/fixture hashes are verified, and the complete workspace gate contains
all 40 source/report/parameter controls under every JSON union. Initial design
rejections, their focused accepted rereads and both scoped implementation reads
remain linked; no review waiver is used.

This qualifies the source capture, additional V3 report, logical Script
coordinates and decoded-sample witness only. Report V1/V2 goldens and native
format 2 are unchanged. Complete sample/Script conversion, source metadata,
resource/observation classes, full project publication, archive/recovery and all
remaining original 10D exit obligations remain due. Final receipt/status prose
uses the fast documentation gate and author diff audit; no phase exit is claimed.

## Complete sample library

The standalone [sample-library converter](phase-10d-sample-library-work.md)
qualifies complete WAV census, physical admission/work limits, per-leaf metadata
repair and immutable final-candidate report production. The provenance inventory
includes bundle.rs with source revision
7fe1dd4cdca712093be9c4ec686e980aa260f557766d316ef694f3db20b0a7fb;
constructor/descriptor payloads remain unchanged.

The [initial design consultation](reviews/phase-10d-sample-library-design-review.txt)
required five source-policy repairs: whole-table V1 rejection versus per-leaf
salvage, ignored shape-info fields, source playback region bounds, hypothetical
shadowed-row projections and corrupt-header budget precedence. The
[focused consultation](reviews/phase-10d-sample-library-design-focused.txt)
accepted those repairs and required STATE-0056 reconciliation. The
[final design read](reviews/phase-10d-sample-library-design-final.txt)
accepted that reconciliation and clarified source typing, nullable-owner targets
and the strict adapter's separate scope.

The [initial implementation read](reviews/phase-10d-sample-library-implementation-review.txt)
required support for V1's positional struct sequences, present-JSON-only V4 tags,
pre-decode entity admission and precise region-child diagnostics. Author audit
also required physical container-width admission before work grants. The
[focused implementation read](reviews/phase-10d-sample-library-focused-review.txt)
accepts all repairs without a blocker. It confirms that ID rows use the report's
declared identity mapping, not numerical equality or source ordinal reuse.

The [quality receipt](reviews/phase-10d-sample-library-quality-results.json)
records all 33 repository/consumer commands passing without warnings. All 13
library and four V4 controls execute under all eight JSON feature unions. Seven
actual V1/application controls cover both source versions and all nine Echoing
WAVs with exact decoded PCM agreement. The optional sequence-test gap is closed:
the actual V1 DTO accepts `[[]]`, rejects short/over-long roots, rows and regions,
and a valid companion row proves whole-table rejection during actual bundle
loading. That final test-only hardening passes formatting, application all-target
Clippy and all seven source controls; production code and other gate input hashes
remain unchanged. The preliminary interrupted matrix and the first complete
attempt's repaired test lint are not acceptance evidence. No review waiver is used.

This qualifies library value/assets/report staging only. Native format 2 and
report V1/V2/V3 meanings remain unchanged. Sampler-node adaptation, complete
Script/resource/observation conversion, parent project publication, production
archive/recovery and every remaining original 10D work/exit item remain due.
Final receipt/status prose uses the fast documentation gate and author diff audit.

## Sampler nodes and resource maps — qualified root component

The [Sampler frame](phase-10d-sampler-work.md) covers the library-to-node
identity boundary, derived maps/zones, complete scalar/reference histories and
source-selection versus exact-key hydration. Independent design consultation was
required before adopting the reference-omission policy; its results follow.

The initial five development-only actual V1 controls passed: complete constructor/setter
snapshots with lossless u64 IDs, object versus numeric saved-reference
interpretation, SampleId objects on recognized scalar keys and BTreeMap alias
order, actual project hydration restricted to the exact saved object key, and
the selected-B/played-A case with actual rendered buffers.
The hydration control runs both accepted project versions and observes the actual
SampleMissing diagnostic independently from the stored selected ID. Targeted
headless application Clippy passes. No native Sampler conversion/adoption or
phase exit is claimed by these source controls.


The [initial Sampler consultation](reviews/phase-10d-sampler-design-review.txt)
blocked the first frame for active crop/loop metadata that V1 hydration ignored,
incomplete selected-versus-loaded observations, undefined invalid/numeric/default
reference classes and an overstated library failure classification. The revised
frame uses full-frame loop-free zones, explicit hydration-request/root observations,
source-qualified numeric references and descriptor-default invalid-leaf repair.
It keeps the library's Retained/Omitted/Undeclared vocabulary, explicitly scopes
root instrument patches, and reports metadata-root repair per node. The revised frame proposed report
V5 for typed resource observations; older profiles keep their meanings.
The [focused Sampler consultation](reviews/phase-10d-sampler-design-focused.txt)
accepts the revised frame for implementation. The standalone model now constructs
one full-frame map per retained sample plus an empty unassigned map, replays
Sampler references and scalars, and emits typed report V5 observations. Root graph
conversion consumes the same checked resource context and omits a final unavailable
Sampler together with its dependent edges. At that point implementation
qualification remained due; final results are recorded below.

Six actual V1/application controls now pass, including all nine Sampler nodes in
the complete Echoing source graph pools. Each node retains its exact source sample
binding and a full physical PCM region without an active metadata loop. This is
component integration evidence, not complete project conversion or publication.
The model tests additionally cover immutable source bindings, modified nodes/maps,
missing library bindings, report budgets, exact V5 action encoding, metadata root
differences and dependent graph omission. These targeted controls did not establish final independent implementation
review or the complete repository gate; final results follow below.
The complete original 10D objective remains active.


The [initial implementation review](reviews/phase-10d-sampler-uncommitted-review.txt)
found three blocking report defects: a positive hydration request followed by a
zero final selection missed its per-node diagnostic; unavailable references lost
the interpreted u64/normalization flags; and an omitted exact-key reference got
both an event omission and a duplicate hydration omission. The repair retains
typed resource observations for all outcomes, with explicit null native IDs when
unavailable/omitted, compares hydration IDs including zero and justified roots,
and emits one omission disposition per reference leaf. New regression controls
cover all three findings and the omitted-versus-undeclared outcomes. The repair required a focused
independent implementation reread and fresh complete gate, recorded below. The first
gate attempt was stopped during workspace tests after the review; it is not final
qualification evidence.


The [focused implementation reread](reviews/phase-10d-sampler-focused-review.txt)
finds no blocking defect after the three report repairs. The actual selected-zero
V1 render control still plays the exactly hydrated buffer. All fifteen native
Sampler controls and six actual V1/application controls pass, including native
envelope/digest/identity round trips and report readability after native input
owners are dropped. Every JSON feature-union run is required to execute the full
fifteen-test Sampler target by name. This focused read preceded the fresh complete gate; its
passing result is recorded below and does not establish phase exit.


The [Sampler quality receipt](reviews/phase-10d-sampler-quality-results.json)
records all 33 repository/consumer checks passing without warnings on the exact
27 code/test/fixture hashes. All fifteen model controls execute under each of the
eight JSON feature unions; six actual V1/application controls include the nine
Echoing root Samplers. The initial interrupted gate is excluded. Independent
implementation and focused reads are retained, with no review waiver.

The [bounded scope review](reviews/phase-10d-sampler-scope-review.txt) confirms
that Mod Grid has a separate real Sampler consumer, while Matrix children are
Control Scripts rather than nested Samplers. The nonexistent-profile statement
was removed from active scope prose and the adjacent draft project-converter
frame. That draft is separate unfinished work, not this component's qualification.
Root Sampler conversion is qualified; the complete converter/publication, Mod Grid
Sampler profile, archive/recovery, native corpus and every original 10D exit
obligation remain due. Final status/receipt prose uses the fast documentation gate.


## Complete project converter — active frame and source controls

The [whole-project frame](phase-10d-project-converter-work.md) preserves the full
original converter/publication scope. The
[initial consultation](reviews/phase-10d-project-converter-design-review.txt)
found nine blocking gaps across Matrix source interpretation, Script bindings and
audio domain, cross-owner field/automation rules, load-time graph rewrites,
protected Application opening, corpus coverage and a nonexistent nested Matrix
Sampler profile. The author verified the findings against current code. The
old single-graph grouping claim was already obsolete: the actual canonical
instrument layout and qualified group adapter span patch and channel graphs.

The [focused consultation](reviews/phase-10d-project-converter-design-focused.txt)
accepts the repaired policies except for two remaining defects: omitted numeric/
bool Matrix selector interpretation and inconsistent register counts/constraints.
The latest frame states the independent numeric enum-index route, uses the actual
231-path partition of 162 component addresses and 35 gaps, and reconciles the
position constraints with the existing instrument scope. Static voice source
getter controls exclude automation overrides and modulation offsets, selecting
Base rather than the first proposal's Automated layer for the thirteen controlled
kinds. The final bounded semantic reread below resolves these repairs before policy adoption.

The [conversion corpus](inventories/project-conversion-corpus.json) now names all
28 current V1 inputs under both assets/examples/projects and corpus/v2-reference/projects,
including exact container/version/content hashes. A development control checks
that inventory against complete directory discovery and actual source bytes,
including the bundled ZIP primary. Matrix controls execute actual Session.apply_patch
and distinguish raw sorted duplicate/prefix observations, string fallback/display
aliases, numeric/bool selectors, overflow and ignored SampleId objects. A stale
prefix is counted by the prepass even when the subsequent actual handler reports
InvalidModuleId; the control observes that diagnostic rather than accepting it as
a successfully loaded source module. Initial development compilation failures
and the first incorrect no-diagnostic assertion are excluded.

The new source controls and frame are uncommitted. They are inputs to the complete
converter, not an implemented standalone whole-project entry, Application handler,
archive/recovery result or phase exit. The qualified root Sampler remains on
commit 1fc6b6b8; the complete 10D objective is unchanged.


The [final bounded consultation](reviews/phase-10d-project-converter-design-final.txt)
finds no blocking defect in the repaired numeric selector, static Base-layer,
non-scalar refusal and register policies. It reuses the prior focused read for
unchanged remaining policies. Optional wording now distinguishes macros/fixed
Kinetic roles from positional role addresses and names the 231-field register
partition precisely. These are author-audited wording repairs, not a new mapping.

All 24 development-only best-effort source controls pass, including the five new
Matrix/getter controls and exact 28-input census. Headless application Clippy,
formatting and the fast documentation check pass on the current draft. The full
converter code, source-category/profile qualification, protected handler and all
remaining original 10D delivery/exit requirements are still due; design acceptance
and source controls are not their completion evidence.


The next uncommitted bootstrap expands the embedded catalogue to all 26 source
kinds represented by the current native node model (Control/Audio Script share
one native variant). It captures actual constructor/descriptor data and response
curves, including the V1 visualizers through one named development-only engine
edge. The normal/build model dependency closure still excludes that engine, as
checked by the existing resolved-graph guard and the new named-oracle control.
The embedded-only table advances to internal version 2 with required curve data
and explicit old-table rejection; native format 2 and report V1-V5 meanings do
not change. Its decoder is private and accepts only the built-in artifact.

The initial bootstrap kept the new Script/Matrix/observation graph routes at
PendingKind until their consumers were implemented; the observation progress
below follows that capture-only stage. Source knowledge alone must not activate them or
reclassify an unfinished supported mapping as permanent loss. The eighteen
reference-free graph controls remain explicit; Sampler retains its checked
resource context. The constructor/descriptor capture, 67 targeted regressions,
three catalogue rejection controls and both named/dependency boundary controls
pass. This is targeted bootstrap evidence, not complete-gate or implementation
review qualification of the remaining converter. The complete original scope
remains due.


The uncommitted observation consumer now maps all ten authored controls of
LevelMeter, Oscilloscope, SignalMonitor and SpectrumAnalyzer through the common
native scalar/parameter-object producer. Actual constructors and thirty endpoint/
interior setter cases round-trip through independently read typed native fields.
Native requests, zero capture windows, trigger type fallback, declared defaults
and nonfinite input diagnostics are exercised explicitly; captured frames, buffers,
subscription state and sample-rate/runtime counters remain absent.

The graph control now covers all twenty-two scalar kinds, with twelve voice and
ten channel nodes, complete header/layout/default reports and fresh IDs. Known
source kinds without a native representation get an owning UnsupportedKind and
dependent edge omissions. At this historical bootstrap, supported Script, AudioScript and ModMatrix
consumers were fatal PendingKind; the later consumers below replace those guards.
Sampler still requires its checked resource context, which the remaining
PendingKind regression now covers.

The in-memory NativeAssignment field is now named source_state_unrepresentable
instead of source_setter_refused. Actual SpectrumAnalyzer accepts an infinite
V1 Gain value; the converter cannot use that state as a finite native fallback.
The new name states that distinction without changing native/report encodings.
All repository-local consumers are updated. The new checks pass as thirty-six
model/graph/source tests, and model Clippy is clean. The feature-union driver now
requires the observation constructor/setter and source-value cases by name.
Independent uncommitted implementation review and the complete gate are still
required for this cumulative work before commit. No complete project converter,
protected handler, archive/recovery delivery or original phase exit is claimed.

At the initial Script-census checkpoint, preparation had an immutable
source-scoped census. It selected only the exact active slot "1", preserves invalid authored text, records ignored
slots and malformed source members, reserves the sorted union of parsed knob
declarations and valid saved parameter names, and collects deduplicated lexical
module selectors. Omitted lexical instances mean one; explicit zero remains zero.
Control and structural stereo AudioScript domains are selected from source kind,
independently of source compilation or mono output spelling. Parser recovery does
not erase retained saved names. The census has no native node/report destination
authority and does not yet interpret saved values or activate the graph route.

Five integration controls cover source ownership, slot selection, malformed text
and members, deterministic reservations and selector agreement with actual compiler
inputs. They were named in the JSON feature-union driver. At that checkpoint,
the remaining Script work was saved-value disposition, checked complete-graph
binding and candidate-bound reporting; the Script/AudioScript/Matrix graph
routes were still pending.

A further development control installs actual compiled knob declarations on both
V1 Script kinds through the public graph API. It observes the separate cached
descriptor refresh, then checks declared-range normalization of stored base
values, exclusion of live automation/modulation, and the setter's retention of a
saved value outside the declared range. The actual voice resolver reads this
cached descriptor and graph getter. This supplies the previously missing dynamic
knob getter evidence; it does not yet implement or qualify native bindings. The
initial control omitted the descriptor refresh and failed because the cached
descriptor still had no knob; only the corrected explicit refresh sequence passes.

The five census controls and ten graph regressions pass on this draft. Model
all-target Clippy and headless application Clippy for the changed integration
target are clean, as are formatting, diff whitespace, the fast documentation
check and its 52 unit tests. These are development checks; the cumulative
independent implementation review, feature-union execution and complete gate
remain due before commit.

The next Script stage prepares sparse authored values against the complete name
history. It compiles only to discover the V1 root descriptor's current knob set;
the bytecode is not persisted and this is not an execution-fidelity claim. The
actual descriptor lookup gives stable names precedence over display aliases and
applies case/underscore normalization. Source BTreeMap order determines the last
write, and earlier aliases are marked shadowed without reassigning logical IDs.
Resolved display aliases are not diagnosed as invalid saved logical names.

Finite active and inactive numeric/bool requests are retained, including values
outside the declared range. Inactive values are explicitly source-inactive.
Active string choices follow the source descriptor's no-choice zero fallback;
inactive strings do not invent a scalar. Foreign SampleId objects remain ignored
identity, never a float. Malformed or nonfinite active requests remove a prior
alias write and select the declaration default through sparse absence. Nonfinite
intermediates have explicit diagnostic encodings. Failed compilation retains the
source text, name history and finite inactive values; it creates no fake program,
active descriptor or implicit stored zero. These value dispositions still need
their candidate-bound report producer and full graph binding.

The expanded nine Script controls pass, including alias collisions, stable-name
precedence, sparse-default restoration, foreign identity no-op, source inactivity,
binary32 narrowing, signed zero and nonfinite diagnostics. Seven actual V1
Matrix/Script controls pass, including a new Session.apply_patch test proving
post-compilation alias restoration in sorted source-key order for both root
Script kinds. The public graph/setter control additionally checks bool, integer,
float, unknown choice, foreign identity and accepted infinite V1 values. Model
all-target Clippy, headless application integration-target Clippy and the fast
documentation gate with 52 unit tests pass. The JSON feature-union driver now
requires all nine Script controls; its eight-union execution and the cumulative
independent review/complete gate are still due. No graph route or phase exit is
activated by this value-preparation stage.

The uncommitted graph producer now stages root Script and AudioScript nodes with
fresh central ScriptStateIds, then resolves bindings only after every retained
root node and Script knob history exists. The second pass validates target
membership and updates both the returned nodes and the exact expected report
trace. At that checkpoint Matrix remained pending. Reference matching uses actual output-port-first
lookup and exact source parameter type IDs, independently of saved-value aliases.
Static qualified reads use their native field projection with Base and
NormalizedDescriptor; active Script knobs use their owner's retained local ID
with the separately controlled dynamic Base getter. Real signal reads carry a
previous-block timing disclaimer; they do not infer AudioSignal from a name.

Missing/omitted/invalid owners, cross-graph targets, absent members, inactive knobs
and unsupported Kinetic output reads keep source text with named missing-binding
diagnostics rather than fabricated zero constants. Non-scalar sample identity is
a separate refusal. Unfinished supported getter qualification (currently the
observation voice kind) and nested native scalar projections remain fatal pending
errors, not permanent source omissions. They remain required converter work.

The Script report producer requires report V4 or later, binds the original source
Arc, frozen catalogue and complete expected node, and poisons completion after a
failed emission. Source, structural domain, fresh state and binding table have
explicit destinations; local values use ScriptParameter destinations, never paths
through parameter_state. Sparse declaration defaults, nonfinite requests,
inactive values, ignored slots and shadowed aliases have explicit dispositions.
Execution and compilation diagnostics remain unqualified. Native V2 and older
report meanings do not change; this is still a component of the full project
conversion/publication objective, not a whole-project opening or phase exit.

The fifteen graph controls and nine Script controls pass, including forward
references, native versus local parameter addressing, duplicate-owner omission,
cross-graph and inactive/missing-member refusals, Kinetic output classification,
structural right-channel retention with mono or malformed audio text, sparse and
shadowed reports, old-report refusal and changed-candidate poisoning. The named
development-only visualizer edge guard and model all-target Clippy pass. All
fifteen Sampler controls and twenty-six actual application best-effort controls
also pass after the graph staging change. The full cumulative review, feature
matrix and complete gate remain due; no phase qualification is inferred.

Script binding now reads compiler declarations and the actual V1 voice resolver,
so the frozen provenance inventory additionally covers all twenty-two tracked
synth_script Rust/manifest inputs and voice.rs. Its regenerated revision is
404e1e7b61d6d54b824bf7dcb78eae4e0ec55940f27fde76dd50ecaf17d80d61.
The source-hash control explicitly requires the compiler, parser, AST, symbols
and voice resolver. The embedded table shape and source constructors/descriptor
values are unchanged by that provenance expansion.

Author audit found a further unfinished source profile: parse_mod_slot_key accepts
numeric spellings such as "01" and "+1" as root slot one. The original census's
blanket ignored-slot classification was therefore too broad. Such aliases now
have a PendingSlotAlias census fact and a fatal graph-stage guard before any
native result/report can claim source inactivity. The report producer also
refuses that pending fact. Canonical "1" remains implemented. Conversion of the
alias sequence and its successful/failed compile/remap ordering remains required
work; this guard is not an approved permanent omission or a narrower exit. The
actual Session.apply_patch alias control now exercises all three spellings for
both Script kinds.

After the alias guard repair, all fifteen graph and nine Script tests pass.
The actual application control confirms "1", "01" and "+1" load successfully
for both V1 Script kinds. Model all-target and changed application-target Clippy,
formatting, whitespace and the fast documentation gate with 52 unit tests are
clean. The regenerated catalogue's five ordinary conformance tests and the
fifteen Sampler regressions also passed. No qualifying independent implementation
review or complete/feature-union gate has yet been run for this cumulative draft.

The [slot-alias correction](phase-10d-script-slot-aliases.md) now has a bounded
independent [design review](reviews/phase-10d-script-slot-alias-design-review.txt)
with no blocking defect or false source claim. The author reported the findings
before implementation. Actual Session and real module controls agree on source
key order, failed-compile retention, changed surviving defaults, declaration
reordering and removal/reintroduction, with saved aliases and foreign SampleIds
applied after remapping. Both Script domains are exercised. This design read is
not the cumulative uncommitted implementation review.

The draft replaces PendingSlotAlias with a complete numeric-one source census.
It selects the last successful program, or the last authored String if every
compile fails, and reserves names across all candidates. Successful program
remaps use the pinned off-thread ScriptParams law; finite surviving defaults
that differ from the selected declaration default become explicit logical values
with their original program coordinates. Later saved requests shadow or reset
these values according to the existing declared policy; foreign identities do
not write. Replaced source and failed alternatives remain source-shadowed or
invalid-program rows with retained original text. Selected aliases have a named
spelling normalization. Nonfinite source defaults have an explicit diagnostic
instead of a stored nonfinite value. The previous temporary slot-alias guard is
therefore removed; remaining getter/projection and Matrix work is unchanged.

All seventeen graph and twelve Script controls pass after alias implementation.
They cover both source versions/domains, last-success and all-failed selection,
retained failed text, constructor-default origins and resets, saved writes versus
foreign identities, and report rows that cannot claim a shadowed carried value.
The actual V1 sequence control also verifies that an infinite constructor default
survives a later finite declaration in both the Session mirror and real module;
the native preparation diagnoses it and keeps its stored values finite. Model
all-target Clippy and the changed headless application-target Clippy pass, as do
formatting, whitespace and the fast documentation gate with 52 unit tests. The
JSON feature-union driver at that checkpoint required all twelve Script and
seventeen graph names;
its full execution, cumulative independent implementation review and complete
repository gate remain due before commit. This is progress toward full 10D,
not a reduced phase exit.

The remaining MSEG and SignalMonitor Script projections now use existing native
contracts. All forty-eight MSEG segment fields use MsegSegmentSlot.parameter_key
with the declared Time/Level/Curve role, preserving fixed role identity rather
than deriving a key from an array pointer. SignalMonitor's four actual getters
join the static Base-layer controls; the control requires all four fields rather
than permitting a skipped field to pass. A graph control checks all fifty-eight
MSEG/monitor descriptor fields, including renamed fixed controls, exact target
nodes and explicit Base/NormalizedDescriptor bindings. No new native key spelling
or persisted meaning is introduced.

Root project loading separately skips the three visualizers and SignalMonitor.
Their retained native nodes now receive v1_project_observation_not_installed
diagnostics in addition to graph execution disclaimers. An actual Session control
checks four skipped module results and an empty installed graph; the complete
twenty-two-kind graph control requires exactly four such report diagnostics.
Getter qualification is therefore not presented as proof of V1 project execution.

Matrix input preparation now has a source-scoped raw instance census and typed
source/destination interpretation. It counts zero, duplicate, stale-prefix and
later-omitted declarations before filtering, preserves sorted repeated source
instances, applies the literal Patch key suffix string upgrade, and keeps display
aliases/plain-parse fallback separate. Numeric/bool requests and exact foreign
SampleIds use the previously qualified common source decoder. The census uses
the graph pool's streaming trusted row bound and rejects parameter profile or
version mismatches. Four named controls exercise these routes, and the JSON
feature-union driver requires them. This is reference interpretation only:
native Matrix slot projection, child programs, diagnostics and complete graph
binding still needed their producer at that checkpoint; its graph route was
still fatal PendingKind.

At that checkpoint the draft passed seventeen graph, twelve Script and four Matrix-reference
tests, including all fifty-eight MSEG/monitor fields and four explicit observation
loader disclaimers. All nine actual application Matrix/Script/observation source
controls pass. Model all-target Clippy, changed headless application-target
Clippy, formatting, whitespace and the fast documentation gate with 52 unit
tests are clean. The expanded feature-union driver is compiled but its complete
eight-union run, cumulative independent implementation review and complete
repository gate are still due before commit. Full project conversion/publication
and every remaining original 10D requirement remain active.

Matrix preparation now replays all sixty-five stored source roles from the frozen
constructor before native graph references are resolved. The source owner must
be an actual Matrix entry inside the exact raw census scope with a matching
version; all roles are checked for complete/unique valid coverage. Missing,
malformed and present parameter objects are distinct. Every recognized leaf
retains its typed request, source-state result and numeric/reference stages;
malformed leaves carry their actual decode failure and declared constructor
fallback. Later source aliases shadow the same typed role. Exact foreign sample
identities remain ignored requests and never become routing scalars. Unknown
keys are separate dispositions. The stage grants no native IDs, report evidence
or publication authority.

Two added actual-oracle controls compare all sixty-five roles across four numeric/
bool/overflow requests (260 complete-state comparisons) with real V1 setters,
and verify constructor defaults, malformed leaves, alias ordering, foreign IDs,
source ownership and version refusal. This is source-state reconstruction, not
native Matrix slot or execution acceptance.

ScriptSourceProfile now explicitly distinguishes RootControl, RootAudio and a
typed MatrixSlot. Each Matrix role compiles in the V1 single-output Control
dialect, with numbered CV ports and local knobs disabled. All source key aliases
for that role use the already qualified successful-program selection. Other
Matrix positions are handled by their own child preparation, not ignored. The
Matrix program census keeps only roles with authored String content, retains
failed authoring text and diagnostics, and diagnoses malformed objects/keys/values
without fabricating children. Parent Matrix parameters are excluded from both
the child name census and value replay. The first child-isolation control caught
an unguarded value-replay read after the name-census guard; it was repaired before
the next verification run. At that preparation-only checkpoint, native child IDs,
complete binding, slot projection and candidate-bound reports were still due.
The native component checkpoint below implements these parts.

After that repair, all 49 targeted model tests pass: seventeen graph, twelve
Script, twelve constructor/value (including the two Matrix replay controls),
four Matrix-reference and four Matrix-program tests. The actual application
source controls pass as ten tests, including Matrix single-output dialect and
per-slot compile-failure retention. Model all-target and changed headless
application-target Clippy are clean. The named source-oracle dependency guard
passes and compiles the expanded feature-union driver. Formatting, whitespace
and the fast documentation gate with 52 unit tests pass. Full feature-union
execution, independent cumulative implementation review and the complete gate
were due at that preparation checkpoint; it did not claim native Matrix publication.


## Native Matrix component and cumulative review repairs

The current draft activates native Matrix graph construction, all sixteen slot
roles independently of grid visibility, fresh owned Control Script node/state
identities, complete forward graph binding and candidate-bound parent/child
reports. Twenty graph controls include valid forward references, slot sixteen,
owned children, failed references, parent/child tampering and older report refusal.
This is component construction, not Application publication or phase acceptance.

The independent [component read](reviews/phase-10d-matrix-component-review.txt)
found stale status prose, conflated Matrix omission reasons, incorrect ignored
Script-field dispositions, missing child identity reporting and an unqualified
normalization claim. Repairs distinguish omitted, undeclared and invalid owners,
cross-graph topology and unsupported Kinetic outputs. Supported but unrepresented
Matrix projections retain explicit NativeAbsence and named capability diagnostics;
they are not labelled as unsupported module kinds. Non-consuming scripts fields
are SourceIgnored. Each retained Matrix child has its own source-slot entity row.

Parameter bindings preserve the authored Base/NormalizedDescriptor representation
and qualified source getter observation, but no native descriptor range/curve
transform has been qualified. Every such reference now carries the specific
v1_script_descriptor_normalization_unqualified capability. Capturing and checking
the frozen V1 ranges/curves does not establish native equivalence. The existing requested-graph conformance provider in tests/document.rs refuses
this representation rather than silently treating it as physical. That provider
is not a production lowerer. Matching native normalization metadata or an explicit
production preparation refusal remains required.
No native format or existing report enum meaning changes in these repairs.

Post-repair targeted checks, focused independent reread, the eight JSON feature
combinations and the complete repository gate remain due before commit. All
whole-project, Application, archive/recovery, corpus and original phase-exit work
remains active.


The focused component reread accepted the repaired Matrix dispositions, child
identity witness, SourceIgnored policy and explicit normalization limitation. It
caught that JSON Value equality loses signed-zero distinctions and identified
four remaining unmarked historical status statements. The golden comparison now
sorts object keys recursively and compares serialized values, preserving number
signs/types and array order. Those historical statements are labelled by their
checkpoint. The SourceIgnored control also explicitly checks version-two refusal
and poisoned completion before its version-four acceptance. Matrix invalid-address
handling is defensive: the producer builds each address from a closed ModuleType
prefix and u16 instance, so this branch has no externally constructible witness.
Post-repair qualification and the complete original phase remain due.


The [final bounded reread](reviews/phase-10d-matrix-component-final.txt) confirms
that sorted serialization preserves signed zero, numeric types, number values and
array order under the JSON feature combinations, and that the SourceIgnored
version-two refusal/version-four acceptance control is correct. It found one
additional historical pending-route sentence; the author corrected its tense and
self-audited the remaining checkpoint wording. This editorial repair changes no
reviewed contract, conclusion, evidence method or code boundary and uses the
PROCESS author-audit rule rather than another broad review. The complete gate
is running on the repaired code; no full qualification or phase exit is claimed.


## Qualified Script, Matrix and observation component

The [quality receipt](reviews/phase-10d-matrix-quality-results.json) records all
32 complete repository commands plus the standalone serialization consumer test
passing, without compiler warnings/errors. The workspace boundary driver executes
all eight JSON feature combinations, including twenty graph and twelve Script
controls. The actual application target passes 243 tests, including all 29
best-effort V1 source controls and exact discovery of the 28-input corpus.
The receipt checks every changed code/build/data input against the gate's initial
hashes; only mechanical status/review documentation changed during the run.
Final status/receipt prose receives the fast documentation gate separately.

This qualifies the cumulative catalogue/curve capture, observation scalar mapping,
root Script/AudioScript aliases and values, complete graph binding/report traces,
and native Matrix slots/owned children. It does not qualify native descriptor
normalization equivalence, a whole-project converter or Application publication.
All remaining original 10D work, including production archive/recovery and
P10C-R003, remains active. The next converter work is whole-project owner census,
instrument/track/song/graph/automation transfer and protected fresh-document opening.


## Whole-project owner census and instrument field preparation

The next converter stage inventories the seven project-level identity pools:
instruments, tracks, patterns, return buses, sections, Note Grids and Mod Grids.
It reuses the existing typed V1 keys, including real instrument zero and full
u64/u16/u32 source ranges. All colliding declarations remain visible and ambiguous
before owner-content filtering; none wins by source position. Original row order
retains the first source declaration even when invalid or ambiguous, for the later
focus fallback. Missing identities, invalid identities and scalar owners have separate facts; absent/invalid pools distinguish a missing/invalid song
parent. The raw source remains immutable and strongly owned, and foreign equal-
text captures cannot authorize lookup.

Falsifiers are a lost raw declaration, collision resolved by filtering, source
order used as native identity, foreign-source lookup, or silent row truncation.
Per-pool and cumulative limits charge malformed and colliding rows before any
filtering. Source allocation cursors remain raw observations, never allocation
authority. The shared bounded-array reader is extracted without changing the
existing graph/Matrix limit and syntax-error behavior.

At the initial checkpoint, eight census, twenty graph and four Matrix-reference
tests passed, together with model/Core all-target Clippy, formatting and
whitespace checks. The driver then required eight census controls; the ten-control
repair below supersedes that count. That checkpoint did not qualify the updated
JSON-combination run, independent review or pre-commit gate.
This stage creates no native owners, report or Application publication. Full
owner/field construction, protected opening and the complete original 10D scope
remain due.


The [owner-census read](reviews/phase-10d-owner-census-review.txt) found that the
initial object-only draft missed V1 record sequences, including mixed-shape
identity collisions and the six pools in a positional Song. It also found that
an unreadable pool could be labelled undeclared. The repaired census accepts
object and sequence owners, keeps exact identity-leaf paths, and reads Song pool
positions from its pinned persisted field order. Empty records have missing
identity/pool facts rather than a fabricated identity. Invalid/missing parents
and invalid pools return UnavailablePool. The later absence repair below supersedes
this checkpoint's optional-pool lookup behavior.
Readonly paths are observations for the held source, not source authorization.

Ten census controls now pass together with the twenty graph and four Matrix
controls. The initial eight-test JSON-combination run passed all eight settings
before this repair; it is historical evidence only. A new actual V1/application
control checks all seven complete owner records and positional Song through the
real derived/custom deserializers before checking the source coordinates. That
actual V1 control passes for both source versions. Updated feature checks, focused
independent reread and the pre-commit risk-selected gate remain due; no new
component qualification is claimed yet.
The entire original 10D scope remains active.


The focused owner-census reread confirmed the positional-record and unreadable-
pool repairs but caught that required pool absence still shared the optional
Absent class. Instruments, patterns and tracks now use MissingRequired and return
UnavailablePool when absent, including short positional Songs. The actual V1
control removes each required member from a complete project, observes V1's
refusal and checks the census result. The new helper's sole integration-test
includer is pinned like the existing source oracles. These source-contract repairs
require updated checks and a focused reread before qualification. No native owner
construction/publication or original phase-exit obligation is discharged.


The final focused read caught that a short positional Song still made an absent
optional field look like a read, empty pool. The repair makes absence a separate
lookup outcome, AbsentPool, for both object and sequence records. Undeclared now
requires an actually present source array with no matching typed declaration.
Missing required fields and unreadable shapes still return UnavailablePool.
This is a raw declaration census, not whole-Song validation: malformed metadata
or truncated parents must not hide declarations already present. Defaulting an
absent optional pool belongs to later owner construction and its explicit report.

The actual V1 control now first accepts its normalized positive input, checks
missing-field error causes, and exercises Song lengths on both sides of V1's
last required position. It checks that present declarations survive even when
V1 refuses the parent, and that absent fields never become Undeclared. Object
and sequence absence use the same factual rule. Updated checks and a focused
reread remain due. Interrupted feature runs are not qualification evidence.


The bounded absence reread accepts the census logic but caught a circular
expectation in the truncation control. The test now derives each expected pool
class from its independently specified source position, the truncation length
and the V1 required-field rule, before checking any census output. Present pools
must retain exactly one original typed declaration and its original source path.
The full positional control separately holds those positions to real V1 decoding.
This is an evidence repair; updated targeted checks and its focused reread remain
due before qualification.

The first reservation draft used one central AllocationBatch and kept source
ambiguity/absence/unreadability separate from reservations. Its namespace/floor
lookup check was insufficient provenance and is superseded by the actual batch
identity checks below. An instrument reserves its instance, patch,
channel and distinct voice/effect graphs; a return reserves its bus and graph.
Other project owner domains receive their own typed IDs. Reservation is not
retention, candidate validation or publication, and no source cursor sets a floor.
Tests and independent review of this new reservation scope remain due.


At the first reservation checkpoint, five controls passed, but they did not
prove batch provenance: a sibling could have the same namespace/floor. They also
did not prove preflight ordering for the aborted empty case. The six-control
repair below supersedes those claims. The raw census was retained, IDs were
centrally minted, and no reservation represented retained content or publication.
Model Clippy and the extended actual V1 truncation control passed at that
checkpoint; final independent review, JSON combinations and pre-commit gates
were still due. All original 10D work remained active.


The joint reservation read accepted the repaired truncation expectation and
found a provenance hole: namespace/floor alone did not distinguish sibling or
stale batches. Each AllocationBatch now has a distinct ephemeral batch identity,
separate from its authority generation. The book retains that token, and lookup
requires the actual matching batch plus a fresh candidate_snapshot check against
its current authority. Plain AllocationState data cannot authorize lookup.
The token is private and never persisted; native allocation bytes are unchanged.

The new controls compare a sibling snapshot equal to the book snapshot and
require refusal, retain the original batch across restore/unrelated commit and
require StaleBatch, and allow additional allocations only on the original live
batch. A near-exhausted stale batch pins validation before owner allocation by
requiring StaleBatch rather than Exhausted. Invalid identity rows are included,
and internal map invariants have their own diagnostic. Updated default checks,
focused provenance review and later JSON/gate qualification remain due.


Six reservation controls pass after the identity repair, including sibling batches
with exactly equal namespace/floor snapshots, dropped originals, restores and
unrelated commits. The source control also removes each optional object pool,
including sections, observes real V1 acceptance/default-empty serialization, and
checks AbsentPool. Default regression/Clippy reruns and a focused independent
provenance reread precede the new JSON-combination run. This remains uncommitted
identity preparation toward complete owner/field construction and the original
10D gate, not a native project converter or publisher.


The [focused reservation reread](reviews/phase-10d-owner-reservation-focused.txt)
finds no blocking defects in the actual-batch proof, its cold allocation cost,
unchanged persisted bytes, six tests, source oracle or driver registration.
Remaining historical wording is author-corrected without changing a reviewed
contract, conclusion or evidence method. The dropped-original case additionally
creates a new equal-snapshot batch after the original is dropped and requires
BatchContext. This supplements the retained strong-identity proof; it is not a
claim to force allocator address reuse. Updated targeted checks precede the
fresh JSON-combination run. Pre-commit qualification and full 10D remain due.


All eight JSON feature combinations pass the ten census controls, six reservation
controls and the actual V1 source control. The selected
[feature results](reviews/phase-10d-owner-identity-feature-results.json) retain all
sixteen command outcomes, log digests and source hashes checked against that
run's initial snapshot. This predates record-reader integration and is component
feature evidence, not complete pre-commit or phase qualification.

The next field-transfer primitive reads frozen V1 record layouts in object or
sequence form without changing source bytes. It preserves actual field paths,
missing versus explicit null, and unknown object fields/sequence tails under a
trusted field-count limit. It neither supplies defaults nor accepts a whole V1
owner nor constructs native values. An isolated normal-dependency prototype
passes two path/lexeme/absence/limit controls; repository integration and actual
layout controls remain due. Full owner field transfer, source/report production,
Application publication and all original 10D work remain active.


The record reader is integrated with two repository controls. The actual V1
control now qualifies all twelve profiles: seven source owners, Song, Project,
Patch, GlobalProjectState and Author. Project is qualified in its admitted root
object form; nested records use positional forms checked by real V1 deserialization
and reserialization with independent layout tables. Original field coordinates
and values are then checked through the production reader. No positional Project
envelope admission is claimed.

Project metadata construction now transfers the three independent Song strings
and structured project credit. Missing source-default text becomes empty;
invalid or missing required text uses the explicitly reported native empty-text
repair. Missing optional credit stays absent, explicit null remains exact, and
an invalid credit owner uses reported native absence. Partial credit records
retain valid siblings and report unknown fields or sequence tails. Missing
positional fields report their default at the existing owning record, preserving
report-version semantics without inventing absent source leaves.

Five metadata controls pass for object/sequence values, lexical evidence,
missing/invalid/null distinctions, unknown additive values, record limits,
source-allocation and final-candidate binding, and poisoned report failure after
budget exhaustion. Model all-target Clippy passes. The actual V1 control also
compares converted metadata with the real typed ProjectFile; its updated rerun
and independent record/metadata review are still due at this checkpoint.
This component constructs metadata only; complete owner construction, final
candidate/assets/report production, Application import and the full original
10D exit remain outstanding.


The [record/metadata review](reviews/phase-10d-record-metadata-review.txt) found
that absent object fields were incorrectly anchored to their entire parent,
which both falsely reported present source data and could exhaust the report
budget on unrelated content. Missing object fields now use their real missing
member coordinates; a missing Song uses /song. Parent anchoring is limited to
missing positional fields and existing invalid parent values. A sixth metadata
control requires missing source values at those exact paths and succeeds with
200,000 bytes of unrelated source text under the smaller report budget.

The review also found that equal fixture values could hide a shared field swap
in the production and oracle tables. The earlier roundtrip-only profile claim
was too strong. A complementary fail-closed source declaration guard now compares
every layout against V1's actual field declaration order, excluding serde-skipped
state and rejecting unsupported field-body addressing/syntax changes. Container
attributes and custom deserializer behavior remain separate review obligations;
this declaration check does not prove their interpretation. The real typed
roundtrips remain necessary for actual admission and values. Explicit Track
mute/solo and Pattern notes/automation swaps fail this independent order check.
Updated checks and a focused reread of both repairs remain due at this checkpoint.


The [focused reread](reviews/phase-10d-record-metadata-focused.txt) accepts the
report-coordinate repair, its missing-value/budget evidence, all twelve current
field declarations, the real V1 control and six-test registration. It finds an
overstatement about the declaration guard covering all source interpretation
changes. As the reader permits, the comment and evidence claim are narrowed to
field-body declaration checks. Struct-level serde redirection and handwritten
deserializers require independent source review and real decoding controls;
no general Rust/serde interpretation verifier is claimed. The reader checked the
current declarations and their actual deserialization forms. This documentation
repair changes no implementation, test, field-order assertion or native contract.

All six metadata controls and both record controls pass in the default build and
with preserve_order, float_roundtrip and arbitrary_precision enabled together.
The updated actual V1 control passes for both admitted versions, with the new
source-order checks and distinct mute/solo values. Model all-target Clippy,
headless application integration Clippy, boundary-target Clippy, formatting and
diff checks pass. The named dev-only application boundary control also passed.
The earlier eight-combination census/reservation receipt remains evidence for
its explicitly older snapshot; no eight-combination claim is made for these new
metadata/record changes. Complete pre-commit qualification and the original 10D
work remain due; nothing in this checkpoint publishes a native project.


Instrument-owned patch metadata now derives its source path and native owner
from the same live reservation. Missing, ambiguous or unavailable source owners
cannot acquire metadata targets; sibling or stale batches cannot authorize the
conversion. A missing or scalar required patch is an explicit source-owner error,
not a fabricated empty patch. The outer owner converter still needs to classify
and report those errors before whole-project acceptance.

This component transfers name, version, optional description/notes, structured
credit, color and ordered tags. The shared text/credit primitive preserves the
previous project metadata defaults and source coordinates. Missing version uses
V1's 1.0 default; invalid name/version use explicit native empty-name/1.0 repairs.
Invalid optional text, credit or color uses reported native absence. Checked
colors reuse the qualified six/eight-digit parser and retain source spelling in
the report. Tag order, duplicate strings and empty strings survive. Invalid tag
rows are individually omitted without hiding valid siblings; the trusted tag
limit charges every source row before filtering. Unknown patch fields remain for
the outer patch converter, while unknown nested credit fields are reported here.

The falsifier is a supported metadata leaf without its correct final native
value and source disposition, source/owner confusion, or successful completion
after budget/provenance failure. Report emission requires the exact source
allocation and matching final instrument/patch identities and complete metadata.
It locates final array coordinates by stable native identity rather than source
position and poisons report completion on failure. This is metadata preparation,
not retained instrument construction or a complete project/candidate publisher.

Five patch metadata controls pass along with the six project metadata controls.
They exercise object/sequence paths, all values, malformed siblings, optional
presence, tag budgets, actual batch identity and stale generation, native-owner
binding, foreign source, changed metadata and report budget failure. Model
all-target Clippy and the actual V1 integration control pass; its further optional
field cases and an independent review of this new scope remain due at this
checkpoint. Instrument performance/mix/settings, graphs and all other original
10D work remain active.


The [patch metadata review](reviews/phase-10d-patch-metadata-review.txt) finds no
blocking defect in the declared component but identifies missing disposition
assertions and the unexplained native empty list when every tag is invalid.
A sixth patch control now directly checks name/version repairs, invalid optional
text, valid/invalid colors and malformed tag containers against the expected
normalization, original source value and final native value. An all-invalid tag
array now emits a NativeDefault row for the empty native tags field in addition
to every InvalidValue omission. Nonempty retained tags keep their ordered leaf
mappings. The new evidence and empty-list reporting repair need updated checks
and a focused reread before qualification.


The [focused patch reread](reviews/phase-10d-patch-metadata-focused.txt) finds the
repair sound and no blocking defect. It accepts the disposition assertions and
empty-list row, and notes one low-severity missing assertion for the opposite
branch. The pure-valid object/sequence and mixed-valid tag controls now explicitly
forbid a parent tags row when any tag survives, so deleting the early return
cannot silently add a false NativeDefault disposition. The existing optional
presence control also checks all optional rows: explicit nulls/empty tags remain
Exact, and missing object/sequence fields remain SourceDefault. The author audited this assertion coverage against the already reviewed behavior.
No production code, source interpretation, evidence oracle or report contract
changes in this repair.


The strengthened six patch controls pass in the default build and with all three
JSON features together; the six project metadata regressions also pass. The
record controls passed with that combined feature configuration, for fourteen
selected controls across the three targets. Actual V1 ProjectFile admission and
metadata comparison pass for 1.0/1.1, including positional/object forms, missing
optional members, explicit null and the shared color parser's accepted/refused
spellings. Model all-target, application integration and boundary-target Clippy
pass; the named application dev-only dependency/includer guard passes. Formatting
and diff checks pass. This remains an uncommitted component checkpoint, not the
complete repository gate or a whole-project conversion/publication result.


The next component transfers instrument-owned scalar controls and channel mix.
Its falsifier is an admitted supported source control with an incorrect native
value/disposition, guessed owner, lost sibling, or successful stale/budget failure.
It owns name, description, category/color, MIDI channel/key range, transpose,
allocation/stealing/oversampling, voice count, detune/spread, velocity responses,
and volume/pan/mute. Patch data, sidechain references and patch settings remain
separate inputs; a provisional reservation cannot prove a referenced owner was
retained. Solo remains the approved ignored session field.

Numeric selection first uses a checked native authored request under the active
V1 numeric decoder. If that cannot be represented, apply the actual source type
law and then its setter law before a declared native default. Unit responses and
pan use V1's documented clamping newtypes; Gain does not clamp, so an unrepresentable
channel volume uses a reported native unity default rather than inventing a V1
clamp. Native-finite transpose requests beyond V1's +/-24 setter range are kept
with an execution-difference diagnostic. A nonfinite decoded transpose may use
the actual source setter before native validation; nonfinite values never enter
native controls. Integral source controls must satisfy their actual u8 wire
representation before native projection. In that domain, positive voice-count
requests above V1's 128 clamp remain native authored requests with a diagnostic;
zero follows the source VoiceCount clamp. Outside u8 is an invalid leaf, not a
new source representation. Missing optional controls use the frozen source default;
invalid leaves and missing required controls use explicit native defaults.


Six instrument-control tests pass for values and object/sequence coordinates,
numeric/type/setter/default dispositions, source u8 domains, declared defaults,
malformed siblings, unowned context, source/batch/owner authority, field limits,
apply preflight and poisoned report failure. Controls update only an unpublished
matching instrument/channel and leave patch/settings/reference data untouched.
The final report binds the exact source and all owned fields by stable instrument
and channel identity. Report V4 or later is required for approved SourceIgnored
solo diagnostics. The shared canonical source/candidate fixture also supports
patch metadata controls, whose six regressions pass.

The actual V1 control reads ProjectFile directly from wire, rather than through
Value, and checks both admitted versions and record forms, all u8 codes for the
four encoded controls, key-range construction, enum objects and missing defaults.
It checks actual category/newtype/transpose behavior; oversampling's three-arm
source-code correspondence remains an explicit review obligation. Initial
cross-feature checks exposed that float_roundtrip rejects some overflows at f32
decode while the ordinary decoder can produce infinity for a later source clamp.
The converter already follows that decoder result. The repaired test expectations
classify the primitive source decode independently, and the actual V1 control
first witnesses ProjectFile rejection before comparing explicitly declared leaf
repairs on independent input. It never uses the converter's output as expected
source data. Both the combined-feature model rerun and actual V1 control now pass.
Model all-target, application integration and boundary-target Clippy pass.
Independent review and final selected verification remain due. This still does
not construct retained instruments, resolve sidechains, build patch settings or
complete the original whole-project/Application/archive/recovery/corpus scope.


The [instrument-controls review](reviews/phase-10d-instrument-controls-review.txt)
finds no blocking defect and accepts numeric selection, integer domains, defaults,
source/batch/owner binding, apply preflight, report poisoning, fixture extraction
and the rejected-overflow oracle. It verifies the three-arm oversampling mapping
against actual project_apply source. One low-severity attribution is repaired:
V1 keeps negative zero, while native UnitValue/Pan canonicalize it. The producer
now selects the existing native_zero_canonicalization_v1 policy for that specific
SourceType row, matching the established parameter report contract rather than
blaming V1's type law. Source type clamps retain the frozen V1 policy. Controls
now check negative zero on all five canonicalized fields, negative underflow,
and sign preservation for cents/transpose. Native values and report wire tags
are unchanged; updated checks and a focused attribution reread remain due.


The [focused controls reread](reviews/phase-10d-instrument-controls-focused.txt)
finds no defects in the signed-zero repair. The producer uses the existing
normalization/policy contract, and the tests distinguish source clamping from
native canonicalization without changing native values. Updated default and
combined-feature instrument-control tests pass; model all-target Clippy passes.
The actual V1 control and application integration Clippy pass after the repair.
The deterministic evidence gate and all 52 checker tests also pass.

All 36 selected census/reservation/record/project-metadata/patch-metadata/control
checks passed together before the attribution-only repair. The actual V1 control
also passed with all three JSON features together, and the named dev-only
application boundary check passed. These are selected component results, not the
complete repository/pre-commit gate or original Phase 10D exit. This work remains
uncommitted. Next construction still needs patch settings, retained sidechain
bindings and complete instrument assembly before the remaining whole-project,
Application, archive/recovery and corpus work can be qualified.


Patch settings preparation follows the accepted embedded-project policy: retain
per-instrument preview octave and effect-chain order; report present embedded
master volume, BPM, glide and canvas hints as approved ignored fields. Missing
ignored fields do not fabricate source observations. Missing whole settings or
members use their actual justified default coordinate; malformed values use
explicit native defaults. Standalone patch import policy is not changed.

The ordering falsifier is a final insert list that differs from the checked source
law, loses a retained effect, guesses an owner, silently selects a colliding
module declaration, or survives a budget/binding failure. Qualified source IDs
listed in the request appear first, once each, followed by retained unmentioned
nodes in original source declaration order. Invalid and undeclared references share InvalidIdentity. Invalid values use
InvalidValue, omitted declarations use DependentOmission, voice-graph references
use InvalidTopology, and repeated requests use SourceIgnored. Supported retained observation nodes keep their
native authoring order, with the existing graph execution diagnostics; their
source loader omission cannot erase a native-representable request. Original
order is captured inside GraphBindings, not inferred from mutable native vector
order, fresh-ID magnitude or a source cursor. Native order contains every retained
effect node exactly once. The scope still confers no publication authority.


Six embedded settings/order controls pass, along with all twenty graph-part
regressions and the two record-reader controls. The component prepares preview
and bounded order requests before binding, then requires matching source,
patch scope, graph pair and complete retained effect identity set. Apply and
report checks require the exact native owner/graphs, complete final order and
preview; failed checks or row budgets poison report completion. Missing, empty,
malformed, duplicate, alias, unknown, omitted and wrong-graph references have
explicit tests. The source-order witness deliberately uses non-sorted module
IDs and reverses mutable native vectors before binding. Observation authoring
order is retained, while GraphTrace still owns its execution diagnostic.

The actual V1 control now covers the thirteenth record profile, PatchSettings,
with typed positional decoding and the existing declaration-order guard. It
checks preview defaults and full i32 values, and compares native order against
real EffectChain::set_slot_order populated through the actual effect factory,
including aliases, repeated/invalid/unknown requests and unmentioned slots, for
both source envelope versions. Those chain controls use unique real effects;
the native all-collision omission policy and retained observations have separate
model controls. Standalone patch policy and whole-project publication are not
established by this component. Model, application integration and boundary-target
Clippy pass. Independent review and final feature/evidence checks remain due.


The [patch-settings review](reviews/phase-10d-patch-settings-review.txt) finds no
blocking defect and accepts defaults, source shapes, quotas, original order,
binding/apply/report preflight, observation handling and actual V1 comparison.
Two low-severity findings are repaired: identity-preserving order references now
use Exact, consistent with graph reference reports. A complete supplied permutation
also uses Exact; only dropped requests or appended unmentioned nodes produce a
SourceSetter normalization of an explicit order list. Missing/malformed lists
retain their SourceDefault/NativeDefault dispositions. Tests now assert both
complete and partial cases, including aliases. The work log also clarifies that
invalid and undeclared references share InvalidIdentity in the existing closed
wire enum. Native order and values are unchanged. Updated checks and a focused
attribution reread remain due; no wire tag or shipping edge is introduced.


The [focused settings reread](reviews/phase-10d-patch-settings-focused.txt) finds
no defects in the repair and identifies two low-severity assertion gaps. The
all-retained-effects-listed case now checks that dropped requests alone produce
SourceSetter on the parent and Exact on kept entries. The missing/malformed matrix
now checks the order row as well as preview. Two additional cases make their
expected default reasons deliberately differ, so one field cannot silently
inherit the other field's reason. The author audited these assertions against
the already reviewed source/default/completion law. No production code, evidence
oracle, native value or report contract changes in this assertion repair.


The strengthened six settings controls pass in the default build and with all
three JSON features together. All twenty graph-part regressions passed after the
production attribution repair. Model all-target and application integration
Clippy pass; the actual V1 control passes after that repair. The deterministic
evidence gate and 52 checker tests pass. Before the attribution-only repair,
the actual V1 control also passed with the combined JSON configuration, and the
named application dev-only dependency/includer guard passed. No all-eight-feature
or complete repository qualification is claimed for this checkpoint.

This remains uncommitted preparation and binding of embedded settings/order.
Complete instrument construction still needs retained sidechain reference
binding, graph outputs/groups and positional graph-field integration, followed
by all other original whole-project/Application/archive/recovery/corpus work.
The original 10D phase gate remains active and unfulfilled.

Sidechain binding now prepares a Channel/PreFader tap only from the complete
supplied constructed instrument set, after matching all five reserved owner IDs
against the live original allocation batch. Reserved-but-unconstructed targets
produce DependentOmission; undeclared and ambiguous targets produce
InvalidIdentity. Invalid scalars produce InvalidValue. Each repair also records
NativeAbsence at the actual nullable native destination; missing and null fields
retain distinct SourceDefault and Exact dispositions. Source zero is a real ID.
Object and positional source paths use the bounded instrument record reader.

The falsifier is a tap to a reserved-only, wrong-role or replacement channel, or
a report whose retained owner relation differs from the final immutable candidate.
Report emission rechecks the complete retained owner set, role IDs and final tap,
so a later-added target cannot leave an earlier omission falsely justified.
Retained references carry an unqualified previous-callback timing diagnostic.
Source self references/cycles retain authoring intent with that diagnostic; V1's
command handler rejects cycles, and conversion does not claim V1 runtime replay
or install a routing plan. The source post-effects/pre-fader capture law is
confirmed in mix_channel_busses and the previous-output buffer in SynthEngine.
Tests, independent review and qualification for this component remain due.

The [sidechain review](reviews/phase-10d-sidechain-review.txt) blocks the initial
cycle handling and its setter oracle. The previous timing-only description is
superseded: V1's command and saved control snapshot reject self references and
source-order cycle-closing edges. The converter now replays that guard over raw
unique declarations in source order, before native owner filtering. Requests
retained as editing data that V1 would reject receive the dedicated
v1_sidechain_cycle_rejected capability, rather than the previous-callback timing
capability. Accepted routes keep the separate timing diagnostic. No claim is
made that V1 itself saved cyclic routes; edited input may contain them.

The actual V1 control now sends AddInstrument and SetSidechainSource through the
real command sender and examines its synchronous saved control snapshot. It
compares the source-order rejection decision for self references, both two-owner
orders and three-owner cycles, without using the unguarded Instrument setter.
Model controls emit reports for cycles, distinguish accepted versus rejected
edge diagnostics, and keep an omitted raw intermediate owner in the guard's
source chain. The source decision is immutable; final report checks still bind
the complete retained owner relation and the current final tap. A stale-after-
restore control now checks StaleBatch explicitly, and null assertions exclude
spurious absence/omission rows. Updated tests and a focused independent reread
remain due. The first complete gate was intentionally interrupted at workspace
tests to repair the review findings; it is not a qualification receipt.

The [focused sidechain reread](reviews/phase-10d-sidechain-focused.txt) accepts the
first cycle repair and command/snapshot oracle, but finds a remaining raw-source
collision defect. The unique-only guard replay above is superseded. V1 replaces
an earlier duplicate instrument declaration with a fresh sidechain-free snapshot
before processing the new declaration's sidechain command. The source-only guard
replay now processes all valid instrument IDs, including collisions, and resets
the replaced outgoing edge before walking the proposed chain. Native identity
reservation still omits every colliding declaration; no native winner is chosen.
Two opposite duplicate-intermediate cases distinguish adding a new chain edge
from resetting an earlier edge. Both have model report and real V1 command/
saved-snapshot controls. The positional self-reference control now also checks
its dedicated capability and excludes the timing capability. The u64 maximum
control qualifies decoding and command/snapshot decisions, not the full V1
Application installation path, whose legacy next-ID increment can overflow.
Updated checks and a final focused reread remain due. The second complete gate
was intentionally interrupted at workspace tests for this repair as well.

The [R1 reread](reviews/phase-10d-sidechain-final.txt) finds no defects in the
saved-control replay, native collision omission or its oracle. An additional
author check distinguishes that saved state from the audio engine: V1's
handle_add_instrument appends duplicate IDs, whereas control_snapshot replaces
them. Their later first-match walks therefore need not describe the same chain.
The saved-control getter is now named saved_control_cycle_rejected to make its
boundary explicit. It is not evidence of duplicate-ID live audio acceptance.

Whenever the raw instrument census contains duplicate valid IDs, retained
sidechain requests now receive
v1_sidechain_duplicate_source_installation_unqualified instead of either a
live cycle-rejected or previous-callback timing classification. This deliberately
marks the entire duplicate-ID source installation profile unqualified, including
routes that could be unaffected, rather than guessing live behaviour from the
saved snapshot. Native retention and authored taps do not change. The two
opposite duplicate cases still compare saved guard decisions against real
command publication, and their reports now require the installation capability
and exclude both narrower capabilities. Unique-ID self/cycle cases retain the
specific rejection diagnostic and unique accepted routes the timing diagnostic.
Qualification and a focused independent read of this boundary clarification
remain due; neither interrupted full gate is reused as a completed gate.

The [boundary reread](reviews/phase-10d-sidechain-boundary.txt) finds no blocking
defects and confirms the live/saved duplicate divergence, conservative capability
choice, native retention and current tests. Its low comment finding is repaired:
the replacement rule is explicitly scoped to the control snapshot publication,
not live AddInstrument. This comment-only repair changes no code behavior or
qualification method. The optional unrelated-duplicate regression is not claimed
as covered: the two current duplicate controls exercise chains through the
colliding ID. The entire-profile flag is checked in the independent code read.

Current default-build sidechain controls (five), the actual V1 command/saved-
snapshot control, model all-target Clippy and application integration Clippy pass
after the final boundary clarification. Fast documentation checks, 52 checker
tests and formatting pass. Combined JSON controls passed before that final
capability/getter clarification; the complete gate is now running to qualify
all final configurations. No complete gate or commit is claimed yet.

The final comment clarification was byte-audited against the gate's captured
source hash: reverting only its two comment lines reproduces that hash exactly.
Fast documentation checks and 52 checker tests pass after the final status notes.
The current complete gate passes evidence/checker/format/build and both initial
Clippy commands, then stops during workspace-test linking: rust-lld reports
undefined hidden anonymous symbols for sampler_runtime_bridge. No test assertion
failed in that invocation. The failed log is
/tmp/pertylizer-10d-owner-sidechain-qualified-gate/07.log. With no live Cargo
process remaining, only generated sampler_runtime_bridge incremental and matching
failed-target artifacts were removed. A fresh targeted rebuild/test is running;
its log is /tmp/pertylizer-10d-sampler-linker-rebuild.log. The workspace command
and remaining gate commands still need successful completion before a commit.

The fresh targeted sampler rebuild passes all 149 default controls. The complete
repository gate then passes all 32 required commands plus the standalone consumer
tests, with no warnings or errors. The [owner/instrument component receipt](reviews/phase-10d-project-owner-quality-results.json)
records all 33 command results and log hashes. All 27 captured code/build/data
inputs match the final worktree bytes. The workspace boundary driver passes all
eight JSON feature combinations, including the 47 new project component
controls. The default application integration suite passes all 244 tests,
including its actual V1 project control. Mixed Sampler coverage passes 211 tests;
the release resource-limit control and Rust 1.98 checks pass as required.

This qualifies the independently reviewed census/reservation, record/metadata,
scalar controls, embedded settings/order and retained sidechain components for
commit. It is not complete instrument or project construction, a protected
Application import/open handler, archive/recovery delivery, complete corpus
conversion or acceptance of the original Phase 10D exit. Graph outputs/groups
and positional graph-field integration remain the next instrument construction
work; the original full 10D objective and all other original requirements remain
active.

## Positional graph records and source coordinates

After the owner/instrument preparation commit, root graph conversion is being
extended to positional Patch, ModuleState, Position and ConnectionState records.
The existing bounded source record table now includes the three nested profiles;
its Patch profile is reused. A borrowed field view reads only already-admitted
SourceDocument slices, so source payload/value budgets bound every field and
sequence tail before interpretation. Unknown tails retain their actual numeric
source paths. No synthetic object, default source field or rewritten source text
is introduced.

The falsifier is a different retained authored value or identity relation between
corresponding object/sequence inputs, an invented source path, a lost mixed-shape
collision, a row quota bypass, or a report that completes after a binding failure.
Header/parameter/script/position/connection paths now follow the actual record
shape in scalar, Script/AudioScript, Matrix and Sampler consumers. Missing scalar
parameters in a short positional ModuleState select source constructor defaults;
both default rows and their summary anchor at the existing module record, not
an absent array leaf or its containing module pool. The original source scope,
raw Matrix census and final native bindings remain authoritative.

The 23 graph-part controls pass, including new positional ordinary/dynamic
records, short records, source lexemes/unknown tails, mixed object/sequence ID
collisions and positional quota checks before malformed sibling filtering.
All 15 Sampler-resource controls pass after adding positional direct-node and
graph-parent retained/omitted cases to the existing source/asset-bound control.
The actual V1 control is being extended with real ModuleState, Position and
ConnectionState positional decoding and explicit qualification of ModuleState's
single type-field rename. Independent review, feature checks and final delivery
qualification remain due. Graph output/group construction, complete instrument
assembly and every other original Phase 10D obligation remain active.

A source-kind audit additionally found that derived V1 ModuleType decoding admits
tagged unit objects as well as string labels. The former string-only graph
header guard silently rejected supported values such as {"oscillator":null}.
The graph header now uses actual ModuleType decoding; malformed non-string
payloads still get InvalidTopology and unknown string labels UnsupportedKind.
A fourth new graph control checks object/sequence tagged discriminators and
invalid payloads, while the actual V1 ModuleState control separately confirms
admission. The graph driver now lists 24 controls.

The [positional graph review](reviews/phase-10d-positional-graph-review.txt)
accepts layouts/rename, coordinates/tails, raw census/limits and the admitted-
source budget proof. It finds two defects in the first default implementation.
Short Sampler records attempted to capture the missing /4 coordinate before
scalar defaults were reached. Their default-selection evidence now anchors at
the actual module record. The direct-node and graph-parent Sampler control adds
three-field records, emits their full V5 reports and excludes absent /4 paths;
real V1 decoding separately confirms the corresponding optional-field defaults.

The public convert_parameters path API again rejects missing array indices,
including a module-pool index, a tags index and a real short module's /4. A new
tenth parameter-object control pins those Location errors. Only the containing
module consumers can construct the private ParameterLocation for positional
absence; its factory checks the source record discriminator against the qualified
catalogue module and derives the parameters coordinate itself. Scalar graph and
Sampler paths use that internal factory. Both per-field defaults and summary
remain anchored at that exact source module. No native format is changed.
Updated controls, combined JSON/evidence checks and a focused independent reread
of these source/default/API repairs remain due. No complete delivery gate,
complete instrument or original Phase 10D completion is claimed.

The [focused positional reread](reviews/phase-10d-positional-graph-focused.txt)
finds no blocking defects and accepts both Sampler/parameter-API repairs and the
tagged-unit source-kind correction. Its non-blocking control weakness is fixed
with stronger assertions: the short direct and graph Sampler controls now select
the actual normalized sampler SourceDefault fields and the matching node's
v1_execution summary. Every selected row must anchor at the exact module record,
so an unrelated owner-level execution row cannot mask a pool/root anchor.
These assertions strengthen the already reviewed method without changing code.

The combined JSON run exposed an incidental fixture boundary: V1's untagged
ParamValue float decoder rejects the graph-record control's marker float under
arbitrary_precision. The record-layout control now uses an integer marker to
isolate nested wire records from that separately controlled scalar law. Position
coordinates still use exact fractional f32 values. The oracle still decodes real
ModuleState/ProjectFile records and checks the same source coordinates; it makes
no general ParamValue-float admission claim. Updated default/combined runs,
Clippy, evidence and documentation checks are running. Complete delivery gate
qualification and the original full Phase 10D remain due.

After those assertion/fixture repairs, all 49 selected model controls pass in
both the default build and the combined preserve_order/arbitrary_precision/
float_roundtrip configuration (24 graph parts, 15 Sampler resources, 10 parameter
objects). The real V1 record/source control passes in both builds as well, for
both admitted envelope versions. Model all-target Clippy, application integration
Clippy, boundary-target Clippy, the deterministic evidence gate, 52 checker tests,
formatting and diff checks pass. The focused review accepted the production
repairs; the final assertions and integer fixture change were author-audited
against its already reviewed anchoring and real-decoder method. These changes
remain uncommitted and still need delivery qualification at the next coherent
instrument-construction checkpoint. No complete repository gate, full project
conversion, protected publication or original Phase 10D exit is claimed here.

## Source-only voice output analysis

The [output consultation](reviews/phase-10d-output-consultation.txt) rejects the
initial proposal's single selector and filtered-topology assumptions. The corrected
boundary preserves two independent V1 selectors. ModuleGraph chooses its mono
`out` buffer by descriptor category, accepted cables and processing order. Voice
chooses its terminal by source ID prefix priority and map order, then resolves each
channel independently (`out_l`/`out_r`, `left`/`right`, `out`, mono fallback).
Duplicate admitted voice IDs replace previous descriptors; skipped observations,
SignalMonitor and non-voice declarations do not erase an earlier voice node.

The new source-only analyzer reads the immutable raw patch before native filtering.
It bounds both raw pools before filtering rows, preserves object/sequence source
records, replays source cable acceptance in original row order, rejects closing
cycles, and calculates the source processing order. Its result retains the exact
source Arc, patch scope, accepted source cables, order, mono endpoint, terminal
and both channel endpoints. Missing or invalid pools return an error; empty valid
pools produce explicit absence. Source addresses are temporary observations, never
native identity or allocation/publication authority.

An exhaustive Rust match freezes factory eligibility, ordered ports, signal types
and Output category for all 75 kinds (45 admitted voice kinds) under the two
accepted source versions. The existing application-only V1 control compares every
entry against the real factory for both versions. No native format, catalogue
manifest or shipping dependency is changed. External port strings are compared to
the frozen names before using their interned typed names; arbitrary source port
strings are not interned by this analyzer.

The topology oracle uses distinct constant labels on every output of test modules
with actual factory descriptors. The real V1 ModuleGraph and Voice select and
process those labels; analysis must predict the mono and both stereo buffers,
accepted cable set and processing order. Controls cover empty and disconnected
sources, independent mono/terminal choices, declaration permutations, duplicate
replacement, skipped observations, all six row orders of a cycle through a
source-only BodyResonance, migrated aliases, invalid cables and all 45 admitted
voice descriptors behind stale terminal prefixes. Every case runs under both
source versions and object/positional module and connection representations.
These controls qualify selection and topology only, not DSP execution parity.

For the next native binding step, the existing strict precedent remains the
contract: GraphDefinition.output projects only the source mono selector's `out`.
The terminal and left/right selections remain separate data-only evidence with
source bindings, following the existing strict receipt shape. An omitted or
ambiguous selected source owner must yield explicit native absence, never a
replacement chosen from retained nodes. Known selection with native omission must
remain distinct from genuine source silence or unavailable source knowledge.
Binding must validate final owner/source identity and the selected port's output
direction against qualified metadata, and reporting must check the final candidate
and diagnose the single-endpoint/stereo difference. The effects graph output stays
absent. Native binding, final report integration and complete instrument assembly
are not implemented by this source-only component.

Falsifiers are a filtering-dependent or wrongly ordered source selection, accepting
a cable V1 rejects or dropping one it accepts in the source replay, guessed source ports, fabricated
silence for unreadable pools, a changed native output meaning, or a DSP/publication
claim based only on these selector controls. Independent implementation review and
the next coherent delivery gate remain due; original Phase 10D is incomplete.

The [implementation review](reviews/phase-10d-output-implementation-review.txt)
confirms the two selector laws and source cable replay but finds a blocking
qualification hole: malformed wire rows were skipped without distinguishing the
result from a V1-loadable graph. The repair separates graph-row decoding from
best-effort replay. SourceOutputKnowledge distinguishes DecodedGraphRows from
RepairedGraphRows, with exact repaired-row coordinates. A source-only wire profile
checks every ModuleState and ConnectionState row, including required positions,
positional tails, optional field types and V1's untagged ParamValue ordering.
Selector replay can still repair those rows, preserving valid siblings, but its
result is explicitly counterfactual in that case. Neither state claims admission
of the enclosing ProjectFile; the standalone component does not run its decoder.
A native output report must retain that limitation and report repaired topology.

The review also bounds oracle independence: graph/voice selection executes real
V1 code, but factory eligibility and saved cable alias migration are copied setup
rules checked by author review against Session, not calls to Session.apply_patch.
The all-kind factory comparison qualifies descriptors; it does not independently
qualify those Session setup rules. Additional controls address the any-sink mono
fallback, the all-cables-rejected boundary, and the independently exposed terminal.
The metadata table is checked against every actual factory; its optional JSON
export is not a repository Rust-code generator.

Source edge ordering uses interned PortName identities and is not portable across
processes; future persistent receipts must order port names by string. The current
reachability replay has worst-case O(V * E^2) work under trusted row limits; those
limits bound input size, not execution time. It is cold conversion code and makes
no real-time or linear-time claim. Focused independent rereading of the row
qualification repair remains due.

## Bound instrument output projection

A separate outputs component now binds a source analysis to one unique live
instrument reservation and its exact source-scoped GraphParts. It checks the
original batch/authority, all five owner identities, source Arc and patch path.
Each retained selected endpoint must belong to the voice graph, match the source
module's declared type and native definition, and name an output port in the
qualified catalogue. All colliding source declarations, source-only selected kinds
and other selected native omissions have distinct data-only loss dispositions.
No retained replacement is selected when the source mono owner is omitted.

ConvertedInstrumentOutputs retains the source mono/terminal/left/right receipt
and their independent native bindings. Only mono `out` populates the native
GraphDefinition.output, matching the strict precedent. Applying this projection
requires the original complete voice graph; final reporting checks its canonical
nodes, edges and output, as well as the complete owner relation. Declaration
reordering is accepted; graph changes invalidate the receipt. Effects output
remains absent. This component does not publish a document or install a processor.

The existing report vocabulary records the derived output or native absence and
named capabilities for stereo differences and selected-owner omissions. Every
output receipt explicitly leaves whole-ProjectFile admission unqualified, and
repaired graph rows add their own capability. No new native field or report wire
tag is introduced. The data-only receipt remains inspectable after report emission;
whole-project assembly must retain it alongside the completed flat report rather
than treating the flat capability names as all of the selector evidence.

The binding controls cover independent mono/stereo binding, source cycle order
through an omitted node, source-only/ambiguous owner absence without replacement,
readable topology absence, foreign source/batch/type rejection, and apply/final
report tampering plus report-budget poisoning. Positional owner binding and the
receipt/report distinction for repaired rows have separate controls. Root Script
and AudioScript ports require the qualified Control and AudioStereo domains; a
native AudioMono shape cannot stand in for the root stereo AudioScript interface.
Full instrument assembly, original project conversion and Phase 10D exit remain
incomplete.

The [binding review](reviews/phase-10d-output-binding-review.txt) accepts B1's
repair, source/owner/batch bindings, mono meaning, separate selector evidence and
final report checks. It finds an interaction defect: native cable acceptance after
source-only node omission can differ from V1's original cycle check, while the
GraphTrace still calls the entire retained cable exact. Best-effort import keeps
that explicitly authored native cable, but now compares it with the source replay
before emission. A retained cable absent from the source accepted set receives
SourceRepair with policy v1_retained_cable_source_rejection_v1 instead of Exact.
Endpoint identity/port leaves remain separately checked structural bindings; this
normalization reports the differing connection admission, not DSP equivalence.
A dedicated graph control checks the actual completed per-cable report.

The source-replay falsifier applies to its own accepted set. Native topology may
retain a V1-rejected authored cable under the accepted best-effort policy only
with the explicit per-cable difference above; a graph-wide execution capability
alone does not qualify a false per-row exact claim. Source output selection still
uses the original replay, never that changed native topology.

The review's optional apply concern is repaired: an existing output must be absent
or already equal to the receipt before applying. The repaired-row control name now
states that coordinates stay in the receipt and the flat diagnostic is patch-wide.
Author audit also restricts root AudioScript binding to native AudioStereo: merely
classifying AudioMono as the same source kind would wrongly authorize stereo port
names. Script/AudioScript controls exercise both valid domains and reject AudioMono.
The ParamValue variant body/order is pinned and real-decoder controls add an
out-of-i32 scalar, sequence-form SampleId and a non-string connection ID. Source
preflight already rejects duplicate object keys before any output analyzer exists.
Affected verification and focused independent rereading of these contract/report
repairs remain due. No complete delivery gate, commit or full Phase 10D exit is
claimed.

The [focused output reread](reviews/phase-10d-output-focused-review.txt) finds no
blocking defects. It accepts the source-limit reuse, original source comparison,
per-cable SourceRepair snapshot, unchanged structural endpoint mappings, V4
refusal for older reports, existing-output guard and root script domain repair.
It also accepts the retained-cable policy under ADR-0102 and confirms the driver
names/counts, extra decoder controls and duplicate-key preflight boundary.

After the repairs, all 66 selected model controls pass in default and combined
preserve_order/arbitrary_precision/float_roundtrip builds (25 graph parts,
9 instrument outputs, 7 source outputs, 15 Sampler resources, 10 parameter
objects). The actual V1 helper passes in both configurations, including all-kind
factory comparison, graph/voice topology selectors and row qualification for both
source versions. All 244 application project-parameter integration tests pass.
Model all-target Clippy, application integration Clippy, boundary-target Clippy,
the deterministic evidence gate, 52 documentation-checker tests, formatting and
diff checks pass. These uncommitted changes still need the complete delivery gate
at the next coherent instrument-construction checkpoint. Module groups, complete
instrument/project assembly, protected publication and the other original 10D
requirements remain due; no phase exit is claimed.

## Best-effort instrument group construction

The next construction boundary reuses the copy-side SourceGroupId stand-in for V1 patch::GroupId (zero
and the full u32 range are valid), the original live owner reservation/allocation
batch, the qualified module catalogue and the same source-scoped GraphParts.
It produces one instrument-scoped native layout across voice and effect graphs,
with fresh layout/group IDs in that batch. No native schema, shipping dependency
or publication behavior changes.

The group policy keeps independently readable siblings and leaf values. Census
all raw group IDs before retention; every colliding group owner is omitted. Charge
raw group/member/exposed-port arrays and nested record field counts before owner
filtering. Invalid required identity omits its group; invalid leaf fields receive
explicit native defaults. Missing optional groups/ports/color use their existing
source defaults. Every omission/default/rename has a real source coordinate,
including positional records and missing positional members.

A node cannot belong to multiple native groups. When retained source groups share
it, omit that membership reference from every competing group, preserve the groups
and unrelated members, and omit their dependent exposed ports. Repeated identical
membership within one group is set normalization. Exposed endpoints are checked
against both graph ownership and the qualified descriptor's port direction; saved
left/right aliases use the source ID prefix rule. All colliding exposed endpoints
are omitted, so a label or source order never chooses a winner. Empty groups are
valid. Root script domains use the same qualified native-shape check as outputs.

Falsifiers are a first-winner group/member/exposure collision, a lost valid sibling,
a dangling or wrong-direction port, a stale source/book binding, filtering before
budget charging, an unexplained default, or a report accepted after native owner,
group, node or port shape changes. Final reporting checks the complete layout and
both native graph definitions canonically; output endpoints are outside this
component's claim and are checked by the independent output receipt. The final
layout/group vectors may reorder by their stable IDs; field values and explicit
membership/exposure sequences must still match. Actual V1 group/port decoding and object/positional controls now pass in both
default and combined JSON builds. Nine group controls and two generic record
controls pass in both builds; model/app/boundary Clippy and the evidence and
documentation gates pass. The initial independent review is recorded below.

The [group review](reviews/phase-10d-groups-review.txt) finds no blocking defects
and accepts the source/book/owner guards, early nested budgets, conflict policy,
port authority, source coordinates and canonical final-state checks. Its optional
findings improve explicit differences and evidence. V1's actual editor loader
(load_groups_from_patch/parse_exposed_ports in gui/patch_editor.rs) lets the first
group keep contested members, drops groups with no accepted members, keeps the
first duplicate raw exposed endpoint without validating its direction/name,
retains saved left/right spellings and overwrites an earlier group with the same
ID. The native conversion's persisted-intent projection follows the declared
no-winner/direction/rename policies and can retain empty groups. These differences
are explicit through per-row omissions/normalizations and a separate
v1_group_editor_load_projection capability on every retained group. No V1 editor
cache or UI loading equivalence is claimed.

Group source IDs and the source patch's layout now have explicit stable entity
mappings; leaf values keep snapshot destinations. The absent native viewport has
an explicit NativeAbsence row. Native group-value controls check decoded text,
RGBA bytes, geometry and ports; the actual V1 controls pin every required group
and exposed-port field by removing it, and pin each optional color/exposed-list
default separately. SourceGroupId is the existing copy-side type, distinct from
the original application's transparent-u32 GroupId. Updated controls and focused
independent rereading of these report/evidence refinements remain due. The whole
instrument/project builder and complete delivery checkpoint remain incomplete.

The [focused group reread](reviews/phase-10d-groups-focused-review.txt) finds no
blocking defects. It accepts the explicit editor-load projection capability on
each group, group/layout entity mappings, absent viewport, real required/optional
field controls and unchanged final-state guards. The actual loader facts were
also checked directly against gui/patch_editor.rs:941-983 and 1148-1172.

After those refinements, all nine group and two generic record controls pass in
both default and combined preserve_order/arbitrary_precision/float_roundtrip
builds. The real V1 helper passes in both builds, including both source versions,
zero/u32::MAX group identities, object/positional records, decoded values and
each required/optional field. All 244 application project-parameter integration
tests pass. Model all-target, application integration and boundary-target Clippy,
the deterministic evidence gate, 52 documentation-checker tests, formatting and
diff checks pass. The complete delivery gate is still due at the coherent
instrument-construction checkpoint. The changes remain uncommitted; whole
instrument/project construction, protected publication and the remaining original
Phase 10D requirements are incomplete.

## Instrument owner assembly boundary

Compose the qualified controls, patch metadata/settings, graph/Sampler resources,
output and group constructors in the original live allocation batch. Convert the
required patch graph first. A missing or unreadable required patch/topology
returns an omitted instrument plus the batch and a trace for the existing source
instrument; it must not discard valid siblings or fabricate an empty patch.
Fatal bounds, context, pending-implementation or allocation failures abort the job.
Retained construction returns one native instrument, its one instrument layout,
source graph bindings and an aggregate trace. Cross-instrument sidechains stay a
separate mandatory project binding pass over the final retained instrument set.

The assembler supplies explicit native-only defaults: unity instrument/patch
trims, project-default tuning and absent per-instrument glide override. Their
report rows must bind the final fields. It retains unknown instrument/patch
fields as reported omissions, uses source-derived insert order and mono output,
and preserves output selector receipts alongside the completed flat report.
There is no publication, processor plan, saved association or filesystem action.

Falsifiers are a lost batch on recoverable owner omission, a fabricated required
patch, field loss between qualified constructors, a foreign resource/source
binding, unreported defaults or unknown fields, a false omitted-owner report when
any of its reserved identities exists in the final candidate, or aggregate report
completion after one child fails. The whole project producer remains responsible
for sidechains, all other owner domains and full report coverage before protected
publication. The implementation and verification results follow below.

The instrument assembler is implemented as prepare_project_instrument. It converts
required topology before the remaining components, returns recoverable owner
omission with its batch, checks omitted identities against the final identity
table, and retains graph bindings for subsequent project joins. A missing Sampler
resource scope has its own fatal MissingSamplerResources error. Native-only trim,
tuning and glide defaults are checked and reported; unknown owner/patch fields
are captured. Aggregate emission delegates every child trace and returns the
separate output receipt for retention by the whole project result. Sidechain
binding remains the mandatory later project pass over all retained owners.

Nine initial composition controls pass: owner values/graphs/layout/order/output
and unknown fields; recoverable required-patch loss with a retained sibling;
false omitted-owner resurrection; binding sidechains after two owner builds;
aggregate default/child/budget poisoning; missing Sampler context; same-batch
Sampler construction; foreign resources/fresh batch/graph-bound refusal without
committing; and real WAV decoding/assets/map composition with successful V5 and
poisoned older-version reporting. The shared test fixture now accepts an already
bounded capture for that real bundle path; its plain-capture constructor retains
the same original behavior. All nine group, nine output, six controls, six
settings and two record tests also pass after fixture reuse changes (41 selected
controls in total). Model all-target and boundary-target Clippy pass. Combined
JSON qualification, independent assembly review and the complete delivery gate
remain due. No full project construction or original Phase 10D exit is claimed.

The [assembly review](reviews/phase-10d-instrument-assembly-review.txt) finds no
blocking defects and accepts the original source/owner/batch checks, recoverable
omission, identity-table absence guard, composition, unknown fields, native-only
defaults, failure poisoning and retained output receipts. Its source-resource
concern is hardened: SamplerMapBindings now retains its original non-persisted
AllocationBatchIdentity, and instrument assembly requires that exact batch as
well as the exact source document. General Sampler binding APIs keep their prior
behavior; no persisted or shipping contract changes. A same-capture/different-
batch control pins the new assembly guard.

The WAV control now asserts the concrete selected map and its zone's sample ID,
not just successful report completion. Foreign-source, fresh-batch and graph-limit
controls pin their exact error variants. An end-to-end positional instrument and
patch control checks source indices 0/21 and nested module coordinates, forbidding
named patch coordinates for a positional instrument. The driver now requires eleven assembly controls. The
mandatory project-wide sidechain pass is still deliberately separate; the whole
project producer must make it impossible to finish without its receipt. That
producer is not implemented by this private-owner constructor. Updated checks
and a focused reread of the resource identity/evidence repair remain due.

The [focused assembly reread](reviews/phase-10d-instrument-assembly-focused-review.txt)
finds no blocking defects. It accepts the strong original resource-batch token,
its lifetime and unchanged general Sampler APIs, original-batch success and
same-capture foreign-batch refusal, selected map/sample assertions, exact errors
and indexed source-coordinate control. Eleven assembly and fifteen Sampler
resource controls pass after that refinement in default and combined JSON builds;
model all-target and boundary-target Clippy, evidence, 52 checker tests, formatting
and diff checks pass. Complete repository qualification now runs for the coherent
instrument-construction delivery checkpoint. This is not whole-project conversion
or original Phase 10D acceptance.


The complete instrument delivery gate passed all 33 commands: the 32 repository
checks plus the standalone serialization consumer tests. No warning or error
was reported. The [delivery receipt](reviews/phase-10d-instrument-quality-results.json)
records each result and log digest and the exact 34 changed source-file hashes;
those source files remained unchanged throughout qualification. Workspace tests
include all eight JSON feature combinations and the actual V1 decoder/factory/
output-selector controls. All independent scope reviews and focused rereads above
are complete. This checkpoint delivers instrument preparation and report binding;
whole-project construction, its mandatory sidechain pass, protected opening,
archive/recovery and the original Phase 10D exit remain incomplete.

The next project-construction step assembles the complete instrument pool before
binding sidechains. It must retain source-scoped graph bindings, recoverable
owner omissions and every component trace, then run the sidechain pass against
exactly the constructed set. Its aggregate report operation must emit both
instrument and sidechain traces, including for an empty set. A missing or invalid
required pool must fail rather than fabricate an empty pool. Source identity
collisions must omit all participants without losing unrelated instruments.

Falsifiers are a forward reference treated as missing before its target is built,
a missing sidechain report, an added/removed final instrument accepted by the
aggregate report, a foreign allocation accepted for an empty pool, or partial
export after preparation fails. This step has no publication authority and does
not replace the remaining root, track, note, automation, bus or archive work.


The instrument-set constructor and aggregate trace are implemented. They keep
all source-ID collisions as omissions, construct unique valid siblings, preserve
source-keyed graph bindings and resolve all sidechains against the completed
retained set before applying them. Report emission checks exact final instrument
membership even when the prepared set is empty, emits owner/omission/sidechain
traces together and returns output receipts keyed by the existing typed source
owner key. Empty pools still require the original allocation batch; missing or
unreadable required pools fail. Reservation lookups reuse the extracted unchanged
batch/authority check.

Fifteen instrument-preparation, six reservation and five sidechain controls pass
in default and combined preserve_order/arbitrary_precision/float_roundtrip builds.
The four added set controls cover forward and cyclic routes, colliding and broken
owners with dependent targets, removed/added final owners (including an empty
preparation), empty-pool batch refusal, valid empty reporting, malformed pools
and a late Sampler handoff failure. The boundary driver requires all fifteen
instrument-preparation controls. Model all-target Clippy, boundary-target Clippy,
the fast documentation gate, 52 checker tests and diff checks pass. Independent
set review and the core delivery gate remain due; this change is uncommitted.

The [instrument-set review](reviews/phase-10d-instrument-set-review.txt) finds no
blocking defects. It accepts the completed-set sidechain pass, collision and
required-pool handling, unchanged reservation preflight, exact report membership
checks and late-failure behavior. Its optional evidence suggestions are addressed
with exact InvalidIdentity omission checks at both colliding source rows and an
actual missing instruments field control. The result's documentation now says
unpublished rather than implying restricted Rust visibility. The existing
sidechain component still replays the census and retains a full owner relation
per instrument, so this assembly currently has quadratic owner work/storage;
source/census limits bound it, but no linear-cost qualification is claimed.
The core delivery gate remains due after these author-audited evidence changes.


The instrument-set core delivery gate passed all 19 commands without warnings
or errors. Workspace tests include all eight JSON feature combinations and all
fifteen instrument-preparation controls. The [core delivery receipt](reviews/phase-10d-instrument-set-quality-results.json)
records command results, log digests and the five changed source-file hashes;
those files remained unchanged throughout the run. The independent review and
author audit above are complete. This checkpoint completes instrument-set
preparation and aggregate sidechain reporting, not the full project producer,
protected opening, archive/recovery or original Phase 10D acceptance.

The next construction component covers track metadata, faders and retained
instrument bindings. It must keep track mix separate from instance mix and keep
multiple tracks bound to the same retained instance. A missing instrument field
uses the actual V1 source ID zero default; explicit null uses InvalidValue, undeclared and ambiguous
identities use the existing InvalidIdentity category, and declared-but-omitted
owners use DependentOmission. The required single-valued Polyphonic mode maps to native InstrumentTrack
structure and must never change instance voice allocation. Invalid or missing
required mode must return a recoverable owning-track failure for the future
project producer. Sends and automation remain separate mandatory construction
work, with no fabricated completed track or publication claim from this component.

Use the actual SequencerTrack decoder as the source oracle for object/positional
records, numeric constructor clamping and direct binary32 decoding. Transfer RGB
color intent to RGBA with explicit alpha, report leaf repairs and unknown fields,
and retain the approved solo omission. Falsifiers are a position/name used as
identity, a missing-field zero treated as a sentinel, changed instance mix/policy,
a substituted omitted instrument, a foreign batch accepted, or report completion
after final values/retained owners differ. Preparation and final reporting must
both bind original source reservations; every report failure poisons completion.

Track controls are implemented and uncommitted. Seven controls pass in default
and combined preserve_order/arbitrary_precision/float_roundtrip builds; fifty
existing instrument/group/output/reservation/sidechain controls also pass after
the shared native instrument fixture extraction. The extracted constructor body
is byte-for-byte unchanged. Model all-target and boundary-target Clippy, the fast
documentation gate, 52 checker tests and diff checks pass. The boundary driver
requires all seven track controls; its complete eight-combination run remains
part of the later delivery gate, not a result claimed here.

The actual V1 decoder distinguishes finite out-of-domain faders (constructor
clamping) from an extreme exponent rejected before construction. The corrected
control separately pins that refusal and reported best-effort leaf defaults.
Native signed-zero canonicalization uses its existing named policy rather than
being attributed to V1. Controls additionally pin real missing-field instrument
ID zero, retained shared instances with differing track mixes, exact report
coordinates after native reordering, and final owner-role changes or omitted
instrument resurrection poisoning the report. Independent track review and the
core delivery gate remain due. Complete track construction, sends, automation and
the remaining project producer/10D work are not delivered by these controls.

The next mixer stage resolves track and return sends only after both owner sets
are constructed. Capture and bound each raw send list before filtering its rows;
count all valid target identities before interpreting levels, omit every row in
a target collision and retain unrelated rows in source order. Missing optional
lists/flags use actual source defaults; malformed levels use explicit leaf
repairs, while malformed or missing target values use InvalidValue,
undeclared/ambiguous/colliding identities use InvalidIdentity, and declared-but-
omitted targets use DependentOmission. All bindings use reserved stable bus IDs.

Retain active return cycles as authored editing data and report their unqualified
execution; do not import the strict adapter's cycle refusal. Track sends need an
explicit channel-resolution diagnostic for V1's shared-instance and sixteen-send
runtime behavior. Falsifiers are a first duplicate winner, a changed target after
filtering, silently truncated rows, an active cycle rejected as native editing
state, partial mutation on a context failure, or report completion after retained
owner roles or final send values differ. This mixer component supplies no runtime
plan or complete-project/publication authority.

The [track review](reviews/phase-10d-track-controls-review.txt) finds one blocking
evidence defect: the numeric control's whole-report search could pass on mode or
color normalization. The repair pins the complete ordered normalization/reason
and policy list separately at both volume and pan paths. It checks constructor
clamps, decimal rounding, underflow, native zero changes in both fields and
rejected extreme exponents; unexpected SourceType rows now fail the golden.
Optional refinements exercise source track IDs 5/2 independently of source/native
order, apply_to and its wrong-ID no-mutation refusal. Existing InvalidIdentity
wording now explicitly covers both undeclared and ambiguous references; the test
name no longer promises distinct categories for those cases. Fatal retained-owner
context validation now precedes recoverable invalid-mode failure, with a combined
bad-mode/duplicate-context control. A focused reread of those repairs remains due.

Before the T1/S1/S2 repairs, complete-set send preparation and final-candidate
reporting were implemented and uncommitted. Eight send controls passed in default and combined JSON builds,
including real V1 TrackSend/ReturnSend object and positional decoding with short
optional tails and explicit flags in both source versions. Reversed bus order
and source ID zero pin stable reference binding. Controls cover all-target
collisions before invalid levels, omitted/ambiguous/undeclared buses, source-order
retention, active and inactive cycles, explicit empty/default/malformed lists,
exact per-level normalization policies, trusted raw limits, preserved twenty-send
lists, atomic apply refusal, changed final values/roles/retained sets and report
budget poisoning. The boundary driver now requires all eight send controls and
the seven refined track controls.

At that pre-repair snapshot, all 67 selected track/send, instrument/group/output,
reservation/record and sidechain controls passed in default and combined preserve_order/arbitrary_precision/
float_roundtrip builds. Model all-target Clippy, boundary-target Clippy, fast docs,
52 checker tests and diff checks pass. The new send review and focused track
reread are running. The new scopes still require their core delivery gate; none
of these results establishes whole-project construction or Phase 10D exit.

The [send/track reread](reviews/phase-10d-sends-and-track-focused-review.txt)
accepts the numeric goldens and earlier track refinements but finds three
blocking issues. Track reordering now checks the exact source-to-snapshot field
paths and captured volume values for both owners. Send preparation and reporting
now exclude derived automation tracks from the exact send-owner relation while
still rejecting duplicate IDs or reuse of any reserved source instrument-track
ID for automation. A control inserts a fresh automation track before or after
preparation, verifies unchanged automation data and shifted report coordinates,
then checks preparation/apply/report refusal for a reused source-track ID.

Malformed, null, missing and out-of-domain send targets now use InvalidValue;
undeclared/ambiguous/colliding identities use InvalidIdentity, and omitted known
buses use DependentOmission. Controls pin all categories, no leaf rows below
colliding sends, exact destinations after row filtering and explicit default-flag
rows for object and short positional records. Field-limit, foreign-capture and
extreme numeric controls are added. Scalar goldens reject stray non-normalized
rows too. The boundary driver now requires nine send controls and seven track
controls. The first core run was intentionally stopped during workspace build
after these review findings; it is not a passing delivery gate. Updated checks
and a focused reread of these boundary/evidence repairs remain due.

After the T1/S1/S2 repairs, all 68 selected controls pass in default and combined
preserve_order/arbitrary_precision/float_roundtrip builds. Model all-target Clippy,
boundary-target Clippy, fast documentation checks, 52 checker tests and diff
checks pass. The focused repair review is running. No core delivery pass is
claimed: the interrupted run will be superseded by a fresh run on the repaired
source after review. Remaining root/bus/effect/note/automation construction and
original Phase 10D acceptance remain open.


The [focused repair reread](reviews/phase-10d-sends-track-repairs-review.txt) finds
no remaining blockers in T1, S1 or S2. It accepts exact reordered destinations
and captured values, derived automation tracks before/after preparation, stable
reserved-source-track protection, corrected target categories, filtered row
coordinates, default flags, bounds and per-path numeric evidence. A duplicate
native track-ID preparation control is added after its optional suggestion.
The level fallback now uses the identical typed UnitValue::MIN constant; this
cosmetic change and the added assertion use author audit and affected checks.
Absent/unavailable source pools retain the existing DependentOmission convention
shared with the earlier binders; they are not asserted to be readable empty
pools by this component. The historical eight-control/67-test statements above
are explicitly labelled pre-repair. The fresh core gate remains due.


The final track/send delivery run uses the complete repository gate before
committing this new functionality: all 32 repository commands plus the standalone
serialization consumer tests. The earlier prepared core-only runner is not used.
The running delivery runner captures the eleven changed Rust-file hashes for
final consistency checks. Its results remain pending; this is not delivery or
Phase 10D acceptance.

The first complete track/send delivery run passed commands 1-6 and the entire
all-eight-JSON matrix, but workspace testing failed its separate named legacy
oracle consumer assertion: the new track/send tests use the existing dev-only
synth_sequencer oracle and were absent from that assertion's exact file list.
The repair adds only those two conformance test paths; it does not change any
shipping dependency or weaken normal/build edge checks. The failed run is not a
delivery pass. A focused independent review, the exact failed assertion, and a
fresh complete delivery gate are required on this repair.

The [focused oracle-consumer repair review](reviews/phase-10d-oracle-consumer-repair-review.txt)
finds no defects: exactly eight test consumers are named, both new files compare
actual V1 decoded values, and the dev-only declaration and normal/build edge
checks remain intact. The exact previously failing boundary assertion now passes.
A fresh complete run uses the final repaired source; the previous failed run
cannot establish delivery. Return scalar drafts remain outside the repository
until this checkpoint is verified and committed.

The repaired track/send checkpoint passes all 32 complete repository gate commands
plus the standalone serialization consumer tests. All eleven source hashes match
the tested snapshot; logs contain no compiler or checker warnings/errors. The
[delivery receipt](reviews/phase-10d-track-sends-quality-results.json) records the
commands, log digests and source hashes. The complete workspace test includes
all eight JSON feature combinations with nine send and seven track controls.
The independent component reviews and focused oracle-consumer repair review
are complete. This delivers only the track/send construction components; return
controls, global effects, whole-project assembly, protected opening, production
archive/recovery and original Phase 10D acceptance remain required.


Return mixer preparation (isolated, not delivered): share checked metadata/fader
leaves with the accepted track converter, retaining required-track defaults.
Return mute/color/description missing values follow actual V1 SourceDefault;
invalid present values use explicit NativeDefault. Bind bus and effect graph
roles to the original batch, retain unknown/ignored field reports, and resolve
final snapshot coordinates from stable IDs. Falsifiers: a shared-helper change
alters existing track values or reports; absent optional fields become exact or
NativeDefault; malformed fields become SourceDefault; wrong owner/graph applies
any mutation; reordering changes evidence targets; final value, role, source or
budget changes still permit report completion. Sends, insert chains, root and
protected opening remain required separate stages.

The first return-control review found a test-coordinate blocker: absent
positional leaves are reported at their existing source record, not nonexistent
sequence indices. The test now asserts that record and distinguishes all three
SourceDefault rows by their final snapshot destinations. This agrees with the
existing source/report contract; the converter is unchanged. After correcting the test, all 23 selected return/track/send controls passed
in default and combined JSON builds. A further track regression pins missing required
color/mute to NativeDefault; its affected reruns are pending. The initial boundary
count string registered seven required controls, not a claimed passing delivery.
No return delivery or whole-project acceptance is claimed. A focused reread
must check the positional evidence repair before delivery. Other optional
suggestions require no production change: both private shared-helper callers
pass their matching source kind and that relation was inspected in review.

The focused reread accepts the repaired positional evidence and required-track
regression. It flags a stale wording of the pass claim from its supplied diff;
the current text now says only that all 23 controls passed after the test repair.
The added track regression subsequently passed in both default and combined
JSON runs. The isolated all-target Clippy, fast documentation checker and exact
legacy-oracle boundary assertion pass. A final wording check is pending; these
isolated results still do not establish the complete delivery or Phase 10D exit.


The final wording review finds no defects and closes the false-claim finding.
The reviewed return-control scope is now transferred from its isolated worktree
onto the committed track/send checkpoint. All nine transferred Rust files match
the isolated reviewed/tested bytes. Seven return controls are registered under
all eight JSON combinations, including the exact named dev-only oracle consumer.
The complete repository delivery gate remains due on this integrated snapshot.

The integrated return-control checkpoint passes all 32 complete repository gate
commands plus the standalone serialization consumer tests. All nine Rust-file
hashes match the tested snapshot; recorded logs contain no compiler/checker
warnings or errors. The [return-control delivery receipt](reviews/phase-10d-return-controls-quality-results.json)
records commands and source/log digests. Workspace testing requires all seven
return controls under all eight JSON combinations and preserves the track/send
controls. Independent scalar/refactor review and focused evidence/wording repairs
are complete. This delivers return metadata/faders and their evidence only;
global effects remain isolated pending repair review, and whole-project/root,
notes/automation, protected opening, production archive/recovery and original
Phase 10D acceptance remain required.


Global effect-chain preparation (isolated, not delivered): convert the real
ModuleState paths selected by the enclosing global-carrier pass, preserving
per-chain source order and exact GlobalEffect parameter lookup. A stale parsed
ID prefix does not select the module kind. Census all canonical identities before
filtering; omit every collision and preserve unrelated siblings. Reuse checked
module metadata and parameter traces without fabricating a source Patch.
Falsifiers: cross-chain address aliasing; an alias parameter becoming active;
first/last-wins collisions; lost source rows; unbounded raw records; a final
changed graph/order/position or foreign capture still finishing a report. The
outer producer must validate original owner/batch roles and select carriers in
source order; this node-chain stage has no publication authority.


The isolated chain draft now has six controls for exact global lookup (including
Delay's real descriptor key time), stale parsed prefixes, canonical collisions,
raw count/record bounds, actual source versions/object/positional records,
unsupported kinds, graph-scoped bindings, reordered returns and final report
poisoning. Its six controls plus ten existing parameter-object controls and five
existing catalogue controls pass in both default and combined JSON builds, with
one existing ignored catalogue test. Targeted library/new-test Clippy and diff
checks pass. The enclosing global-carrier stage, all-eight JSON registration,
independent global-scope review and complete delivery remain required.


Global effect-carrier integration (isolated, not delivered): validate the original
owner/allocation batch even for empty source pools. Bind every actual return bus
and graph to its unique source reservation, plus the supplied fresh master roles.
Bound raw carrier and effect counts before target filtering; repeated valid
carriers append in source order and feed one complete chain identity census.
Create Graph-scoped layouts and replace only those owned chain/layout parts
after a whole-set preflight. Reports must reject changed bus roles, retained
sets, graph contents, processing order, layouts, capture or budgets. Falsifiers
include a duplicate/omitted/undeclared return binding selecting a native winner,
a filtered row bypassing a raw limit, partial apply on role failure, a repeated
carrier replacing a chain, and any coordinate derived from return display order.
Global scalar settings, complete root construction and protected opening remain
separate pending requirements; this component has no publication authority.

The initial global-effect review finds a blocking false Exact/default claim for
an empty or repaired contribution followed by another carrier on the same bus.
Repeated contributions now use SourceType with an explicit append policy; an
empty repair uses the named native-empty-then-append policy. A missing effects
member is anchored to the existing carrier record. Regression cases cover empty,
null and missing contributions before and after the active carrier and pin the
policy, final order destination and captured non-empty native value.

Master IDs must now lie within the originating authority's current allocation
high-water mark and cannot share any reserved entity ordinal, including other
kinds or omitted owners. The fresh root skeleton may allocate its master before
source-owner reservation; a lower bound above the reservation floor would reject
that legitimate construction order. Current-mark, self-alias and all-reserved-
ordinal checks prevent the reviewed reuse cases before any effect allocation.
The standalone chain trace also checks Graph layout scope explicitly, and a
control proves wrong scope fails native validation before a report can exist.

Ignored global values use a source-only copy of V1's untagged ParamValue shape,
without admitting a nonfinite source float into native data. The existing strict
authoring helper is unchanged. An actual application ParamValue control confirms
that [5] is refused (the review's claim for that case was incorrect), while an
object sample reference with extra fields is accepted; admission of 1e40 depends
on the active JSON features and is compared with actual V1 decoding. The application control now compares the prepared trace's
omissions directly with actual V1 decoding, and the all-eight JSON driver runs
that control plus eight chain and seven carrier controls. All 27 selected model
controls pass in the default build; combined/app/Clippy reruns and the focused
boundary/evidence reread remain pending. No global delivery or Phase 10D exit is
claimed.


The focused global reread accepts repeated-contribution evidence, all-reserved
ordinal/current-mark checks, graph layout scope and the actual decoder oracle.
It catches fixed float expectations under arbitrary_precision: ignored-key
lookup controls now use valid bool payloads to isolate address dispatch. All
global keys use the same V1 wire-shape predicate. A recognized finite authored
value may still be recovered when that wire decoder rejects it; the trace now
emits SourceRepair with the named global-wire-rejection/native-authored-recovery
policy, so it never claims V1 admission or Exact transfer for that recovery.
The actual application oracle compares both ignored-value dispositions and the
active 0.875 recovery against V1 under each JSON combination. A separate control
pins the final SourceRepair/Exact distinction and retained authored value. The
new master self-alias guard also has a regression. Nine chain and seven carrier
controls are registered. Updated checks and a focused final reread remain due.

Two isolated repair test runs failed from the temporary build volume quota;
those runs are not passes. The task-owned incremental cache was removed, but
the combined application build reached the quota again. Following the committed
return checkpoint aa07f17a, global work is transferred to the main worktree and
validation will use its ordinary disk-backed build directory. No generated
build files or cache cleanup are part of the source delivery.

The final global repair reread accepts the production recovery/disposition logic,
actual oracle, self-alias guard and feature registrations, but finds that the
report test inferred its expected repair from the report itself. The control now
independently decodes 0.875 through the frozen untagged V1 shape and requires
SourceRepair exactly when admission fails; the actual application oracle
qualifies that shape in each JSON combination. Removing repair-row emission
therefore fails the registered report test. Its focused evidence reread and
affected reruns remain due.

Known follow-up before whole-project/Phase 10D acceptance: the same untagged-wire
rejection can occur on Patch lookups under arbitrary_precision. The new repair
reporting currently applies to GlobalEffect only; active patch floats retain the
previous Exact behavior. Qualify and repair that diagnostic boundary separately,
including affected Script/Sampler/root module profiles, without losing supported
native authored values. This is outside the bounded global-component delivery
and is not waived by its tests or reviews.

The focused evidence closure finds no remaining defects. The independent V1
admission assertion now makes deletion of SourceRepair emission fail in the
arbitrary_precision combinations. All nine strengthened chain controls pass in
the combined JSON build. The preceding final checks passed the 28 selected model
controls in default/combined builds, the actual application decoder comparisons
in both builds, project all-target Clippy, boundary-target Clippy and application
oracle-target Clippy. The fresh complete repository gate now verifies the final
snapshot, including the strengthened assertion and all-eight application oracle.
Its results remain pending; none of this establishes Phase 10D exit or resolves
the separately recorded Patch-profile follow-up.

The first complete global delivery run passed commands 1-6 but workspace testing
stopped on a ledger citation: the new effect_chain.rs made LIMIT-0001's bare
filename ambiguous. Its existing line-339 citation now names the original
crates/synth_engine/src/effect_chain.rs explicitly; the line still contains the
same debug assertion. This is a mechanical address repair, not a changed evidence
conclusion. The failed run is not a delivery pass. All thirteen Rust-file hashes
remain unchanged, and a fresh complete gate supersedes it.

The fresh complete global-effect delivery gate passes all thirty-three commands,
including all eight JSON feature combinations and the actual application wire
oracle. All thirteen captured Rust-file hashes match the checked artifact and
all command logs are free of compiler/checker warnings and errors. The complete
command results and log hashes are recorded in
reviews/phase-10d-global-effects-quality-results.json. The mechanical fully
qualified LIMIT-0001 citation is included. This delivers global-effect preparation
only; scalar/owner-set integration, the recorded Patch diagnostic follow-up and
the original whole-project, protected opening, archive/recovery and Phase 10D
acceptance requirements remain pending.


Global scalar preparation (isolated, not delivered): master volume maps to
MasterBus.volume and authored glide in seconds to ProjectCandidate.default_glide.
Finite native-valid authored requests outrank V1's runtime ceilings (2 gain and
5 seconds); report those execution differences rather than clamping stored
intent. A native-invalid negative request can use the actual V1 setter's zero
with SourceSetter. Missing optional controls use source defaults 0.8/0; invalid
present values use explicit native fallbacks. Report rounding and zero
canonicalization separately. Drop the project keyboard octave by ADR-0013,
without repurposing per-instance preview. Global FX fields belong to their own
producer; this producer owns global unknown-field reporting. Falsifiers include
lost above-ceiling values, unit changes, hidden negative clamping/defaults, an
Exact claim after rounding/canonicalization, mutation on wrong-master apply,
and report completion after changed values, owner, source or budget.

The scalar review finds V1-accepted f32 overflow bypassing its bounded setter and
a gap in combined normalization controls. Source observations now retain the
active decoder result long enough to apply V1's finite clamp; nonfinite values
are never serialized into native controls or numeric evidence. Native-authored
and typed candidates still require finite checked values. Default seven-control
tests pass: +/-1e39 use SourceNumeric then SourceSetter when the actual Gain/
Seconds decoder accepts overflow, or explicit NativeDefault when it rejects it.
Negative underflow pins numeric then canonical-zero rows with separate policies;
a negative rounded fraction pins numeric then setter rows. Updated combined/Clippy checks and the focused
reread remain due; neither scalar delivery nor full Phase 10D exit is claimed.


Return-set construction preparation (isolated, not delivered): assemble every
uniquely reserved return in original declaration order before sends/global FX
resolve targets. Omit every invalid/colliding owner, never select a duplicate
winner. Missing optional pool means explicit SourceDefault empty; malformed
present pool means NativeDefault empty, and present empty is Exact. Required
Song parent admission remains with its containing producer; absent/unreadable
parents fail this stage rather than fabricate missing child owners. Fatal field
budgets or foreign allocation abort preparation. Falsifiers: row-index identity,
changed metadata/roles or resurrected/added final owners still finishing a report,
missing omission evidence, or an empty pool bypassing the original batch check.
This prepares unpublished returns only, with empty FX/sends for their later
aggregate producers; it does not construct or publish a complete project.


The focused scalar reread finds no remaining blocking defects. Seven repaired
controls pass in default and combined JSON builds, and the affected library/test
Clippy passes. The optional reference to an unrecorded five-test snapshot is
removed. Source overflow is observed only long enough to obtain a finite checked
setter result; actual decoder rejection still selects explicit native defaults.
Scalar integration into the main worktree/all-eight driver and complete delivery
remain pending until the global-effect checkpoint is verified and committed.


Instrument-track set preparation (isolated, not delivered): validate the complete
retained instrument role set even when no source track survives. Assemble unique
reserved tracks in source order, preserving shared instance references, per-track
mix, and absent-instance diagnostics. Invalid required mode omits the owning
track and its dependent values; invalid/colliding identity omits every collision.
Do not fabricate required missing/unreadable track pools. Later derived automation
tracks must have fresh IDs and may coexist in the final candidate, but cannot
reuse any reserved source owner ordinal of any kind, including omitted owners. Falsifiers: a
malformed retained instrument accepted for an empty track pool, mode rewritten
as instance allocation, a source reservation resurrected as automation, a changed
retained track set or instance roles still finishing a report, or any partial
publication. Sends/automation values remain owned by later stages.

The return-set review blocks acceptance because authored order was not checked
against the final candidate. The trace now seals the retained ID sequence and
rejects reordering, while individual leaf producers continue resolving final
coordinates by stable identity. The construction test keeps source order, and
reversal is a poisoning case. The short sequence Song fixture is now built from
actual V1 Song values, includes its fourteen required fields, and is accepted by
the actual V1 decoder. Empty-pool controls pin the exact destination, policy,
reason, captured [] and sole row. PoolParent wording and exhaustive dispositions
clarify that full Song admission belongs to its parent. These boundary/evidence
repairs need a focused reread before delivery.

The new instrument-track set similarly seals the relative source-track order
while permitting fresh derived AutomationTracks between them. It protects every
reserved source owner ordinal of any kind, including omitted owners, and preflights all five
retained instrument roles even for an empty pool. The existing track-control
role helper is shared with explicit owners/batch/authority/instruments arguments;
no fabricated source track identity is used for preflight. Latest owner-set
checks are running; neither set establishes complete root construction.


The owner-set reread accepts the return order/evidence repairs but blocks the
track aggregate: derived automation could reuse an omitted reservation from a
different owner kind. The trace now seals every reserved entity ordinal from
the original batch, including all five instrument roles and both return roles.
A cross-kind test exercises twelve omitted ordinals; each candidate remains
natively valid but aggregate reporting must reject it. Additional controls pin
removed/resurrected tracks, changed values/instrument roles, foreign source and
exhausted budgets, including an empty track pool with instrument resurrection.
The repaired default suite passes 7 track-set, 7 track-control and 6 reservation
tests. Combined checks, affected Clippy and a focused reread are pending.


Patch parameter wire follow-up (isolated preparation): all parameter-object
lookups consume V1's same untagged ParamValue wire enum. Recover a supported
native authored value when that decoder rejects its original token, but report
SourceRepair under a Patch-specific policy rather than Exact. Preserve the
existing global-effect policy and unrelated strict authoring adapters. Falsifier:
an active Patch parameter-object scalar rejected by the actual V1 decoder survives without repair
evidence, or a profile that accepts it gains false repair evidence. The actual
application oracle must exercise both lookup contexts under all eight JSON
feature combinations; trace tests must also inspect the emitted report rows.

The focused track-set reread accepts the cross-kind guard and final-report
falsifiers. Its nonblocking test suggestions are applied: the unchanged mixed
valid/invalid-mode fixture finishes a report, and fresh automation succeeds in
the exact cross-kind fixture before each reserved-ordinal substitution is
required to fail at emit_report itself. Scope wording now states the full
cross-kind contract. These controls distinguish the intended rejection from an
unrelated baseline failure. Final reruns remain pending.

The Patch review accepts the shared admission logic but blocks delivery on the
stale ten-test matrix pin. The all-eight driver now requires eleven parameter
object tests, including the rejection/repair control, plus the new scalar and
owner-set suites. The actual V1 application oracle now checks report rows for
both lookup policies and rejects Exact on wire recovery; its verdict is the
actual ParamValue decoder, not the mirrored enum. The iterator documentation
now includes Patch. Separate Matrix scalars, Script dynamic values and Sampler
reference/resource selectors still need their own wire-profile qualification;
this repair covers common parameter objects and Sampler scalar replay only.

The repaired combined run exposed the report-version boundary: SourceRepair is
intentionally unavailable before report V4. The parameter-object controls now
retain a plain SourceCapture and select V4 when recovery evidence is needed;
accepting profiles still exercise the unchanged V2 wire golden and budget. A
rejecting-profile control explicitly requires V2 emission and completion to
fail, rather than changing its serialized meaning. The actual application
oracle likewise uses V4 for repair rows. This was an observed test failure, not
a passed delivery; affected runs and a focused version-boundary reread remain due.

The focused version-boundary reread accepts the V4 helper, old-format refusal,
source binding and actual oracle. Its alias-row finding was already caught by
the combined run and repaired: both recovered alias fields carry SourceRepair,
while only the overwritten field carries source_key_order. Its two integer
findings are rejected by direct decoder controls and the passing combined run:
untagged Int precedes Float, so 2 and 20 remain accepted under arbitrary_precision.
Explicit assertions pin both. Forty-two combined model controls and the actual
V4 application oracle now pass; final default/Clippy reruns remain pending.
The recovery iterator documentation also distinguishes ignored foreign sample
identities from native field assignments. Matrix/Script/resource wire profiles
and whole-root construction remain required before Phase 10D acceptance.

Final preflight: all forty-two selected model controls pass in default and
combined JSON builds. Project all-target Clippy passes with preserve_order,
float_roundtrip and arbitrary_precision together. The actual V4 application
wire oracle passes in that rejecting profile. The explicit integer admission
assertion rerun remains live. This records component preflight, not the required
main-worktree complete delivery or whole-project/Phase 10D acceptance.


Fresh native root preparation: the containing Application must reserve a fresh
namespace before calling this cold constructor. Create one unpublished allocation
authority/batch, then mint tuning, keyboard, master and master-graph IDs through
that batch. Later source-owner reservation continues the same batch. Seed remains
None; no source allocation cursor or legacy path grants native authority. Use
twelve ascending cents degrees 0..1100, a 1200-cent period, keyboard degrees
MIDI-key minus 69 and A4=440 Hz. Empty owner/resource pools are unpublished native
construction defaults, not claimed source transfers. Falsifiers: the one-degree
test-fixture scale reaching production, octave/semitone errors at any MIDI key,
initial authority advancement before final publication, duplicated root IDs, or
a second batch silently replacing the one needed by subsequent reservation.
This constructor does not establish whole conversion or protected Application opening.

The independent fresh-root review finds no blocking defects. Its named-reference
suggestion is applied: keyboard degrees derive their offset from MidiNote::A4,
which also owns the tuning reference key. Tests directly pin the requested
namespace, single tuning, initial floor four and 1200-cent period, in addition
to all 128 pitches. The third control reserves source owners through the actual
root batch and rejects a sibling batch at subsequent reserved-owner lookup.
The public prepared-value wrapper is not a full construction authority: the
containing aggregate must retain the original batch and synchronize its final
allocation floor before validation. That sequencing guard remains required in
whole-root assembly; final duplicate/high-water validation is still mandatory.
Three default controls pass before the named-reference refinement; final reruns
and combined/Clippy preflight remain pending.

The global-effect checkpoint is committed as 7f657e0d after its complete gate.
The next fifteen Rust files and nine component review artifacts are now
integrated into the main worktree. All forty-five selected model controls pass
here. The final fresh-root three controls also pass in default and combined JSON
builds, and combined project all-target Clippy passes. The new actual V4 wire
oracle passed its combined run before integration. No new complete delivery gate
or feature commit is claimed for this integrated preparation: whole Song/
transport, notes/patterns/grids/automation and the complete candidate/report
aggregate remain to be implemented and verified before their delivery.


Song transport preparation: consume actual object/sequence Song fields under
trusted raw change-count and record-field bounds. Preserve direct V1 Bpm/f32
decoding and its documented 120-BPM setter fallback, with separate numeric and
setter/default evidence. Meter and editor-grid zero values have explicit native
repairs; do not invent a V1 setter that serde never calls. Preserve valid loop
bounds/enabled state, including disabled loops; invalid optional loops become
explicit native absence. Construct tempo/meter changes in strict native tick
order. Omit every colliding temporal-address row, and report the smallest
invalid row instead of picking a duplicate winner. Ordering/omission repairs
are explicit; source raw counts never shrink before budget admission. Retain
ramp shape with a named execution qualification for V1's linear-BPM versus
native linear-period law. Sections belong to their reserved owner producer and
are preserved by apply/report checks. Falsifiers: a wrong default or false Exact,
silent duplicate winner, fabricated sequence coordinate, missing source/final/
budget rejection, a ramp timing-equivalence claim, or erased unrelated sections.
This does not complete Song admission, root conversion or protected opening.

The independent transport review blocks missing/malformed Song refusal. This
producer now supplies six native-default destinations at the real Song anchor,
without inventing child records or claiming optional source defaults beneath an
unreadable required parent. Root record/field limits still propagate. Ten
transport controls now include that parent case, valid enabled/disabled loops
with Exact leaf evidence, and sixteen final/source/version/budget falsifiers.
The review's claim that every sibling already defaults such a parent is too
broad: return/track/instrument set producers still refuse unavailable required
pools. Their whole-root best-effort handoff needs repair before full converter
acceptance; this transport repair does not claim that assembly is complete.
The initial nine controls passed default/combined; Clippy's small test clone
suggestion is applied. The repaired runs and focused reread remain pending.

The focused transport reread catches a real positional-record defect: the
reporting anchor for a missing array member was reused as that member's record
location. Meter and row-grid decoding now require actual member presence before
capturing a child record. Missing signatures get a whole-field native default
at the parent anchor; missing optional grids get SourceDefault there. The new
eleventh control uses a short meter-change row and 13/14-element Song records,
checks the real V1 Song admission boundary, and rejects tick-as-numerator or
unrelated Song-member UnknownField reports. Record-limit failures remain fatal.
Repaired runs and the focused positional reread remain due.

The positional reread confirms the meter/grid repair and all eleven test pins.
Its remaining root-array reachability claim is rejected by crates/synth_project_v2/src/conversion/source.rs:127 and
crates/synth_project_v2/src/format.rs:188: SourceDocument::decode itself dispatches through the strict object
envelope reader. New direct public-decoder controls prove short root arrays are
refused. The root Song read nevertheless now requires actual member presence,
matching the other readers and removing that misleading code shape. Optional
review suggestions also pin the short meter row's destination/policy and the
13-field Song's whole default-meter row. Eleven controls passed default/combined,
combined Clippy and the actual V1 consumer boundary check before this equivalent
root-read refinement. Final affected reruns and bounded closure remain pending.

The final bounded transport closure finds no blocking defects and explicitly
corrects the earlier array-root reachability finding. All eleven final controls
pass in the default build. The previous positional snapshot passed all eleven
in the combined JSON build, combined all-target Clippy and the named actual V1
consumer boundary test. The final equivalent root-presence guard has fresh
combined/Clippy reruns underway. The four independent review artifacts preserve
the findings and their resolution. No whole-project conversion, complete gate
or Phase 10D exit is claimed; sibling pool defaults and the remaining authored
owners/references still need their containing aggregate.

Final transport preflight passes all eleven controls in default and combined
JSON builds, and combined project all-target Clippy is clean. The actual V1
consumer boundary test passed after adding this named consumer. The fast
documentation gate and its fifty-two unit tests pass. These are component
checks; the next feature's complete repository gate and whole-project/Phase 10D
acceptance remain pending.

Next root assembly repair: preserve the original census distinction between
unavailable and absent pools while constructing explicit native empty owner
sets for missing/invalid required pools or Song parents. Keep original-batch,
retained-role and all-reserved-ordinal guards even on empty inputs. Never
fabricate source records. In particular, an empty source instrument-track pool
cannot justify Exact or default-empty evidence for the whole native tracks
array when fresh derived automation tracks coexist. Its aggregate needs an
explicit source-empty projection/contribution policy, with final-candidate and
source/budget falsifiers, before complete-root assembly can use it.


Root-owner pool defaulting implementation: preserve every census disposition
and original allocation preflight while projecting missing/invalid required
instrument/track input and missing/invalid Song parents to explicit native empty
sets. Optional absent returns remain SourceDefault; present empty input is Exact
only when its whole native destination is empty. Short positional parents anchor
missing-member evidence at the parent, without parsing it as a child. Check root/
Song record budgets even on empty paths. A final tracks array containing fresh
derived automation uses a named SourceType append/projection policy rather than
false Exact or default-empty evidence. Falsifiers: altered census classification,
foreign batch acceptance, source reservations reused as automation, wrong source
anchor, false whole-array default evidence, changed final roles/sets, or completed
report after source/budget failure. Existing refusal controls must become positive
empty-projection controls, with new falsifiers before acceptance.

The pool-default review and failing missing-track control expose a lost repair
classification: SourceType cannot reference a missing member, and a single
append policy hid the NativeDefault intermediate. With derived automation, an
authored [] still uses SourceType; unavailable required tracks now use
SourceRepair with v1_source_tracks_native_empty_repair_then_derived_tracks_v1.
This preserves the native-empty repair as a named intermediate without falsely
calling the nonempty final array a default-empty value. Existing V4 source
validation permits that repair; its contract is unchanged. SourceDefault has
a separate default-then-derived policy. The nonempty-return budget test now
expects the intentionally earlier root Record(Limit) error. Present-empty
instrument Exact evidence and instrument empty-path root limits are pinned,
alongside source/budget and omitted-owner ordinal controls. Updated counts are
16 instrument, 10 track-set and 4 return-set tests. Reruns and focused review
of the new source repair evidence remain pending.

The focused pool-default reread finds no remaining defects. All thirty selected
controls pass in default and combined JSON builds (16 instrument, 10 track-set,
4 return-set), and combined project all-target Clippy passes cleanly. Original
census classifications remain available, while explicit native empty projections
now let missing/invalid required pools reach later whole-root assembly. Existing
source/budget/version/role/batch/ordinal safeguards remain active. The separate
SourceDefault-then-derived track arm is unreachable under the current required
track-pool profile and is not claimed as a tested scenario. Complete-root
construction, other Song owners and original Phase 10D acceptance remain due.


Arrangement-section construction: use uniquely reserved SectionIds from the
original census/batch. Preserve positive u32 source lengths and u64 starts,
reject overflowing ends, and omit every invalid/colliding owner or invalid
required kind/temporal topology. Ordinary invalid name text has an explicit
native empty-string fallback. Valid RGB bytes map to opaque native RGBA; invalid
required color members use explicit native kind-palette fallbacks, never a
claimed serde default. Preflight every raw section/color record before owner
filtering. Stable native start ordering preserves source multiplicity/order at
equal starts; no source row/index/name becomes identity. Empty/unavailable pools
use the existing source/default distinction and real anchors. Falsifiers: ID
resurrection, a duplicate winner, zero-length constructor clamping presented as
serde behavior, lost equal-start order, wrong post-sort field coordinates, hidden
invalid color repair, or report completion after changed final/source/budget.
This prepares sections only; other Song owners and complete root remain due.

Initial section emission fails correctly at the existing report boundary:
Normalized requires a captured native field, while Entity destinations have
identity evidence only. Section mapping now follows existing producers with
Exact(Entity) for the stable owner binding plus a separate SourceType snapshot
ID field for the fresh-ID remap. The report schema and validator are unchanged.
The composition control also retains an unrelated return owner/mix, giving a
meaningful use of the shared fixture helper without suppressing dead-code warnings.
The earlier failed run is not recorded as a pass; affected tests remain due.

Nonempty section pools also report a whole-collection SourceType projection,
covering canonical start ordering, fresh ownership and explicitly omitted rows.
Leaf and entity mappings remain separately witnessed against that same final
list; a filtered-to-empty collection is not falsely called an authored empty
or default-empty pool. Empty/unavailable input still uses its one existing
Exact/default row. ID controls now require both supported Exact(Entity) and
SourceType(ID-field), with no Normalized(Entity) action.

The focused section reread finds no blocking defects after the ID, omission
classification and color-parent repairs. Nine default controls pass. Optional
coverage suggestions now pin the nonempty collection projection even when all
owners are omitted, a passing record exactly at the six-field limit, and the
real V1 rejection of an eight-field positional Song. SourceDefault there denotes
the optional section field's declared rule within best-effort record handling;
it does not claim full V1 Song admission.

An additional composition control uses the production 12-TET root and continues
its one original batch through census/reservations, instruments, returns, tracks,
sections, metadata, transport, global scalars, global FX and sends. It validates
one final candidate and emits every aggregate trace against that same candidate/
source, while the allocation authority remains uncommitted. Typed actual V1
module discriminators and canonical dly IDs are used, and retained voice/insert
nodes and track-to-instrument/send-to-return bindings are asserted. This composes
implemented stages only; it is not full-root import or Application publication.
The initial standalone composition control passes; strengthened combined and
Clippy checks remain due alongside the final section preflight.

Final selected section/composition preflight passes nine section controls and
one root-stage composition control in default and combined JSON builds. Combined
project all-target Clippy and the named V1-consumer boundary check are clean.
The root-stage control verifies real retained voice/insert/global effect nodes,
track-to-instrument and send-to-return bindings, final-candidate/source report
binding and no allocation-authority advancement. The focused section review
finds no blocking defects; its optional coverage/claim clarifications are applied.
The separate integration-control review remains pending. These are component
preflights, not a complete repository gate or Phase 10D exit. Patterns/notes,
Note/Mod Grid, automation/placements and the complete production root converter
still remain, along with protected opening, archive/recovery and other original
phase deliverables.

The root-composition reread confirms all five fixture repairs. Its outstanding
work-record finding was that final repaired-content checks were still pending.
Those checks have now completed successfully: nine section tests plus one root
composition test with all three JSON features, the new actual V1 ProjectFile
decoder oracle, both affected-package Clippy commands, and the named V1-consumer
boundary check. The shared fixture exercises two instrument/return choices,
nondefault send flags, reversed authored insert order and distinct master/return
effect types. This remains stage composition, not whole-project conversion.

Pattern-local note identity preparation must precede native note construction.
Count and inspect raw notes in every pattern declaration before filtering invalid
or colliding parent IDs. Scope each legacy note ID to its source pattern; mark
all same-pattern collisions ambiguous, reserve none of those collisions, and
allow the same local ID in different unique patterns. Reserve native NoteIds
only in the original root batch. Keep unavailable required note pools distinct
from authored empty arrays. Falsifiers are cross-pattern aliasing, a duplicate
winner, bypassed raw budgets under invalid parents, accepting a foreign batch
or source, or advancing the allocation authority during preparation. Note scalar
conversion, graph/rack bindings and automation remain subsequent construction.

The note-owner review finds three identity/disposition holes: repeated reservation
could replace a source-to-native mapping, omitted note ordinals were absent from
the derived-track guard, and unavailable parent pattern pools resolved as if
undeclared. The repaired API consumes and returns the root owner book, installs
its note book once (including empty preparation), rejects repeated assignment,
and includes every reserved note ordinal in the existing aggregate guard. Native
notes are still not claimed as constructed. Note lookups now preserve unavailable
parent-pool dispositions. New controls cover repeated assignment, missing/invalid
Song or pattern pools, exact raw record limits and stale preparation; the existing
cross-kind automation refusal control now exercises a reserved omitted note too.
Repaired-content checks and a focused independent reread remain pending.

Author self-audit also identifies an ordering hole: a track trace captured before
note reservation would freeze an incomplete ordinal guard. Track preparation now
requires the installed note book before capturing that set. The root composition
control already prepares notes first; every track-set fixture now does the same,
with a dedicated refusal control for the earlier state. This makes single
assignment protect the guard for the remainder of the staging lifetime.

The ordering-only independent reread finds no defects: the missing-note-book
refusal precedes capture of the track ordinal set, and single assignment keeps
that set complete thereafter. All nineteen selected controls pass in default
and combined JSON builds: seven note-owner, eleven track-set and one root-stage
composition test. This verifies identity preparation and guard composition, not
native pattern/note value construction or complete-root conversion. Supporting
Clippy, boundary and documentation checks are still running at this checkpoint.

Final supporting preflight also passes cleanly: combined project all-target
Clippy, the named V1-consumer dependency boundary control, the fast documentation
checker and its 52 unit tests, formatting and whitespace checks. The selected
test driver now names all seven note-owner and eleven track-set controls for
each JSON feature combination. Only default and combined combinations were run
locally for this checkpoint; the entire eight-combination matrix and complete
repository delivery gate are not claimed. No commit, merge or phase exit occurs.
Native pattern/note construction, graph/rack/automation/placement integration and
the remaining original Phase 10D deliverables remain due.

Native pattern/note construction must consume the already reserved root and
pattern-local identities, without allocation or reconstructed source documents.
Keep authored note order distinct from canonical storage order, retain hidden
onsets and explicit zero durations, and preserve editor lanes. Required invalid
pattern length omits that owner; invalid required note value leaves use declared
conversion defaults (start zero, middle C, velocity 100/127, legato false, lane
zero). Optional invalid duration/expression members use native absence. Nested
glide/vibrato scalar repairs use declared neutral native values without changing
valid siblings; unknown glide-from discriminators remove that smallest optional
block. Ornament defaults must follow the actual V1 serde behavior, including its
field-level defaults. Wider native integer domains retain representable authored
requests with explicit source-wire repair classification. Bound nested records
before filtering owners. Falsifiers: changed reserved identity, lost tie order or
hidden/zero-duration intent, a repaired leaf changing a valid sibling, missing
source anchors, old cursor authority, omitted-ID resurrection, or report completion
after final/source/budget mismatch. Nonempty graph/rack/automation relations remain
unprepared and must fail explicitly until their producers join; this intermediate
producer does not define complete Phase 10D acceptance.

The actual V1 numeric falsifier exposes a wrong native default for velocity
underflow: V1 decodes the request to zero, whereas the first builder selected
100/127. Note scalar selection now decodes the source binary32 value first and
then constructs its checked native type. Saturating Velocity/NormalizedValue
fields apply their actual source clamp even for f32 overflow; other nonfinite
source scalars require the declared native default/absence. The original native
value/parser contracts are unchanged. A new actual-V1 control pins underflow,
saturated overflow and physical-scalar origin classification. Initial seven
pattern controls and the extended root composition control passed before this
repair; repaired-content checks and the independent review remain due.

The combined-feature run rejects the float control's assumption of universal
source admission: actual V1 scalar decoders can reject extreme magnitudes under
float_roundtrip. The control now obtains each expected value/admission from the
actual Velocity, NormalizedValue, Milliseconds and Semitones source types in that
configuration, then checks the declared native replacement for rejection. One
source leaf's refusal cannot hide the separately decoded sibling's result. The
producer already uses the same active source f32 decoder; this repair changes the
test's oracle assumptions only. No failing combined run is recorded as a pass.

The independent pattern review finds five reporting/default defects. Repairs
now distinguish duration's object-only implicit Option default from short
positional absence; emit each actual numeric, clamp and canonical-zero step;
classify unchanged float transfers as Exact; remove an invalid glide-from Pitch
block instead of inventing a middle-C sweep; and name source/native policies by
record kind, field and rule (with shared binary32 and canonical-zero policies).
The previous eight-pattern/one-composition default and combined preflights,
Clippy and actual project-decoder checks passed before these repairs. Repaired
checks and the focused independent reread remain pending.

The focused pattern reread confirms the five repairs and finds three small
non-blocking followups. Author repair/audit adds the missing unknown-field row
on the other glide-drop path, distinguishes canonical note storage from authored
tie-order policy and end-overflow absence from decode absence, and pins exact
normalization sequences for literal negative zero and negative underflow. These
followups change diagnostics and assertions only, not native values, identities,
clocks or the reviewed construction conclusion. No focused reread was requested
for them. Affected selected tests, Clippy and documentation checks remain due.

Final selected pattern preflight passes after all followups: nine pattern/note
controls and the extended root-stage composition control in default and combined
JSON builds, combined project all-target Clippy, the named V1-consumer dependency
boundary control, formatting, whitespace, and the fast documentation checker with
52 unit tests. The unchanged shared source fixture/app oracle also passed the
actual V1 ProjectFile decoder and headless app test Clippy before these reporting
followups. The fixture now has one genuine source pattern/note, and composition
emits ten aggregate traces against one final candidate and original source. The
independent main/focused reads and author-audited minor followups qualify this
construction step only; all eight feature unions and the complete repository
delivery gate are not claimed. Graph/rack/automation joins, placements, full-root
conversion, protected opening, archive/recovery and the remaining original Phase
10D deliverables are still due. No feature commit, merge or phase exit occurs.

Arrangement construction must resolve both source endpoints through the original
census/reservations and the actual retained pattern/instrument-track sets. Never
substitute the first retained owner for an absent, ambiguous or omitted target.
Preserve source occurrence order and multiplicity, zero length overrides and
repeat/clip intent. Allocate each retained occurrence's fresh PlacementId in the
original batch; a source row coordinate is diagnostic provenance, not persistent
identity. Bound every raw placement record before endpoint filtering. Invalid
value leaves use declared native conversion defaults (start zero, transpose zero,
unity gain, repeat mode, absent override); an end overflow omits that placement
as invalid topology rather than wrapping or clamping time. Existing pattern
node-binding slots need their later automation join and must fail explicitly
until joined. Derived automation placements may coexist without taking a source
reservation's ordinal; report coordinates follow the final mixed order. Falsifiers
are endpoint substitution, an ambiguity winner, lost equal-start multiplicity,
zero treated as absence, a new allocation lifetime, hidden scalar/zero repairs,
wrong mixed-array coordinates, foreign/stale input, or report completion after
changed final values/roles/endpoints or exhausted diagnostics. This construction
step does not close the original graph/automation/open/archive/recovery phase.

The independent arrangement review finds an undeclared-target classification
error and a missing slot-binding refusal control. Undeclared/ambiguous endpoints
now report InvalidIdentity; an unavailable pool or a declared-but-omitted target
reports DependentOmission, while an inconsistent reserved role fails Context.
Controls pin both endpoint domains and every omission reason. A ninth control
requires referenced node slots to refuse the unprepared join, while unplaced
slots remain authored. Author self-audit additionally binds the trace to the
original batch's project namespace and adds a valid foreign-namespace candidate
falsifier. The eight-control/one-composition preflight, actual app decoder oracle
and supporting Clippy/docs checks passed before these repairs. Repaired-content
checks and a focused independent reread remain due.

The focused arrangement reread finds no blocking defects: endpoint omission
classification, the referenced-slot refusal control and original-namespace binding
all hold. The reviewer confirms nine named controls in the feature driver. Its
optional pool-unavailability coverage suggestion is not claimed as an executed
scenario; that branch matches existing sibling policy by inspection. Repaired
standard controls pass (nine arrangement, one root composition); the combined
build and supporting checks remain in flight at this checkpoint.

Final selected arrangement preflight passes after the repairs: nine arrangement
controls and one root composition control in standard and combined JSON builds,
combined project all-target Clippy, the named V1-consumer boundary control,
formatting/whitespace checks and the fast documentation checker with 52 unit
tests. The unchanged extended fixture also passed the actual V1 ProjectFile
oracle and its headless app Clippy before the diagnostic/namespace-only repairs.
Root composition now emits eleven aggregate traces, with two retained source
placements and one original uncommitted allocation lifetime. This is intermediate
construction evidence, not a complete-repository gate, complete eight-union
matrix or phase exit. No feature commit or merge occurs. Pooled Note/Mod Grid,
rack relations, automation/binding joins, complete-root construction, protected
opening, archive/recovery and all other original Phase 10D requirements remain.

Retired rack construction belongs to pattern preparation: reuse its qualified
field selector and native NoteGridConfig types, retain all four source processor
kinds in authored order, and allocate derived Graph/Node/Edge/Layout IDs in the
original mutable batch. This is structural conversion, not V1 migration or
execution parity. Source seed requests survive without host-salt XOR or reseeding.
Bound every raw stage/tag/payload/array before parent/owner filtering; exceeding
trusted limits fails, never truncates to V1's runtime node capacity. Unknown stages
and each incident implicit adjacency get explicit omissions, with no bridge over
a missing stage. Invalid leaves use the actual declared source/native defaults
and preserve valid siblings; native wider banks/counts remain explicit repairs.
Report fields bind original source coordinates to late native graph positions.
Falsifiers are a new allocation lifetime, reinterpreted or changed seed intent,
hidden truncation, synthesized source provenance, bridged omission, lost inactive
chord intervals, overwritten optional intent, wrong final graph/layout/namespace,
or report completion after changed source/final data or diagnostics failure.
Pooled graph precedence/dormant-rack and missing-graph fallback relations still
need their actual source controls and joins before full conversion acceptance.

The retired-rack builder now joins pattern preparation and the shared root
composition fixture. All four processor kinds retain authored order, complete
chord banks/count requests, octave requests and numeric seeds. Native chord span
overflow uses the declared zero-strum default with its own replacement policy;
controls distinguish inactive banks, one-gap maximum requests, the last valid
multi-gap request and the first overflowing request. The test oracle decodes
positional processor payloads through the actual V1 type before comparing its
canonical configuration; production provenance still uses original source paths.

Before independent review, selected rack preflight passes: seven rack, nine pattern, nine arrangement and
one root composition controls in standard and combined JSON feature builds.
The additional chord boundary cases pass in both builds. Model all-target Clippy
passes in both builds; the actual V1 ProjectFile fixture oracle, headless app
oracle Clippy, named development-only V1 dependency boundary, formatting and fast
documentation checks with 52 unit tests also pass. The independent rack review
is still pending at this checkpoint. This is component construction evidence,
not the complete eight-union matrix, complete repository gate or phase exit.

The independent rack review reports five defects: missing graph fields were
misclassified as repairs, omitted terminal stages were bridged to the output,
incoming-link omissions looked like omitted retained nodes, pending relations
consumed provisional IDs before refusal, and three externally tagged unit enums
lost V1's single-entry null-valued object form. Repairs distinguish absent/null/
invalid graph fields, select Source output after an omitted terminal with an
explicit native-default row, and describe each missing adjacency as a named
SourceRepair normalization of the graph edge collection at the actual stage
coordinate. Stage omissions remain separate object dispositions. Relation checks
now precede rack allocation, including note-local graph references. The unit-variant
reader accepts both V1 forms with bounded single-entry parsing; raw variant
records are also bounded before parent filtering. An eighth rack control pins
absence classifications and unchanged batches on all pending refusals. Extended
controls cover prefix/middle/terminal/all-stage omissions and actual V1 enum-map
admission. Repaired-content checks and a focused independent reread are pending.

The first focused rack reread confirms absence classification, pre-allocation
refusals and V1 enum-map admission. It observes the earlier NativeAbsence link row,
which the concurrent test run also rejects because that disposition requires a
null destination. The final link row uses the existing SourceRepair disposition
for a repaired edge collection, without changing report validation or wire
meaning. Invalid graph references also receive their own native-named repair
policy instead of the V1 source-absence policy. The final focused
[reporting reread](reviews/phase-10d-racks-reporting-review.txt) finds no defects
in either repair; prior findings are preserved in the
[initial review](reviews/phase-10d-racks-review.txt) and
[first focused review](reviews/phase-10d-racks-focused-review.txt).

Repaired selected preflight passes: eight rack, nine pattern, nine arrangement
and one root composition controls in standard and combined JSON builds; the last
policy-only repair repeats the eight rack and one composition controls in both
builds. Both model all-target Clippy builds, the named source-consumer boundary,
formatting/whitespace checks and fast documentation checks with 52 unit tests
pass. The unchanged source fixture's actual V1 decoder and headless application
Clippy controls passed earlier in this scope. The final reader notes optional
extra adjacency-path/count assertions; these are not claimed as executed controls
or blocking defects. No full eight-union matrix, complete repository gate, feature
commit, merge or phase exit is claimed. Shared Note/Mod Grid construction and
bindings, dormant rack precedence/fallback qualification, automation, complete
conversion, protected opening, archive/recovery and all original 10D obligations
remain required.

Pooled Note Grid construction retains all twelve native configurations, original
source-local keys, owned metadata, full authored requests and uncompiled Script
text under the original reserved GraphIds and mutable batch. Raw graph/node/edge/
metadata/configuration limits run before identity and type filtering, including
wrong-shaped collections. Invalid node or connection topology omits its owning
object; an invalid graph collection shape or drawn cycle omits the graph. Canonical identity aliases get no winner, and no omitted endpoint gets a
replacement or bridge. V1's load-defined connection sanitization is a separate
value law: exact duplicates collapse to the last occurrence, and the last
Value/Gate source for an input shadows earlier entries before endpoint filtering.
Remaining stream fan-out or writer conflicts are omitted without a winner. Drawn terminal selection uses V1's longest stream chain
and smallest numeric source-terminal tie rule. Native span overflow has a named
zero-duration replacement; Script's required invalid/missing text gets declared
native empty text. Runtime compilation, non-edge execution, source caps and
shared-host behavior remain unqualified, not prerequisites for retaining valid
authoring data. Falsifiers include lost supported fields, raw-budget bypass,
source-key/index confusion, invented topology, a new allocation lifetime, source
or namespace substitution, stale final graph/layout coordinates or completion
after changed final content or exhausted diagnostics. Pooled reference joins,
dormant rack precedence and fallback, Mod Grid and the full 10D scope remain due.

The initial pooled Note review reports six defects: terminal promotion after a
lost downstream edge, loss of stream edges with invalid ignored input indices,
loss of duplicate connections, nested-limit bypass through wrong collection
shapes, incomplete reservation-order guards and false whole-pool default evidence
when derived graphs coexist. Author source-path audit also confirms that actual
load calls sanitize_connections before rebuilding: its last Value/Gate writer
rule must apply even when that writer later fails endpoint/role validation.
The existing real V1 sanitizer control passes. Repairs preserve authored terminal
candidates, report an explicit Source output default or repaired terminal choice,
normalize invalid ignored stream indices with a named repair, and select source
shadowing before native endpoint filtering. Raw members are bounded even under
wrong collection shapes; note reservations are mandatory before graph preparation;
composite nonempty graph arrays use structural repair evidence. Controls pin
omitted note-ID quarantine, all six findings and actual loader sanitization,
including no resurrection of an earlier writer. Repaired checks and focused
independent reread remain due; no phase-exit claim is made.

The focused pooled reread finds an undecodable-source resurrection hole, an
unused repair witness for omitted edges, a false terminal-loss claim on value-only
graphs and missing output-policy assertions. Repairs claim a Value/Gate sink
before decoding its source identity, retain stream-input repair witnesses only
when an equivalent repaired wire survives, and distinguish value-only Source
output from Source fallback after lost stream topology. Controls now cover
undecodable source strings/negative/oversized IDs, omitted and duplicate-collapsed
input repairs, value-only output, ordinary terminal evidence and the surviving
independent terminal after downstream loss. These boundary-sensitive repairs need
affected checks and a final focused reread before component acceptance.

The final four-finding reread confirms those repairs and identifies one remaining
classification edge case: losing all stream-capable nodes made the kept set look
value-only. Source output now also accounts for omitted nodes with known stream
capability or unknown capability. A known value-only omitted node still preserves
the ordinary Source rule. Controls pin invalid/oversized stream-node keys, unknown
node capability and a known value-only omitted node. Final affected checks and
this last focused classification reread remain due.

The final [output-classification reread](reviews/phase-10d-pooled-note-output-review.txt)
finds no defects. The earlier
[initial review](reviews/phase-10d-pooled-note-review.txt),
[six-finding reread](reviews/phase-10d-pooled-note-focused-review.txt) and
[four-finding reread](reviews/phase-10d-pooled-note-final-review.txt) preserve the
findings and their bounded closures. The reader's conservative-classification
observation for an unreadable value-node payload is non-blocking and agrees with
the declared unknown-capability policy; it is not execution-equivalence evidence.

Selected pooled Note preflight passes: ten pooled Note controls, eight rack,
nine pattern, nine arrangement and one root composition control in standard and
combined JSON builds (37 total). The final classification-only change repeats
ten pooled controls and the composition control in both builds. Model all-target
Clippy in both builds, formatting/whitespace checks and fast documentation checks
with 52 unit tests pass. The named development-only V1 consumer boundary, actual
V1 ProjectFile fixture oracle and headless application oracle Clippy also pass;
the source fixture is unchanged by the diagnostic repairs. The real V1 sanitizer
control and four exact next-scope migration/precedence/fallback controls pass.
The missing-note-scope control covers an unornamented note; actual source falls
through to ordinary ornament handling when no graph resolves. Mixed ornament/
graph behavior needs its own controls before joining references.

Root composition now combines twelve aggregate traces under one uncommitted
allocation lifetime and includes an unreferenced pooled graph plus its owned
layout alongside the derived rack graph. This is component construction evidence,
not the complete eight-union matrix, complete repository gate, feature commit,
merge or phase exit. Pooled references and dormant rack precedence/fallback,
Mod Grid, automation, complete conversion, protected opening, archive/recovery,
corpus/assets and every remaining original 10D requirement remain due.

Pattern preparation now constructs the complete pooled Note projection alongside
all derived racks, then joins pattern and note references through the original
root book and actual retained graphs. A retained pooled graph wins even when
empty; the suppressed rack survives as an unbound graph with named fallback
limitations. A genuinely source-missing graph may activate the rack. A declared
but native-omitted or ambiguous graph never silently activates that rack. Missing
note-scope references use native absence while preserving ornaments; valid graph
and ornament fields both survive with unqualified pipeline diagnostics. Real V1
controls qualify their combined seeding and pure-generator behavior. Every
returned graph/layout must be installed before the aggregate trace can finish.
Falsifiers include endpoint substitution, dormant-data loss, a declared omission
mistaken for source absence, lost ornament intent, fabricated native identity,
wrong late source/native coordinates or successful completion after tampering or
report exhaustion. Automation still refuses before allocation. Full Mod Grid,
complete conversion/open/archive/recovery and original 10D obligations remain.

Three actual V1 Mod Grid load controls now pass through Song decoding and
SharedSong publication. They pin first-valid-writer input ownership, rejection of
unknown endpoints and Target sources, exact duplicate collapse, source-order
cycle repair, and preservation of independent cables. Descriptor-free load
validation retains unknown port names; that is not descriptor or runtime wiring
qualification. Serialized graphs above the editor node cap and dormant Global
assignments (including duplicate missing-track references) also survive source
load. The future native projection must apply trusted raw budgets independently,
report each dropped cable at its original index, and resolve assignments and
ports without treating source load acceptance as native admission. These controls
are development-only source evidence, not a completed Mod Grid producer.

The first reference-join review identifies two classification defects and one
overclaimed limit control. An absent optional Note pool and an explicit empty
pool must classify a dangling reference identically as InvalidIdentity. An
unreadable pool or a declaration without a recoverable identity cannot prove a
reference absent, so it suppresses rack activation. Repairs apply that rule to
pattern and note scopes; controls include scalar/null/object pools and malformed
or missing identities. The graph-limit control now pins GraphLimit before an
invalid graph owner is filtered, and a separate RackLimit case uses an invalid
pattern parent. Pending automation still checks refusal without allocation.
Affected checks and focused independent reread remain due.

Repaired selected preflight passes in standard and combined JSON builds: seven
reference-join controls, ten pooled Note controls, eight rack controls, nine
pattern controls, nine arrangement controls, one root composition control and
three actual Mod Grid source-load controls (47 total). Model all-target Clippy
passes in both builds. The actual V1 ProjectFile fixture oracle, headless
application oracle Clippy, final named development-only V1 dependency boundary,
format/whitespace checks and fast documentation gate with 52 unit tests pass.
The focused independent reread remains pending. This is not the complete
eight-union matrix, full repository gate, feature commit or 10D phase exit.

The [focused reference-join review](reviews/phase-10d-note-bindings-focused-review.txt)
closes all findings from the [initial review](reviews/phase-10d-note-bindings-review.txt)
with no blocking defects. Its two non-blocking source-evidence precision findings
receive author self-audit and affected checks: the Mod Grid tests now name Song
rebuild explicitly, and an unknown-destination cable is checked separately from
an unknown source. These controls run decoding plus SharedSong publication, not
the complete application project-open path. Inspection confirms project_apply
uses the same Song::rebuild_mod_graphs function; this is not an application-open
regression test. Neither repair changes the reviewed conversion contract or
evidence conclusion, so a further independent reread is not required.

The next Mod Grid construction step separates hosted numeric module parameters
from patch ParamValue decoding. Its falsifiers are a display-name/normalized
lookup hit, acceptance of Boolean/choice/SampleId-shaped requests as numeric
Mod Grid values, use of buffered ParamValue decoding instead of direct source
f32 decoding, unbounded parameter members before filtering, fabricated missing
source coordinates, and successful report completion after a changed/removed
module, foreign source or exhausted diagnostics. Reuse checked native assignments
and default/overwrite reporting, but resolve Mod Grid module fields against
the final grid/node position with existing SnapshotField destinations. This
introduces no report wire representation or persisted native format change.
Resource-bearing modules retain their separate qualified profiles and joins;
this shared scalar step must not pretend to construct those resources.

The [initial Mod Grid scalar review](reviews/phase-10d-mod-parameters-review.txt)
finds a short-positional-record contract hole. The scalar API now accepts the
containing bounded ModuleNode record, checks its source module_type against the
catalogue and derives the params member internally. A dedicated ModModule record
profile authorizes only its actual missing positional params index; diagnostics
then use the existing record anchor for source defaults. Explicit params retain
their object/sequence coordinates. All local callers use the clean new API with
separate trusted record/member limits; there is no path compatibility shim.
A sixth control compares short and populated positional records with the actual
V1 ModuleNode decoder in both source versions and pins source anchors, header
refusal and record bounds. Affected checks and a focused independent reread are
required before accepting this contract repair.

The [focused Mod Grid scalar reread](reviews/phase-10d-mod-parameters-focused-review.txt)
closes the positional-record finding without new defects. Repaired selected
preflight passes in standard and combined JSON builds: six Mod Grid scalar
controls, eleven parameter-object controls, 25 graph-part controls, sixteen
instrument-preparation controls, twelve native-parameter controls, seven global
effect controls and one root composition control (78 total). Model all-target
Clippy passes in both builds; the six-name development-only V1 dependency
boundary, formatting/whitespace and fast documentation gate with 52 unit tests
also pass. Earlier scalar construction runs complete the six additional JSON
unions; the record-level repair is qualified by the repaired standard/combined
preflight, not a claim of a complete current-tree eight-union gate.

This completes the bounded hosted scalar producer, not the whole Mod Grid pool
producer. Root Mod Grid reservations, graph/node/edge/layout construction,
source-order cable replay, complete target/tap/assignment joins and separate
resource-module profiles remain to be integrated. Automation, complete project
conversion, protected application opening, archive/recovery, assets/corpus and
every other original 10D obligation also remain. No feature commit, merge, full
repository gate or phase exit is claimed.

Root Mod Grid construction uses the original reserved ModGraph owner and cold
allocation batch. Its falsifiers are allocation or cumulative-budget bypass
after invalid-owner filtering, node identity winners for colliding source keys,
resurrection of a cable after native endpoint/port removal, hidden graph/node/
assignment truncation, guessed target owners, stale layout or late snapshot
coordinates, and completion after source/namespace/content/report tampering.
Source cable replay precedes native filtering: first valid source input writer
and source-order acyclic admission. Every source cable keeps its original index
in diagnostics. Module scalar traces join the final native definitions. Separate
resource module and AudioTap qualifications must refuse explicitly while their
construction is pending, rather than masquerading as unsupported source kinds.
This is incremental construction; the full Mod Grid scope and 10D remain due.

The initial root Mod Grid producer now constructs retained pools, layouts,
reference-free modules, Macro/Transport/MidiCc sources and Target nodes with the
original reserved graph owner and batch. It preserves numeric source-node order,
cable sequence, full seeds, MIDI channel requests, metadata and repeated valid
assignments. Topology replay retains source first-writer/cycle history before
filtering native endpoints or ports. Unreadable node capability uses a named
conservative native repair, never a claim of an admitted V1 graph. Source-local
invalid identities, unsupported kinds, dependency loss and topology drops have
individual dispositions. Complete source graph order, content, owned layouts,
root owner roles and source context are sealed at report emission, using late
snapshot coordinates.

Six pool controls and the composed root control pass in the initial standard
preflight; model all-target Clippy passes. The shared real-V1 fixture now includes
a Track-scope Mod Grid with repeated/missing assignments, channel/module/track/
master/relative targets and a hosted LFO. Composition preserves valid repeats,
resolves both instrument channels and module identity, and omits a missing first
Filter target plus its dependent cable. Pending AudioTap/resource and supported
non-voice module qualifications still refuse before child allocation; the complete
Mod Grid feature is not accepted. Independent review, repaired checks, combined
configuration and real application oracle checks remain due.

The initial Mod Grid pool review reports nine defects: incomplete module-port
coverage (SignalMonitor), orphan metadata classified as dependency loss, missing
conservative history for malformed writers, ignored cheap-source output labels,
missing whole Target omission coverage, overly broad conservative-repair claims,
unit-map combine misclassification, silent wrong-shaped metadata and unbounded
map-form unit variants. Author audit had already repaired cheap labels and
metadata-map dispositions. Further repairs use the source/catalogue module kind
for all hosted ports, distinguish undeclared from omitted metadata owners, keep
readable sink/input history for malformed writers, derive repair knowledge from
actual cable replay, cover omitted Target bodies, use the real unit-enum decoder
and bound variant records before parent filtering. Three additional controls pin
these repairs. Affected checks and focused independent reread remain due.

The focused pool reread confirms the nine repairs except three remaining
contract edges: malformed-cable recovery reused an unreadable-node capability,
a missing target produced contradictory whole-body omissions, and an unknown
to_port lost node-level cycle history. Repairs use a general named conservative
topology-recovery capability, keep an existing precise whole-body omission, and
retain readable node-to-node history even when an input name cannot be claimed.
Controls pin truthful capability names, one InvalidValue body disposition for
missing named/positional targets, and rejection of the reverse cable after a
malformed forward cable with an unknown input name. Affected checks and final
focused reread remain due.


The [cycle-control reread](reviews/phase-10d-mod-pool-cycle-control-review.txt)
accepts the three production repairs but rejects the malformed-input regression
control: its reverse LFO cable used nonexistent input `reset`, so ordinary port
validation masked missing cycle history. The repaired control uses `rate_cv` and
first proves the reverse cable is retained when the malformed forward cable is
absent. A mutation run temporarily removes only malformed-cable node history:
the repaired test then fails at its expected empty-edge assertion. The production
file is restored after that run. The unchanged production implementation passes
the repaired control. Affected final checks and a focused evidence reread remain
due; this does not accept the remaining pending resource or AudioTap profiles.


## Root Mod Grid AudioTap conversion frame

V1 Track taps read the referenced track's instrument output, rather than its
performance-mix contribution; Master taps read the actual master buffer. Source
reads are delayed, with follower state, source mute hold and click policy that
are not established by a native position name. The root producer will retain a
valid Track request as TrackSourceChannel at PreFader and Master as a concrete
Point at the captured master BusId and PreFader. This transfers the supported
pre-fader source-channel/bus intent under SourceType policy
`v1_mod_grid_prefader_tap_intent_v1`; it does not invent a default or claim exact
execution. An Unqualified row names the unresolved delay/follower/mute/click law. No native schema or runtime
meaning changes. Native grid execution remains refused by its existing compiler.

The falsifier is an accepted source tap bound to the wrong owner role, an
undeclared/ambiguous/dropped track retained as a usable source, an absent track
instrument silently replaced by master, or any accepted tap lacking the explicit
source-intent and execution-qualification rows. Missing or invalid required
source omits the node with InvalidValue; undeclared/ambiguous track identities
use InvalidIdentity and a dropped track uses DependentOmission. A retained
InstrumentTrack without an instrument still retains the supported tap intent,
with an explicit unbound-source execution diagnostic; no assignment host or
relative track is substituted. The trace must reject later
track/instrument/master/tap mutation. Cables still participate in original source
history before a native omission, so a dropped tap cannot resurrect a later
writer. Map-form source enums must receive the existing preflight record bound
and unknown members must be reported. Controlled source decoding, actual owner
bindings, explicit report rows and failed/tampered paths are required evidence.
The unresolved signal-point asymmetry receives independent design consultation
before implementation; it cannot be hidden by the older logical-point adapter.


The [focused cycle-control read](reviews/phase-10d-mod-pool-cycle-control-focused-review.txt)
finds no defects and closes the rejected regression evidence. The nine pool
controls plus joined root composition pass in the default configuration; the
combined preserve_order/arbitrary_precision/float_roundtrip run passes all 23
pool, root, Mod scalar and note-binding controls. Both all-target model Clippy
runs pass. The compiler continues to refuse native grid execution, and pending
resource/tap qualifications and the complete original 10D scope remain due.


The [AudioTap design consultation](reviews/phase-10d-mod-tap-design-review.txt)
finds no blocking defects in the source-channel/master binding and identifies the
actual source read points. Author audit rejects its broader suggestion that any
reported approximation is permitted: ADR-0102 allows only its declared policies.
The revised frame above therefore uses SourceType for the supported source intent,
not NativeDefault for a valid leaf or a new approximation policy. The source's
pre-fader instrument/master roles are directly represented; V1's delayed follower,
held muted/solo-excluded buffers and master click ordering remain explicitly
unqualified. A final code/evidence reader must check this narrower claim against
ADR-0102 rather than inherit the consultation's broad policy statement.

The initial implementation removes AudioTap from pending preflight, resolves
Master to the captured master BusId, and resolves Track only through its original
reservation to a retained InstrumentTrack with an actual retained instrument.
No relative host, absent instrument or master fallback is invented. Missing or
malformed source omits the node; unknown enum members retain explicit source
omissions. Source topology still runs before native filtering. The new controls
cover both versions, source enum string/map forms, native point tampering, missing,
invalid, undeclared, ambiguous, dropped and unbound track sources, shadow-history
preservation and bounded source records before invalid parent filtering. Joined
composition now includes valid Master and Track taps through the actual shared
instrument set. Affected checks and independent uncommitted review remain due.


AudioTap's eleven pool controls and the joined root control pass. The combined
preserve_order/arbitrary_precision/float_roundtrip run passes all 25 Mod scalar,
pool, note-binding and joined-root controls, and both all-target model Clippy
runs pass. The actual application V1 ProjectFile decoder accepts the extended
fixture and confirms that the Track tap names the source track bound to
instrument 9; the headless application oracle Clippy and named development-only
V1 boundary control also pass. Fast documentation checks and all 52 checker unit
tests, formatting and diff checks pass. Independent code review is still in
progress. This is targeted evidence, not the full eight-union matrix, complete
repository gate, complete Mod Grid acceptance or Phase 10D exit.


The [AudioTap code read](reviews/phase-10d-mod-tap-review.txt) finds two defects,
two evidence gaps and a diagnostic issue. An unbound InstrumentTrack is a valid
stored tap target, so it must retain its reference and cables with a named
unbound-source execution diagnostic. The field inventory must reflect the newly
selected supported pre-fader intent rather than keep Master as a gap. The
positive Track control must choose a nonfirst track in both source versions;
late track binding, instrument, master and tap-reference changes need failing
controls. An invalid array-form source must not report positional elements as
unknown object fields. All findings were read and reported before repairs.

Repairs retain unbound track taps with SourceType plus execution diagnostics,
limit enum unknown-field reporting to object forms, and update the field ledger
with a typed master-point address witness while keeping runtime laws explicitly
unqualified. Joined composition now has two tracks with different source
instruments, taps the second and runs in both 1.0 and 1.1. Four additional
per-version mutation runs validate the altered candidate before requiring the
Mod Grid trace to reject it and poison report completion. The omission controls
now distinguish an unbound retained track from a dropped track and reject array
source without false UnknownField rows. Affected checks and focused reread are
due. A separate unconnected Script preparation draft is not part of this tap
scope and has no enabled consumer yet.


The repaired pool, joined root and typed field-address suites pass (11, 1 and
7 controls). The joined root now exercises both source versions plus four
validated-candidate mutation refusals per version. The combined JSON-feature
run passes all 32 scalar, pool, note-binding, root and inventory controls. The
real V1 decoder initially rejected the added source track because its required
color was missing; that fixture error is corrected, and default/combined joined
root plus the real ProjectFile decoder pass again. Both model Clippy runs and
headless application oracle Clippy pass on the corrected fixture. The field
checker now permits the closed Master address gap and reserves the new master
position execution law; two mutation controls forbid reverting that gap or
claiming the position as qualified source data. Fast documentation checks and
all 52 top-level checker controls pass after that update. Focused independent
reread remains in progress. No full matrix, complete repository gate, resource
profile acceptance, commit, merge or phase exit is claimed.


The [focused AudioTap read](reviews/phase-10d-mod-tap-focused-review.txt) finds no
defects and closes all five findings, including the updated checker controls.
The corrected source fixture, native controls, real V1 ProjectFile decoder,
Clippy and documentation checks above pass. This accepts the declared AudioTap
conversion-data scope only; execution equivalence, remaining Mod Grid resource
profiles and the complete original 10D scope remain due.

## Root Mod Grid fresh Control Script frame

The V1 ModuleNode contains no Script program or bindings. Its fresh ScriptModule
has no active knob descriptors. Preserve valid numeric authored requests in the
native inactive logical parameter history, report that V1's fresh host ignored
them, and select native sparse absence for invalid values without fabricating a
zero or program. Reserve valid names in sorted source-name order before value
filtering. Invalid names have explicit identity omissions. Missing parameters
select the source empty-map default, covered by fresh-host constructor rows rather
than a separate protected-state row. A malformed parameter container is omitted
with InvalidValue while the fresh constructor remains unchanged. Source numeric values use
direct binary32 decode. Preserve the independent seed request and allocate a
fresh ScriptStateId from the original batch.

The falsifier is an active/invented Script program, a lost valid inactive request,
a changed logical name-to-ID binding after value filtering or reordering, a
nonfinite stored knob, a fabricated zero, or a stale source/definition/history/
seed accepted by report completion. Reports must use existing logical
ScriptParameter destinations for knob values; structural parent SnapshotField
rows must not bypass the protected parameter_state boundary. Graph/pool/node
coverage uses existing entity destinations while the producer freezes complete
contents and sequence. No native or report wire format changes are introduced.
Both source versions, actual fresh V1 descriptors, malformed leaves, trusted
limits, late tampering and full joined composition need executable controls and
independent code review. Sampler, Matrix, unsupported hosted kinds and external
resource target joins remain separate required work rather than being guessed.


Fresh Control Script preparation is now connected to the original Mod Grid
allocation and mandatory trace. Valid names reserve logical history before value
filtering; finite direct-f32 requests are retained, invalid values use sparse
absence, and invalid names are omitted. The actual fresh V1 Script descriptor
has no parameters, so retained valid requests also report SourceIgnored. The
empty source, bindings and fresh state identity have explicit constructor-default
rows. A malformed parameter container is omitted as InvalidValue while retaining
the fresh empty constructor state, matching the existing root Script policy.

The first report integration failed because Normalized(Entity) has no native
value in the existing report contract. It is not enabled by changing that
contract. Pool/graph/present-node-map structure now uses Exact entity joins only,
which witness ownership rather than scalar or DSP equality. The complete graph,
sequence and node definition remain frozen by the producer. A missing node map
can still use the original safe empty-array default witness. Script constructor
fields use safe SnapshotField leaves and every retained knob uses logical
ScriptParameter destinations; no structural row intersects parameter_state.
Malformed containers have explicit omission rows, and no invented logical ID or
unrelated scalar serves as a parameter-state witness.

Three additional controls cover actual fresh V1 descriptors, both source
versions, fixed ports, seed requests, inactive sorted names and signed zero,
overflow/underflow/invalid values, malformed containers, short positional source
records, history/value/state/program/seed tampering and late report-budget
failure. Joined composition includes a real fresh Script host and two source
cables. Initial fourteen pool controls and joined composition passed before a
Clippy large-enum warning; boxing the off-thread traces addresses that warning
without an allowance. Final affected checks and independent code review remain
due. Sampler/Matrix, unsupported hosted families, external resource targets and
all original Phase 10D obligations remain due.


The final standard fourteen pool controls plus joined root control pass after
boxing the traces and adding missing/positional Script-parameter defaults. All
35 combined JSON-feature controls pass, both model all-target Clippy runs pass,
and the actual V1 ProjectFile oracle admits the extended source fixture and
checks its Script kind, numeric request and exact seed. Headless application
oracle Clippy and the named development-only constructor boundary control pass.
Fast documentation checks, all 52 top-level checker controls, formatting and
diff checks pass for this implementation checkpoint. Independent Script review
remains in progress; no full eight-union matrix, core/complete repository gate,
feature commit, merge, complete Mod Grid acceptance or Phase 10D exit is claimed.


## Root Mod Grid Sampler resource frame

The Mod Grid ModuleNode profile uses exact descriptor IDs and direct binary32
numeric decoding. Its sample_select request uses the source Param::with_f32
numeric-to-SampleId law, not a Patch ParamValue object/alias route. V1's Mod Grid
builder creates a fresh Sampler and applies numeric requests, but does not hydrate
sample bytes or metadata from the project library. Native maps may retain the
selected resource under best-effort conversion; the lack of V1 hydration and
resulting execution difference must be explicitly unqualified. Root Patch source
interpretation and hydration observations remain unchanged.

Reuse the checked library and SamplerMapBindings from the same original capture,
catalogue, namespace and allocation batch. Resolve zero to the checked empty map,
a positive retained source sample to its actual map, and unavailable/undeclared
resources to owning-node and dependent omissions. No missing asset is replaced by
zero, a native ordinal or same-named bytes. Raw graph/parameter limits precede
filtering and child allocation. Numeric invalid leaves use the existing declared
source/native parameter defaults; no object, bool, alias or choice is accepted as
a valid Mod Grid numeric reference. Scalar requests use the distinct Mod Grid
producer with an explicitly checked selected map, never a fabricated ModuleState.

The existing V5 resource evidence must bind this separate source profile. Its
wire shape stays unchanged; the free policy identifier names the Mod Grid rule,
while Root Patch keeps its existing policy and hydration fields. Mod Grid has no
hydration request. Preserve the reference interpretation, source map/sample
identity, checked decode evidence, source metadata and playback differences, plus
an explicit selection-without-hydration execution diagnostic. Even an omitted
Sampler must contribute its mandatory resource trace. A parent node conversion
must therefore retain resource traces independently of retained node configs.

NodeField already addresses a NodeDefinition owned by graph/node identity. A
hosted Mod Grid module has that definition and those identities, but the report's
current implementation indexes only root DSP captures. Extend the internal value
index to these existing hosted definitions without changing the serialized
vocabulary. Preserve the existing root-only producer binding law: binds_node and
binds_script_child must still require a DSP graph. Add a separate hosted binding
check for the Mod Grid profile. Resource evidence must select its checked owner
role by sealed source profile rather than accepting either role opportunistically.
Omitted-node checks must cover every actual native NodeId role, including cheap
grid nodes, to prevent reusing an omitted resource node's identity elsewhere.

The falsifier is a cross-profile source interpretation, a guessed resource or
hydration observation, stale/foreign capture or batch acceptance, an omitted
resource trace, a root-only trace accepted on a grid, a grid trace accepted on a
root node, or a changed existing V5 record meaning. Existing Root Patch V5 wire
fixtures must stay unchanged. Controlled real V1 numeric requests must cover
fractional/negative/large/underflow/overflow cases; resource controls must cover
zero, retained, missing and invalid assets, source metadata, limits, source cable
history, late node/map/sample/capture/role tampering and budget failure. Both
source versions and JSON feature unions remain required. Independent design
consultation must resolve the report owner-role extension before implementation;
independent final code review and the complete original 10D gate remain due.


The [fresh Script code read](reviews/phase-10d-mod-script-review.txt) confirms the
core source behavior, inactive histories, values, ports, state identity, seed and
protected-state reporting. It finds missing SourceType node-ID remap rows and
conflated numeric/default policies. It also asks for precise missing/malformed
container wording and stronger assertions for policies, constructor destinations
and invalid ports. Findings were read and reported before repairs.

Every retained Mod Grid node now has a safe id-leaf SourceType row with a named
numeric-order/fresh-identity policy, alongside its ownership join. Script values
separate kept requests, finite rounding, invalid numeric input and direct-f32
nonfinite sparse absence. Underflow uses SourceNumeric; invalid input and
nonfinite decode use different NativeAbsence policies, and nonfinite requests
also receive the same kind of unqualified-state diagnostic as root Scripts.
The existing report contract rejects any ScriptParameter null result whose
normalization reason is not NativeAbsence. Therefore the numeric-to-nonfinite and
sparse-absence stages are named together in
v1_mod_grid_direct_f32_nonfinite_sparse_absence_v1; no fake numeric value,
unrelated field, or wire change is introduced to emit a separate SourceNumeric
row on an absent knob. A focused reader must assess this explicit constraint.

Controls now assert each node's remap destination/policy and constructor-default
leaf destinations/native values; they test both positive fixed-port cables and
rejection of out/in5. Actual V1 ModuleNode decoding witnesses positive and
negative overflow. Script controls distinguish those absences from false,
assert underflow's SourceNumeric policy and negative zero's SourceType policy,
and check the params ownership join. Missing/malformed-container wording now
states the actual aggregate evidence. Tamper controls qualify the public
aggregate trace's graph-equality boundary; they do not claim to execute the
private inner Script trace's redundant check independently. Affected checks and
focused independent reread remain due.


The [Sampler source-profile consultation](reviews/phase-10d-mod-sampler-design-review.txt)
finds no blocking design defects. It verifies the exact numeric SampleId cast,
absence of Mod Grid hydration, existing V5 field meanings and the need to guard
every root-only node-index consumer when adding hosted definitions. Implementing
this frame still requires executable source/resource/role evidence and final
independent code review; the consultation is no implementation or phase-exit
claim.


The [focused Script read](reviews/phase-10d-mod-script-focused-review.txt) accepts
the remap rows, distinct policies, constructor evidence, negative-port tests and
combined nonfinite-decode/absence policy without a wire change. Its minor source
omission distinction is now explicit: an accepted nonfinite V1 request also
reports SourceIgnored by the fresh host; a refused source value reports
InvalidValue. The diagnostic is named for a nonfinite request, not native state.

A combined-feature run caught an overstrong new oracle assertion: with
float_roundtrip, the actual V1 ModuleNode f32 reader refuses large numeric
requests that the default reader admits as infinity. Controls now inspect each
sign through the actual source ModuleNode decoder. The producer distinguishes
this numeric decode refusal from a nonnumeric leaf using
v1_mod_grid_invalid_numeric_script_sparse_absence_v1, preserves the accepted
nonfinite case under its combined decode/absence policy, and keeps both native
values absent. The real decoder's branch determines the expected source
omission and whether the single per-owner nonfinite diagnostic is present.
These are source-parser outcomes, not invented V1 setter laws. Both affected
configurations and a focused numeric-outcome reread remain due.


The [numeric-outcome reread](reviews/phase-10d-mod-script-numeric-review.txt)
finds no defects. It verifies the real source load path and both decoder outcomes,
the distinct absence policies/omissions, per-owner diagnostic and unchanged null
contract. On the final source, the standard fourteen pool controls plus joined
root pass; all 35 combined-feature controls and both all-target model Clippy runs
pass. Formatting and diff checks pass. These results use a final sequential run
with separate numeric-check logs after earlier overlapping development runs had
finished. Fast documentation checks and all 52 top-level checker controls pass.
This closes the declared fresh Control Script conversion scope only. Sampler's
consulted frame is ready for implementation; other Mod Grid profiles, source
joins, complete converter/open/archive/recovery and all original 10D obligations
remain due. No complete repository gate, commit, merge or phase exit is claimed.


## Root Mod Grid Sampler implementation checkpoint

The consulted Sampler profile is now connected. A private source profile keeps
Root Patch type/parameters/ParamValue/hydration behavior intact and selects
ModModule module_type/params/exact-ID/direct-f32 interpretation for grids. The
scalar producer shares its checked ModModule location and receives the selected
native map explicitly. Resource context binds the original batch, source capture,
catalogue, namespace and full sampling scope before child allocation. A graph
retains every Sampler trace even when unavailable resources omit its config.

The report indexes existing hosted NodeDefinitions for NodeField values, while
root binds_node and binds_script_child explicitly retain DSP graph guards.
Sampler evidence carries a sealed source scope and selects one corresponding
owner check. Omitted-node checks now query all actual NodeId identities, including
cheap grid nodes. Existing Root V5 resource output is unchanged; the grid profile
uses v1_mod_grid_sampler_resource_v1 with no hydration request and a named
selection-without-hydration diagnostic for positive selected resources.

Eight new controls cover both versions and actual source numeric casts through
fractional/negative/underflow/overflow/large-u64 cases; checked empty/retained maps;
missing/corrupt resources; invalid object/bool/string and missing/positional
requests; metadata roots and inactive crop defaults; source cable history; foreign
capture/batch and raw-limit precedence; stale map/sample/node state; report version
and budgets; Root trace rejection on a hosted definition; a grid trace moved to
a validated Root DSP graph; and an omitted identity reused as a cheap grid node.
The reverse-role control qualifies the public aggregate graph-role boundary, not
an independent execution of its redundant inner check. The cheap-node control
uses the public Root producer with a missing resource, so it directly exercises
the strengthened global omitted-node check without a Mod Grid parent trace.

Joined composition now constructs the library and derived empty map through the
original batch, passes the same bindings to instruments and Mod Grids, and emits
V5 library evidence before dependent traces. Its source fixture includes an
unassigned numeric Sampler with retained level/seed and two source cables. The
native grid has twelve nodes and twelve edges, and both source versions plus the
four validated-candidate mutation refusals pass. Standard targeted tests for
resources, parameter objects, conversion reports, Script bindings and Matrix
references/programs pass; all-target model Clippy passes. Combined configurations,
actual application oracle, named boundaries and independent final Sampler review
remain due. No resource-target/Matrix/non-voice completion, full repository gate,
feature commit, merge or original Phase 10D exit is claimed.


The final targeted standard and combined preserve_order/arbitrary_precision/
float_roundtrip runs each pass 97 controls across twelve model test targets,
including the unchanged Root Sampler V5 fixture. Both all-target model Clippy
runs pass. The actual application ProjectFile decoder accepts the extended
fixture and confirms the Sampler kind, zero request and exact seed; headless
application oracle Clippy and both named development-only dependency controls
pass. The eight new Sampler controls additionally round-trip every successful
candidate through native JSON decoding with its assets in both configurations;
those affected runs and both Clippy runs pass after that assertion was added.
Formatting, diff checks, fast documentation checks and all 52 top-level checker
controls pass. Independent Sampler code review remains in progress. This is no
ZIP-container/phase-exit proof, full eight-union run, complete repository gate or
complete Mod Grid acceptance.

The final Sampler review found that omitted-node membership still distinguished
entity kinds even though allocation ordinals are document-wide. The report now
rejects an omitted node's ordinal under every entity kind. The existing isolated
Root-producer control exercises both cheap-node and graph-ID reuse in validated
candidates without emitting a parent Mod Grid trace. A numeric alias control
pins the reference selector's own exact-ID lookup; refusal controls now require
Context, Sampler(LibraryContext), Limit and late Budget errors as appropriate.
The stale root-only module description is corrected. A direct private report
control independently checks that binds_script_child accepts a matching DSP
Matrix child and refuses an otherwise matching hosted Mod Grid child; it does
not rely on a parent trace's earlier refusal. Affected standard/combined checks
and a focused independent reread are pending. This repairs the bounded Sampler
scope, not the remaining Matrix/target profiles or original Phase 10D exit.

## Next bounded scope: hosted Mod Grid Matrix

The source host in crates/pertylizer/src/mod_grid_build.rs builds factories in
numeric source-node order, inserts each supported module into ModuleGraph, and
then applies params by exact descriptor type_id through with_f32. ModuleNode has
no persisted scripts or program slots. The existing application oracle in
crates/pertylizer/tests/support/mod_grid_reference_import.rs already checks all
sixty-five numeric Matrix roles against actual factory getters and host-assigned
module IDs. The saved authoring importer has a separate prepare_mod_grid path;
Root Matrix conversion instead performs Patch string upgrades and Root program
capture, so it cannot be applied to ModModule records unchanged.

The next implementation must retain a sealed source profile, bounded raw params,
exact-ID/direct-f32 replay, all sixty-five constructor roles and no fabricated
program children. Its address census must count source-hosted factory kinds in
numeric source-node order before native resource omission. Cheap nodes and
unhostable kinds do not advance factory counters. Reference resolution must
preserve unavailable source endpoints as diagnosed omissions rather than shifting
a later retained module into their instance. Native references must remain within
the containing grid; Root Matrix and Root child report guards remain DSP-only.

Falsifiers are a source factory getter mismatch for any role; an alias, string,
Boolean or object entering the numeric route; a missing first resource node
renumbering a later endpoint; a cross-grid endpoint being retained; a fabricated
Script child or Script parameter-state capture; and a report accepting a moved
or changed Matrix. Controls must include actual source instances whose numeric
node keys sort differently as text, two instances of one kind, a missing
resource before a retained instance, unchanged Root Matrix fixtures, native JSON
round trips and report poisoning. This is an implementation frame, not accepted
Matrix evidence or Phase 10D completion.

The focused Sampler reread reports no remaining defects in any of its five
findings. The repair run passes 47 controls per configuration: twenty-two Mod
Grid controls, fifteen resource controls, one joined-root control, eight V3
report controls and the direct Matrix-child role control. Standard and combined
preserve_order/arbitrary_precision/float_roundtrip runs and both all-target model
Clippy checks pass without warnings. Formatting, diff checks, the fast document
gate and all fifty-two top-level document-checker controls pass. The earlier
97-control component qualification remains recorded separately; the repair run
does not claim to repeat that complete set or the full repository gate. Matrix
implementation, original Phase 10D obligations, feature commit and phase exit
remain outstanding.

The hosted Matrix value stage is implemented separately from Root Patch
interpretation. prepare_mod_grid_matrix_values checks the ModModule header and
raw parameter bounds through the shared checked location, then reuses the
sixty-five-role replay with exact-ID lookup and decode_mod_grid. Its private
profile prevents prepare_programs from reading Root scripts, even if an extra
scripts member exists. The Root path retains its reference census, string
upgrades, aliases and program capture. No native endpoint or report destination
is authorized by this value-only entry point, and the aggregate Mod Grid
converter still refuses Matrix pending its second-pass binding/report work.

Two initial controls pass. Across both versions, seven numeric requests for
every one of the sixty-five roles are compared to actual V1 factory setters and
getters (910 cases), including thresholds, truncation, underflow and overflow.
Additional controls cover absent/positional/default values, alias and nonnumeric
refusal, no fabricated programs, raw unknown/array limit charging and wrong-kind
headers. The JSON-union boundary driver now names both controls. Broader Root
regressions, combined configuration and all-target Clippy runs are in progress;
this checkpoint is not independent Matrix acceptance or completion.

The value-stage regression run passes seventy controls across six targets in
both standard and combined preserve_order/arbitrary_precision/float_roundtrip
configurations. These include the two hosted controls (with 910 actual-factory
numeric comparisons), unchanged Root Matrix reference/program controls,
GraphParts reporting, joined root composition and all Mod Grid controls. Both
all-target model Clippy runs pass without warnings. This proves the bounded
value preparation and its exercised regressions; hosted Matrix endpoint binding,
report emission, independent final review and original Phase 10D exit remain due.

## Hosted Matrix graph and report integration checkpoint

The aggregate converter now stages hosted Matrices and resolves their references
in a second pass after all native configs are known. A private source-host census
counts supported factory kinds independently in numeric source-node order before
native omission. A distinct ModGridModuleBindings type carries checked source
capture/scope and declared-versus-retained addresses without inventing instrument
Patch targets. Shared Matrix projection keeps Root Patch resolution separate and
checks containing graph identity. Hosted programs remain absent; no child or
ScriptStateId is allocated by this profile. Resource selectors and Matrix routing
selectors remain nonscalar targets under the existing diagnostic policy.

Matrix reports select the owner guard from the sealed value profile, retain
Root policy names and use separate hosted numeric/default/program-absence policy
names. The common Mod Grid header row captures only Matrix grid_size rather than
a whole definition. Existing Script parameter-state capture restrictions remain.
The Matrix pending preflight case is replaced with the still-pending AudioScript
profile; external resource targets and other original pending profiles remain.

New controls exercise numeric keys 2 and 10 with two LFO instances, a first Filter
endpoint, a factory in another grid that cannot supply a missing local endpoint,
changed validated Matrix candidates, V3 refusal and exact late row budgets.
A joined resource control omits a Sampler between source LFO nodes while retaining
the second LFO endpoint and mandatory Sampler resource evidence; both roles use
the original resource batch and round-trip through native JSON. Sampler is not a
numeric legacy Matrix endpoint family: this control proves per-kind address
stability across an unrelated resource omission, not a missing Sampler endpoint
projection. A direct private Matrix trace control exercises both matching roles
and both cross-role refusals without relying on a parent graph trace.

Joined root composition adds Matrix, Filter and a second LFO and now retains
fifteen grid nodes and twelve edges. The application source oracle is extended
to both source versions and actual ModuleGraph host insertion/getters, checking
first/second LFO IDs, selected addresses and absent Matrix programs. The initial
aggregate run passes twenty-six Mod Grid controls and the joined-root control.
Final standard/combined regressions, app oracle, all-target Clippy, named boundary
controls and independent final Matrix review remain pending. No full Mod Grid,
converter/open/archive/recovery, repository gate or Phase 10D exit is claimed.

## Next bounded scope: external Mod Grid parameter targets

The next target qualifier must inspect the concrete bound NodeDefinition, rather
than the requested source address prefix. Root ModuleState IDs may name a prefix
that differs from their factory type. A Script target must resolve an exact
ParameterKey through that concrete Script's retained history and preserve its
local ScriptParameterId. It must never allocate a replacement ID, infer a name
from a collection position or emit a Native selector on a Script. Retained
history may be inactive; target activation/dispatch remains explicitly
unqualified. Unknown names must be explicitly omitted.

Scalar Sampler and Matrix target keys may retain their existing compiler-
diagnostic Native selector meaning. Sampler sample_select is resource identity,
and Matrix source/destination role selectors are routing structure; they cannot
silently become scalar native automation. Their unavailable projections must
have explicit omissions and named capabilities on the existing target owner.
Malformed enum arrays must not produce invented UnknownField rows. This target
work is separate from the already-running Matrix final review.

Falsifiers are a Native selector on an actual Script, a changed owner-local ID,
an unknown name being guessed, a resource/routing selector becoming scalar,
a prefix mismatch selecting the wrong parameter space, a fabricated field
coordinate, or a report accepting changed concrete target owners. Tests must
include both source versions, active and inactive retained Script names,
unknown names, a deliberately mismatched prefix, scalar and nonscalar resource
families, native JSON round trips and final-candidate/report poisoning. No new
persisted selector or serialized meaning is proposed.

The Matrix review blocked the census's native-catalogue filter: V1 can host
voice factories that this native converter omits. The census now declares every
is_voice_module factory independently of native catalogue coverage. New controls
cover both EnvelopeFollower instances and Kinetic position/velocity/acceleration;
they require the dependent-omission or Kinetic-output disposition, never a false
undeclared-source diagnostic. The cross-grid control now places the other grid
first and requests its actual lfo-1 address, so both ordering and endpoint
availability make the negative control meaningful.

The non-blocking scope note is also repaired for the new hosted boundary:
Matrix binding derives the containing source-grid scope from its module record
and checks source Arc, scope and target graph even with no endpoint reads. A
private control varies each authority independently against a passing baseline.
The application oracle now calls build_mod_grid_runtime directly and reads its
real ModGridInstance module IDs and DSP getters, replacing the copied factory
loop. Root binding semantics remain unchanged. These repairs require focused
independent reread and affected standard/combined/application checks. External
target qualification has begun separately and is not claimed accepted by the
Matrix review; its tests and review remain due.

The focused Matrix reread reports no defects in the four repair findings. The
foreign-grid control additionally asserts that the earlier foreign LFO remains
in native output, addressing the reader's optional fixture-hardening note.
Affected Matrix and application checks are being repeated with the target work
below; the earlier complete Matrix development run passed before these repairs.

## External parameter target implementation checkpoint

External targets now inspect the concrete bound native definition. A known
Script name uses its exact retained local ID for Control and Audio Script alike,
including an inactive historical name and an address whose prefix is LFO but
whose actual definition is Script. Unknown Script names are omitted with an
unreserved-name capability. Native scalar parameter keys retain the existing
compiler-diagnostic selector meaning; sample_select identity and Matrix routing
selectors are explicitly omitted with named unrepresented-projection
capabilities. No target selector kind, format version or persisted meaning is
changed. The blanket resource-target Pending preflight is removed; unrelated
hosted-module qualifications remain pending.

Kept Script activation diagnostics belong to each retained Target node. Omitted
projection capabilities belong to the existing concrete root module and use
its checked source Patch scope as a stable anchor. This matters for repeated
targets: ReportBuilder requires one coordinate per owner/capability, and repeated
requests must not poison a report by giving that pair different coordinates.
Every omitted request still has its own source omission. Malformed target enum
arrays are rejected at their actual value before object-only unknown fields
are enumerated.

The initial target controls pass for both source versions, all six kept target
selectors, repeated missing/reserved-name and nonscalar requests, malformed enum
coordinates, native JSON round trips and joined library/instrument/Mod Grid
reports. Validated mutations change a Script selector to another known local ID
or change its instrument owner; the isolated Mod Grid trace rejects both and
poisons completion. An additional old-report/exact-late-row-budget control and
full affected standard/combined/application checks are pending. The JSON-union
driver now names four root-composition tests. Independent target review is due;
this is not full Mod Grid or original Phase 10D acceptance.

The combined affected run passes 103 controls per configuration: 101 integration
controls across eight targets plus two private Matrix role/context controls.
The three external-target controls include the exact late budget and V3 refusal.
Both all-target model Clippy runs pass after collapsing the now-single pending
module condition as Clippy requested; that mechanical repair changes no branch
condition or source policy. The affected Mod Grid/root tests, production runtime
oracle, application Clippy, named dependency boundaries and formatting/diff
checks continue in the final sequential pipeline. Independent external-target
review is still running. No complete repository gate, commit or Phase 10D exit
is claimed.

## Revised frame: remaining hosted module profiles

The source and native admission sets differ. V1 build_instance calls only
create_voice_module, so persisted non-voice effect/visualizer ModuleNodes are
not constructed or assigned source host instance numbers. Native Mod Grid data
already permits their NodeDefinitions. V1 can host AudioScript, but native Mod
Grid validate_node_context rejects non-Control Script domains. These are actual
admission differences, separate from unqualified execution laws.

Retain representable non-voice authored module intent as ordinary native config
with conversion-time execution diagnostics. This is not a persisted editing-only
mode: no new mode/marker is serialized, and a future qualified native consumer
may execute the native data. The import report remains separate session data.
Keep bounded ModModule fields, exact descriptor IDs, direct-f32 requests, seed,
layout/description and source cable order. Keep the source-host census voice-only.
Route every covered non-voice kind, including visualizers, through an explicit
unhosted profile; do not let visualizers enter the ordinary hosted producer just
because is_effect is false. Unsupported native kinds keep whole-object and
reference omissions. No NodeDefinition tag or native admission law changes.

Leaf classification follows ADR-0102 lines 64-76 in its required order:

- Preserve the decoded authored request whenever its native type explicitly
  represents it. Unchanged authored-value transfers use Exact. This is a value
  transfer classification, never an execution/state-equivalence claim.
- Report actual persisted-decoder width changes as SourceNumeric. Where a
  catalogue-defined typing/choice representation is required, use SourceType
  with a separately named unhosted catalogue-interpretation policy. It records
  the converter's application of that pinned type law, not an observation that
  V1 called with_f32 in this grid. Representational/unit changes must be distinct
  from unchanged values; no blanket normalization of unhosted leaves is allowed.
- If the authored request cannot be represented directly, apply only the existing
  pinned source catalogue's documented setter/default/clamping law as ADR-0102
  requires, then validate native data. Record each applied catalogue setter law
  as SourceSetter under a separately named unhosted catalogue-interpretation
  policy. Explicit per-node capabilities report that V1 never instantiated or
  applied any parameter/seed to this grid node. These rows describe conversion
  interpretation only, not observed V1 grid state or audible equivalence. Do
  not add any new clamp, approximation or guessed unit/range rule.
- If the result is still invalid, use a declared native default, then permitted
  native absence, otherwise omit the smallest owning object and its dependents.
  Parameter defaults for untouched/missing fields are NativeDefault, never a
  source initialized-constructor default for the absent V1 host. Invalid leaves
  have explicit invalid-value dispositions and original/replacement evidence.
  Use permitted missing-member coordinates for native-default normalizations.

This revises the first frame's contradictory ban on both Exact transfers and
SourceSetter classifications. ADR-0102 explicitly authorizes documented source
catalogue interpretation before native fallback, even without an execution
consumer. The revised method proposes no counterfactual clamp outside that
catalogue and no new report reason. Its source-law policies and unhosted
capability must make clear that the law was applied by conversion, not by a
V1 grid factory. Whether that adequately preserves the existing reason meaning
was the bounded question for the focused design consultation, which now permits
implementation under these explicit classifications.

The trace must validate the final complete definition/owner and report the
factory-unhosted boundary on each retained node. Seed/cable requests remain
stored intent; use an unhosted-seed-not-applied capability instead of suggesting
V1 host seed salting. A retained edge from an unhosted node is a disclosed
execution difference: V1's Target source would be null. No wiring/runtime parity
is inferred. Unknown/invalid requests remain available in report source data.

For AudioScript, use an Omitted(UnsupportedKind) row on each whole module,
explicitly meaning unsupported by the native Mod Grid Script-domain role, plus
a named native-role-unrepresented Unqualified capability owned by the retained
graph and anchored once on the real source grid. Do not convert Audio to Control,
widen native admission or silently lose requests. ADR-0102's approved explicit
unsupported-object loss policy applies. Source-host counting includes omitted
AudioScripts. Repeated omissions use one stable graph capability coordinate.

Update the ownership ledger and checker evidence for Module.module_type,
params{}, params{key}, seed and affected references; leave no unexplained gap or
claim of complete 10D based on these isolated profiles. Controls cover both
versions, multiple effects plus a visualizer, actual V1 factory refusal contrasted
with standalone catalogue-law observations, unchanged authored Exact values,
typing/clamping/default paths with explicit converter-law policies, exact keys,
invalid/numeric/raw limits, repeated AudioScript omissions, source cable history,
seed/layout/description, round trips, foreign authority and changed-candidate
report poisoning. The source-field ledger must distinguish unhosted retention
from native-role omission.

Falsifiers are a non-voice node counted as a V1 host instance; an unchanged leaf
mislabelled as normalized; a rule outside the documented catalogue; a report
claiming source grid construction/setter/seed execution; a missing parameter
called a source initialized default; Audio becoming Control or new native wire
meaning; silent loss; or accepting changed owner/config/source/authority.
A false claim, contradiction, unauthorized wire change or unfillable hole blocks
acceptance. Optional implementation detail does not. The focused design consultation accepts this frame for implementation only;
the full original Phase 10D remains incomplete.

The target review found an insufficiently specific source-runtime disclosure and
two evidence gaps. Effect-chain targets now additionally emit
v1_mod_grid_effect_chain_target_was_inactive on their concrete module owner,
anchored on its checked source Patch. V1 apply_grid_module_offset dispatches only
to voice.graph; the retained native absolute target is editing intent with
execution still unqualified. The reader's AudioScript premise is not accepted:
AudioScript is explicitly in is_voice_module, and the normal Root binding puts
it in the voice graph. A separate Chorus target in the effect chain tests the
actual difference; no false inactive-effect claim is applied to AudioScript.

The target controls now retain seven nodes and assert every repeated request's
own SourceIgnored/InvalidIdentity omission, all four kept Script activation
capabilities (including Dormant), and the actual InvalidValue row for the malformed
enum array. The mutation control now also moves the Dormant target to another
concrete Script owner while retaining the same numeric local ID, verifies that
both IDs exist/equal and that owners differ, validates the resulting candidate,
and requires report refusal. The prior selector-value and instrument-metadata
mutations remain separate checks. All three affected target controls pass.
Focused independent target reread and affected standard/combined/Clippy checks
are pending. This closes neither the proposed remaining hosted profiles nor
original Phase 10D.

## Remaining hosted profile implementation checkpoint

The focused design consultation permits the revised frame. The scalar producer
now seals hosted versus unhosted Mod Grid context from the checked module kind,
including non-effect visualizers. It keeps directly representable authored
requests and Exact rows, uses distinct unhosted catalogue type/setter policies
when those existing laws are needed, and reports missing parameter initialization
with Normalized(NativeDefault) under its own missing-parameter policy. Invalid
leaves/objects have explicit dispositions and native fallback; native zero and
invalid-value default policies retain their existing native meaning.

The aggregate converter retains covered non-voice configs, full seed requests,
layout and descriptions. Its factory-unhosted and seed-not-applied capabilities
state the V1 admission difference; they do not serialize a special native mode.
AudioScript is explicitly omitted under the existing Control-only native Mod
Grid role, with one stable graph-owned capability coordinate plus each object's
UnsupportedKind row. Its incoming/outgoing history remains in source replay;
no later writer is resurrected. Only missing Sampler resource context remains a
Pending construction condition.

Three initial graph/report controls pass for both versions where applicable:
Chorus raw mix remains Exact, negative rate uses the pinned setter law under the
new policy, fractional voices use the catalogue type policy, Delay missing
parameters use native defaults, and LevelMeter takes the unhosted route. Repeated
AudioScripts have per-object omissions and a single graph capability. Both
inbound and outbound Chorus cables in this fixture are explicitly omitted because
Chorus has no catalogue module ports; their source-order claims still shadow later
writers. Compressor and EQ do have catalogue ports, so matching cables can be
retained as native data with the node's factory-unhosted execution disclosure.
No port is invented. Invalid/positional requests, final config mutation, raw-limit
precedence, full-u64 seed/description/layout and native JSON round trips are
covered. All forty initial tests across parameter objects, Mod Grids and joined
root controls pass. All-target model Clippy passes.

The production application oracle accepts the shared fixture in both versions,
calls build_mod_grid_runtime, proves that non-voice nodes have no host IDs and
that omitted AudioScripts/LFO do have them, and observes a null Target source
behind the unhosted first writer. Actual standalone Chorus getters independently
confirm the same typed/clamped values. A further control admits actual constructor
data for every one of the ten covered non-voice kinds in both versions. The
static component register remains a static-address proof; the ownership ledger
now records the separate dynamic native routes and explicit removals for its
three Module fields and seed. These declarations require final independent code/
semantic review and affected standard/combined/gate checks. No whole-project
converter, product open/archive/recovery or original Phase 10D exit is claimed.

The final targeted development run passes 114 controls across eight model targets
in standard and combined preserve_order/arbitrary_precision/float_roundtrip
configurations. Both all-target model Clippy runs pass. The production-host /
standalone-effect application oracle, headless application oracle Clippy and
both named development-dependency controls pass. Formatting and diff checks pass.
These runs include all ten non-voice constructor kinds (both versions), all
thirty pooled Mod Grid controls and the unchanged resource/Root report controls.
Fast documentation checks and fifty-two top-level checker controls pass for the
updated ledger. Independent final unhosted code/semantic review remains running.
No full eight-union run, complete repository gate, commit or Phase 10D exit is
claimed.

The unhosted review found two documentation blockers: the component register has
91 addresses and 13 dynamic routes after the master-tap closure, not 90/14; and
the checkpoint generalized the fixture's Chorus cable omission to all unhosted
kinds, although Compressor and EQ declare module ports. The text now distinguishes
that omission from Compressor/EQ, whose declared ports permit retained native
edges under the same factory-unhosted disclosure. The shared fixture adds a
Compressor, an inbound cable and an outbound Target cable. Both remain native;
the production V1 oracle requires no host ID for the Compressor and null sources
for both Target sinks. The earlier unmappable/omitted first-writer cases remain.

The optional evidence notes are also addressed. Missing positional parameters
must report NativeDefault at the actual module anchor and never a fabricated
array index; null/invalid leaves must have both the replacement and InvalidValue
rows at their exact source paths. A new two-version control checks real f32 width
change, same-authority foreign-batch rejection without allocations, and exact
late budget poisoning. The static component counts are recounted from the JSON.
The four focused unhosted controls pass. The named pooled test list now has
thirty-one controls. Focused independent reread and affected checks remain due;
this does not close original Phase 10D.

## Proposed frame: pattern automation and derived placement bindings

Authoritative source data is Pattern.automation: ordered AutomationLane records
with a target and a points Vec. Targets are Track(None), Track(Some), Instrument,
Global or Module. Points use u32 PatternTick, a decoded/clamped f32
NormalizedValue and Linear/Step/Exponential(i8 -127..127)/SCurve. V1 serde keeps
point/lane Vec order; the authoring add_point sort/dedup helper is not its loader.
value_at assumes ordered points and holds the first/last endpoint outside the
point interval. Arrangement collection uses pattern_tick_at, resolves host-track
targets, runs automation despite track mute/solo, and deduplicates parameter
outputs with thresholds. Placement-less preview skips every Track target.
These facts must be checked by actual source controls, not inferred from native
storage or interpolation names.

Native Pattern.automation and AutomationClip.lanes use ClipTick/UnitValue and
RelativeTarget. They require strictly increasing point times and at most one
lane per relative target. AutomationClip placements may sit on InstrumentTrack
for ThisTrack mix/pitch or on AutomationTrack for ThisTarget. The latter track
has an explicit TargetOwner; node parameter selectors include retained local
Script IDs. No new native field/variant or silently widened meaning is proposed.

The proposed mapping is:

- Unique Track(None) lane targets become relative Pattern ClipLanes using
  ThisTrackPerformanceMix or ThisTrackPitch. No concrete instrument/track is
  baked into the reusable pattern. Preserve points after the pattern period as
  dormant authored data rather than clipping them.
- Fixed targets resolve through the original source reservations, retained
  instrument/track sets and checked GraphBindings. Resolution uses the actual
  bound definition, including exact retained ScriptParameterId and explicit
  nonscalar-resource/routing omissions. Share checked owner/selector lookup
  primitives only, not Mod Grid's Instrument-target selection: V1 automation's
  Filter/Envelope Instrument targets select the lowest existing source voice
  module instance of that type, even when instance 1 is absent. Choose before
  native filtering; never retarget an omitted source winner to a later module.
  V1 GUI restoration can rebuild a skipped visualizer/SignalMonitor from its ID
  prefix. If that creates a lower winner than headless loading, neither concrete
  owner is selected: report UnsupportedKind and the named session-dependent
  selection capability. A valid identity with known inactive mismatched-type
  dispatch must not be relabelled as an invalid source identity.
  Module targets retain their explicit source instance. Qualify voice-graph-only
  dispatch, descriptor automatable admission and inactive effect-chain targets
  under automation-specific capabilities. Instrument Volume/Pan directly mutate
  stored V1 state and do not revert at stop; Global MasterVolume does likewise.
  Qualify these separately from the
  transient module override path.
- Each fixed source lane gets an independent AutomationClip with a ThisTarget
  lane, and an AutomationTrack bound to its concrete TargetOwner. One clip per
  source lane preserves duplicate target lanes without violating native lane
  uniqueness or silently merging their data. Source lane positions are capture
  addresses, never persisted IDs; every new entity uses the original batch.
- Every representable source PatternPlacement gets a corresponding automation
  occurrence for each extracted clip, copying start, explicit optional/zero
  length_override and Clip/Repeat mode. Use the same positive native pattern
  period. Do not copy note transpose/gain into curve values. Preserve occurrence
  multiplicity and source ordering without expanding repeats into points. Inspect
  raw source occurrences, not just retained native note placements: fixed lanes
  use their AutomationTrack and do not require a retained native host track.
  Any matching host ID that existed in V1 still permits a fixed occurrence,
  including duplicated source IDs or native host conversion omitting the track:
  the fixed occurrence references no native host, and V1 only requires that a
  matching track exists. A host absent in V1, omitted pattern, invalid time/window
  or overflow gets its own explicit
  omission with the actual dependency; preserve fixed occurrences independently
  of note-only transpose/gain failures. Host-relative lanes require a retained
  uniquely resolved native host and report each dependent omission separately.
- If a fixed-target curve has no representable source occurrence, retain the clip
  and target track and add an explicitly generated zero-window AutomationPlacement
  (start 0, length_override Some(0)). This is an ordinary generated native
  zero-length occurrence, through which ThisTarget resolves to its owner; native
  storage has no binding-only placement marker. Report every generated field/
  identity under a named native default policy and qualify this occurrence's
  execution explicitly. Make no audible/silent claim about its runtime meaning.
  Preserve separate omission rows for any unrepresentable source occurrences;
  never describe their pattern as source-unplaced. Test resolve_clip_target after native JSON
  round trip; no track/name/index guess supplies the binding.
- If Track(None) targets repeat in one source pattern, extract every lane in that
  duplicate-target group into separate relative AutomationClips, placed on the
  original InstrumentTrack for each source occurrence. Keep unplaced duplicates
  as unplaced relative clips; never invent a host track or choose real ID 0.
  Unique host-relative targets remain inline in Pattern.automation.

Extraction changes editing association: native Pattern does not own references
to the extracted clips. Copying/moving/resizing it later need not move those
clips. Report that loss of implicit association explicitly on the affected
pattern/clip; names/descriptions may help display but never act as identity or a
hidden source mirror. The zero-window placement is generated native occurrence
data with unqualified execution, not an occurrence found in the source. This structural
law and its editing tradeoff are the main unresolved design consultation scope.

Add bounded lane/point counts per source pattern/lane and totals, charged before
owner/target filtering; derived entity/placement limits use checked arithmetic
before allocations. Source f32 decode and NormalizedValue's existing [0,1]
saturation precede strict native UnitValue construction and have separately
named numeric/type dispositions. Finite unchanged values stay Exact; no new
clamp or timing approximation is allowed. Preserve the four curve tags and
exponential strength as authored data, with tag spelling/type normalization.
Malformed values use declared native zero defaults. A recognized Exponential
curve with invalid/missing strength, including -128, retains its kind and defaults
only strength to native zero; an unrecognized/malformed curve shape defaults to
Linear. For recognized unit curve tags with a malformed non-null payload, keep
the curve kind and report the invalid payload explicitly. Report original/
replacement at the actual leaf/container anchor. Accept the source unit variants'
string and one-null-member object forms.
An invalid required target or point time omits its smallest owning lane/point.
First omit invalid point times, then test all remaining points in source order
for any decrease, before considering collisions. For non-decreasing point times,
omit every point in each repeated-tick group as
UnsupportedKind: V1 admits the discontinuity, but native strict point order
cannot represent it. Pick no winner and retain every noncolliding point with
explicit curve-execution qualification. If source times decrease, omit the whole
points list as InvalidTopology and select a declared native empty-points default,
keeping the valid target and lane. Do not reorder points: their ordered
relationships are unrepresentable. This is the topology exception to the
point-retention rule in the converter work record; keep the whole omitted points
source in the report. Unknown additive fields
have exact-path dispositions. Missing or malformed points and Pattern.automation
containers select declared native empty-vector defaults, preserving the valid
owning lane/pattern; malformed input also gets an InvalidValue omission at its
actual container path. None of these defaults claims source serde admission.

Split source parsing from placement/owner joining. Pattern construction consumes
inline relative lanes and returns sealed extracted-lane plans tied to source
Arc, namespace, original allocation and source PatternId. Arrangement joining
uses final retained target endpoints and independently checked raw source
occurrences, and adds derived clips/tracks/
placements. Pattern and arrangement traces must witness their final own parts
while tolerating explicitly separate derived pools, resolving report paths by
stable IDs. The complete converter must emit all mandatory traces against one
validated candidate; no partially joined pattern or report can be published.

Execution remains unqualified for curve evaluation, descriptor denormalization,
before/after endpoint handling, source loop/clip windows, mute/solo/preview gates,
overlap/duplicate-target priority and dedup thresholds. These are named owner-
scoped capabilities, not data-loss labels. Invalid source topology/identity,
generated native defaults, association extraction and explicit omissions remain
separate dispositions. No relative clock is cast into absolute song time without
an actual placement, and no repeated/overlapping curve is flattened.

Falsifiers include one concrete owner inside a reusable host-relative lane;
clock offsets/zero overrides/multiplicity changing unnoticed; an unplaced fixed
curve losing its typed owner; duplicate lanes silently merged; a point tail
removed; an invalid order silently repaired; Script IDs resolved by position or
wrong owner; a derived entity reusing an omitted reserved ordinal; unchanged
values called normalization; omitted targets reappearing through later matching;
and a changed final owner/clip/placement/source/batch accepted by reporting.
Controls must include both versions, actual raw V1 decoding/value_at/placement
walks, unplaced/empty/dormant curves, duplicate targets/ticks and unsorted input,
all targets including prefix/type mismatch, Script local-ID collision, all curve
tags/strength limits, width/range/invalid inputs, overflow/zero/repeat/clip windows,
raw/derived budgets, foreign batches, late row budgets, native round trips and
cross-component report poisoning. Preserve the original full Phase 10D scope.
Include sparse Filter/Envelope instances (2 and 3 with no 1), a dropped native
host that existed in V1, absent/duplicated source hosts, colliding-point groups
with retained noncolliding tails, malformed/missing collection defaults,
Exponential(-128) strength-only replacement, malformed recognized unit payloads
and unit-variant object forms. A decreasing [10, 5, 10] sequence must retain its
target with an explicitly emptied points list, never silently become [5].
Consult an independent reader on the authored structural/time method before
implementation; false claims, unauthorized contracts or an unfillable hole block
acceptance, while optional detail does not.

Automation source-record groundwork now declares the V1 lane (`target`, `points`)
and point (`tick`, `value`, `curve`) field orders. The raw record reader preserves
unsorted and duplicate times, numeric lexemes, missing positional fields and
unknown-field coordinates without applying point or target conversion. Its new
control passes alongside the two existing record controls; package all-target
Clippy, workspace formatting and diff whitespace checks pass. The boundary
driver now requires all three named record controls. This does not discharge
the pending structural/time design consultation or the automation join.

The first independent consultation completed successfully as a reader process
and blocked the original frame on three defects: Instrument-target selection,
duplicate-tick classification/granularity and reliance on retained note
placements. It also required generated-zero-occurrence, malformed-container and
curve-strength policy repairs. Findings were read and reported before repair;
the revised frame above addresses all six. A focused independent reread of these
contract changes is required before implementing the automation join.

The focused consultation accepted the principal repairs but found two narrower
retention asymmetries: decreasing points must not discard the valid lane target,
and fixed occurrences do not depend on unique source host identity. The
frame now defaults only the decreasing points list and admits a fixed occurrence
whenever any matching V1 host exists. It also makes decreasing-order validation
precede collision removal and preserves a recognized unit curve kind with an
invalid payload. Findings were reported before repair. Only these repaired
clauses require the next focused reread; the accepted design is not reopened.

The final focused design reread accepted all four repaired clauses and explicitly
allowed implementation of the automation join. It confirmed target retention
with empty points, fixed occurrences with duplicated source host IDs, validation
order and recognized unit-curve payload repair. Its optional summary wording
correction is applied above. This is design acceptance, not code qualification
or completion of the original full Phase 10D.

Raw automation capture now has typed per-pattern/total lane and per-lane/total
point budgets. It counts scalar-invalid entries and points under invalid targets
before admission, preserves missing/invalid/empty containers and positional source
anchors, and commits shared budget charges only after a successful full pattern
capture. No target selection, sorting, defaulting or native allocation occurs in
this stage. At the capture-only checkpoint, five source-record controls passed in both standard and combined
preserve_order/arbitrary_precision/float_roundtrip JSON builds. Package all-target
Clippy, workspace formatting, fast documentation checks and their 52 controls,
and diff whitespace checks passed. The subsequent point-projection checkpoint
below expands the required boundary list to seven controls.
This capture stage is not the automation join.

Clip-point projection is now implemented as a separate preparer with deferred
field dispositions, before assigning lane owners or occurrences. It decodes u32
source times into ClipTick, omits invalid-time points, checks decreasing order
before duplicate groups, explicitly empties only decreasing points lists, and
omits every member of repeated-tick groups as UnsupportedKind. It preserves the
remaining point values and curves with separate f32-width, source normalization,
native signed-zero and invalid-leaf default dispositions. Invalid Exponential
strength defaults only its strength to zero; malformed recognized unit payloads
retain their curve kind. Empty unchanged arrays stay Exact. Nested curve field
bounds are checked during raw capture even for points later omitted.

Seven source/point controls pass in standard and combined JSON feature builds;
all-target model Clippy passes. The production V1 ProjectFile oracle passes in
both source versions, demonstrating that serde preserves duplicate times,
NormalizedValue saturates the wire values, value_at departs from the last point
at a repeated time, and invalid -128 strength is rejected. The named boundary
driver requires that oracle and all seven controls. The additional assertions
pass in both configurations; final model and headless application all-target
Clippy, formatting, fast documentation checks with 52 controls and diff checks
pass. The first bounded code review completed and its findings are recorded
below. Final lane/owner/
occurrence joins, candidate-bound mandatory trace emission
and original full Phase 10D qualification remain outstanding.

The source/point code review found mutable public capture/preparation fields,
an independent late field limit, an unbound shared budget, and a scalar-lane
default with no possible destination. Findings were read and reported before
repair. Capture lanes/points and prepared point payloads now have private fields
and immutable accessors; point projection inherits its captured field bound and
refuses scalar lanes. The shared budget binds the first successfully captured
source Arc and rejects a foreign document without charging it. A control checks
both the scalar refusal and foreign-source budget refusal. The optional V1 oracle
controls now pin negative zero, actual f32 narrowing, rejected curve forms and
decreasing loader order. These admission/provenance repairs require a focused
independent reread.

Pattern construction now integrates unique host-relative automation lanes into
the final Pattern.automation pool, including fresh typed lane IDs and deferred
point-field dispositions resolved to the final inline paths. Empty/invalid
containers retain their declared native-default distinctions. Point tails remain
stored past the pattern period. Raw automation bounds run across every source
pattern before invalid owners/lengths are filtered or native IDs are allocated.
The five repository callers now supply explicit automation limits.

Fixed-owner lanes and all members of duplicate host-target groups are preserved
as separate sealed plans with the original source Arc, native pattern/length,
fresh lane ID, points/dispositions and optional relative target. Plans bind the
original allocation batch and cannot be constructed or mutated externally.
Their owner/clip/occurrence join is not implemented yet: a pattern trace with
such pending plans rejects report completion, rather than accepting partial
automation data. The later join must discharge this guard with final witnesses
for both retained and explicitly omitted plans. This is an intermediate stage
of the accepted full design, not a replacement scope or a 10D exit.

Four new pattern controls cover both source versions, inline targets and tails,
native JSON round trips and report fields, separate duplicate/fixed plans and
batch/source binding, raw limits before invalid-owner filtering, and final
value/target/budget poisoning. The old blanket pending-automation test now checks
explicit invalid-lane omissions, while rack and note-binding refusal controls
use actual automation limits. The pattern boundary list now requires thirteen
controls. All 48 affected controls pass in both standard and combined JSON
builds; model all-target Clippy passes after a mechanical test initializer fix.
The expanded production oracle and application checks are running. A fresh
independent review covers the required admission/provenance reread and the new
source-to-pattern admission scope; no full 10D acceptance is claimed.

The inline review accepted the capture/provenance repairs, including the public
outer-array variants, but found automation IDs allocated before pooled Note Grid
admission. Findings were read and reported before repair. Pooled graph admission
now precedes automation preparation; its complete source preflight still precedes
its own first allocation, and automation/rack source bounds run before it. The
graph-limit refusal control now includes a valid host automation lane and requires
the allocation snapshot to remain unchanged. A focused independent reread of this
admission/identity repair is due.

The same review's mechanical capability repair adds named parameter
denormalization and endpoint-hold qualifications. A new host-target control checks
explicit null and positional host references, present fixed references, invalid
parameters, two-member versus unknown-only tags, unknown lane/body fields, and
all shifted inline report field coordinates after an omitted lane. The pattern
boundary list now has fourteen controls.

Sequencer-specific fixed target projection is implemented separately from Mod
Grid dispatch. It checks the original sealed plan/source/batch, retained pattern
period, master ordinal role and retained instrument graph bindings. Track,
Global and Instrument mix targets retain their typed concrete owners. Filter and
Envelope Instrument targets select the lowest existing source voice-graph ID
before native filtering, rather than assuming instance 1. GraphBindings now
retains that transient source census, keyed by parsed ID but admitted by stored
factory type. The initial headless-only census excluded visualizer/SignalMonitor
skips; the subsequent review below requires distinguishing GUI restoration. An
omitted source winner never promotes a later retained node.

Module targets use the actual bound definition and exact retained Script local
IDs, including inactive history and prefix/type mismatches. Scalar Sampler and
Matrix targets remain native descriptor requests; sample identity and routing
selectors have explicit SourceIgnored omissions and named capabilities. Effect
chain targets retain data with an automation-specific inactive-dispatch
capability. Instrument mix stored-state writes, mismatched Instrument descriptor
dispatch and module descriptor admission have separate capabilities. This
preparer returns immutable projection/disposition data; it does not yet create
native clips/tracks/placements or a completed conversion report.

Three new composition controls cover both source versions, sparse Filter/
Envelope instances, an omitted lowest source winner, concrete Script histories,
scalar/resource boundaries, effect-chain versus AudioScript dispatch, and
foreign plans/batches. The composition boundary list now has seven controls.
The 52 affected model controls pass in standard and combined JSON builds and
model all-target Clippy passes. Additional master-role/period refusal assertions
pass in both JSON configurations, as does model all-target Clippy. The actual V1
ModuleGraph/factory oracle passes and pins
numeric lowest-instance selection before descriptor matching, including a
prefix/type mismatch. The boundary driver requires both automation V1 oracles.
The expanded automation source loader oracle also passes; the filtered command
additionally runs the existing standalone note-pool automation-budget control.
Headless application all-target Clippy, formatting, fast documentation checks
with 52 controls and diff whitespace checks pass. Independent review of target
projection and the focused inline admission repair is running. The clip/owner/
occurrence/report join and full Phase 10D remain open.

The target review accepted the inline admission-order repair and its allocation
falsifier. Four new findings were read and reported before repair: GUI restoration
can change the first Filter/Envelope winner; SignalMonitor dispatch depends on
the session; MasterVolume writes stored state; and a retained mismatched-kind
Instrument target could be misclassified as an invalid Script identity.

GraphBindings now records skipped GUI declarations separately. A lower skipped
prefix produces no guessed Instrument target and an UnsupportedKind omission
with `v1_automation_instrument_headless_gui_winner_unrepresented`. Explicit
SignalMonitor/visualizer-sensitive targets receive a session-dispatch capability;
Global volume gets its stored-state capability. Instrument-kind mismatch is
classified before Script lookup; every known inactive Script Instrument path
is SourceIgnored even when a same-named knob exists, while an explicit unreserved Script target
remains InvalidIdentity. New controls cover both session-dependent winners and
retained Lfo/Script mismatches. A GUI unit oracle calls the real session
apply_patch and populate_editor_from_patch paths to observe prefix restoration.
These identity/omission repairs need a focused independent reread.

## Automation clip and occurrence join implementation frame

The final join consumes sealed pattern plans and checks their source/batch plus
the validated pre-join candidate and assets. Every planned lane ordinal must be
absent from the input identity table, across all entity kinds, including plans
that will be omitted. Limits cover derived clips, tracks and occurrences before
IDs are allocated; occurrence counts are checked before pushing intermediate
occurrences, and dependency capabilities are emitted once per lane.

Each retained extracted lane gets one independent AutomationClip with its source
period and points. Fixed targets get an owner-bound AutomationTrack; duplicate
host targets keep their relative selector. Read the original arrangement through
the same bounded raw-pool reader as note placement conversion. A fixed occurrence
requires that its source host ID exists, including collisions or native omission;
a relative occurrence requires a uniquely retained native instrument track.
Required invalid start/window values omit that occurrence without inventing a
song clock. Valid explicit zero/None windows, repeats, point tails and occurrence
multiplicity are retained; generated zero-length fixed occurrences remain
distinct from source occurrences and have unqualified execution. Preserve source
order among derived occurrences without expanding repeats. Source writer
priority across inline/extracted pools remains unqualified as already declared.

Install the join after all other native construction. It validates the complete
output and retains its existing SemanticProjectDigest, which hashes direct native
serialization without retaining a document-sized byte buffer. This freezes the
entire final authored candidate, including allocation and owner definitions; no
later native edit is tolerated. A separate fresh lineage token ties the join to
exactly one pattern preparation. ProjectPatternsTrace::with_automation accepts
only that join, clears the pending guard and owns mandatory join emission. The
join trace cannot be independently emitted through the public API. Every report
destination is resolved late by typed entity ID, with explicit generated defaults,
target bindings, point/curve fields, editing-association loss and execution
capabilities. False ownership, omitted-ID reuse, changed final bytes or a foreign
lineage blocks completion and poisons report emission.

Five new join controls exercise native round trips, independent clips, original
windows/order, unplaced fixed and relative curves, source host collisions versus
absence, overflow, derived/raw limits, ordinal reuse, lineage mismatch and final
value/owner/placement/budget poisoning. The implementation and controls are being
compiled and tested; no join acceptance or full Phase 10D exit is claimed.

The first join checks pass: all five join controls, target repairs, existing
pattern/note-binding controls and model all-target Clippy are clean. The real GUI
session-path oracle passes for both SignalMonitor and Oscilloscope declarations
saved under a Filter prefix: headless apply_patch leaves the ID absent, while GUI
population installs a Filter descriptor. This establishes the input ambiguity;
the converter neither chooses a session nor promotes the later headless winner.

A further composition control runs every implemented root producer with unique
inline automation, duplicate host lanes and fixed Global/Module lanes, then joins
automation last and emits all mandatory stage traces against one final candidate.
It passes in the standard JSON build with two source versions, original note
placements plus eight derived automation placements, and two added owner tracks.
The composition boundary list now has fifteen controls. All sixty affected
controls pass in both standard and combined preserve_order/arbitrary_precision/
float_roundtrip JSON builds. Model and default-feature application all-target
Clippy, formatting, fast documentation checks with 52 controls and diff checks
pass. Independent reread of the target repairs and review of the complete clip/
occurrence/final-witness scope are running. Original full Phase 10D remains open.

The join review accepted the session-dependent winner repair and the overall
join, bounds, lineage and final-candidate digest method. It found one remaining
meaning change: a mismatched Script with a knob named cutoff could receive a
previously inactive Instrument lane. Findings were read and reported before
repair. Script Instrument mismatches now omit as SourceIgnored before all local
key lookup, including a positively reserved cutoff knob; a focused reread is
required. The same review's unreadable-track-pool classification is corrected to
DependentOmission. Added controls cover explicit/missing None windows, default
loop mode, invalid/missing clocks, unreadable pools, relative host loss with a
surviving fixed lane, an omitted planned ordinal retyped as a Node, and an
unrelated metadata edit after the final digest. The composition list now has
seventeen controls; all pass in standard and combined JSON builds. Model
all-target Clippy, formatting, fast documentation checks with 52 controls and
diff checks pass. The focused independent reread is running.

## Proposed frame: complete cold project conversion

Expose separate prepared-conversion and validated-conversion result types after
the already separate SourceCapture/container admission. One private job owns a
fresh native root, its single original allocation batch, captured source,
catalogue, canonical assets and every aggregate producer trace. Assemble the
qualified library/resources, instruments/sidechains, returns, tracks, sections,
patterns, arrangement, metadata, transport, globals, effects, sends and Mod Grids,
then apply root finalization and the final automation join. Neither result type
opens, compiles, replaces an incumbent or carries saved-file authority. Namespace
freshness/reservation and ADR-0102's untitled/unsaved/dirty product policy remain
the protected application handler's obligations, not inferred from a filename.

Validation consumes the prepared job, validates all references/assets, emits all
mandatory aggregate traces against exactly that final candidate, finishes and
verifies the report, and only then completes the private allocation authority.
Any stage, domain, asset or late-report failure returns no conversion product;
partial native objects, assets and provenance cannot escape independently.
Typed stage errors retain the original error chain. No shipping dependency on
V1's engine/module implementation is introduced.

Root finalization owns still-unclaimed project control fields and defaults:
discriminators are consumed explicitly, legacy allocation counters are reported
as ignored rather than copied into native identity, root unknown fields get
exact-path dispositions, and generated tuning/seed/project-automation defaults
are named. Saved focus follows ProjectFile::resolved_active_instrument: a real
requested source ID (including 0) precedes fallback to the first source row.
Resolve that choice before native filtering. An omitted/colliding first source
owner cannot promote a later retained native instrument. Missing or malformed
required focus selects a declared native no-focus default with its replacement
disposition, not a pretend successful V1 load. All generated defaults and focus
are finalized before the automation digest freezes the candidate.

Falsifiers are a result escaping before a mandatory trace/report succeeds;
foreign source/catalogue/batch assets mixed into the job; a default/counter/root
field disappearing unexplained; ID 0 treated as a sentinel; a fallback chosen
from native retained order; source focus silently redirected after owner
omission; or a conversion product carrying incumbent/open/saved authority.
Controls must exercise both source versions and JSON profiles, actual V1 focus
resolution, raw/asset/late-report failures, original one-batch construction,
native round trips, exact output/report pairing and ordinary examples. This
frame does not discharge container I/O, protected open, recovery, corpus,
standalone-format, asset-lifecycle or complete Phase 10D exit obligations.

## Complete cold conversion implementation checkpoint

The opaque prepared/validated conversion boundary now composes the existing root
producers in one original allocation batch, carries the actual canonical assets,
finalizes root defaults/focus before automation, and requires every aggregate
trace plus report verification before returning a validated product. The isolated
authority commits last. Stage errors retain their original cause. The new root
field trace reports legacy counters, discriminators, unknown root fields and
generated defaults explicitly. No incumbent, runtime or saved-file authority is
part of this API.

All twenty-one root-composition controls pass in both standard and combined
preserve_order/arbitrary_precision/float_roundtrip JSON builds. Four new controls
cover the complete mandatory report, native round trip, real-zero and first-source
focus (including omitted first owner and missing/invalid focus), derived/report
limit failure, and bundled original WAV plus canonical PCM retention. Empty asset
storage cannot validate the converted sampled document, and a zero PCM budget
refuses during library conversion. The boundary control list names all controls.
Model Clippy and the actual V1 focus oracle are still running; independent review
of this integration is pending. This is not complete Phase 10D qualification.

The automation join's focused independent reread accepted the Script knob-collision
repair and the added window, dependency, digest and ordinal-reuse controls. Its
remaining mechanical diagnostic precedence finding is repaired: an unparseable
source track key reports InvalidIdentity before testing pool availability; a
parsed key with unavailable pool reports DependentOmission. The matching control
and the explicit omitted-target assertion pass in both JSON builds above. The
reader did not require a focused reread for that diagnostic-only correction.

The [complete-conversion review](reviews/phase-10d-complete-conversion-review.txt)
accepted isolation, original allocation lineage and pre-filter source focus. It
found missing Song unknown-field reporting, a false SourceIgnored disposition on
consumed envelope discriminators, misleading empty-source focus repair, shared
policy names and focus-control gaps. Findings were read and reported before
repair. Song unknown members now have exact-path omissions. Consumed V1 envelope
tags are reported as UnsupportedKind for native authored retention: they select
source admission but have no field in ProjectCandidate; this does not reject the
recognized source envelope. No report wire meaning changes. Empty source owners
produce an explicit source-type no-focus result without a fictitious repair.
Identity remap, empty-source absence, missing-required default and unavailable
focus absence each have their own policy. Both converter and actual V1 oracle
now consume the same four valid source cases for both versions, with additional
converter-only malformed/omitted controls and report-row assertions.

The review's compile/inventory finding observed an intermediate corpus edit.
The sibling helper is now pub(super), and all twenty-two tests are named in the
boundary driver. The real seventeen-project plain JSON corpus is being run; ZIP
example conversion remains a separate container obligation. Its first run
exceeded the small fixture's points-per-lane budget on Nemesis (3,371 authored
points). The trusted corpus profile now admits that input explicitly.

The corpus also exposed a report-building cost: every snapshot-field row scanned
all indexed native locations for protected Script parameter-state subtrees.
The repair caches those exact protected paths once from the admitted immutable
snapshot index and applies the unchanged ancestor/descendant predicate per row.
Node-field captures retain their existing check. This changes no report bytes or
permission rule. Falsifiers are a formerly protected structural path becoming
attributable, a string value masquerading as a structural key, any golden report
or exact-budget change, or a stale cache observing another snapshot. Existing
logical Script/subtree refusal and report wire controls, the actual corpus and
a focused independent reread qualify this repair; results are pending.

After removing the repeated whole-index scan, the corpus reached a genuine
round-trip failure within two seconds: Nemesis converts and validates, but its
native default tempo 93.98351287841797 reads back as 93.98351287841795 under
Serde JSON's default fast binary64 parser. This changes the semantic digest.
TempoBpm now parses its original numeric JSON lexeme directly as binary64, then
applies the existing positive/finite/finite-period domain check. Serialization,
field shape and the binary64 unit/meaning are unchanged; this fixes loss of the
already authored binary64 value rather than reinterpreting a persisted field.
The falsifier is any changed binary64 bit pattern after serializing a valid
native tempo, any admitted invalid/non-number tempo, or profile-dependent native
tempo results. A named control covers the observed value, wide exponents, the
largest finite value and invalid tokens; the transport boundary list now has
twelve controls. Complete corpus, report-wire/security, JSON-profile, Clippy and
actual V1 focus checks are running again. Independent numeric review is required
before this repair is accepted.

With the tempo repair, all seventeen bundled plain JSON projects convert,
validate, round-trip their canonical document and verify against the original
mandatory conversion report. The complete standard root-composition target has
twenty-two passing controls (3.33 seconds including the corpus), and all twelve
transport controls pass. Nemesis preserves twenty-two instruments, 209 patterns
and a 121,606-entry report. Report format/security controls also pass: the V1/V2,
V3 and V4 targets retain their golden wire and exact-budget tests. These results
do not qualify ZIP handling, unexplained-loss coverage across the full prescribed
capability corpus, resaved examples, runtime compilation or Phase 10D exit.
Combined JSON-profile checks and both focused independent reads remain pending.

The [focused integration read](reviews/phase-10d-complete-conversion-focused-review.txt)
accepts Song unknown fields, discriminator retention policy, shared focus cases,
the twenty-two-control inventory and the Script-state cache. It finds that the
ordinary successful V1 first-owner fallback also cannot use SourceRepair under
the existing report definition. The fallback now has one SourceType row with
its own first-source policy only when the chosen owner survives; an unavailable
fallback has its explicit NativeAbsence and DependentOmission rows, with no false
repair/type-transfer row. The instrument producer owns invalid fallback identity
diagnostics; the saved focus reports its dependency loss. Added malformed and
colliding first-owner controls ensure neither promotes a later owner. The reader's
formatting observation captured the diagnostic helper before formatting; final
format verification is repeated after the last edits. A focused reread of the
fallback classification is required; the accepted cache needs no broad rereview.

The [fallback reread](reviews/phase-10d-complete-conversion-fallback-review.txt)
accepts the production classification and confirms all source versions, real
zero, empty pool and unavailable-owner cases. It identifies a fixture flaw:
colliding both fixture instruments leaves no survivor, so the test cannot detect
promotion. The test now adds a third unique retained instrument, asserts that
it survives alone, and still requires no focus. Exact saved-selection row counts
plus the required omission/normalization rows exclude false extra type, repair
or invalid-identity rows. This repairs the existing counterexample without
changing its criterion, evidence method or production behavior; it receives
author self-audit and affected tests, not another broad independent review.

The [numeric review](reviews/phase-10d-native-tempo-review.txt) finds no defects
in the binary64 repair, including existing field meaning, original-lexeme reading,
Strict/from_value support and V1 isolation. Its optional direct envelope coverage
is added to the existing format round-trip control with the observed Nemesis
tempo. The latest root and transport controls pass in both JSON configurations;
report golden/security, native format/read controls and model all-target Clippy
pass. The final fixture/envelope edits and documentation/format checks are being
verified before this checkpoint is closed. The complete original 10D goal remains
active, with the remaining production I/O, protected open, recovery, lifecycle,
standalone formats, corpus conclusions and phase gates still due.

Final affected verification is clean after the fixture and envelope edits:
twenty-two root-composition controls and thirteen native-format controls pass in
both standard and combined JSON profiles; model all-target Clippy, workspace
format checking, fast documentation checks with fifty-two controls and diff
checking pass. The third-instrument survivor and exact focus-row cardinality
assertions pass in both builds. Earlier unchanged transport (twelve), report
wire/security (twenty), format read (sixteen) and actual V1 focus controls remain
green. This closes the reviewed cold-conversion integration checkpoint only.
The complete repository gate and original Phase 10D exit remain outstanding.

## Production archive dependency decision and durable replacement frame

The [exact dependency proposal](phase-10d-archive-dependency-proposal.md) names
three normal model edges and includes a manifest patch that passes
`git apply --check` without applying it. All twenty-four existing archive-host
controls pass on the current worktree. Specific maintainer approval is requested;
no shipping edge has changed. Pending approval does not prevent dependency-free
filesystem work through the application's existing tempfile implementation.

Add a separate durable-write API to the existing atomic filesystem module. Keep
the current V1 callers and their error/result semantics unchanged. The new path
opens the parent directory before replacement, writes a uniquely owned sibling
temporary, preserves the existing ordinary file permission policy with surfaced
errors, flushes and syncs the completed file, atomically replaces the destination,
then syncs the parent directory. Its pre-replacement Err guarantees the previous
destination survived. Directory sync failure after replacement is a separate
must-use outcome retaining the payload result and the actual I/O diagnostic;
it must never be an ordinary Err or an apparently successful durable save.
No saved marker, project publication, native archive or recovery is implied.

Falsifiers are a replaced destination returned as a pre-replacement error, a
post-replacement sync failure reported as durable, loss of the original payload
or cleanup diagnostic, premature payload invocation when the parent cannot be
opened, a changed existing V1 atomic-write contract, or a permission/sync failure
that continues to replacement. Real filesystem tests and injected failure at the
durability cut must distinguish old bytes from replaced bytes. The unchanged
SaveBackend outcome contract and FORMAT-INV-007 supply this decision; no new
persisted format, dependency edge or unsafe code is needed. Linux checks do not
qualify crash durability on any platform, including macOS; platform cutover
remains gated by actual tests. The outcome tests qualify classification only.

The durable-write API is implemented as a separate must-use outcome. Its
permission preparation rejects non-regular destinations (including symbolic
links), applies the existing ordinary mode policy before the file sync, and
propagates failure through the existing explicit temporary-cleanup path. The
V1 branch retains best-effort permission handling after its existing file sync.
All fifteen atomic unit controls pass on Linux, including six new durable-write
controls and nine existing controls. Headless application all-target Clippy is
clean. An independent uncommitted review of this persistence scope is running;
no production archive placement, SaveBackend adapter or platform crash durability is
claimed. The three shipping dependency edges remain unapplied pending approval.

The [independent durable-write read](reviews/phase-10d-durable-atomic-review.txt)
found two claim/policy defects. The status now explicitly disclaims crash
qualification on every platform, not only non-Unix. Non-Unix permission handling
matches V1's no-op rather than introducing readonly-attribute copying. The API
also states its path-based namespace-coordination precondition: holding a parent
handle alone does not bind temporary creation or rename against external path
swaps. The desktop host must coordinate its own path mutations before adoption;
this helper is not a secure-directory capability API. Permission failure/order
and native-path failed-cleanup coverage remain inspection-only; the six new
tests do not claim to inject those cuts. Existing cleanup tests preserve error
text and the temporary path, not the original typed error chain. Focused review
of the policy repair and affected checks are pending.

The [focused durable-write read](reviews/phase-10d-durable-atomic-focused-review.txt)
finds no defects after those repairs. All fifteen atomic controls, headless
application all-target Clippy, workspace formatting, fast documentation checks
with fifty-two controls and diff checking pass on the repaired code. This
qualifies the outcome/permission implementation checkpoint only, with the stated
namespace precondition and no platform crash/cutover claim. The pending production
archive dependencies remain unapplied; the original Phase 10D goal stays active.

The next dependency-free scope is the
[protected opening frame](phase-10d-protected-open-work.md), covering incumbent
provenance, private import namespace reservations, exclusive canonical/file
authority through actual retirement, and infallible publication of the prepared
successor. The existing fallible SaveHost replacement primitive is explicitly
not claimed as the product handler. An independent design consultation precedes
implementation because the retirement/publication cut crosses that boundary.

The [initial opening consultation](reviews/phase-10d-protected-open-design-review.txt)
blocks the first frame on native-read authority, whole managed recording/runtime
custody, pre-retirement capture checks, successor allocation/binding and
compilation/admission ordering. It also requires recheck under custody, complete
namespace rules and one shared instance mint. Findings were read and reported
before the author revised the frame. The repair chooses an exclusively fenced
native read, managed-owner custody, separately prepared successor owner/backend,
pre-retirement compilation/admission and infallible final state swap; it changes
no normative invariant. A focused design reread is running before implementation.

The [JSON run record](reviews/phase-10d-cold-conversion-json-results.json) retains
the actual named results of six targeted suites across all eight unions of
preserve_order, arbitrary_precision and float_roundtrip: sixty-seven controls per
configuration pass, including all seventeen bundled plain-project conversions
and exact native tempo/envelope/report checks. The record checks target counts,
named successful controls and absence of compiler warnings/errors, and stores
output and current source-input hashes. It is a targeted run receipt, not the
complete repository gate, an unexplained-loss corpus conclusion, production I/O
qualification, audio parity or Phase 10D exit.

The [focused opening consultation](reviews/phase-10d-protected-open-design-focused-review.txt)
accepts the revised frame for implementation without blocking defects. Its
fillable details are now explicit: separate old/new runtime ledgers under one
overlap quote, splitting file-registration state from the successor application,
a distinct no-fail commit path, and fencing incumbent activation work against
new starts while allowing managed retirement to resolve it. These details do
not relax APP-INV-005 or qualify the eventual product handler.

## Managed replacement registration and retirement implementation

The first implementation component adds a trusted managed-lifetime replacement
guard to SaveHost. It owns both RecordingOwner/backend values, checks explicit
revision/history/close intent, preflights empty capture custody, and keeps file
authority borrowed throughout retirement. Only old-owner render/end/collection
progress and readonly observations are exposed; canonical edits and successor
rendering are unavailable through the guard. Refusal or explicit abort returns
both owners. The successor must already have current native admission pending
or current editing-only diagnostics before preparation can succeed.

File registration is separate from the successor application now owned by its
recorder. A direct mutable incumbent SessionState reference is resolved before
retirement. Only a managed session-ended observation followed by the recorder's
actual Closed result can produce the final commit capability. Its commit has no
Result, lookup, mint or application constructor: it swaps the prepared state and
returns recovery cleanup failures as receipts. Existing trusted SaveHost
replacement conveniences keep their earlier fallible semantics.

The library and default all-target check compile. The first native test invocation
selected zero controls because the actual owned-runtime fixture is behind
mixed-source-rehearsal; that invocation is no evidence. The initial corrected
feature invocation ran three named controls for actual old-family retirement,
separate ledgers, allocation-free commit including cleanup failure, first new
activation, abort of a never-rendered successor, and stale/dirty/unprepared owner
retention. No native-read, namespace/job provenance, shared mint, product handler,
overlap-budget admission, production I/O or complete Phase 10D exit is claimed by
this trusted component. Those original obligations remain due.

Five actual native controls now pass with mixed-source-rehearsal, including
retaining a real active PCM capture before refusal and keeping a valid authored
amplifier value editable/silent after the actual dev compiler refuses it. The
positive cut checks old native programs released while the independently
prepared successor remains owned, zero allocations in the initial fixture's final
commit and the successor's own first acknowledged activation. The generic
backend-callback allocation claim is corrected by the later repair below.
Abort returns the old active owner and the never-rendered successor, whose real
cancel/close protocol releases its program. Stale revision/history, dirty Clean
intent and unprepared-successor controls retain both owners without ending audio.
The guard's pending result now retains the exact recording release reason;
existing RecordingOwner::close keeps its old return shape via the same check.
Default and mixed-source all-target Clippy are clean. Existing save/recording
unit controls and an independent uncommitted implementation read are running.
No product handler or full Phase 10D qualification is claimed.

The existing twenty-seven save-host and fifty-four recording/runtime-storage unit
controls also pass after the shared recording-release check changed. The native
feature target executes exactly the five new named managed-replacement controls;
the two all-target Clippy configurations are clean. The independent uncommitted
review remains live. The previous JSON receipt records its earlier cold-converter
source checkpoint; it is not a claim to execute this new lifecycle component.

The [implementation read](reviews/phase-10d-managed-replacement-review.txt) found
three blocking holes: an already-ending successor could pass, a rendered but
uncollected successor looked pending in coordinator telemetry, and backend
cleanup I/O inside commit could allocate. Findings were read and reported before
repair. Successor preparation now refuses ending state and requires an explicit
backend opt-in that proves no render since its current binding. The actual
native fixture records that fact in render_runtime and validates its private
binding; other backends fail closed until qualified.

Managed commit now performs metadata-only close and returns Deferred cleanup
capabilities. It never invokes the backend. Existing close paths retain their
original immediate-cleanup semantics through a shared helper. Post-commit
retry_cleanup retains its incarnation/staleness checks and reports its own
result without changing the completed replacement. The fixture callback now
deliberately allocates, so the measured zero-allocation commit would fail if
backend cleanup leaked back into that cut. Its later retry is checked separately.

Six native controls pass after repair. The added control covers ending pending
and editing-only successors plus a successor that actually rendered but was not
collected, while verifying old audio is untouched. Refusal coverage now includes
both foreign provenance and actual stale revision/history after an edit within
the same instance. All five earlier controls still run, including actual PCM
capture retention and editing-only silence. The native cleanup helper handles
the real Inactive/silent interval between close collection steps rather than
pretending a requested close is already acknowledged. A focused independent
reread and affected save/recording/Clippy checks are pending; no wider phase
qualification is inferred.

The [focused implementation reread](reviews/phase-10d-managed-replacement-focused-review.txt) reports no blocking defects and closes all three findings. Six native controls, twenty-seven save-host controls, fifty-four recording/runtime-storage controls, default and mixed-source all-target Clippy, formatting, the fast documentation gate and its fifty-two unit tests pass for that repaired component. The reader did not execute gates; these are separate author-run results. This accepts only the trusted managed lifecycle component, not the outstanding product open/import handler or Phase 10D exit.


### Validated loader seam and shared host-selected instance mint

The protected-open frame requires the root to select every open-instance token;
a backend must not create a separate registry while decoding. SaveBackend now
returns opaque LoadedProject content, validated through InitialDocument with
retained assets, rather than ApplicationCore. Native and recovery opening take
the trusted root's shared OpenInstanceRegistry and ApplicationLimits and mint
under their existing exclusive file authority. Every repository-local backend
and caller is updated; persisted bytes and dependency edges are unchanged.

Falsifiers are decoding that mints a token, reuse after close, native/recovery
opens escaping the supplied capacity, a decoded document granting saved authority
before registration, and failure silently installing a partial application.
New controls share a bounded mint across native and recovery opens, keep equal
persisted documents while requiring distinct revisions, exhaust retained capacity
after both close, and distinguish decode failure (no mint) from later application
admission refusal (token retained, no session installed). This is the prerequisite
loader seam: the complete product root, private requests and namespace reservations
remain outstanding. Existing trusted replacement constructors still accept a Core
and must not be mistaken for that product root. Checks and an independent scoped
uncommitted read are running; no gate success is inferred.


The [independent seam read](reviews/phase-10d-loaded-project-review.txt) reports no
blocking defects and two low-severity record/control defects, read and reported
before repair. The helper comment now limits the implemented paths to native and
recovered opens and states the eventual product-root requirement separately.
The refusal control now explicitly includes missing input, malformed JSON and a
syntactically valid candidate with an absent default tuning; a direct constructor
check confirms the latter reaches semantic validation. None consumes a token or
installs a session. These repairs use author self-audit and the affected save-host
tests; they do not change the reviewed identity contract or loader algorithm.
The initial twenty-nine save-host tests, six real-file consumer tests and six
managed native controls pass. The fast documentation gate and its fifty-two unit
tests pass. The strengthened control and Clippy results are pending.


After the two author-audited repairs, all twenty-nine save-host controls pass,
including the malformed-JSON and invalid-tuning cases. Mixed-source all-target
model Clippy, the fast documentation gate and its fifty-two unit tests, formatting
and diff whitespace checks pass. The real-file six-control suite and managed
native six-control suite passed for the loader change; the repairs only refine a
comment and the save-host refusal test. Headless application all-target Clippy
also passes. No manifest or lockfile changed. The full core/repository gate is
still required before delivery/commit; this checkpoint neither commits the work
nor qualifies the outstanding product root, namespace jobs or Phase 10D exit.


### Serial file root and private import requests

ProjectFileRoot now owns SaveHost, one private OpenInstanceRegistry, admitted
namespace rows and a bounded pending import registry. Initial, native and recovery
opens all use that retained mint; mutable file or registry authority cannot escape.
Native copies may retain equal persisted namespaces. Fresh generation excludes
all admitted namespaces, captured source exclusions and pending reservations,
using the existing eight-attempt OS-entropy policy. Metadata is count-bounded
separately from SaveHost's path/capture grant; immutable sources and conversion
backing retain their own limits. Every root open resolves its mutable admission
row before installing a file session, so there is no fallible bookkeeping lookup
after registration.

An opaque non-cloneable ImportOpenJob captures the root/request identity, source,
namespace, save session, expected revision/history and close intent. Its convert
method calls the real complete converter with that exact source and namespace;
foreign or cancelled jobs cannot be staged. The root rechecks the actual incumbent
and ordinary close conditions before minting an unpublished revision-zero
application. Conversion and staging refusals return job custody. Staging retains
the immutable source/report and grants no file registration, saved marker, runtime
retirement or active replacement. It is deliberately a preparation stage; the
managed-recorder adapter, combined overlap admission and final namespace promotion
remain to connect before a complete product handler is qualified.

Falsifiers are a foreign/stale request gaining publication or an instance token,
a colliding fresh namespace, token reuse after close, a pending worker being
silently treated as completed, or staging changing the incumbent. Pending handles
are explicitly cancelled; cancelling a session's requests can reclaim orphaned
worker reservations, and successful session close invalidates its pending jobs.
Neither action disposes native resources or fabricates a runtime acknowledgement.

Seven root unit controls cover initial/native/recovery mint sharing, native copy
namespaces, source/admitted/pending exclusions and the eight-collision cutoff,
foreign/cancelled/closed-session jobs, same-instance revision/history staleness,
metadata bounds before entropy and dropped-worker cancellation. Initial fixture
failures exposed a missing V1 file_type discriminator; the source fixture is now
properly dispatched. Three cold integration controls execute the actual converter
through the private job, verify its final report and reserved namespace, preserve
source Arc provenance and the incumbent, and retain conversion/refusal custody.
Those three passed before the later session-cancellation extension; the refreshed
unit/full integration controls and Clippy are running. The root-composition
boundary inventory now names all twenty-five controls. No production codec,
application dependency edge or Phase 10D exit is claimed.


The refreshed root checkpoint passes all thirty-six save-host/root unit controls
and all twenty-five root-composition integration controls, including the three
private-job staging controls and the bundled plain-project corpus. Model
all-target Clippy with mixed-source-rehearsal, the fast documentation gate and its
fifty-two unit tests, formatting and whitespace checks pass. No manifest/lockfile
changed. The independent root/request read is still running; the scoped checks
do not replace final core/repository verification or qualify the remaining runtime
adapter, overlap grant, native replacement handler and Phase 10D exit.


The [root implementation read](reviews/phase-10d-file-root-review.txt) found a
substantive ordering defect: create_initial minted before an ordinary untitled
registration refusal. It also found wrong error classes and five weak/missing
control predicates. All findings were read and reported before repair.
SaveHost now factors ordinary registration policy into preflight_registration;
create_initial checks it before entropy/minting, and prepare_registration reuses
it. Untitled ownership, session capacity, ordinal exhaustion and retained storage
are checked there. Native root opens use the same preflight before selecting
metadata, so active destination ownership stays visible even when full. Cold close
preserves ForeignHost/ExpiredSession; metadata exhaustion for admitted sessions
uses SaveError::Capacity rather than an expired-request or pending-metadata error.

Controls now pin Mint(Capacity), test the first copy's namespace before opening
its sibling and the sibling after the first closes, and prove the staged app is
not registered. The cold staging test name no longer implies actual runtime
retirement coverage. Conversion refusal checks both the Owners stage and the
actual ProjectCensusError::Limit(Instrument). A new post-mint refusal control
pins InitialDocumentLimit, retains job/reservation, consumes exactly one token
and leaves the incumbent registered, then successfully retries with a new token.
Initial refusal controls repeat the untitled rejection eight times without
burning a token, check storage refusal before minting, preserve foreign/expired
session errors, and retain destination ownership at full session capacity.

All thirty-nine save-host/root unit controls and twenty-six root-composition
controls pass after these repairs. The boundary inventory names all twenty-six.
Affected Clippy and the focused independent reread remain pending; the changed
registration policy requires that reread before accepting this root checkpoint.


The [focused root reread](reviews/phase-10d-file-root-focused-review.txt) closes
all seven original findings but identifies the same ordering hole in recovered
open. Findings were read and reported before repair. Recovered load now runs the
shared registration preflight after decoding its original path and before
minting. The root and host share an offer/capacity preflight, preserving invalid
recovery capability errors before full admission metadata. Native trusted opens
also use the common preflight. The loader comment now names the implemented root.
A repeated-untitled recovery control retains the same offer through eight
refusals with unchanged token count, then closes the incumbent and recovers with
exactly the next token. A focused recovery reread and affected checks are pending.

### Combined runtime/recording overlap preflight

The managed transition already requires independently owned successors. Its next
adapter prerequisite now exposes the backend's actual RuntimeStorage ledger by
explicit trusted opt-in; default backends refuse. RuntimeStorage::shares_ledger
compares private Arc identity rather than limits/balances. RecordingOwner's cold
preflight requires empty incumbent capture custody, managed successor, two
qualified distinct healthy ledgers, checked summation of both recording byte
ceilings and both immutable runtime byte ceilings, and a sufficient combined
grant. It neither binds the successor nor changes runtime ownership. Fixed
ledger metadata belongs to the recording backend base charge; canonical document,
history, immutable source/report and file metadata retain their separate grants.
This is conservative requested backing, not allocator/RSS or full application
memory accounting. It will be called before constructing the successor recorder;
it does not by itself connect the staged import to final replacement.

Falsifiers are accepting a shared ledger, using current balances instead of full
ceilings, overflow, changed native ownership during preflight or a successor bind
before admission. One ledger identity unit control distinguishes shared clones
from numerically equal independent empty ledgers. The actual native control keeps
old audio live, refuses one byte below the four-ceiling sum, admits the exact sum,
proves unchanged balances and an unbound successor, refuses a backend using the
incumbent's real ledger, and refuses arithmetic overflow. Its first compilation
found a mistyped private fixture status field; it is corrected to binding. Tests,
Clippy and an independent overlap read remain pending.


The [recovery reread](reviews/phase-10d-file-root-recovery-review.txt) reports no
blocking defects and confirms all four repaired ordering/provenance claims. It
notes one minor remaining counter-order defect and an inaccurate comment. Those
findings were read and reported before repair. The recovery incarnation ceiling
now joins the shared offer/capacity preflight before any decode or mint. Final
session and recovery rows are both resolved before either is changed; registration
and offer resolution then use direct infallible state updates. A counter-exhaustion
control repeats refusal eight times with zero minted tokens and preserves the
offer, bytes and empty session table. A narrow reread of this final counter/cut
repair is pending.

The repeated-untitled control initially tried to request another offer while one
was already pending; that expected call was wrong and is corrected to the actual
RecoveryOfferPending diagnostic. Its same original capability successfully opens
after close. All forty save-host/root controls passed before the final counter
repair, and all twenty-seven ledger controls pass including ledger identity.
The actual native overlap test initially gave the old compiler a ledger smaller
than its real preparation quote; the fixture now grants 500 MB and 600 MB ceilings
and pins their combined recording/native quote at 1,132 MB (decimal units).
All seven managed native controls pass, including exact-threshold, one-below,
shared-ledger and overflow overlap refusal with unchanged actual ownership.
Mixed-source all-target model Clippy passes for that checkpoint. No admission
threshold or production budget policy changed to accommodate these fixture fixes.
Final affected checks and both independent reads remain pending.


The [final counter/cut reread](reviews/phase-10d-file-root-counter-review.txt)
reports no defects: both mutable rows resolve before the first state write and
the prechecked incarnation is unchanged through decoding/registration preparation.
All forty-one save-host/root controls, six real-file consumer controls, mixed-source
all-target model Clippy, the fast documentation gate with fifty-two unit tests,
formatting and whitespace checks pass for that final root checkpoint. This accepts
the cold root/request staging scope, not a complete managed product open handler.

The [independent overlap read](reviews/phase-10d-project-overlap-review.txt) found
an ownership gap: a numeric preflight did not bind the later constructor's limits
or backend. It also found equal old/new recording limits that could mask a wrong
sum, missing refusal controls, a weak audio predicate and the wrong unit for a
combined grant. Findings were read and reported before repair. The standalone
numeric helper is removed. build_project_successor now owns the exact application,
backend and limits through the actual RecordingOwner::new call. Its sealed
PreparedProjectRecording exposes readonly observation and cold compile/activation,
with no mutable owner/backend borrow or render route. Explicit abort consumes the
preparation and returns actual custody. Unbuilt errors return application/backend;
a post-bind contract refusal retains the actual bound recorder instead of dropping
or pretending to close it. Actual ledger identity is rechecked after binding and
the qualified never-rendered successor preflight must pass. The adapter's ledger
must remain stable from preparation through binding and final resource release.

ProjectOverlapBytes now names the combined grant. The actual native control uses
16 MB versus 18 MB recording ceilings, 500 MB versus 600 MB native ceilings and an
exact 1,134 MB sum. It checks one-below refusal while the returned backend is
still unbound, then builds that same returned application/backend at the exact
threshold, compiles/prepares the retained successor and preserves the exact old
audible revision plus actual nonzero rendered PCM. Shared-ledger/overflow controls
use this owned constructor. Additional controls cover unqualified ledgers on both
sides, a non-managed successor, an insufficient recording registry grant and a
ledger substituted during binding; the last returns bound custody for real close.
The actual armed-PCM refusal now also exercises the owned constructor before its
existing managed-replacement refusal. A ledger unit control poisons/corrupts each
side's real private state and checks the shared admission helper refuses.

Eight native controls and twenty-eight ledger controls pass for the owned repair
before the final insufficient-registry subcase. Refreshed tests/Clippy and a focused
independent reread remain due. No root/import runtime adapter or final product
qualification is inferred from this constructor alone.


The refreshed owned-constructor checkpoint passes all eight named managed native
controls including the insufficient-registry and active-capture subcases, all
twenty-eight ledger controls, mixed-source all-target model Clippy, the fast
documentation gate with fifty-two unit tests, formatting and whitespace checks.
The focused independent owned-constructor read is still live; its verdict is not
inferred from those checks. The previously accepted forty-one-control root/save
checkpoint and twenty-six-control conversion checkpoint retain their scope.
No manifest/lockfile changed, no content was staged/committed, and final complete
repository verification and the original Phase 10D exit remain outstanding.


### Private V1 import through the managed replacement cut

The [owned-constructor reread](reviews/phase-10d-project-overlap-owned-review.txt)
closed the original five findings and identified remaining handoff holes before
product-adapter consumption. Findings were read and reported before repair.
PreparedProjectRecording now retains the incumbent capture-owner identity,
recording ceiling and real ledger, plus the successor ledger. A root handoff
rechecks those identities, both current ceilings/health and empty capture custody.
Constructor binding is followed by another ledger-health check. The qualified
successor proof has an explicit refusing native control whose Bound error retains
actual owner custody. Capture-fence controls isolate a real occupied row with
adversarial hidden backend counters, and backend-only orphan retained/active claims
with no row. Those latter predicate-only fault controls do not claim actual source
ownership or fabricate any native retirement witness; real sources still use the
existing arm/stop/quality/disposal protocol. Their advertised orphan claims apply
only to a live binding, so actual end does not resurrect them during close.

The root now consumes a still-pending staged import under file authority, invokes
the owned overlap constructor and keeps private source/report provenance with its
sealed recorder. It exposes only cold compilation/admission and readonly views;
there is no successor render/edit path. Before beginning actual retirement it
rechecks the job, incumbent revision/history/close conditions and exact incumbent
budget proof under whole-owner custody. The protected guard forwards only the
incumbent's real render/end/collection progress. Every refusal or explicit abort
retains both physical owners plus inspection/job custody. The generic SaveHost
primitive remains a trusted seam; the product root consumes the checked preparation
through a separate internal handoff, rather than treating abort as admission.

Only the real Closed witness produces ReadyImportReplacement. Commit performs the
existing infallible file-registration cut, replaces the already selected namespace
row, retains immutable source/report evidence for the new session and invalidates
all pending requests tied to the old session. Inspection Arc/backing and namespace
storage are prepared before retirement. No mint, fallible lookup, application/recorder
construction, compilation, backend cleanup or allocation remains in commit. The explicit result names old/new
instances. Imports start at revision zero with empty history, no active destination
or saved marker; recovery cleanup remains deferred and independently reportable.
Session inspection is not native persisted content and is removed from the root
when that session closes. A caller-retained inspection view grants no file authority.

Three actual native composition controls pass: the real complete converter/private
job stages a valid but unsupported authored document, actual compilation selects
editing-only, the actual old family closes, measured commit allocates zero, the
new session retains its exact source/report and fresh namespace, sibling jobs
expire, and the new backend renders Inactive with actual zeros. Abort and cancelled
request controls preserve old audible ownership and return staged native custody
for actual close. A third control closes/reconstructs the incumbent with the same
document and ledger and proves the old capture-owner proof refuses that handoff
before managed retirement. Native input uses a virtual validated fixture payload;
this does not qualify archive I/O, crash durability or the production GUI handler.
A standalone typed fixture-limit helper supplies the native composition target;
it does not introduce production defaults or import another test tree.

The eight strengthened managed-replacement controls pass. Initial fixture/compiler
failures included missing Arc import, missing mutable enumeration access and
uninspected must-use collection replies; all are corrected, and collection controls
now inspect activation and end independently. Clippy identified a large cold-refusal
variant and a complex return type; the refusal's staged application is boxed before
retirement and the return type is named. Refreshed Clippy/docs/format checks and one
independent final adapter read are pending. The root-native protected-read handler,
production codec/UI and every other original Phase 10D exit item remain due.


The [independent composed-import read](reviews/phase-10d-managed-import-review.txt)
reports no blocking defects and closes the five earlier constructor/handoff
findings. It identifies three low-severity evidence/wording gaps, read and reported
before repair. The composed control now directly compares the committed document's
namespace with the job reservation. A fourth native control swaps the actual
incumbent ledger during recompile, or successor ledger during compile, after
admission. Each exact ledger-identity refusal occurs before managed retirement,
preserves the same audible revision and nonzero old PCM, and retains all custody
for real cancellation/closure. Cleanup checks the original ledger handles as well,
so a substituted empty ledger cannot stand in for native release evidence.

Post-bind and handoff health checks remain trusted-adapter defences with no native
integration fault injected at those exact call sites. The ledger unit controls
exercise the actual shared rejection helper with poisoned/inconsistent private
state on either side. This limitation is explicit; neither unit controls nor a
static call-site review are presented as actual native post-bind corruption tests.
The commit description now says no fallible lookup or application/recorder
construction; it still performs an infallible pending-row scan and constructs
plain metadata/result values on preselected storage. These repairs change tests,
private fixture faults and wording, not the reviewed production contract or cut.
They use author self-audit and affected checks under the review protocol.

All four named composed-import controls pass and mixed-source all-target model
Clippy is clean after the repairs. The earlier full native target passed all 222
controls, save/root passed all forty-one, and root composition passed all twenty-six.
A refreshed full native target now includes the fourth composition control; its
result and final documentation/format checks remain pending. No native production
archive/platform/GUI qualification or full Phase 10D exit is inferred.


The refreshed full mixed-source sampler_runtime_bridge target passes all 223
controls. The final documentation gate and its fifty-two unit tests, formatting
and whitespace checks also pass. Together with clean mixed-source all-target
model Clippy, forty-one save/root controls and twenty-six root-composition
controls, this closes the scoped managed-import composition checkpoint. The
independent review has no blockers; its low-severity control/wording repairs use
the documented author self-audit and affected native controls. No manifest or
lockfile changed, and nothing was staged or committed. This does not close Phase
10D: protected native replacement, production archive/save/recovery/standalone
formats, complete corpus/assets/UI obligations and full repository delivery gates
remain within the original goal.


### Protected native open and own-path revert

ProjectFileRoot::prepare_native_replacement now owns the incumbent from the first
ordinary checks through the trusted synchronous read, preparation and returned
managed guard. It checks session/lifetime, expected revision/history, explicit
close intent, queue/dirty state, qualified distinct healthy backend ledgers and
combined byte ceilings before reading or minting. Shared private backend admission
serves the early ordinary check and the owned constructor; an early check grants
no handoff capability. Destination/registration preflight uses the incumbent's
own slot, so reverting its active path is allowed while another document's path
remains protected. The one shared instance mint opens validated plain content;
the backend cannot supply a pre-opened application or saved marker.

The root borrow begins before load_project and remains exclusive until refusal,
abort or final commit. A compile-fail E0502 control prohibits even readonly root
access while the guard remains live. Successor compile/admission backing is
prepared before retirement. Actual compiler or admission refusal with a current
failure and no runtime claims selects editing-only; missing outcomes or mandatory
storage/backend failures refuse without ending the old owner. Superseded compile
results remain explicitly owned in refusal data. Both physical owners survive
all bound failures. Only real managed closure produces the infallible commit,
which binds the read path and clean initial history marker, installs its actual
persisted namespace, clears prior import inspection and expires old-session jobs.
No native codec, OS/platform qualification or shipping application edge is added.

Falsifiers are a root write racing the native read, rejecting own-path revert,
accepting another session's path, token consumption on ordinary early refusal,
old audio interruption before successful preparation, a saved marker from any
frontend-predecoded value, retained old history/runtime after commit or a new
allocation/fallible state lookup after old closure. Five actual native controls
cover own-path revert after a real authored edit with fresh history and first new
activation; dirty/stale/queued/one-below/read refusals; another session's path and
abort custody; valid unsupported native data kept clean/editable/silent; and an
actual backend admission refusal diagnosed before retirement and kept editing-only.
Native payloads are still virtual validated fixture bytes, not archive/platform
I/O evidence. The new error is NativeOpenError to distinguish opening from the
existing native-program preparation error. An initial test tried a private runtime
claim helper; it now inspects the public compiling/prepared/installing/audible
observations. Checks and an independent uncommitted native-scope read are pending.


Five native replacement controls pass, including real compiler and admission
refusal outcomes. The borrow-fence compile-fail E0502 doctest passes. All 228
controls in the complete mixed-source sampler_runtime_bridge target and all
forty-one save/root controls pass after the internal native registration seam
and shared early backend preflight changed. Mixed-source all-target model Clippy,
the fast documentation gate with fifty-two unit tests, formatting and whitespace
checks pass. Clippy's match-like-matches warning in a refusal assertion was repaired
mechanically and the affected full target rerun. The independent native read remains
live; none of these gate results imply its acceptance. No manifest/lockfile changed,
and nothing was staged or committed. Original Phase 10D delivery obligations and
full repository verification remain due.


The [independent native-open read](reviews/phase-10d-native-replacement-review.txt)
reports no blocking code defects and confirms ordering, uninterrupted root borrow,
shared mint, own-index destination policy, current-failure editing-only choice and
infallible native registration. It finds three test-truthfulness gaps, read and
reported before repair. A new control starts with an actually imported session
whose inspection is Some, then commits native opening with zero measured allocation
and verifies that only the new session loses that inspection; a caller-held old
view remains immutable and grants no file authority. A second new control reaches
all three bound refusal classes: Recorder through actual successor-proof refusal,
Prepared through a compile-time ledger substitution, and Managed through a known
insufficient close-receipt grant. Each retains both actual owners and the old clean
path/marker, keeps old nonzero PCM audible and closes native custody using actual
progress; checks retain the original ledger handles, not a substituted empty one.
Both earlier editing-only controls now perform a real typed note edit after clean
opening and verify the document becomes dirty with no audible runtime.

All seven named native controls and mixed-source all-target model Clippy pass.
The new refusal controls prove those exercised branches only. Superseded/None
compile outcomes, activation false without a current failure, and late vanished
session metadata remain defensive type/static paths without an actual native
integration control; the qualified synchronous backend has no legal mutation path
that produces them. Superseded payload ownership is explicit in the refusal type,
not advertised as executed native evidence. These changes affect private fixtures,
controls and evidence wording rather than the reviewed production cut, so author
self-audit and affected checks apply under the review protocol.

The final affected full sampler_runtime_bridge rerun passes all 230 controls.
The fast documentation gate, all fifty-two checker units, formatting and
whitespace checks also pass after the review repairs. This closes that scoped
verification only; it is not the complete repository gate or Phase 10D exit.

## Durable recovery design consultation

The [recovery frame](phase-10d-recovery-work.md) records P10C-R003's concrete
ordering gap and falsifiers. A content digest cannot distinguish manual A,
autosave B and a later explicit manual Save A after failed cleanup. The proposed
protocol secures the requested manual-Save capture as a later recovery head
before replacing the manual file, retaining exact-head conditional retirement.
Save As, uncertain sidecar durability and retired-slot recreation remain
explicit review subjects. An independent, read-only Claude consultation was
started before implementation; no recovery codec is accepted or activated by
this frame. Existing V1 persistence and native version 2 remain unchanged.

The consultation exits successfully and reports seven blocking defects, read
and reported before any repair: overwriting/blocking prior heads, making manual
Save depend on the cache, the unresolved Save As target, alias discovery,
unimplemented process exclusion, unsafe collection after uncertain durability,
and slot recreation/idempotent retirement. The initial frame is explicitly
rejected and retained as history. No codec was built from it.

An alternative [publication proposal](phase-10d-recovery-publication-proposal.md)
states the exact proposed native version 3 envelope delta and its approval
boundary: an atomically written publication witness separate from authored
identity/semantic digest, plus versioned observed-head recovery associations.
It keeps manual Save independent of the cache, retains conflicting old captures
without silently assigning them saved-file authority, and specifies kernel
locking, persistent generations and protection of both uncertain heads' assets.
This is neither approved nor qualification. A second independent consultation is
running against the alternative and the seven initial defects. No existing
native version, dependency edge or shipping consumer has changed. The fast
documentation gate, fifty-two checker units and whitespace checks pass for the
initial frame and its work record; the alternative's rerun is pending.

The [first publication review](reviews/phase-10d-recovery-publication-review.txt)
accepts the targeted token distinction and reports four remaining blockers.
Those findings were read and reported before revising the proposal: recovery is
now explicitly per persistent line rather than per path; lifetime kernel claims
protect live sessions and offline offers; every process must freshly confirm the
selected recovery publication before collecting possibly ambiguous archives;
and the proposed determinism exception and unobservable external-copy limit are
declared. It explicitly replaces path-wide inherited-head discard with exact
claimed-line discard. A focused independent reread is running. All of this
remains unapproved design; no native envelope or recovery implementation changed.

## Programmatic built-in project corpus

The new `native_builtin_projects` development target invokes the actual 68
programmatic patch constructors and all 12 group-template constructors. Each is
embedded in an actual V1 ProjectFile with ordinary instrument/song/global data,
then captured, converted by the complete converter, validated and round-tripped
through the strict native JSON envelope. The complete ProjectDocument and its
semantic digest compare equal. The report's existing verifier binds it to that
digest; it does not itself validate report rows or source coverage. Names are
unique and the explicit constructor inventories are checked. Group templates
use a synthetic project fixture containing their module/connection/group fields,
not the GUI insertion path; template-only metadata is outside this scope.

The stronger group assertions exposed source losses that a plain valid-roundtrip
claim hid. Chorus + Reverb and Delay + Reverb each lose their four exposed
effect boundary ports; Distortion + EQ loses its two. The frozen V1 descriptors
do not declare those addresses. The controls pin each exact source coordinate,
original port object and InvalidTopology omission rather than inventing native
port aliases. AM Synthesis's unsupported RingMod is separately checked as an
UnsupportedKind module omission and a DependentOmission of its exact rng-1 group
membership. Those three effect templates also lose all five of their explicit
internal connections as InvalidTopology. AM Synthesis loses its three cables
incident on RingMod as DependentOmission, leaving no claimed AM audio path.
The controls pin those source coordinates and original connection objects too.
All other expected group members and exposed ports are checked by their actual
mapped node identities, port addresses and labels, not labels alone.

The [first corpus review](reviews/phase-10d-native-builtins-review.txt) found
that the earlier test and evidence wording concealed much broader patch loss.
After reading and reporting its findings, separate source assertions were added:
all 80 inputs' present scalar/empty-container leaves require an exact-path report
disposition or an explicitly omitted ancestor. The compound key_range is checked
in full against its native value, and an empty source connection list is checked
against both native graphs' empty edge lists, before counting those values as
covered. This tests disposition presence for this corpus, not general semantic
correctness of every report destination. Every source module absent from the
frozen catalogue requires an UnsupportedKind row containing its original source
object, with no node mapping; retained mappings and the actual native node count
must agree. Every connection needs a root disposition retaining its original
object. Per-input output names the omitted module IDs/kinds and cable indices.

The observed output of this executed corpus has module omissions in 47 of 68
patches and in AM Synthesis, and connection omissions in 43 of 80 constructed
inputs. These are observed figures, not pinned semantic-compatibility thresholds.
Losses include main
sound sources such as Fractal Cosmos's FractalOsc, SATB voices' VocalTract and
Granular Cathedral/Storm's GranularOsc; even Moog Resonant Sweep loses its
SubOscillator. Valid conversion and JSON round-trip therefore imply no sound
preservation or audio parity. These are reported unsupported source families,
not silently equivalent replacements. The output/report binding preserves the
original serialized source numbers; comparing a directly constructed f32 JSON
Value would incorrectly expand 0.6 into a different f64 value, so assertions use
the actual captured source JSON.

Both target tests pass across all 80 constructed inputs. Headless application
all-target Clippy, workspace formatting, the fast documentation gate with 52
units and whitespace checks pass. This is project-embedded conversion/native
JSON evidence only: it does not qualify standalone patch/template schemas,
template-only category metadata, ZIP/platform I/O, native compilation or audio
behavior, and it does not close the full built-in exit requirement. A focused
independent semantic reread of the repaired source assertions and these limited
evidence conclusions is pending.

The [focused corpus read](reviews/phase-10d-native-builtins-focused-review.txt)
reports no blocking defects and closes all four original findings. Its minor
port-label finding was read before repair: node, port and label report pointers
must now share the same native port-entry prefix, and that actual port's label
must equal the source label. The ordered label-list check remains additional
evidence. Observed loss figures are explicitly labelled as output rather than
asserted thresholds. The earlier final identity-set rerun, headless all-target
Clippy, formatting and 52 documentation-checker units passed. The final affected
port-label repair rerun also passes both tests across all 80 constructed inputs,
headless all-target Clippy, formatting and the fast documentation gate with its
52 units. The [recorded output](reviews/phase-10d-native-builtins-results.txt)
contains the per-input module/kind and connection losses. The evidence gate is
now running for the changed corpus method. This test/evidence repair changes no production
contract or runtime boundary, so author self-audit and affected checks apply.

The [final recovery clarification read](reviews/phase-10d-recovery-publication-clarification-review.txt)
reports no blocking design defect. Orphan/retention paths require the same line
custody and durable republication as referenced captures; unattributable and
absent/corrupt/newer-layout records cannot authorize automatic deletion. Remaining
implementation wording questions and retention costs are recorded in that read,
not presented as qualified code. A specific native-format approval request has
been sent to the maintainer for the version 3 publication field and declared
recovery ownership/determinism changes. No human answer has been received.
The earlier archive shipping-dependency request remains separately pending.
Neither request is satisfied by internal goal continuations or design reviews.

The evidence gate completes successfully: `check_v2_docs.py --evidence` passes
and all 52 documentation-checker units pass. The final corpus controls,
Clippy, formatting and whitespace checks remain clean after the label-binding
repair. This is the scoped corpus-method gate, not the complete repository
gate or Phase 10D exit. Nothing has been staged or committed.

## Portable sample-source projection

Source inspection finds existing exclusive orphan collection and actual controls
for history, canonical captures, queued saves/recovery cleanup, compilation
tickets and running native PCM ownership. The new work targets a different gap:
explicit portable-export source policy. It prepares a separate validated document
image with either preserved provenance or reported removal of imported path
hints and optional original source blobs. Opaque original files may themselves
contain private metadata, so dropping only the path hint is insufficient.
The [master plan](master-plan.md#phase-10d-project-format-v2-assets-and-conversion)
requires the packaging/redaction policy. [ADR-0017](decisions/ADR-0017-canonical-embedded-assets.md)
still governs unchanged canonical Save/history: this is an explicit reported
export copy, not silent removal of provenance from an existing native document.
Canonical PCM, sample/map/zone identities, authored names/descriptions and tuning
text retain their meanings. No heuristic scans user-authored text for paths.

Falsifiers are repair of an invalid missing original through redaction, changed
PCM/identity or authored controls, silently retained original blobs in a redacted
closure, private path values in the redaction report, input mutation, or creation
of saved-file authority. This is explicit export-copy preparation, not an
implicit transformation in SaveHost or native load. No serialized schema/version
or shipping dependency changes. A retained-output grant bounds the returned
document, asset leases and report. Conservative preflight additionally requires
the incoming DTO and maximum report to fit, so a smaller final image can still
be refused; this is not an allocator ceiling for validation scratch. The scoped
implementation and review outcomes are recorded below.

`sampling::prepare_portable_project` now consumes a separate owned candidate and
requires an explicit Preserve or Redact choice. It validates the incoming
sampling references before removing anything, selects the exact new immutable
asset closure and validates the complete resulting root. Its typed nonpersisted
redaction list records sample/asset identities, never the removed path value.
Exhaustive SampleAsset/SampleSource/origin matches force new source fields or
origin kinds to receive an explicit policy. The output is a separate immutable
image and cannot substitute for an Application-issued CanonicalCapture. The
conservative preflight also requires the incoming DTO and maximum report to fit;
the final check charges the output's actual retained capacities and full asset
backing without sharing credit. Validation scratch and incoming DTO cloning are
separate caller obligations; no hard allocator ceiling is claimed.

Seven integration controls pass for redaction/preservation, exact report/closure,
unchanged PCM pointer/identity and authored root fields, native JSON round-trip,
missing original refusal before redaction, invalid root refusal, missing versus
empty hints and Recorded/Generated origins, and retained grant refusal. A large
original fits only the explicitly redacted result under the tested smaller grant.
All thirteen existing format controls pass. A new actual ApplicationCore
collection control deletes the source sample and trims history, then verifies
the export image pins PCM under both policies and original bytes only under
Preserve; actual byte credit follows their respective last drops. All seventeen
collection controls pass. Model all-target Clippy, formatting and fast docs with
52 checker units passed before adding that last ownership control; the complete
model package regression/Clippy/format rerun is now running. A fresh independent
portable-export read is live. No ZIP/platform writer or product export UI is
qualified by these controls; the separate format/dependency approvals remain open.

The [independent portable-export read](reviews/phase-10d-portable-project-review.txt)
reports no blockers. Its non-blocking findings were read and reported before
repair: the frame now names the conservative preflight and its authority, and
the report explicitly documents retained original-asset fingerprints for local
audit, with no automatic embedding/export. The sample-only policy scope names
future root provenance as requiring a corresponding policy review. Added controls
exercise an oversized incoming hint whose eventual redacted image would fit,
two sample entities sharing one original with deterministic per-sample redactions,
and an original reference with the wrong encoding. The zero-grant control no
longer claims that comparing an untouched caller-side clone proves mutation
behavior. These documentation/control changes leave the reviewed production
behavior unchanged; author self-audit and affected checks apply.

The first full model-package regression exposed frozen catalogue provenance
drift, not a portable-export failure. Parsing its expected/generated JSON found
exactly two semantic differences: the hash of the earlier cfg(test)-only GUI
witness in patch_bridge.rs and the derived catalogue revision. The explicit
ignored regeneration command succeeds and its diff changes only those two
values; no constructor, parameter, port or build-snapshot data changed. The new
source revision is 4481f65e2d5858d2d7233f4f63a3d9ff109725061c73ec28d2a087342414b4e9.
An independent provenance refresh read is running, along with the full model
regression, all-target Clippy/formatting and evidence gate. Historical JSON
receipts retain their original hashes and are not relabelled as current evidence.

The complete default model-package rerun passes 1,667 tests across 92 suites,
including all ten final portable-image controls, all seventeen collection controls
and the ordinary current-source catalogue conformance test. No test fails. The
two default-ignored cases are `history_retention_matrix` (the explicit EVD-0029
allocation experiment) and `regenerate_catalogue`; only the latter was explicitly
run here. The review prompt incorrectly called both regeneration controls;
neither the ignored allocation experiment nor the full repository gate is claimed
as executed by this package run. Model all-target Clippy, workspace formatting,
the evidence gate and all 52 documentation-checker units pass.

The [initial provenance read](reviews/phase-10d-catalogue-refresh-review.txt) and
[focused read with actual staged/unstaged diff](reviews/phase-10d-catalogue-refresh-focused-review.txt)
report no defects. The focused read resolves its earlier baseline-visibility
limit: the complete GUI diff adds only the cfg(test) witness, with no production
change. It correctly notes that model tests alone do not execute that witness;
the exact default-feature application test is now running. No pending native
format or shipping-dependency approval is inferred from any of these results.

The exact default-feature application GUI witness now passes (one selected test,
zero failures). This completes the scoped refresh check without claiming the
whole application/workspace gate. The portable-image implementation, ten
integration controls and actual collection control are reviewable and pass the
model regression/evidence checks above. Shipping archive/save/recovery adapters,
product export integration, two-renderer-rate preparation and the remaining
original Phase 10D work/exit obligations remain due. No files have been staged
or committed, and no pending approval has been applied.

## Derived PCM preparation

The actual Core sampler rejects PCM whose prepared rate differs from its host;
the existing conformance bank likewise refuses different source/host rates.
Canonical source bytes must not be rewritten to remove that restriction. The
next component prepares a distinct immutable source-region image under an
explicit versioned profile, with source digest, region and target rate in its
cache identity. LinearClampedV1 uses exact integer phase geometry, interpolates
inside the chosen source region and holds its final frame at the boundary.
It is not a band-limited filter or an audio-parity claim. Full-source resampling
followed by rounding crop boundaries could mix audio outside a selected region,
so region selection precedes resampling and is part of the cache key.

Falsifiers are a changed canonical digest/bytes or native document, a cache key
collision across profiles/regions, a read outside the chosen region, unchecked
frame/count overflow, allocation before an ordinary budget refusal or publication
of partial output. Frame/work/storage quotes are recomputed from the actual
immutable source lease before allocation. The derived image retains that source
lease and prices it without sharing credit. This component does not itself
activate the existing whole-project compiler at a second rate; its integration,
zone/loop mapping and actual two-rate Core rendering remain required.

The new `assets::prepare_derived_pcm` recomputes frame/work/storage geometry from
the actual source lease. It uses checked integer ceil geometry and rational phase,
preserves source-grid bits including signed zero, performs finite binary32
quantization through checked f64 interpolation, and retains the unchanged source
lease. Cache identity includes source digest, selected region and explicit
LinearClampedV1 target profile. `can_reuse_for` additionally compares source bytes
on equal digests and rejects a forced collision; a hash/key alone is no proof of
equal bytes. Source-comparison work is bounded by admitted source size separately
from the quoted output-scalar work. Cache containers, shared wrappers and later
Core copies remain separately priced caller ownership.

Six integration controls and the collision unit control pass. They cover stereo
cropping with outside-region sentinels, identity-grid bits and finite extremes,
nonintegral/downsample geometry, exact grants and allocation-free typed ordinary
refusals, invalid inputs/overflow, and actual one-zone Core rendering at 44,100
and 48,000 Hz. The last control uses the fixture's authored source region, two
separate HashMap profile entries, exact rendered prepared samples and silence
after their end. Canonical source bytes, asset ID and native document digest
remain unchanged. This is a synthetic voice consumer, not the whole saved-project
compiler, loop/direction/start-offset mapping or a band-limited quality claim.

The [independent derived-PCM read](reviews/phase-10d-derived-pcm-review.txt) finds
no algorithm, identity, pricing or semantic blocker. Its sole blocking finding
was the test module's position before ordinary functions, also found by actual
Clippy and already mechanically repaired before that read returned. Current
all-target model Clippy and formatting pass. Its optional test findings were
read/reported before tightening refusal classes, authored-region selection,
end-of-playback and actual cache lookup assertions; Hash support was added for
the complete key. These affect test precision or a pure lookup trait rather than
the reviewed admission/processing contract, so author audit and affected checks
apply. The final six-plus-one controls pass after those repairs. The evidence
gate and 52 checker units pass; a full model regression is now running. An early
helper used the wrong Core constant name ZERO, corrected to SampleFrame::FIRST
before successful compilation. No native version or dependency approval changed.

The final full default model-package regression passes 1,674 tests across 93
suites, with zero failures and the same two explicit default-ignored controls
described above. All-target model Clippy, workspace formatting, the evidence
gate and 52 checker units pass for this scoped component. The existing owned
whole-project bank/compiler still refused foreign source rates at that checkpoint,
before the host-profile bank integration recorded below; this preparation
and its synthetic Core consumer are not advertised as that product integration.
Direction, loop and start-offset adaptation, full admission/pricing composition
and the original remaining Phase 10D obligations remain open. No stage, commit,
native-format change or shipping dependency edge has been applied.

### Derived PCM boundary projection checkpoint

`PcmPreparationGeometry` now supplies the selected-region frame count to both
the preparation quote and evaluation. Its checked projection rebases source
boundaries and uses exact integer ceiling division; an outside boundary is
refused rather than clamped, and a positive source subregion with no derived
grid positions has the distinct `CollapsedRegion` refusal. No authored field,
canonical source byte or native version is changed.

Four new controls enumerate rational phase membership independently of the
ceiling-division implementation for source and target rates 1 through 8,
including origins above the exact f64 integer range. The frame-count oracle
enumerates an independently bounded candidate range, so an oversized count can
fail. Actual stereo ramp preparation checks both channels against the rational
source phase across rate and crop sweeps. Other controls cover actual
44.1-to-48-kHz crop projection, allocation-free quoting/projection, collapsed
loops, outside boundaries and overflowing output geometry.

The [initial independent read](reviews/phase-10d-pcm-geometry-review.txt) blocked
the use of authored source-frame types for derived output positions. After
reading and reporting that finding, the repair introduced private-field,
nonserialized `DerivedPcmFrame` and `DerivedPcmRegion`. `DerivedPcm` now retains
its actual admitted geometry and exposes it directly. The
[focused reread](reviews/phase-10d-pcm-geometry-focused-review.txt) closes the
blocker and the count/evaluator/geometry-pairing gaps, with no new blocker.
Arbitrarily constructed derived regions still require validation against the
actual consumer image; the constructor checks ordering, not image ownership.
This remains an explicit obligation of the bank/compiler integration. The
compile-fail source/derived conversion control is accompanied by successful
ordinary integration imports and use of both derived types; it is not an
external-consumer or serialization qualification.

The ten targeted controls pass. The full default model regression passes 1,679
tests across 94 suites, zero failures and the same two default-ignored controls
described above, including the new source/derived compile-fail doctest. A later
test-only Clippy repair replaces `chunks_exact` with `as_chunks`; the affected
four-test geometry suite and all-target model Clippy pass again. Workspace
formatting, the evidence gate and 52 checker units also pass. This remains
component evidence: the owned whole-project bank/compiler integration,
crossfade/direction/start-offset qualification and the rest of Phase 10D remain
open. No staging or commit has been performed.

### Host-profile sampler bank integration checkpoint

The nonshipping owned compiler now carries an explicit `pcm_profile` in
`NativeLimits`. The managed grant, ordinary compiler and direct IR entry points
check it against the actual host before constructing a bank. Pricing uses that
same profile. A fractional host rate is refused, never rounded into another
preparation identity. Prepared frame counts must also fit Core's frame domain
before scalar allocation.

The bank cache binds canonical source identity, effective source region, target
rate and algorithm within its immutable captured asset collection. At identical
rates, exact full-source images remain reusable by every crop. At differing
rates, selected-region images clamp interpolation within the authored crop.
Zone and loop boundaries project through the image's actual geometry; a
collapsed loop refuses rather than disappearing. Crossfade remains explicitly
unsupported. `DerivedPcm::into_parts` transfers the scalar allocation together
with its source lease and geometry without a scalar copy.

Bank quotes now include the larger cache and staged-source records, capacity
for multiple prepared crops per source, actual target-rate scalar counts and
derived-preparation scratch. Whole-program and whole-project pricing carry
the same target. The material preflight keeps identical-rate canonical-source
deduplication and conservatively counts differing-rate authored zone images.
Repeated or inactive references may overcharge; there is no sharing discount.

The acceptance falsifier is a source/profile/crop cache alias, source-byte or
authored-position mutation, a wrong projected Core region, measured retained or
construction backing above its quote, allocation before the managed compiler's short-grant
or host/profile refusal, or a failed prepare changing the accepted bank. Such a
failure blocks this component. Full native product integration, durable codecs,
crash qualification, directional/loop waveform controls and the complete Phase
10D exit remain separate open obligations.

The default sampler bridge suite passes 154 tests at the first integration
checkpoint, including new cold/warm stereo images at three rates, distinct
foreign-rate crops, clamped crop tails, loop projection and collapsed-loop
rollback. Managed actual single-instrument Core compilation, rendering and
short-grant refusal pass at 44.1, 48 and 96 kHz with unchanged native semantic
digest. The existing grouped pricing/custody/Core-entry control is now extended
to three rates; it retains its explicit absence of a grouped-plan rendering
claim. That extension, mixed-source coverage and independent review are running.
No native format, manifest, lockfile, shipping dependency edge, stage or commit
has changed in this checkpoint.

The extended grouped control and default 154-test bridge suite pass. The first
mixed-source run exposed an actual offline-job caller changing its requested
rate without updating the new compiler profile. The job request now checks the
host/profile pair before registration, and its affected callers explicitly set
the requested preparation profile. The old canonical-source-equals-output-rate
preflight is removed: Core's prepared-PCM-equals-host-rate admission fence is
unchanged, and cold authoring preparation now satisfies it with the derived
image. WAV export/render controls use one unchanged canonical 44.1-kHz source
at both requested output rates instead of synthesizing a separate canonical
source for each rate. The complete mixed-source bridge suite then passes 235
tests. The full default model regression passes 1,684 tests across 94 suites,
zero failures and the same two default-ignored controls. The independent reads
and final affected checks remain pending at this checkpoint.

The [bank read](reviews/phase-10d-rate-bank-review.txt) and
[offline-job read](reviews/phase-10d-rate-jobs-review.txt) report no blocker.
Their optional gaps were read/reported before adding identical-rate crop/loop
assertions, fractional-host and borrowed Core-frame-range refusals, ordinary
and direct-IR profile-refusal controls, retained-memory measurement and an
exact differing-rate material preflight threshold. These are test-precision
repairs, not changes to the reviewed processing or admission contract; author
audit and affected checks apply. The WAV fixture now varies across frames and
asserts exact original canonical bytes, digest identity and 44.1-kHz shape after
both jobs, as well as unchanged existing output on an export-profile refusal.
The separate bank/component controls pin derived scalar counts and values;
the WAV control is not presented as an independent standalone DSP oracle.

The final full default model regression passes 1,687 tests across 94 suites,
zero failures and the same two default-ignored controls. The mixed-source
sampler bridge passes 238 tests. Default and mixed-source all-target model
Clippy, workspace formatting, the evidence gate and 52 checker units pass.
ADR-0026 now records the scoped cold-preparation consumer while preserving
Core's prepared-rate admission fence and the canonical-source contract; its
independent semantic read remains pending. Direction/start-offset waveform
qualification, crossfade support, shipping adapters, durable native/recovery
qualification and the complete Phase 10D exit remain open. No stage or commit
has been performed.

The [decision read](reviews/phase-10d-rate-bank-decision-review.txt) found a
blocking contradiction between the new differing-rate preparation scope and
ADR-0026's unscoped V1 reproduction stopping rule. Findings were read/reported
before explicitly scoping the rate-ratio and interpolation comparisons to the
same prepared image and routing differing-rate source preparation to the
separate 10D falsifier. The V1 WAV loader's existing import resampling is now
distinguished from its player's stored-rate behavior. The
[focused semantic reread](reviews/phase-10d-rate-bank-decision-focused-review.txt)
closes the contradiction with no blocker and confirms the canonical-source,
Core admission, pitch/interpolation and typed-loop obligations remain binding.
The stale diagnostic documentation is corrected; runtime strings, field names
and serialized meanings are unchanged. The evidence gate passes after the
comment-only Core edit. Later wording/bookkeeping clarifies the prepared rate,
answers the revisit condition and updates the review date without changing the
reviewed conclusion. Phase 10D remains active with its complete exit outstanding.

The next scope is the [standalone package frame](phase-10d-standalone-package-work.md):
closed preset/template envelopes reusing canonical instruments, graphs,
parameters, layouts, resources and explicit source-default context. Inspection
found that current copy bindings already require explicit cross-document
default-tuning policy but take a `ProjectSnapshot` source. A package therefore
needs a typed source adaptation; fabricating project entities or minting an
`OpenInstance` merely to reuse the signature is excluded. The independent
design consultation is running against this concrete source-context/closed-
resource asymmetry. No package schema/admission implementation or native format
change is claimed by that draft. Archive and recovery approvals remain pending.

The [initial package design read](reviews/phase-10d-standalone-package-design-review.txt)
blocked the first frame on copy-source authority, conditional tuning context,
identity-derived seed behavior, glide policy, mixed-graph groups, chain
role/order/output semantics, exact resource reachability and source-less built-in
content. Findings were read/reported before revising those contracts. Inspection
also confirmed that actual V1 `Patch` constructors include `PatchSettings`, so
their settings cannot be discarded as though they were only a bare native graph.
The revised frame supports both bare canonical patch and complete instrument
content, explicit absent source context, conditional inherited tuning/glide,
seed provenance without destination-root mutation, a genuine package-backed
copy source and a separate typed template-instantiation operation. Its focused
design reread is running; no package format or admission is accepted yet.

In parallel, the common-validation extraction moves the existing instrument
census to `InstrumentInstance`, existing graph Script-binding checks to
`GraphDefinition`, and existing layout census/structure loops to slice-based
helpers. Current project callers delegate to the same checks in the same order;
project-only focus/grid/lane checks remain at the project editor boundary.
The [independent code read](reviews/phase-10d-shared-validation-review.txt)
reports no blocker and verifies unchanged census ownership, diagnostics,
allocation behavior and first-error precedence. Its optional comment findings
were read/reported before clarifying that emitted references still require the
enclosing context's resolution and authorization. These helpers grant no
package capability and do not relax project validation.

The full model regression passes 1,687 tests across 94 suites, zero failures and
the same two default-ignored controls after that extraction. Mixed-source
all-target model Clippy and the evidence gate pass. The complete repository
phase-exit gate remains outstanding; no staging or commit has occurred.

The [focused package design read](reviews/phase-10d-standalone-package-design-focused-review.txt)
closes the eight original holes as stated but blocks two new edges: bare-patch
instantiation and order for unhosted chain templates. Findings were read/reported
before naming an explicit bare-patch create-new-instrument operation with caller
creation settings and layout policy, and an explicit caller ordered permutation
and insertion point for an unhosted chain. No existing instrument is silently
replaced and no topology/declaration-order inference is allowed. The frame also
specifies container/layout merging, outside-member binding refusal, exact glide
equality, explicit preview seed/tempo context and deterministic V1 built-in shape.

The standalone candidate module now reuses canonical `PatchDefinition`,
`InstrumentInstance`, `GraphDefinition`, `GraphLayout`, `SamplingData`, tuning
and identity types directly. It adds conditional source-context/provenance DTOs
and template-only metadata/origin; the existing `DspGraphRole` gains a closed
Serde representation for that origin. These are unvalidated candidate bodies:
no versioned package reader, exact-closure admission, validated package capability,
copy-source adapter or publication path is enabled. Native project dispatch
continues to refuse both proposed package discriminators.

Five body-schema controls pass, comparing canonical instrument/patch/graph and
layout JSON, source-less variants and role/order data, required null versus
missing fields, unknown fields/kinds and dispatch separation. An actual negative
test caught Serde accepting extra fields on an internally tagged unit origin;
the empty struct variant now rejects them, matching existing canonical patterns.
Preset content is externally tagged so nested canonical scalar readers retain
their source tokens. The body controls do not claim contextual or reachability
validation. The revised frame and candidate code have an independent read
running; the complete new regression and affected gates are also running.

The [candidate read](reviews/phase-10d-standalone-candidates-review.txt) closes
design holes A/B but blocks the internally tagged template origin: its order
array cannot pass the shared strict decoder's untyped-buffering rule. Findings
were read/reported before changing the origin to external tagging and adding
actual strict-adapter controls for complete ordered Channel/Master/Return
bodies, preset content and positional/unknown/multi-key input. Template free-form
credit is now explicitly `author_text`, distinct from structured patch author.
The [focused reread](reviews/phase-10d-standalone-candidates-focused-review.txt)
closes the decoder conflict with no blocker.

That reread identifies a non-blocking weak positional test: empty arrays fail
from missing fields even under the ordinary decoder. After reading/reporting
the finding, the test now uses full field-order value arrays, explicitly
verifying ordinary acceptance and strict rejection for body, resources,
metadata, graph, layout and inherited context. Unknown/multi-key origin cases
are also covered. The three strict unit controls and five integration body
controls pass. Duplicate fixture compilation reported by Clippy was removed by
sharing the existing crate-level canonical/sample fixtures; the affected
snapshot-storage allocation witnesses pass without changing their data or
measurement. These test-precision/helper repairs preserve the reviewed code
contract and use author audit plus affected checks.

The full model regression passes 1,695 tests across 95 suites, zero failures and
the same two default-ignored controls. Mixed-source all-target model Clippy,
workspace formatting and the evidence gate pass; the final affected strict and
storage controls also pass after test-only repairs. These are candidate-schema
and decoder-compatibility controls, not package admission or phase acceptance.
The next implementation is canonical package census/context validation and
exact resource closure, followed by bounded envelopes and typed atomic import.
No stage, commit, dependency edge or native project format change has occurred.


The [body-admission review](reviews/phase-10d-package-validation-review.txt)
reports no blocking defect. It verifies actual package-root census, same-graph
Script scope, shared parameter-selector behavior, exact resource/asset closure,
conditional context and native-project validation equivalence. Its optional
coverage and stale-status findings were read/reported before repairs. Body
admission retains exact immutable assets and the real identity table, without
inventing a project or granting execution/file/publication authority. The full
model regression at that checkpoint passes 1,706 tests across 96 suites, zero
failures and the same two ignored controls; the separately added cross-graph
Script control also passes. Mixed-source all-target model Clippy passes.

Additional author-audited controls now pin unknown fields on every package DTO,
required nullable metadata, bare-patch layout ownership, exact channel-insert
order and exposed template ports. All seven candidate controls and thirteen
body-admission controls pass, including the prior wrong-encoding/same-digest and
cross-graph Script cases. These test-only repairs preserve the reviewed contract.

The next implementation adds new version-1 preset/template JSON members using
shared bounded lexical admission, incremental asset-manifest decoding, canonical
paths, exact supplied bytes and direct canonical body serialization. Project
version 2 and V1 dispatch remain unchanged; the project entry point still
refuses standalone discriminators. Package semantic digests have a separate
kind/version domain. Actual member reads use the existing shared read budget;
ZIP integration, typed package copying and destination publication remain open.
The JSON-member code and native helper extraction are undergoing targeted
validation and independent review. No approval for the archive dependencies or
native recovery-format change has been inferred, and no staging/commit occurs.


The [JSON-member review](reviews/phase-10d-package-envelope-review.txt) reports
no blocker, checking dispatch-before-decode, strict fields, manifest closure,
canonical representation, digest domain, unchanged native-project helper
behavior and absence of fabricated authority. Its three optional controls were
read/reported before author-audited test repairs: valid complete envelopes now
exercise duplicate-key-specific errors, both kinds receive envelope-shape
refusals, and a consistently declared/supplied unreferenced asset reaches the
body's `UnexpectedAsset` refusal. These test repairs do not change the reviewed
admission contract. The review's staging note is retained for eventual delivery;
`lib.rs` already exports `standalone`, and no files are staged here.

The full model regression passes 1,718 tests across 97 suites with zero failures,
zero warnings and the same two ignored controls. After the optional test repairs,
all affected package-schema, body-admission, package-envelope and native-envelope
controls pass, including seven package-envelope tests. Mixed-source all-target
model Clippy and the fast documentation gate (52 checker tests) pass. These are
scoped checkpoints, not the required complete repository phase-exit gate.
Next work remains typed package-backed copying and atomic destination import;
archive integration and native Recovery retain their separate pending approvals.


Package-backed copy preparation now retains the actual immutable validated
package beside the captured destination. The shared graph/instrument/editor and
sampling/tuning kernels use that source directly, while project-only operations
require a real project source. This creates no synthetic source project,
master bus, snapshot or open instance. Existing project-copy accessors and
unspecified glide behavior are preserved. New package imports require explicit
inherited-glide choices, audited alongside existing default-tuning and reference
choices; source-dependent choices refuse missing context.

The complete-instrument package operation stages one candidate, shared allocation
batch, resources and layouts, validates it and the exact identity delta, then
returns one ordinary prepared snapshot plus an inspection report. Publication
requires the existing owner's guarded commit. Bare-patch creation and template
insertion retain named refusal at this attachment boundary until their policies
are implemented. They are not presented as complete-instrument presets.

Ten actual package/owner controls pass: decoding and source custody without a
source open instance; one commit with unchanged destination roots/defaults/seed;
dropped/refused preparation without allocation publication; exact tuning/glide
and missing-context policies; explicit destination map reuse; foreign plan
bindings/tokens; a different owner with coincident runtime/serialized tokens;
stale revision refusal; shape separation; and exact/one-short limits across all
five copy quantities. The full model regression passes 1,729 tests across 98
suites, zero failures or warnings and the same two ignored controls. Mixed-source
all-target model Clippy, workspace formatting and the fast documentation gate
(52 checker tests) pass. The independent import/source-generalization read is
running; no acceptance or complete repository phase-exit result is claimed yet.


The [initial import read](reviews/phase-10d-package-import-review.txt) finds no
copy-kernel defect but blocks a contradictory old plan sentence and a false
claim that the report itself qualifies remapped randomness. Findings were
read/reported before repairs. The stale sentence is removed; the report now
carries a typed `IdentityRemapQualification`, and `DefaultTuningResolution`
distinguishes a destination definition from a copied source definition. The
whole-project glide/root-policy interaction and the full root-policy name are
clarified without changing materialization behavior.

The same read identifies weak asset-transfer evidence: the initial destination
already held the source PCM. A new control starts from an asset-free destination,
refuses a one-short final asset budget, accepts the exact bound, drops package
and plan before owner commit, then verifies the newly retained exact bytes.
Existing destination tuning is now exercised and reported distinctly too.
Earlier added controls already cover missing/existing map bindings and a foreign
owner with equal runtime/serialized tokens. All twelve import controls pass;
post-repair mixed-source all-target model Clippy passes. The focused report and
coverage reread is running; these scoped results do not qualify runtime custody,
application import, bare/template attachment or the complete 10D exit gate.


The [focused import reread](reviews/phase-10d-package-import-focused-review.txt)
closes both blockers with no remaining blocker. It checks that the report's
actual consumed tuning choice and ID-remap qualification match the materialized
result, and that the asset-free transfer/drop-before-commit witness can detect a
missing strong transfer. Its optional findings were read/reported before author
repairs: the unresolved map test now requires the exact `MissingBinding` target,
the destination tuning test creates and chooses a genuinely different target
ID, foreign-owner refusal now goes through the full preparation call, and the
glide comment names bind-time comparison precisely. These changes refine test
precision and wording without changing the independently reviewed contract.
Bare/template attachment, runtime custody, ZIP/UI and full phase acceptance
remain open; no stage, commit, manifest edge or persisted meaning is changed.


After those author-only test-precision repairs, all twelve import controls and
mixed-source all-target model Clippy pass again without warnings. The required
complete repository gate remains outstanding for final delivery; this checkpoint
establishes complete-instrument model preparation, not a product import flow.


Bare canonical patches now have a distinct create-new-instrument plan. One
provisional batch allocates all selected source remaps and exactly three real
destination creations: instrument, channel and empty insert graph. The caller
provides typed performance, trim, channel mix and presentation; no source
instrument/project is fabricated, and no track or replacement is inferred.
The exact identity-delta helper admits only the operation's private staged
creation IDs in addition to the ordinary remap set. Existing ordinary copy
calls retain an empty creation set and unchanged empty-frontier behavior.

The report's source root is now `PresetImportSource::Patch` or `Instrument`,
with repository-local consumers updated together. This is plain inspection API,
not a serialized project/manifest change. Shared patch/resource/layout rewriting
retains patch metadata, trim, canonical assets and graph-scoped editor intent.
Bare-patch creation values are explicit destination intent, so no missing source
performance/default is invented or attributed to source context.

Seven bare-patch controls and the twelve instrument-import controls pass. The
new controls cover real owner commit, wrong shape/missing root, omitted layout,
invalid destination tuning, explicit destination map reuse, allocation exhaustion
after remapping plus two creations, foreign bindings/stale custody, and exact
result bytes including the three creations. Negative tuning/binding controls
name the exact expected diagnostics. The actual committed result also passes
the existing native-project envelope round trip with identical semantic digest.

The full model regression passes 1,738 tests across 99 suites, zero failures or
warnings and the same two ignored controls. Post-test-precision package controls,
mixed-source all-target model Clippy, formatting and the fast documentation gate
(52 checker tests) pass. The independent bare-patch/source-allocation/delta read
is running; no final acceptance or complete repository gate is claimed yet.
Archive/recovery approvals remain pending. Template insertion, privacy/export,
runtime and application integration remain open. Nothing is staged or committed.


The [bare-patch import read](reviews/phase-10d-bare-patch-import-review.txt) finds
no blocker. It independently verifies source shape/custody, caller destination
intent, one-batch creation, unchanged ordinary mapping, selected layouts/resources,
exact declaration delta, preserved content/root settings and truthful budget
scope. Its optional accuracy/coverage findings were read/reported before author
repairs: report field comments now explicitly describe resulting values; a real
self-sidechain to the new channel is validated; remap-count-plus-three headroom
succeeds at the maximum high-water mark alongside the plus-two refusal; exact
source-selection count is admitted despite the three creations and one-short
selection refuses; metadata, transport, master, returns, automation and patterns
are checked unchanged. These are test-precision and comment repairs, with no
change to the independently reviewed contract or admission implementation.

All seven bare-patch controls and twelve instrument-import controls pass again,
and mixed-source all-target model Clippy remains clean. Bare-patch model
preparation is qualified for this scope; template insertion, product/runtime
custody and the complete repository delivery/10D gate remain outstanding.


Template insertion now targets actual Patch, Channel, Master or Return graphs.
Captured roles/orders must match; unhosted chains require an exact explicit
source permutation, and chain targets require stable Start/End/Before/After
choices. Output selection is separate from exposed ports and requires an
explicit keep-destination/use-template choice. Source graph/layout containers are projected,
not copied as new declarations; nodes, edges, groups, hidden Script state and
selected resources retain the shared source-qualified remapping service.

Existing graph/instrument layout containers retain their scope, viewport and
unrelated content. Otherwise one real graph-scoped layout is allocated with the
component remaps. Shared mutable graph/role/order census and extracted node/edge
and group/position rewriters preserve the previous project traversal and error
order. Complete candidate, consumed-binding audit, exact identity delta and
measured data limits precede one guarded owner commit. Catalogue metadata not
written to the project and source viewport not applied are explicitly retained
in the report, alongside output/order/projections and randomness qualification.

The [template insertion read](reviews/phase-10d-template-insertion-review.txt)
reports no blocker. It verifies container ownership, all role/order/output rules,
layout merging/creation, private identity allowances, unchanged shared traversal,
source/destination custody and truthful report/budget scope. Findings were
read/reported before optional author repairs: source-order scope and error
wording are clearer; unhosted Patch insertion checks preserved graph-layout
scope/viewport/groups; created-layout allocation gets an exact failure/success
pair after all remaps; captured-input bytes and an actual external map binding
receive exact/one-short quantity controls. No reviewed contract is changed by
these comment/diagnostic and test-precision repairs.

The broad model regression passes 1,748 tests across 100 suites, zero failures or
warnings and the same two ignored controls. The updated twelve template controls
pass, exercising all host roles and insertion positions, internal edges/exposed
ports, Script root/hidden child states and bindings, exact resource policies,
new PCM custody after dropping source/plan, empty editing-only content, native
project round trip, stale/foreign bindings and unused container binding refusal.
Post-repair Clippy caught a redundant test struct update after every limit became
explicit; that update is removed and the affected all-target check is rerunning.
Archive/recovery approvals, privacy/export, runtime/application integration and
the complete repository delivery/10D gate remain outstanding. No staging or
commit has occurred.


After removal of that test-only redundant update, mixed-source all-target model
Clippy passes without warnings. The optional repairs retain the reviewed
implementation and use author self-audit plus the affected checks; no broad
review is restarted for test precision or diagnostic wording.


Validated standalone preset/template images now have an explicit portable export
projection using the existing `SourceProvenancePolicy`. Preserve retains exact
member data/assets; Redact shares the project's sample path/original-blob removal
and additionally replaces package source-context seed provenance with Redacted.
Absent context stays absent; inherited tuning/glide, PCM, content/layout,
namespace/high-water and identities remain unchanged. No project, file, saved
marker or runtime authority is created. Source-project selection/extraction and
physical application export custody are still separate open work.

Original and resulting member/asset data must fit explicit `FormatReadLimits`;
an actual-change record limit precedes report reservation/mutation. These are
member/data/record bounds, not the existing portable project's retained-output
storage grant or a transient heap grant. The caller separately admits prior
cloning/cold scratch. Reports retain only affected sample IDs/original-asset
fingerprints and the seed marker, not private paths or seed values, and are not
embedded or automatically exported. Authored text/catalogue/tuning data and
identity namespace remain intentionally visible; no anonymity claim is made.

Eight package controls and the existing ten portable-project controls pass.
They exercise all three package shapes, exact unchanged Preserve encoding/digest,
source-only redaction with exact whole-body comparison, unchanged PCM bytes,
shape and lease pointer, exact output asset closure/round trip, quota boundaries
that still inspect original data, absent/known-unseeded/already-redacted context,
idempotence, shared originals and deliberately preserved authored text. The
shared sample mutation is a direct extraction of the prior project loop; its
validation, conservative storage preflight and report order remain unchanged.
Mixed-source all-target model Clippy, formatting and fast documentation checks
pass. The independent portable-package read and complete model regression are
running. No full export/product/10D acceptance, dependency edge or native format
meaning change is claimed; nothing is staged or committed.


The [portable-package read](reviews/phase-10d-portable-package-review.txt)
reports no blocker. It verifies validated-only input, original/result member
admission order, exact asset closure/strong leases, seed/context and authored-data
scope, report privacy/order, unchanged project storage/validation behavior and
absence of new file/owner/format authority. Its optional findings were
read/reported before author repairs: current status/checkpoint footers distinguish
qualified package images from pending project extraction/product export; the
frame and rustdoc explain reuse of unchanged input validation and input
consumption on refusal; source-asset and JSON quota controls name the exact
original identity/limit; a new empty-hint test proves the output-side JSON bound
can refuse a redacted member that grew by two bytes. The existing exact report
assertions already pin retained original-asset fingerprints for local audit.

The broad model regression passes 1,759 tests across 101 suites, zero failures
or warnings and the same two ignored controls. After these test/comment repairs,
all nine package and ten portable-project controls pass and mixed-source
all-target model Clippy is clean. These repairs preserve the independently
reviewed contract and use author self-audit plus affected checks. Source-project
selection/extraction, physical application export custody, archive I/O, product
integration, archive/recovery approvals and complete repository/10D acceptance
remain outstanding. No staging, commit or persisted meaning change has occurred.

## Source-snapshot package export checkpoint

The source extraction frame in
[standalone package work](phase-10d-standalone-package-work.md#source-snapshot-export-extraction-frame)
now has an implementation in `standalone/extraction.rs` and its template module.
`prepare_preset_export` takes one real immutable snapshot and an explicit full
instrument or bare-patch selection. `prepare_template_export` takes a real
layout/group selection, optional graph disambiguation and caller-authored
catalogue metadata. Neither creates source owners, projects or identities.
The shared canonical document walk selects exact maps, zone samples, tuning and
asset closure. Actual source revision/namespace, inherited instrument defaults,
seed provenance and captured chain role/order remain explicit. Layout projection,
boundary cables, excluded output and omitted instrument settings have local
dispositions; mixed groups and external Script/Matrix/sidechain references refuse.
Portable-package admission and explicit provenance policy apply after selected
canonical content validates. Record/member limits remain data controls rather
than physical heap or runtime grants.

Fourteen real-owner controls pass: independent candidate equality, graph and
instrument layouts, all four DSP roles, exact chain subsequences/resources,
explicit defaults, empty/mixed/non-DSP groups, wrong graph, external references,
historical snapshots, redaction, exact report-count limits and canonical package
round trips. A custody control releases every source snapshot/owner, then checks
the same PCM allocation pointer, bytes, shape and validated package round trip
for instrument, bare-patch and template images under both provenance policies.
The initial test-only compiler failure matched a nonexistent reference-error
field; the repaired assertion checks the actual nested missing identity.

The complete model-package regression passes 1,774 tests across 102 suites with
zero failures or warnings and the same two ignored controls. Mixed-source
all-target model Clippy, formatting, the documentation/evidence checker and all
52 documentation unit controls pass. The independent extraction review is
recorded below; these checks do not qualify the complete repository gate, archive I/O,
physical application export custody, source-less built-ins, recovery or Phase
10D exit. Archive/recovery approvals remain pending; nothing is staged or
committed.

The [extraction read](reviews/phase-10d-snapshot-export-review.txt) reports two
blocking disposition gaps and a missing bare-patch graph-layout control. Findings
were read/reported before repairs. Incoming graph-local Script/Matrix references
owned by an excluded root now emit a distinct source-root/selected-target event
through the shared canonical reference walker, with duplicate targets collapsed.
Outgoing references still refuse. Excluded graph-scoped channel layouts now have
a whole-layout disposition; shared instrument layouts retain their finer
projection/entry dispositions. The frame defines omitted channel content and
separately identifies project-owned automation, placement/node bindings and
other graph containers as outside standalone selection. New controls exercise
inward and outward references under both provenance policies, incoming event
limits, unchanged graph-scoped patch layout/viewport, whole excluded channel
layout and exact/short bare selection-report limits. Focused independent reread
and affected verification are pending; the prior 1,774-test result predates
these repairs.

The [focused extraction reread](reviews/phase-10d-snapshot-export-focused-review.txt)
resolves all three findings and reports no blocker. Its optional rustdoc wording
finding was read/reported and corrected to distinguish reported incoming
Script/Matrix references from refused outgoing ones; no behavior changed.
The repaired model regression passes 1,775 tests in 102 suites, zero failures or
warnings and the same two ignored controls. All fifteen export controls,
mixed-source all-target model Clippy, formatting, documentation/evidence and
52 documentation unit controls pass. This accepts only the model extraction
scope; the complete repository/10D exit and the remaining delivery obligations
above are still open. No staging or commit has occurred.

## Direct standalone V1 source admission

The [standalone source frame](phase-10d-standalone-package-work.md#standalone-v1-source-admission-frame)
now has an explicit `SourceDocument::decode_standalone` entry. It retains the
original Patch/GroupTemplate text and JSON root/index, tagged by
`ConversionSourceKind::Standalone`; it creates no project wrapper, source
context, owner or canonical identity. Current standalone V1 setter semantics
explicitly use the frozen V1.1 module catalogue. The source Patch.version stays
authored data, rather than becoming project-format dispatch. Ordinary project
dispatch is unchanged, and project/native envelope markers refuse at the new
standalone entry. The shared bounded index preserves unknown fields and exact
lexemes while enforcing original bytes, depth, value and pointer limits and
decoded duplicate-key refusal. Project owner census and every project-report
builder reject standalone sources before constructing project diagnostics.

Four model controls pass for original-source preservation, marker/nonobject and
duplicate-key refusals, exact/short index limits and project census/report
separation. An additional exact/short depth assertion is running with the
affected checks. The actual 68 patch and 12 group constructors all serialize
directly into the new source entry and pass graph decomposition at the real root,
without the older project test wrapper. This qualifies source admission and
shared graph conversion only: standalone metadata, patch settings, group
interfaces, complete content/report construction, package admission/round trips
and compile/audio qualification remain due. No new automatic V1 load fallback
or standalone conversion acceptance is claimed.

Independent source-admission review, broad model regression and targeted app
Clippy are running. A complete 32-command repository gate has also started;
its logs/status live under
`/tmp/pertylizer-10d-complete-gate-standalone-source`. Until every command finishes
successfully, this is no repository-gate result. Archive/recovery approvals and
the rest of the original Phase 10D scope remain outstanding. Nothing is staged
or committed.

The [source-admission read](reviews/phase-10d-standalone-source-review.txt)
finds one blocking gap and three minor diagnostics/documentation findings.
Findings were read/reported before repairs. The shared project-root record
reader now refuses standalone sources; this also guards the public global
controls, transport and metadata converters that do not need owner census or
report construction. Each path has an exact refusal assertion for both
standalone source kinds. Dedicated project-source-required error variants replace
misleading lookup/location errors at census/report admission. Rustdoc/frame
explicitly limits this entry to object roots, and the builtin test module doc
now includes direct standalone decomposition. Focused reread and affected
verification are running. The complete-gate runner has passed evidence, docs,
formatting and workspace build, and is at workspace all-target Clippy; commands
affected by later repairs must be refreshed before claiming a current gate.

The [focused source reread](reviews/phase-10d-standalone-source-focused-review.txt)
resolves all four findings and reports no remaining defect. It verifies that
every root converter propagates the shared refusal before constructing defaults,
that other project-root paths already require the guarded census, and that all
listed entry points and both standalone kinds have exact refusal controls.
The catalogue selects identical frozen constructor/setter data for V1.0/V1.1;
standalone source text never gains a serialized project version. All 80 direct
builtin source/decomposition controls and four repaired model controls pass.
The earlier broad model run passed 1,779 tests in 103 suites, zero failures or
warnings and two existing ignored controls; the workspace test run now covers
the repaired boundary. Workspace all-target Clippy and the explicit v2-lowering
all-target Clippy pass. The full repository gate is still running, so no complete
gate or phase-exit result is claimed.

## Repository boundary verification repair frame

The first full repository run reaches workspace tests and finds stale exact
consumer lists in `synth_engine_v2/tests/crate_boundary.rs`. Actual source scans
add four development-only files already present in the uncommitted worktree:
model `derived_pcm_render.rs` and
`sampler_bank_rate_tests.rs`, plus app `native_builtin_projects.rs` and its
`native_builtin_oracle.rs`. Their direct callers are respectively the derived
PCM integration test, the sampler Core bridge support module, and the builtin
integration test. The existing manifests still pin model/Core and app/model
edges to their previously declared development dependencies; no production
source or dependency is admitted by this repair.

Update the exact named lists and pin line-leading literal helper path attributes
by filename across all workspace crates to those existing test callers. This
catches ordinary same-folder, parent-relative, absolute and cross-crate path
spellings. Production names, a new manifest edge, a widened feature/target
dependency exception or an unlisted caller using those attributes must still
fail. The checker is not a Rust resolver: cfg_attr, escaped filenames,
non-line-leading attributes, macro expansion, implicit module lookup and
re-exports remain outside this source scan. Resolved Cargo graph checks remain
unchanged. A normal/build consumer, an unexpected scanned helper caller or a
mismatch between the exact inventory and inspected files falsifies the repair.
Independent boundary review and affected verification are required before
accepting the repaired gate; the initial workspace run is not a passing result.

The [initial boundary read](reviews/phase-10d-boundary-repair-review.txt)
confirms the exact new file inventories, current test callers and unchanged
Cargo dependency controls, but blocks the original caller claim: owning-crate
substring checks miss same-folder and cross-crate spellings. Findings were
read/reported before repair. A common filename-based inventory now scans
line-leading literal path attributes across every crate. All three callers are
pinned by repository-relative paths; a regression control covers same-folder,
parent-relative, support-relative, cross-crate and absolute spellings. Rustdoc
and the frame name the remaining source-scan limitations rather than claiming
general Rust reachability. All three affected controls and test-target Clippy
pass. Focused independent reread and full repository verification are pending.
The newly listed implementation/helper files are untracked; a future commit must
include the intended implementation and its boundary list together. No staging
or commit occurs in this task.

The [focused boundary reread](reviews/phase-10d-boundary-repair-focused-review.txt)
resolves the blocker and reports no remaining defect. It confirms every actual
caller, the workspace-wide scan scope and matching limitations. It separately
notes the preexisting indirect-include gap for other model test helpers; no such
caller exists in the inspected tree, and no general Rust reachability claim is
made. Cargo normal/build controls remain the shipping boundary.

The three repaired controls and test-target Clippy pass without warnings.
The original workspace test process is still live in its eight Serde-feature
conversion matrix. A guarded follow-on run waits for that exact process to exit,
then checks for a terminal step-7 failure containing only the two known stale
inventory failures before starting a fresh complete gate. Any additional failed
test stops that follow-on for inspection. The runner reads the exact 32 commands
from AGENTS.md; new logs/status use
`/tmp/pertylizer-10d-complete-gate-boundary-repaired`. This scheduling is no passing
gate result; complete verification and the original 10D scope remain open.

## Standalone conversion report target checkpoint

The [package-report target frame](phase-10d-standalone-package-work.md#standalone-conversion-report-target-frame)
now has a private canonical target view and `ReportBuilder::new_standalone`.
The builder borrows a real validated package, requires matching explicit source
kind, complete instrument content for V1 Patch and unhosted content for
GroupTemplate, and refuses invented source-project context. It uses a separate
version-1 standalone diagnostic envelope, explicit source/native kind and module
profile, omitting project source-version/member claims. Typed project/package
digest variants prevent report pairing across result domains. `verify_package`
checks the actual historical package; the finished report retains no native
owner or snapshot reference.

Existing project builders retain their source guard and V1-V5 wire formats.
Project-only producers now explicitly require a project target through fallible
private accessors. Shared graph traces resolve complete instrument graph pairs,
whole nodes/edges and positions against actual package body paths. Scalar and
logical Script values share the existing bounded capture/index/report controls;
structural Script state remains excluded. Sample decode/intended-resource
requests on a plain standalone source explicitly refuse and poison completion
instead of borrowing project resource authority. Complete standalone producers,
group graph construction and actual resource capture remain due.

Seven scoped controls pass for real preset/template headers and digest pairing,
canonical package round trips, source kind/context/bare-patch/captured-role
refusals, changed candidates, exact/short body/report byte limits, failure
poisoning, logical Script signed-zero/absence and structural-state refusal,
foreign project capture, and shared instrument graph reporting. Same-content
foreign source and swapped graph-owner checks were added to the graph control
and are being rerun. All twenty existing report controls pass; broad model
regression and independent package-report review are running. Mixed-source
all-target model Clippy, documentation/evidence and 52 documentation unit controls
pass for the preceding scoped revision; affected controls are being refreshed.

The original complete-gate process has now terminated at workspace tests with
three failures: the two repaired inventory assertions and an E0282 compiler error
from a transient report-refactor revision read during the Serde feature matrix.
The unused intermediate map causing that error was removed; `cargo check` passes.
The guarded follow-on correctly refused to start because the extra failure was
not in its allowed set. No second full run has started. Once this report scope
is stable, the complete gate must run again over it; the earlier passing command
prefix is no complete/current gate result. No staging, commit or phase exit is
claimed, and archive/recovery approvals remain pending.

The [package-report read](reviews/phase-10d-package-report-review.txt) reports one
contract defect and two weaker findings. Findings were read/reported before
repairs. The plain standalone row path did not admit missing-value SourceRepair
like V5 captured JSON rows. A shared typed-profile JSON presence validator now
retains the exact existing V4/V5 actions, with standalone pointer admission first
matching `SourceCapture::coordinate`: an actual value or missing field of an
existing object. Absent/scalar parents still refuse. Project V1/V2 no-coordinate
policy is unchanged. A parity control compares real V5 and standalone defaults,
repair, absence and invalid-parent cases, with ignored/shadowed presence checks.

A real converted sampler report supplies private-issued decode/resource evidence
to a validated exact-resource package test. Both public evidence methods and
the direct-action backstop now have explicit refusal/poisoning controls, alongside
the existing mapping refusal. The sampler-map field branch explicitly requires
a project target; it cannot accidentally construct a project path for a package
if a higher guard is relaxed later. All 44 affected report/sampler controls and
mixed-source all-target model Clippy pass without warnings. The initial broad
model regression passed 1,786 tests in 104 suites with two ignored controls; a
fresh run now covers the repairs. Focused reread is running. The complete gate
remains unpassed and will restart only after this scope is stable.

The [first focused package-report read](reviews/phase-10d-package-report-focused-review.txt)
accepts all three original repairs, but finds a remaining V5 discrepancy in
repeated Unqualified diagnostics and an overbroad ignored/shadowed parity-test
claim. Findings were read/reported before repair. Package targets now retain the
first source pointer for each owner/capability pair after successful row/byte
admission. Same-pointer repeats remain idempotent; a different existing pointer
refuses and poisons completion, matching captured V5 source-coordinate binding.
The omission cases now actually run both standalone and V5 builders. Nine package
controls and all 45 affected report/sampler controls pass, with clean mixed-source
all-target model Clippy.

The [final focused read](reviews/phase-10d-package-report-final-focused-review.txt)
resolves both remaining findings and reports no new defect. It verifies matching
insertion/admission order, one-entry idempotence, foreign-pointer refusal and
unchanged project V1/V2 and captured V3-V5 behavior. Its optional test-detail
notes do not block the accepted report-target scope. A model regression and a
fresh complete repository gate cover the final repair; complete-gate logs/status
use `/tmp/pertylizer-10d-complete-gate-package-report`. Neither a pending run nor
this component's accepted review closes Phase 10D. Full standalone producers,
all builtin compile/round-trip qualification, source resource capture,
archive/recovery, product integration and the complete original exit remain due.

The final repaired model regression passes 1,789 tests in 104 suites, with zero
failures or warnings and the same two ignored controls. All nine package-report
controls, sixteen sampler-resource controls and twenty existing report controls
pass. Formatting, mixed-source all-target model Clippy, documentation/evidence
and 52 documentation unit controls are clean. The fresh complete gate has passed
its evidence, documentation unit and formatting commands and is running workspace
build. No Rust edits follow this restart; the gate still has no complete result.

## Serde conversion-matrix inventory repair frame

The restarted complete gate terminates at workspace tests: twenty boundary
controls pass, while the Serde conversion matrix sees all sixteen sampler tests
pass but still expects the prior fifteen-test summary. The new actual-evidence
refusal control was added to `sampler_resources.rs` without updating that exact
feature-matrix inventory. This is a verifier inventory failure, not a failing
sampler result; it still prevents a complete passing gate.

Update the named sampler inventory and exact total together. Add the four direct
standalone source controls and nine package-report controls to the same eight
Serde-feature combinations, retaining exact named execution, zero failures and
zero ignored tests for each selected target. No minimum-count relaxation,
fixture bypass, feature removal or source/production dependency change is
permitted. A missing named test, unexpected total, ignored control, failed
configuration or changed result semantics must still fail. Independent review
and a successful matrix run are required before restarting the complete gate.

The [matrix inventory read](reviews/phase-10d-standalone-serde-matrix-review.txt)
finds no defect. It verifies exact 4/9/16 test inventories, unchanged eight
feature selections, successful named execution and exact zero-failed/zero-ignored
summaries. The new targets have no hidden tests or process/Cargo recursion, and
feature/dependency/shipping rules remain unchanged. Test-target Clippy is clean.
The matrix process remains live; no matrix or complete-gate success is claimed.
A guarded follow-on will restart the complete gate only after the actual matrix
process terminates successfully and the Rust/manifests instruction snapshot has
not changed. Its new logs/status use
`/tmp/pertylizer-10d-complete-gate-serde-matrix`.

## Standalone construction design consultation

While the eight-combination matrix runs, the
[proposed construction frame](phase-10d-standalone-package-work.md#proposed-standalone-construction-policy)
defines full preset construction and a real unhosted graph target without changing
Rust or application load policy. The
[initial design read](reviews/phase-10d-standalone-construction-design-review.txt)
finds two blockers: saved master/glide are not patch-authored intent, and group
GUI insertion has materially different laws from the shared patch-load kernel.
Findings were read/reported before repairs and checked against actual GUI save,
headless save and insertion code.

The repaired proposal keeps global gain/glide as ignored audited source data,
matching active patch loaders and embedded project conversion. Native trim/glide
come from explicit typed creation inputs; serializer zero does not silently
disable destination glide. Preview/order and actual patch metadata remain source
controlled. It explicitly selects native-first patch-load interpretation for
GroupTemplate, with source-root/owner qualifications for stereo migration,
program/description activation, canonical-address exclusions and local matrix
rebinding instead of GUI raw host lookup. Empty/no-supported-member groups have
named refusals. Namespace is caller-supplied, repeat determinism names all inputs,
and remaining instrument/group metadata/default destinations are explicit.

These are proposed decisions awaiting focused reread, not implemented conversion
or acceptance of the 80-member native corpus. Rust remains unchanged, so the
guarded matrix-to-complete-gate continuation retains its source snapshot.

The [focused construction-design read](reviews/phase-10d-standalone-construction-design-focused-review.txt)
resolves both blockers and the namespace/metadata holes, with no remaining
blocking defect. It checks the real save/load behavior, ignored-global parity
with project conversion, chosen group interpretation and its qualifications,
independent source-role checks despite a single native graph, and caller namespace
determinism. The corrected frame is now the construction implementation input;
it does not qualify constructor code, application behavior or Phase 10D exit.
Its verified corpus facts also establish that the 68 built-ins contain no
Sampler, so resource-capture qualification remains a separate original obligation.
Rust has not changed during this consultation. The Serde matrix remains live;
the complete gate will follow only after its successful verified termination.

## Standalone metadata construction implementation in isolation

Implementation proceeds in the detached worktree at
`/tmp/pertylizer-10d-standalone-construction`, copied from the current uncommitted
Phase 10D source without staging or committing. The primary worktree remains
unchanged in Rust while its eight-combination Serde matrix runs. The focused
implementation delta is retained at
`/tmp/pertylizer-10d-standalone-metadata.patch`; its baseline is the primary
worktree, not the detached worktree's HEAD.

The implementation separates patch metadata parsing from project reservations.
The existing project converter retains its owner verification and report paths;
an explicit standalone Patch entry point reads the actual root, shares the field
and color laws, and emits only against matching metadata in an actual validated
instrument preset without source-project context. A foreign source allocation
or changed destination poisons report completion. This is one constructor
component, not a complete preset or template producer.

The isolated targeted run passes six existing patch-metadata tests and eleven
standalone-report tests, including two new standalone metadata controls. The
isolated fast documentation check and all 52 documentation-checker tests pass.
The matrix inventory in that worktree now names all eleven report tests. The initial all-target Clippy run with `mixed-source-rehearsal` is clean.
The independent Claude review found no blocking code defect, but identified
weak report assertions, an unnecessary owner argument and stale module text.
The findings were read and reported before repairs. The isolated repair removes
the owner argument and updates both project callers, checks exact source/action/
destination and color values, and exercises absent fields and the root field
limit. After repair, all 34 tests across `patch_metadata`,
`standalone_conversion_report`, `instrument_groups`, `instrument_controls` and
`group_color` pass, and all-target Clippy with `mixed-source-rehearsal` passes
without warnings. The exact eleven report test names and passing-summary count
match the isolated Serde matrix inventory. An author self-audit verifies both
updated color callers and the cleanly applicable seven-file integration delta.
The final broad isolated run against the repairs also passes all 1,791 tests
across 104 suites, with two ignored tests and no warnings or errors.
The review is retained in
[the review record](reviews/phase-10d-standalone-metadata-review.txt). These results do not qualify the unchanged primary worktree or the complete Phase 10D
exit. Integration must preserve the primary worktree's other changes and rerun
the applicable gates against the integrated source.

## Direct standalone preset constructor checkpoint

The eight-combination Serde matrix against the previous primary source passed
in 2,753.35 seconds. That exact source subsequently passed every one of the 32
complete repository gate commands, with no warning or error, recorded under
`/tmp/pertylizer-10d-complete-gate-serde-matrix`. This is a baseline result;
it does not qualify the preset implementation described below.

The isolated implementation has now been integrated into the primary worktree
through an inspected, cleanly applicable fourteen-file delta. Other worktree
changes were preserved. Nothing was staged or committed. The source delta is
retained at `/tmp/pertylizer-10d-standalone-preset-constructor-final.patch`.

The new `conversion::standalone::convert_standalone_preset` consumes the actual
admitted Patch root, caller-supplied namespace and typed native creation values.
One unpublished allocation batch creates all instrument/channel/patch/graph,
node, group and layout identities. It constructs a real validated preset with
no source-project context, retains graph/parameter conversion and explicit
output selection, and emits against its actual package metadata/settings/layout.
Shared settings, output and groups kernels preserve project wrapper checks and
project report destinations; they no longer need a fabricated project owner for
standalone input. Sampler resources, explicit creation tuning definitions and
external sidechains return named refusals pending their explicit resource stage.
This is not a complete standalone resource or unhosted-template producer.

The first independent settings/output review found a wrong embedded-project
policy label, missing tempo qualification and test gaps. The findings were read
and reported before repairs; the original review is retained in
[the review record](reviews/phase-10d-standalone-settings-outputs-review.txt).
The standalone policy is now explicit. Tempo is never materialized, and the
known 120 BPM constructor default is qualified only when the whole settings
record is missing. Report failure poisoning, foreign graph pairs, actual source
kind/scope guards, stereo/omitted/repaired output capabilities and exact ignored
source lexemes have controls. A focused reread and independent review of the
constructor/groups scope remain pending.

The final isolated targeted run passes 66 tests across six suites. The actual
application corpus control converts all 68 programmatic Patch roots, validates
actual preset packages, round-trips canonical JSON and digest binding, and checks
all source leaves have dispositions (with an explicit empty-cable control).
It passes after the tempo repair. This does not qualify audio compilation or
rendering. Primary-worktree affected tests and Clippy are now running; the new
source still needs its risk-selected gate and final independent acceptance.
Complete Phase 10D exit, archive/recovery approvals and normal application
integration remain outstanding.

The constructor/groups review subsequently identified two acceptance defects:
tempo qualifications named only the voice graph instead of the package root,
and the corpus control exempted an empty source connection pool. Findings were
read and reported before repairs. The review is retained in
[the constructor review](reviews/phase-10d-standalone-preset-constructor-review.txt).
Tempo now names `ReportOwner::Document`, with capability name, source anchor and
owner controls. Empty module/connection pools receive actual package graph-field
rows; the standalone source-leaf corpus control has no empty-pool exemption.
Both explicit creation-reference refusals are tested. Group receipts have a
positive package-relative destination control and poisoning controls for foreign
source, changed layout/group/node and changed instrument identity; non-Patch
source admission is also refused. The unreachable template emission case was
removed rather than bypassing report-builder admission for a test. Omitted,
repaired and stereo output qualifications have actual standalone controls.

The repaired primary source passes all 67 affected tests across six suites and
all four application builtin controls with `--no-default-features --features
v2-lowering`, including the actual all-68 standalone preset corpus. All-target
model Clippy with `mixed-source-rehearsal` passes without warnings. A broad model
regression and the focused independent reread remain running. These are still
component results, not complete repository qualification of the new source or
Phase 10D acceptance.

The focused independent reread reports no code defect and resolves the prior
acceptance blockers. Its remaining finding was a test that could reject a
GroupTemplate source through foreign-Arc provenance rather than source kind.
The finding was read and reported before repair; see
[the focused review](reviews/phase-10d-standalone-preset-focused-review.txt).
The repaired test builds graph parts from that very same GroupTemplate source.
An author mutation control in the isolated worktree disables only the kind guard
and verifies the named test fails at the intended assertion. The original files
were restored byte-for-byte in `finally`; primary source was never mutated by
that control. The production contract and guards are unchanged by this test-only
repair, which uses author self-audit and affected tests under the repair protocol.
The final 20 standalone-report tests and model all-target Clippy pass. The final
broad model rerun after this test strengthening passes all 1,800 tests across
104 suites, with two ignored tests and no warnings or errors. No phase-exit acceptance,
repository gate for the new source, staging or commit is claimed.

## Direct unhosted template construction checkpoint

The previous goal turn made concrete progress by integrating actual standalone
preset construction and qualifying its all-68 package corpus. This turn extends
the same actual-source route to GroupTemplate roots, without a synthetic Patch,
project or instrument owner.

The graph converter now has a genuine single-graph destination from its initial
staging pass. The distinct instrument-pair constructor remains distinct and
rejects aliasing. `GraphBindings::targets()` returns an optional actual instrument
pair, and `unhosted_target()` identifies the real single destination. Every
repository-local consumer is updated. Root Script and patch Matrix references
retain their source voice/effect restriction independently of native graph IDs;
the hosted ModGrid path keeps its separate reference law. No two graphs are
staged and coalesced for an unhosted template. Template graph traces check actual
unhosted ownership, graph output absence, full root node/edge counts, node values,
positions and destination coordinates before emitting package-relative rows.

Shared text, optional-text, color and tag field kernels produce template metadata
without a fabricated patch version or structured author. Name and color bind to
both template metadata and the actual ModuleGroup. The existing checked exposed
port kernel now consumes a graph view and is reused by both instrument groups
and unhosted interfaces. Old project policy IDs and destinations remain in their
project wrappers. A template uses its own metadata/interface policies.

`convert_standalone_template` mints graph, group, layout, node and Script identities
in one unpublished batch. It returns an actual validated Template package,
canonical data and a source-qualified report. Its origin is Unhosted, with no
source-project context, inferred graph role/order or main output. Creation inputs
supply group position/collapse state; relative node geometry is preserved. The
report qualifies the selected native-first patch-load law against GUI insertion,
including owner-specific port/Script/reference policies. Empty or wholly omitted
source groups return named refusals, as does a Sampler without prepared resources.

The actual all-12 builtin template corpus passes package validation, canonical
JSON/digest round-trip and the same strict source-leaf disposition check as the
all-68 preset corpus. No standalone empty-pool exemption is used. All five
application builtin tests pass headlessly with `v2-lowering`, including the older
project and source-decomposition controls. These are package-data controls;
compilation/rendering of all 80 packages and explicit destination runtime hosts
remain separate obligations. The targeted model controls and initial model
all-target Clippy pass. New graph/role, metadata, interface, refusal, namespace
and report-poisoning tests are being finalized; independent review and broad
model regression are running. No new shipping dependency, native format change,
commit, staging or Phase 10D exit is claimed.

The first independent unhosted review found one acceptance defect: Compressor
and EQ expose descriptors even though their source factory roles are effects,
so descriptor lookup alone admitted their template interfaces. Findings were
read and reported before repair; see
[the first review](reviews/phase-10d-unhosted-template-review.txt).
The unhosted interface path now applies the same source voice-role rule as
cables, Script and patch Matrix references. Existing instrument-group descriptor
policy remains unchanged. The new test asserts actual Compressor/EQ port
availability and requires all four effect exposures to be omitted while the two
voice exposures survive. The EQ fixture uses its real `equ` source prefix.

The [focused independent reread](reviews/phase-10d-unhosted-template-focused-review.txt)
resolves the blocker and reports no remaining defect. It also fully reads the
metadata tests added during the first review: both destination bindings, source
identity and poisoning, invalid-value repairs, and changed graph-output refusal.
The only remaining suggestions are nonblocking missing-name/category test pins.
No source contract or gate is weakened for those optional suggestions.

The repaired primary source passes all 1,807 model tests across 104 suites, with
two ignored tests, plus all five headless application builtin controls and model
all-target Clippy with `mixed-source-rehearsal`, without warnings. The Serde
matrix inventory exactly names all 27 standalone-report controls. The existing
project-side empty-cable coverage exception remains unchanged; neither actual
standalone corpus uses that exception. No new full-repository gate or complete
Phase 10D acceptance is claimed by these component results.

An isolated mutation control disables only the new unhosted port-role guard.
The descriptor-present Compressor/EQ test then fails at the intended interface
count (three admitted versus one expected). The isolated production file is
restored exactly in `finally`; the primary worktree is untouched by the mutation.
This confirms that the regression test measures the role guard rather than the
absence of catalogue ports.


## Actual native preset runtime qualification under review

The application corpus now passes all 68 actual encoded native preset packages
to a closed nonshipping probe in the existing model/Core development test target.
The method and falsifiers are recorded in
[the runtime method](phase-10d-preset-runtime-method.md). No normal dependency,
manifest or native format change is introduced. The separate target directory
avoids parent/child Cargo artifact locks; the parent explicitly executes and
checks the otherwise ignored probe, then verifies all source digests and the
checked-in outcome inventory. The ordinary model run deliberately leaves that
one corpus-input-dependent probe ignored, while running its five controls.

The initial and focused design reviews found source-versus-destination identity,
host-dependent refusal, incomplete disposition, collision-falsifier and baseline
comparison defects in the frame. Findings were read and reported before repair;
see [the first consultation](reviews/phase-10d-preset-runtime-design-review.txt)
and [the focused consultation](reviews/phase-10d-preset-runtime-design-focused-review.txt).
The implementation now checks destination mappings, unchanged imported typed
instrument values, semantic node/graph refusal predicates, and the complete
normalized disposition list. The fresh host supplies explicit seed 42 as well
as tuning, glide, tempo, unity master, stereo rate and one A4 note. Host/resource,
copy, budget and unexpected compiler errors fail rather than become exclusions.

All 68 initial corpus outcomes are first-refusal exclusions of this bounded
compiler. The same-route native Sampler control compiles three authored nodes
and renders audible finite audio. This does not establish that the 68 native
packages are inherently unplayable or that V1 performance parity holds. The
five new negative controls pass. Independent uncommitted review, affected
Clippy/architecture controls and documentation verification are pending. All 12
template runtime hosts and the remaining full Phase 10D scope stay open.


The [independent uncommitted runtime review](reviews/phase-10d-preset-runtime-uncommitted-review.txt)
finds no blocking defect. It confirms all 68 first refusals are source-side
conditions under the explicit host and that both consultation repairs hold. The
module comment is corrected to describe actual package/runtime controls while
keeping ZIP, V1 sound parity, production runtime and template hosts open.
The other diff hunk in `sampler_runtime_bridge.rs` belongs to the earlier
[rate-bank review](reviews/phase-10d-rate-bank-review.txt): the over-budget
additional-profile expectation follows explicit native rate conversion and is
not introduced or requalified by this runtime-probe scope. Nothing is staged.
The review notes two nonblocking coverage gaps: node disposition remapping has
no compiled corpus witness yet, and the collision control exercises the mapping
helper rather than the whole compiler/refusal route. Unknown node mappings fail
loudly; neither gap permits a host fault to be accepted as a corpus exclusion.

All six headless application builtin controls, all 243 runtime-bridge controls
with `mixed-source-rehearsal`, model and headless application all-target Clippy,
the evidence gate and 52 documentation-checker tests pass without warnings.
The one input-dependent runtime probe is explicitly invoked successfully by the
application test. The architecture suite is still running its eight-way Serde
feature matrix; no completed matrix or full repository gate is claimed here.


An isolated mutation replaces only the copied-owner helper's destination mapping
with the original source closure. The real same-kind/ordinal collision control
fails at its intended foreign-Delay ownership assertion. The isolated file is
restored byte-for-byte in `finally`; primary runtime Rust is untouched. This
proves the helper control distinguishes source membership from destination
ownership, without claiming full compiler-route mutation coverage. The primary
Serde matrix continues against its frozen model sources. Further template host
preparation uses `/home/per/.cache/pertylizer-10d-template-runtime-source`, a
separate snapshot of the primary worktree, so it cannot change that matrix's
inputs. Nothing from this new isolated scope has been integrated into primary.


The isolated all-12 constructor test also captures the actual native template
packages for host design, while retaining all existing validation, report and
round-trip assertions. Its temporary artifact writer is removed in `finally`.
Only a reusable `converted_programmatic_templates` helper remains as a future
isolated test refactor. The primary application file is not replaced by that
snapshot. A candidate per-template runtime method in the isolated worktree now
pins actual package-local IDs, explicit Patch/Channel roles, all three effect
orders, caller output choices and utility wiring. An independent design
consultation is running before runtime implementation: the unresolved issue is
attribution of a destination-graph two-target refusal to two copied Envelope
nodes, with a same-host native one-Envelope positive control. No template runtime
qualification is claimed from the package inspection or this candidate frame.


## Actual native template runtime qualification

The all-12 template method, probe, closed test transport, exact inventory and
application consumer are integrated into primary after the original 21-test
architecture suite completed successfully (2,876.64 seconds), including its
eight-way Serde feature matrix. The selected matrix targets and their model
library/consumer source closure are unchanged by this test-helper integration.
The changed source-inventory/caller guards receive focused reruns in primary.
No complete repository gate or Phase 10D exit is claimed by that reuse.

The [template runtime method](phase-10d-template-runtime-method.md) declares every
Patch/Channel role, effect order, endpoint and utility connection. Native hosts
start with the actual fresh 12-TET root, seed 42 and unity master; imported host
instrument defaults explicitly follow the destination. Native controls retain
exact asset leases. Source template nodes, internal edges, groups/interfaces and
positions are compared with the real insertion baseline after wiring, note
creation, compilation and the Matrix counterfactual.

The [initial design consultation](reviews/phase-10d-template-runtime-design-review.txt)
found an unclassified Envelope-to-Filter CV edge and host-only audio that did not
prove LFO influence. Findings were read and reported before repair. The closed
copied-edge predicate and supported native Filter/Envelope/Amplifier control,
exact host Matrix IR checks, and paired real-Core rendering resolve them;
[the focused consultation](reviews/phase-10d-template-runtime-design-focused-review.txt)
reports no remaining method defect. The graph-owned two-target refusal is
explicitly conditional on binding both copied Envelopes, with no active host
Envelope allowed to contribute.

The [uncommitted review](reviews/phase-10d-template-runtime-uncommitted-review.txt)
found one missing implementation check: an earlier compiler refusal could hide
an output whose kind/port contradicted the declared table. Every endpoint and
chain kind/order is now checked before host creation, from fixed expected policy
rather than inferred actual kinds. The real Basic Synth Voice package supplies
wrong-kind and nonexistent-port controls. The
[focused binding reread](reviews/phase-10d-template-runtime-binding-focused-review.txt)
resolves the defect and finds no remaining problem.

Actual outcomes are three compiled packages and nine named first refusals.
Vibrato LFO and Slow Modulation each lower one copied node plus four host nodes,
render 8,128 post-latency stereo frames, and change actual audio versus the same
host with zero Matrix amount. Observed maximum differences are 0.01686645 and
0.0016462654, above the 0.000001 threshold. AM Synthesis lowers two copied nodes,
renders silent audio and reports both oscillators as inert; the RingMod/cable
omission remains explicit. The other outcomes pin four oscillator fields,
Chorus/EQ effect kinds, Delay mode, the copied Filter Sweep edge and Dual
Envelope's binding-conditional two-target refusal. These results qualify this
bounded development host; they do not establish V1 sound parity or production
runtime support. All five native host controls compile and render audible audio.

The application receipt exposed a real raw-number replay problem in internally
tagged transport enums. External tagging now preserves the native BipolarAmount
and its exact decimal rejection, without a native format or production API
change. The regression rejects an exact token above one, missing amount and
unknown influence field. The parent verifies finite observations and the actual
Matrix influence threshold in addition to the exact scope inventory. Peaks and
observed differences remain measurements rather than golden audio. An isolated
mutation renders the modulated program on both comparison arms and fails at the
intended zero-difference assertion; the source is restored exactly.

In the isolated final source, all eight application builtin/receipt controls,
model and application Clippy, all 243 mixed-source runtime-bridge controls (two
input-dependent probes ignored there but explicitly executed by the application),
the evidence gate and 52 documentation-checker tests pass. The three changed
nonshipping boundary guards pass. After the binding repair the eight application
controls and model Clippy pass again. Affected primary integration checks are
running. All remaining archive/recovery approvals, application/physical custody,
standalone sampler capture and full Phase 10D requirements remain open. No
manifest, lockfile, shipping edge, native format, staging or commit is changed.


Primary integration checks are complete: all eight application controls pass,
both model/application Clippy commands are clean, and all three affected
nonshipping boundary checks pass. The fast documentation gate and diff check
also pass. The integrated Rust and inventory files are byte-identical to the
independently reviewed isolated versions. The earlier completed 21-test boundary
run is retained only for its unchanged Serde/consumer scope; no whole-repository
gate or phase exit is inferred from component checks. No verification process
from this runtime scope remains active. The next independent work item is the
explicit standalone Sampler resource/capture stage, currently a named refusal
rather than a fabricated source-project or empty-sampler success.


## Standalone Sampler capture and declared export context

The [capture frame](phase-10d-standalone-sampler-capture-work.md) now has an actual
StandaloneSamplerCapture implementation. It owns separate immutable captures
for the exact standalone primary and an explicitly caller-selected V1 project-
bundle library export. It re-admits the export's real bytes in original order
under the remaining shared budgets, preserving aliases, independent versions,
and coordinate/binding custody. The new byte decoder checks source byte/manifest
limits before allocating text. The library producer explicitly refuses the
standalone capture; only the declared export may feed its bundle laws and map
preparation. No standalone source is wrapped in a fabricated project or assigned
its export's project defaults.

The [initial consultation](reviews/phase-10d-standalone-sampler-capture-design-review.txt)
blocked a loose standalone inventory whose missing-resource law had no V1 source
authority. Findings were read and reported before discarding that draft. The
[focused consultation](reviews/phase-10d-standalone-sampler-capture-design-focused-review.txt)
accepts the separate declared-export law: resource absence is relative to that
export and is no claim about an original/live session. Its factual correction
(Patch.version is author data; GroupTemplate has no version) is applied. The
[final uncommitted review](reviews/phase-10d-standalone-sampler-capture-uncommitted-review.txt)
finds no source-authority/budget safety hole; its only blocker was a false plan
claim of whole-export preflight. The plan now accurately states member-count
precheck plus bounded per-member admission, with no code or threshold change.
That documentation-only repair uses author self-audit and affected doc checks.

Six new tests exercise actual WAV/metadata/map preparation, both root kinds,
exact source bytes/lexemes and export ordinals, independent versions, neutral
primary naming, missing/aliased exports, context separation and exact/one-below
shared limits. A budget-bypass mutation fails the intended member-count control
and is restored exactly in the isolated tree. Primary passes all 1,900 model
tests across 105 mixed-source suites (four ignored), model all-target Clippy,
the evidence gate and 52 doc-checker tests. The unchanged project source/library
controls and standalone report/source guards pass. An application builtin
regression is running. No complete repository gate, staging or commit is claimed.

This does not finish standalone Sampler conversion. The subsequent node stage
now joins standalone coordinates and the distinct export-bound resources;
package resource closure and captured reporting must preserve that distinction.
Current MissingSamplerResources and StandaloneCaptureRequired refusals remain.
The additional captured-report contract must be framed concretely without
silently changing standalone report V1 or claiming original-session equivalence.
All archive/recovery/application/custody/full-phase requirements stay open.


The final application regression also passes all eight builtin/receipt controls,
including the explicit all-68 preset and all-12 template runtime probes. No
verification process from the capture stage remains active. This stage changes
production source-capture/library code in the Serde matrix's dependency closure;
the earlier matrix receipt is therefore not current evidence for these changes.
The full risk-selected repository/feature/MSRV gate remains required before
commit or phase exit. Scoped component checks do not replace it.


## Standalone Sampler node replay

The [node frame](phase-10d-standalone-sampler-node-work.md) now has a dedicated
StandaloneSamplerGraph and StandaloneSamplerNodeTrace. Nodes replay actual
standalone parameters while resource lookup stays bound to the exact declared
export. The graph and node IDs are minted in the resources' live batch after
checking batch identity, namespace and authority generation. No arbitrary raw
target is admitted. The shared kernel preserves Root/ModGrid source laws, and
standalone replay makes no project hydration claim. Dedicated trace ownership
and explicit guards keep it out of the existing project report policies.

The [final artifact review](reviews/phase-10d-standalone-sampler-node-uncommitted-review.txt)
confirms the design allocation blocker is repaired and finds no blocking code
defect. Its stale-documentation and coverage findings were read and reported
before repair. Seven new integration tests and 16 existing Sampler resource
controls pass. The mixed-source model regression passes 1,907 tests across 106
suites with four ignored; all-target model Clippy, evidence, 52 documentation
checker tests, format and diff checks pass. All three supplemental direct guards and the seven amended
metadata/unknown-key integration controls pass after that review.

The next [resource projection frame](phase-10d-standalone-sampler-projection-work.md)
requires exact final-node resources, excluding overwritten-only maps while
retaining their immutable trace history. Complete graph/package conversion,
captured standalone reporting, runtime/lifetime qualification and every open
archive/recovery/application requirement remain pending. The core/full
repository gates remain required before commit or phase acceptance. No staging
or commit is performed.


## Standalone Sampler exact final-node resources

The [projection](phase-10d-standalone-sampler-projection-work.md) now selects
only supplied final nodes' maps, their zone samples and the exact immutable
PCM/original asset leases. It checks live batch/capture/library/graph identity,
trace agreement and repeated source paths before returning native resources.
Overwritten-only selections stay in immutable history without becoming package
members. Distinct sample entities sharing canonical PCM retain their identities.

Eleven integration controls and three direct guards pass. A real native
bare-patch fixture admits the projected closure, rejects the full unused library
and retains PCM after all conversion inputs are dropped. This is a native
fixture assembled from replayed nodes, not a complete source graph constructor.
The [independent review](reviews/phase-10d-standalone-sampler-projection-uncommitted-review.txt)
finds no blocking code defect; its contradictory status wording was reported
and corrected without changing method or code. The model regression passes
1,914 tests across 106 suites (four ignored), evidence and 52 documentation
tests pass. The final all-target model Clippy and all eight application builtin controls
pass, including both complete corpus runtime probes. Documentation, format and
diff checks pass after the status repair. No projection-stage check remains
active. Complete standalone graph/package conversion, captured reporting, runtime and
all other open Phase 10D requirements remain required. No commit or phase
acceptance is claimed.


## Standalone Sampler graph integration

The [graph frame](phase-10d-standalone-sampler-graph-work.md) adds real captured
Patch and GroupTemplate graph entry points, same-batch graph/node identity and
exact projection from retained node traces. The independent design consultation
found an overbroad report-completeness claim, which was reported before repair:
trace emission can poison a builder, but a caller can skip traces in a manual
plain builder. Complete captured-producer/report construction remains required.
The frame now states that boundary accurately and records reserved monotonic
graph IDs on an omitted outcome. Final artifact review must reread the repair.


The captured graph entry points are now implemented. The [final review](reviews/phase-10d-standalone-sampler-graph-uncommitted-review.txt)
finds no blocking defect and confirms the repaired trace-emission boundary.
All 15 standalone graph/node/resource tests, 25 existing graph controls,
16 project Sampler controls and four direct guards pass. All-target model
Clippy, evidence, 52 documentation-checker tests, format and diff checks pass.
Before-mint source/catalogue ordering is independently read in the code; the
by-value failure tests observe refusal without observing a dropped batch's
private counter. Actual instrument/template native fixtures validate, encode,
decode and preserve semantic digests. They are caller-authored fixture bodies,
not complete source package/report producers. The final model regression passes 1,919 tests across 106 suites (four ignored);
all eight application builtin controls pass, including both complete corpus
runtime probes. Full core/repository gates and phase acceptance remain open.

The next [captured producer/report proposal](phase-10d-standalone-sampler-report-work.md)
is under independent design consultation. It proposes an explicitly selected
additional standalone report version, separate capture scopes, final-only native
resource bindings, complete historical source observations, explicit unused
resource dispositions and mandatory producer/source coverage. It is not yet
implemented or accepted and changes no current writer or format.


The captured-report design consultation found three holes: ambiguous compound
coverage, unsafe unused constructor-anchor omissions and an undefined export
project disposition. Findings were reported before replacing broad row coverage
with explicit leaf/subtree rules, real metadata-record provenance and a typed
export-project exclusion. The focused reread accepts the latter two repairs and
finds missing issuer cases for metadata identity/dependency failures and known
ignored compound fields; those findings were reported before completing the
issuer categories and bounded per-leaf fallback. The next artifact read must
verify the repaired frame and the new leaf/provenance foundations. No additional
report writer, codec or complete producer is enabled yet.


The captured-report [artifact review](reviews/phase-10d-standalone-sampler-report-foundation-uncommitted-review.txt)
finds no blocking defect in the repaired contract or its source foundations.
Borrowed JSON-leaf enumeration preserves raw number text and empty containers
without another parser or index allocation. LibraryTrace now keeps actual
selected metadata-record coordinates for staged samples, separate from root
constructor anchors; duplicates/positional records and equal-byte foreign
captures are tested. Failed/undeclared-resource source-ID proofs remain part
of the unimplemented coverage ledger, and are not claimed by this native-ID
table. All 58 scoped controls and all-target model Clippy pass; evidence,
52 documentation tests, format and diff checks also pass. The final model
regression passes 1,921 tests across 106 suites (four ignored), and all eight
application builtin controls pass, including both full corpus runtime probes. The captured report writer and complete producer
remain unimplemented; no old report/native format or shipping edge is changed.


## Captured standalone producer implementation under qualification

The additional captured Patch/GroupTemplate producers and report version 2 are
now implemented, together with exact final resource projection, scoped source
inventories, reference history, export-project/unused-resource dispositions
and mandatory private stage/leaf coverage. Metadata resource-failure records
carry a separate census-owned source-ID/coordinate witness; library constructor
anchors grant no source coverage. Six end-to-end controls and two private fault
controls pass, and all-target model Clippy passes. These results supersede the
prior historical statement that the codec/producer were unimplemented. The
[producer frame](phase-10d-standalone-sampler-report-work.md) records the current
qualification boundary. Actual builtin corpus checks, independent final review,
broad regression and affected evidence/documentation gates remain pending.
The earlier 1,921-test regression predates this implementation. Full Phase 10D,
archive/recovery/application approvals and repository qualification remain open.


## Captured standalone producer/report scoped qualification

The complete captured Patch/GroupTemplate producers and additional standalone
report version 2 are implemented and independently reviewed. The implementation
read found ambient subtree authority, insufficient unused-record binding,
duplicate rows, scalar-tag loss and uncovered compound rejections. Findings
were reported before replacing ordinary subtree authority with bounded explicit
per-leaf rows, binding unused evidence to the actual library census and source
record ID/namespace, and issuing captured-only losses at real invalid fields.
The focused reread then caught missing positional Sampler parameters masking
retained module fields and duplicate Matrix/tag losses. Those findings were
reported before repair; the [final focused read](reviews/phase-10d-standalone-sampler-report-anchor-focused-review.txt)
resolves all three without a new defect. The [producer frame](phase-10d-standalone-sampler-report-work.md)
records the full review chain and qualified boundary.

All 78 scoped integration controls, five direct report fault controls and the
metadata dependency ID/scope control pass. All-target mixed-source model Clippy
is clean. Final mixed-source regression passes 1,933 tests across 106 suites
(four ignored); all nine application builtin controls pass, including new
captured construction for all 68 actual presets and 12 templates. The existing
runtime probes continue to exercise the original plain corpus packages; the
captured corpus is construction/codec/report evidence. The two full repository
gate attempts were interrupted for review repairs and are not final full-gate
results. Full core/repository verification remains due before commit/phase exit.
No shipping edge or existing native/report writer is switched. Full Phase 10D,
archive/recovery/application approvals and the remaining original work stay open.


## Captured standalone Sampler packages through actual native runtime hosts

The [runtime method](phase-10d-captured-sampler-runtime-method.md) now exercises
both complete captured producers through native JSON/manifest reopening,
independent asset-byte reconstruction, actual native import/insertion and the
existing Core renderer. The [initial read](reviews/phase-10d-captured-sampler-runtime-review.txt)
confirmed PCM causality and both host routes but blocked shared asset leases
being mistaken for independent reopening and missing report version/scope
assertions. Findings were reported before creating fresh validated asset objects,
checking byte/digest equality and distinct allocations, and asserting report
version 2, separate captures/inventories/rows and exact reference history.
The [focused read](reviews/phase-10d-captured-sampler-runtime-focused-review.txt)
resolves the findings without a remaining blocker. The existing rate-bank
expectation is attributed to its earlier reviewed scope, not this fixture.

Both source kinds compile successfully with two imported authored nodes; named
exclusions fail the control. Changing only an unused overwritten WAV leaves
native package bytes and audio metrics identical, and a direct reference yields
the same native package. Changing selected PCM changes the measured peak from
0.2 to 0.1 at 192 post-latency stereo frames for both kinds. Original local
capture/package handles are dropped before rendering the independently reopened
package; the immutable diagnostic report deliberately retains its source pair.
This is one resource-bearing fixture, not every sampler profile or additional
builtin-corpus runtime coverage. Final mixed-source regression passes 1,934
tests across 106 suites (four ignored); all nine application builtin controls,
all-target mixed-source model Clippy, evidence and 52 documentation tests pass.
Full core/repository verification remains due before commit/phase exit. No
production dependency, format, manifest or feature is changed; full Phase 10D
and its remaining original requirements/approvals remain open.


## Canonical builtin tuning definitions

The [builtin tuning work](phase-10d-builtin-tuning-work.md) adds an explicit
TuningDefinition::from_builtin constructor for all five shared presets: 12-TET,
Just Intonation, Pythagorean, 19-TET and 31-TET. Equal temperaments use authored
cents; the two ratio scales retain exact rational degrees and C-relative mapping
with A4 at 440 Hz. Caller-owned tuning/mapping IDs use existing validation. No
prepared table or new serialized variant is introduced, and the existing fresh
root remains byte-identical. This is canonical construction, not a new V1
project tuning importer or product UI handler.

The [independent review](reviews/phase-10d-builtin-tuning-review.txt) finds no
blocking defect and confirms the interval/mapping formulas and actual playback
route. Fifteen tuning tests pass, including all 128 keys for every preset,
ordinary serde round trips, exact fresh-default equality and overlapping-ID
refusal. The Core control reopens each complete native envelope with preserved
IDs/digest/assets, checks every prepared pitch, and renders distinct audible
key-60 output for all five definitions. Final mixed-source regression passes
1,937 tests across 106 suites (four ignored); all nine application builtin
controls, all-target mixed-source model Clippy, evidence and 52 documentation
tests pass. Full core/repository gates remain due before commit/phase exit.
No format, manifest, feature or shipping dependency changes; full Phase 10D
and the remaining archive/recovery/application work and approvals stay open.


## Native sampler direction, loop and interpolation controls under qualification

The [playback frame](phase-10d-sampler-playback-work.md) adds native-envelope
round trips and exact authored-PCM controls for Forward/Reverse, crops, offsets,
Sustain/Loop release and named unsupported profiles. The initial independent
read confirms the integer-position goldens and 512-frame law, but catches a
missing interpolation-neighbor falsifier: integral positions hide a wrong
second read point. Findings were reported before adding exact half-frame crop
and loop controls in both directions. A focused reread and affected checks
remain required. No Core algorithm, manifest, format or shipping edge changes;
full Phase 10D and its remaining original requirements stay open.


## Native sampler playback controls qualified within their declared scope

The [playback frame](phase-10d-sampler-playback-work.md) now has five passing
controls over 18 supported profiles and three typed/named editing-only refusals.
The [focused independent read](reviews/phase-10d-sampler-playback-focused-review.txt)
resolves the interpolation-neighbor hole and confirms that both crop-end clamp
and loop-end wrap regressions fail the added fractional-position goldens in
Forward and Reverse. Native round trips preserve authored intent; execution
keeps canonical digest and asset bytes unchanged. OneShot, Sustain, exclusive
crops, offsets, prefix/suffix loop order and the full 512-frame loop release are
checked against explicit PCM/index/blend sequences. PingPong, missing loop
region and nonzero crossfade keep their values and refuse by their actual cause.
The existing short render wrapper stays unchanged in behavior; long controls
respect the host callback maximum.

This qualifies identical-rate sampler laws through the existing resource-bank/
direct Core conformance route. It does not claim whole-project/product handlers
or a new differing-rate preparation proof. Final mixed-source regression passes
1,942 tests across 106 suites (four ignored); all nine application builtin
controls, all-target mixed-source model Clippy, evidence and 52 documentation
tests pass. No production algorithm or format/dependency/feature changes. Full
core/repository verification remains due before commit/phase exit. Full Phase
10D, archive/recovery/application work and their remaining approvals stay open.

## Production integration dependency request and current-source census

The remaining-work audit found that the protected-open frame still described
its initial proposed state even though later receipts record the implemented
`ProjectFileRoot`, managed import and protected native replacement. Its status
and links now distinguish that model/runtime qualification from still-missing
production archive/platform/application handlers. The existing replacement
implementation is retained; it is not rebuilt from the stale frame.

The [application-to-model dependency proposal](phase-10d-application-model-dependency-proposal.md)
now supplies an exact unapplied manifest/boundary patch and consumer ownership
plan. It requests moving the existing model development edge to an unconditional
normal edge, preserving renderer-oracle boundaries and the existing source
inventory until actual production consumers are reviewed. `git apply --check`
passes. Independent read is pending; no dependency approval, implementation or
product qualification is inferred. The archive dependency and native recovery
publication/format requests remain separately pending.

The fast documentation gate and all fifty-two checker unit tests pass after
preparing the proposal. Final checks after review repairs remain due. The latest
mixed-source runtime/model and builtin results remain the scoped results in the
preceding checkpoint; this documentation work does not rerun or broaden them.

The [independent dependency read](reviews/phase-10d-application-model-dependency-review.txt)
accepts the exact request without a blocker and finds three fillable precision
issues. Findings were read and reported before repair. The proposal now states
the lexical inventory's indirect-include limitation, names the intended service/
adapter trees and requires unexplained external package/feature deltas to stop
acceptance. A locked current headless inverse graph confirms getrandom 0.3.4
already ships through tempfile; the proposed explicit std feature effect remains
within the requested approval scope. The exact patch remains unapplied.

The [current-source backend read](reviews/phase-10d-protected-open-backend-readiness-review.txt)
then identifies a genuine reservation-time admission gap and five factual host
clarifications. Findings were read and reported before repair. The
[runtime reservation work](phase-10d-runtime-reservation-work.md) records the
typed grant/refusal/error distinction, charged diagnostics, actual current
ticket/token bookkeeping and native-open compiler/activation budget controls.
The protected-open frame now distinguishes post-mint preparation from actual
retirement and states continuous successor callback fencing, discarded abort
output and explicit trusted custody. No shipping edge or serialized meaning is
changed. Independent final-artifact review is running; no acceptance is inferred.

The first broad repaired-model run passes 1,943 tests across 106 suites (four
ignored), before the final infrastructure-classification control. The refreshed
full native runtime target then passes 252 controls (two ignored), including
that control and actual nonzero incumbent PCM before retirement in both budget
cases. The last code self-audit restricts editing-only quote outcomes to typed
byte/program/slot denials; other quote or infrastructure errors stay fallible.
Those affected checks do not stand in for final core/repository delivery gates.

The [runtime repair review](reviews/phase-10d-runtime-reservation-review.txt)
confirms the original opening falsifiers and coordinator bookkeeping, and blocks
acceptance on broad State-error classification and missing within-instance old
audio evidence. Findings were read and reported before the next repairs. The
typed-only classification self-audit is now backed by both infrastructure error
controls and an actual successor PCM-profile misconfiguration refusal that
retains old clean file authority, audible native PCM and staged owner custody.
A separate actual running native quote-denial control leaves exactly the
mandatory diagnostic/confirmation quote available, checks the edited failure
and unchanged old audio, then successfully retries after pressure release.

All 253 native runtime controls pass (two ignored), and the final broad model
regression passes 1,945 tests across 106 suites (four ignored). It includes both
new controls. Mixed-source all-target model Clippy, the fast documentation gate,
all fifty-two checker units, formatting and whitespace checks pass. The evidence
gate also passed for this repair; later changes were private classification and
conformance controls outside the simulator closure. The
[focused independent reread](reviews/phase-10d-runtime-reservation-focused-review.txt)
closes both findings without remaining defects and confirms the original native
opening budget falsifiers. Its nonblocking old-count note is already resolved
in the current repair frame. This accepts the declared runtime reservation repair
only. Nothing is staged or committed; no original 10D exit or current
complete-repository gate is claimed.

## Named asset closure and ZIP membership diagnostics

The current-source asset audit confirms that ADR-0017 selects embedded source
assets and inert provenance, rather than external-path relinking. Existing
exclusive collection, lease/history/job retention and explicit portable-image
redaction retain their scope. It identifies a different remaining exit gap:
the unit AssetClosure error and ZIP count mismatch refuse correctly but omit
the known offending asset ID/path.

The [named diagnostic work](phase-10d-asset-diagnostics-work.md) records the
falsifier and implementation. Shared model closure checks now return typed
asset/relation diagnostics, with deterministic missing-before-extra priority,
without changing accepted sets or serialized contracts. The existing native
archive host preserves physical layout validation, reuses its directory storage
as a sorted name index and names missing/undeclared members before asset decode.
All 38 model format/read/standalone controls pass. The archive target, broader
checks and an independent uncommitted read are running; no qualification beyond
the executed scoped controls or production file support is inferred.

The [independent named-asset read](reviews/phase-10d-asset-diagnostics-review.txt)
reports no blocking defects and confirms the set-equality acceptance law,
manifest-path binary-search ordering, retained physical validation and refusal
before payload decoding. Its nonblocking test-truthfulness finding was read and
reported before repair: the bank control now names/pins the smallest unexpected
asset ID, rather than claiming to prove insertion-order independence that the
bank already guarantees. The redundant equivalent-bank run is removed. Other
observations remain explicit scope limits in the frame; no production boundary
changes after review.

All 25 native archive controls and all 38 focused model format/read/standalone
controls pass. The fresh broad mixed-source model regression passes 1,947 tests
across 106 suites (four ignored), including the renamed minimum-ID control.
Mixed-source all-target model Clippy, headless archive-target Clippy, fast docs
and all fifty-two documentation checker units pass. Affected final control and
mechanical checks follow the author-audit repair; none of these results is the
full core/repository delivery gate or original Phase 10D exit. All three pending
format/dependency approval requests remain unapplied, and nothing is staged or
committed.

## Whole inventory construction and original-exit audit

The [requirement audit](phase-10d-exit-audit.md) now maps every original work and
exit bullet, its component evidence and open proof, plus all 32 delivery commands
copied from AGENTS.md. It closes no phase checkbox. The earlier complete-gate
receipts predate current source; the later failed/stopped prefixes remain so.

The actual inventory has 28 projects, not just the 17 previously exercised plain
JSON examples: 27 JSON inputs across both roots and echoing.ptz.zip. The
[new corpus construction control](phase-10d-corpus-audit-work.md) passes every
original file hash through complete conversion/validation, retains its exact
source/report capture, rebuilds fresh canonical bytes and verifies document,
semantic digest, report binding and byte-identical envelope re-encoding. Both
corpus controls pass; the ZIP produces 18 assets. This does not prove complete
source-field disposition or an empty unexplained-loss set; those remain explicit
original exit requirements.

The audit reproduced a current crate-boundary failure on the already-used
captured_builtin_conversion.rs helper. Its exact dev-only registration and sole
include site are now pinned, together with the full-corpus helper's new model
use. The feature matrix also had stale sample_library and source_capture counts;
both added negative/inventory controls are now registered by name, with actual
counts fourteen and seven. Normal/build dependency prohibitions remain in place.

All nine actual builtin controls pass on the current source, including both
native package/runtime probe families. Headless native_project_parameters
Clippy, the repaired single consumer-boundary control, formatting and the fast
documentation gate with fifty-two unit controls pass. The first full boundary
rerun passes twenty controls and fails at the still-stale source_capture count;
that newly exposed registration is repaired and the refreshed full run is live.

The [independent audit read](reviews/phase-10d-corpus-audit-review.txt) accepts
corpus construction, include constraints and the complete requirement/command
mapping. It blocks on the exposed source_capture drift and stale present-tense
descriptions of initial findings. Findings were read and reported before repair;
the frame now records historical findings and their actual fixes. The
[focused reread](reviews/phase-10d-corpus-audit-focused-review.txt) closes both
source/document findings, conditional on the refreshed full run actually ending
with all twenty-one boundary controls passing. That runtime check remains live;
no completed matrix result is inferred. No shipping dependency, native format
meaning, commit or original phase exit is applied or claimed.

The next authorized source-disposition scope has a concrete
[complete-project coverage frame](phase-10d-project-coverage-work.md). It proposes
private source-owned origin/stage accounting and actual leaf/member coverage in
the complete producer, preserving generic component-report scopes and existing
wire tags. Constructor/default anchors and Unqualified notices cannot stand in
for interpreted source, and generic ancestor rows grant no descendant coverage.
The initial independent design consultation found the method implementable
with conditions. The first focused reread then exposed a false P5 premise:
co-located omission/normalization rows deliberately retain both original-value
loss and native fallback, or script-knob intent and ignored source execution.
The findings were read and reported before repair. The amended frame preserves
those pairs, limits whole-value expansion to an actual interpreter omission,
and correctly identifies the public model admission API rather than a shipping
application path. A fresh amendment read is running. The primary-root guard,
positive per-operation ownership, origin-based eligibility and no-exported-V5-
completeness boundary remain. No contract or shipping edge is changed.

Implementation is isolated at
/home/per/.cache/pertylizer-10d-coverage-85t_36s_; its path is also retained in
/tmp/pertylizer-10d-coverage-worktree-path. The snapshot copies tracked and
untracked source under crates/third_party and the Cargo inputs, excluding target
and .codex. The main repository's still-live feature matrix retains unchanged
Rust inputs. The first isolated compile hit the /tmp disk quota; relocating the
snapshot to the ordinary disk resolved it. The model check passes there, and
six private gate fault controls pass. The real complete-producer probe is now
running; its emitter migration and full corpus are not yet qualified. These
isolated results do not update the main repository's model test totals or phase
exit. No isolated Rust patch has been applied to the main worktree.


## Complete-project coverage operation repair

The amendment design read found that merely asking interpreters to omit whole
values left the existing expand-every-Omitted operation available as a shortcut.
It also identified intrinsic decoded/resource evidence ownership and review/API
reach precision gaps. Findings were read and reported before repair. The
[coverage frame](phase-10d-project-coverage-work.md) now separates direct source
recording from explicit whole-value omission; action tags and reasons cannot
select expansion. Its fresh operation read closes the substantive findings; the
remaining history-only finding is repaired by author self-audit.

The isolated implementation passes eight private gate controls and one actual
complete-producer negative control, exercised under both V1 versions. A direct
execution omission on a compound cannot cover unreported children. An original
value omission plus native absence remains admissible. The root trace keeps
creation anchors distinct from source rows and whole-value decisions. The rich
producer/corpus emitter migration and caller inventory are still due; no root
Rust patch, phase acceptance or main-worktree test-total update is claimed.


The isolated checkpoint now passes nine private gate controls (including its
conservative lexical whole-value reference inventory), the actual complete-
producer fault control under both source versions, seven existing global-
controls tests, and model-library Clippy without warnings. Global scalar traces
classify actual input separately from absent/default anchors. The rich producer
probe first advanced from active_instrument_id to global/glide_time, and after
that repair now correctly refuses global/master_effects/0/parameters. That
empty source object is not covered by creation/default anchors. Its parameter
interpreter still needs an honest source-default disposition; no report-contract
approval is inferred or bypassed. The main feature matrix remains live with
unchanged root Rust inputs, observed in the final three-feature combination.


## Boundary matrix terminal result

The original refreshed boundary session 92123 completed with exit zero and
[all 21 controls passing](reviews/phase-10d-boundary-matrix-result.txt) in
2879.29 seconds. Its JSON union case completed all eight combinations with the
registered 14 sample-library and seven source-capture controls. The main Rust
snapshot remained unchanged throughout; coverage implementation stayed in the
isolated source tree. This satisfies the independent corpus-audit reread's
conditional runtime stopping rule. It is neither G07 cargo test --workspace nor
the full final repository gate.


## Actual empty-parameter and global-effect source dispositions

The isolated ParameterTrace retains the decoded empty-map decision separately
from creation/default anchors. In complete mode it emits existing source-default
(or the existing unhosted native-default) policies at that actual source
container, targeting each concrete constructor field. The original anchors are
not promoted, and generic component reports retain their old row sets. The new
real-interpreter deletion control passes under both versions; all ten private
gate controls and eleven existing parameter-object tests pass.

Global effect list traces now retain explicit input presence separately from
missing-field anchors; carrier IDs are direct source rows and fully discarded
carrier/unknown values have an explicit private whole-value decision. All seven
existing global-effect tests pass, as does the real whole-producer negative
control after the change. Model all-target Clippy is clean in isolation after
copying existing inventory/fixture files omitted from the first snapshot.

The richer producer's opt-in test-only inventory exposes 203 remaining source
leaf gaps, starting at instruments/0/channel. Those control, timeline, note and
Mod Grid emitters are not yet migrated. The private gate/empty-map/global scope
is under a fresh independent implementation review, not phase acceptance. No
isolated Rust change is applied to the main worktree and no commit is made.


## Source-owner controls and scoped review repairs

The first private-gate implementation review reports no false completeness
grant, budget hole, unauthorized wire/dependency change or unsafe code. It
identifies a root code/frame mismatch, missing empty-global dispositions,
invalid-input default provenance, a weak empty-parameter fault and absent
required controls. Findings were read and reported before repair. The frame
now distinguishes direct scalar selection pairs from explicit full rejection
of an invalid compound selection. Invalid Song owners and parameter containers
retain actual source-owned whole-value decisions; empty globals retain their
own source-default rows. Generic component row sets are preserved.

The strengthened empty-map fault puts actual creation rows on the missing
container's exact coordinate. New controls exercise same-pointer foreign
members and a real parameter interpreter retaining a known sibling beside an
omitted unknown subtree. Twelve private gate tests and five actual producer
controls pass, including both V1 versions, real root anchors, actual focus pairs,
song:5, and empty/invalid globals and hosted parameter containers. Their focused
independent reread is still running; no final review acceptance is inferred.

Shared scalar Transfer rows now carry actual-field, default-anchor, project-only
child-projection or unproven provenance. The 22 partial pattern rows remain
explicitly unproven while their interpreters await migration. Mixer RGB values
have explicit project-only child rows. All 45 existing targeted tests pass, and
model all-target Clippy is clean. The richer producer still refuses, with 149
unadapted leaves rather than 203; the next address is
song/arrangement/0/gain. The full corpus and final core/repository gates remain
due. Source changes are still isolated; nothing is staged or committed.


## Arrangement and admitted-shape repair checkpoint (2026-11-09)

Nine existing arrangement controls pass after source-field/list provenance and
project-only rejection decisions are added. The rich producer's next refusal
moves to song/default_tempo with 135 uncovered source leaves, down from 149.
The earlier focused core reread confirms the first five repairs and reports no
false completeness grant, but identifies additional refusal shapes and missing
discriminating controls. Findings were read and reported before repair.

The actual root default-anchor fault is strengthened at an existing coordinate.
Shared scalar provenance now retains real input rejection separately from
creation, adding whole-value loss only in complete mode. Empty credit/Song
records, ordered key-range children, object/positional RGB and rejected metadata
contents are addressed. Eight actual producer controls pass, including the
first-source and broken focus fallbacks, missing/empty source pools and nested
owner omissions. Generic component row sets remain unchanged.

A real inactive Mod Grid Script map now has a direct execution-only diagnostic
beside its retained native request values. The new actual-interpreter two-way
control passes and distinguishes it from a false whole-map loss claim. This is
stronger than the earlier sibling-only parameter control, which is not counted
as closing that distinction. Input classification is retained from actual
parsing; source_ignored keeps its existing execution facet. The expanded focused
review and latest regression/Clippy run remain due. All Rust changes remain in
the isolated snapshot, with no staging or commit.


The extended shape/regression checkpoint passes 72 existing tests across seven
targets, twelve private gate controls, eight actual producer controls and the
real inactive-Script two-way control. Model all-target Clippy is clean. The rich
producer now reports 134 remaining leaf gaps, first at song/default_tempo; it
still returns no validated conversion. This is one fixture, not a full-corpus
source-loss conclusion. A fresh shape-focused independent read is live against
the latest controls, source shapes, Script execution facet, arrangement and
empty-pool changes. Nothing is staged, committed or applied from the isolated
source snapshot to the main Rust worktree.


## Isolated source coverage: transport, Mod Grid and sends

The [coverage checkpoint](phase-10d-project-coverage-work.md) records the actual
source/default and rejected-value emitter migration. The representative rich
fixture now has 29 uncovered leaves, down from the prior 134; it still refuses.
Thirteen complete-producer controls, twelve private gate controls and Model
all-target Clippy pass. Existing transport (12), Mod Grid (31) and sends (9)
targets pass. Invalid compound tag/pool inputs have actual rejection provenance;
focus/key-range/RGB controls now check the previously missing distinctions.
The scoped emitter read is running; broader affected-target regression is also
running. No isolated Rust changes have been promoted, and no 10D phase or final
exit criterion is closed by this checkpoint.


## Isolated emitter review and bounded repair checkpoint

The [emitter review](reviews/phase-10d-project-coverage-emitter-review.txt) returned
successfully, with no false completeness grants or false descendant loss found.
Its six refusal/control defects were reported before repair. RGB and unit-object
projections, actual rejected-value decisions, empty-record projections, actual
anchor faults, negative rejection controls and dispatcher-input inventory changes
are now implemented in the isolated copy. The [repair receipt](reviews/phase-10d-project-coverage-emitter-repair-tests.txt)
records 17 complete-producer controls, 13 private gate controls, 43 affected
existing tests and clean Model all-target Clippy. The rich probe still refuses
on 29 pattern/note leaves. Focused independent reread remains due; these are
uncommitted implementation results, not accepted phase-exit evidence.


## Isolated pattern and structural-source checkpoint

The representative whole-project fixture now passes its actual per-leaf source
coverage gate. Pattern rows retain source/default provenance, actual scalar
rejections and typed payload projections. Fully omitted data uses explicit
whole-value decisions; a collapsed empty expression retains its known default-
valued fields at native absence without claiming they were discarded. Corpus
failures led to concrete patch-settings and structural/effect-row repairs.

The [checkpoint receipt](reviews/phase-10d-project-coverage-pattern-tests.txt)
records 24 complete-producer controls, 13 private gate controls, 70 affected
existing tests and clean Model Clippy. The frozen 28-project inventory passes,
but the conversion loop only reaches four exact native round trips before a
real automation-point coverage refusal in Karu Sydän. Automation provenance,
independent reread, deferred caller controls and the full corpus remain open.
The implementation is still isolated and no original 10D exit requirement is
marked complete.


## Isolated conversion reaches the frozen 28-project corpus

All 28 inventoried projects now convert through the private complete-source gate
and exactly round-trip native data with retained reports. The ZIP example has
18 checked canonical assets. Automation input origin and target projections,
sidechain provenance, checked empty graph collections, logical Script defaults
and sampler object-reference members resolved the observed coverage refusals.
The earlier deferred Script/arrangement caller controls now execute through the
actual complete producer.

The [frozen checkpoint receipt](reviews/phase-10d-project-coverage-corpus-checkpoint-tests.txt)
records 1908 passing Model tests across 106 suites, four intentional ignored
experiments/probes, all 32 complete-producer controls, 13 private gate controls,
clean Model Clippy and formatting. Source hashes remain unchanged while the
[bounded final emitter read](reviews/phase-10d-project-coverage-final-emitter-review.txt)
runs. No Rust promotion or phase-exit acceptance is claimed. Runtime/source-law
qualification, product native handlers, durable recovery, format/dependency
approvals, example resave and complete delivery checks remain open.


## Source disposition repairs reviewed and promoted

The final emitter read's three findings are repaired and independently reread.
The additional builtin consumer exposed a whole-group-port omission gap, which
is repaired with exact child-loss expectations and preserved retained-port
checks. Its production and oracle rereads have no remaining blocking defect.
The [coverage work note](phase-10d-project-coverage-work.md) links the scoped
reviews and frozen receipts: 1911 Model tests, 35 complete-producer controls,
all 28 corpus projects, nine builtin controls, 251 application project controls
and clean affected Clippy/formatting checks.

The [promotion receipt](reviews/phase-10d-project-coverage-promotion.txt) records
70 guarded source copies into the main worktree. The required core gate is
running there; its first three commands passed and the workspace build is
recompiling Model. No phase requirement is closed by that partial gate, no
commit/staging occurred, and the pending native format/shipping dependency
proposals remain unapplied. All original product, durable recovery, source-law,
resave and final-delivery obligations remain part of 10D.


## Declared sampler resource inventory reviewed and promoted

The [resource work note](phase-10d-sample-map-inventory-work.md) records actual
native preparation/compilation for all 37 maps and nine zones from the 28 frozen
projects. Eighteen nonempty map/rate cases compile; one real unassigned Sampler
and 27 unused empty maps have separate named refusals. Nine actual source-rate
PCM comparisons, typed rates/assets, exact node binding counts and closed
transport rejection controls pass. All six targeted controls and affected Clippy
are clean. Initial classification/proof/archive/Serde findings were repaired,
read again and left no blocking defect in the declared scope.

Four reviewed test files are now promoted. The prior core run failed only at
an Engine worked-example doctest's linker SIGBUS; a separate workspace-doc run
passed with disk-backed TMPDIR, without establishing the crash cause. A fresh
full core gate is running for the combined promoted snapshot. No whole gate,
source-law universal, production open/save/recovery, pending format/dependency
proposal, or original phase exit is accepted, and no commit/staging occurred.


## Combined core failure and exact conformance registration repair

The combined report/resource core run terminated with exit 101 at command 7,
`cargo test --workspace`, after its six earlier commands passed. The failing
boundary control required the newly introduced sampler runtime probe to appear
in the exact project-oracle source list. The other 20 boundary controls passed.
The source file and sole `sampler_runtime_bridge.rs` caller are now registered;
normal/build dependency and literal reachability checks remain unchanged.
The targeted boundary control and formatting pass. The
[bounded independent read](reviews/phase-10d-resource-boundary-review.txt) found
no blocking defect. Earlier failed run logs remain intact. A fresh complete core
run is due after the pending source-law repair read; no whole gate or phase exit
is claimed.


## Initial source-law families reviewed and promoted

The [source-law work](phase-10d-source-law-work.md) covers eleven historical gap
paths in four families: category codes, colors, discarded allocation counters
and vestigial per-note track. All 39 complete-producer controls, Model all-target
Clippy and formatting pass in the isolated checkpoint. The first independent
read found the track ownership fixture lacked actual competing tracks; the
repaired fixture now has two bound instruments, two tracks, a placement and lane
3, and compares native document/digest plus output bindings and assets. The
focused repair read found no blocking defect. Two test paths are promoted with
frozen source hashes and backup. The existing address register remains unchanged.
The full source-law/capability audit, actual application/filesystem integration,
all pending contract/dependency approvals and original phase exit remain open.


## Promoted snapshot passes all core commands

The new [frozen core receipt](reviews/phase-10d-source-law-core-result.txt) records
19 sequential commands with exit zero and per-log hashes. It covers the reviewed
report/resource/first source-law promotions and the exact sampler source/caller
registration. Workspace tests, feature-specific runtime controls, Clippy and
documentation all passed. Earlier failed runs are preserved. The separate
isolated track-mode repair is not covered. This is not the complete 32-command
configuration/MSRV gate, original phase exit or production file integration.
No source format/dependency proposal was applied and nothing was staged/committed.


## Track-mode source-law failures repaired and promoted

Actual complete-producer controls exposed two report holes: valid tagged-unit
Polyphonic mode had no null-payload projection, and a discarded invalid track
had no explicit whole-owner/descendant loss. Both are repaired without changing
source semantics, native data or partial V4 report output. Three new controls
cover object/positional modes across both versions and all instance allocations,
invalid required mode with a retained sibling, and no winner for duplicate track
identities. The first reader accepted production changes but blocked an author
assertion for a nonexistent intermediate row; the leaf assertion is corrected
and the focused reread has no blocking defect.

All 42 complete controls, seven track controls, 11 track-set controls, 26 root
composition controls, six corpus controls and nine builtin controls pass with
clean Model all-target Clippy/formatting. The
[promotion receipt](reviews/phase-10d-track-mode-promotion.txt) records four guarded
copies and backups. The previous passing 19-command core snapshot excludes this
repair; current core delivery verification remains due. All original 10D product,
durable recovery, pending approvals, full source-law and exit obligations remain.


The post-promotion main controls also pass: 42 complete controls, clean Model
all-target Clippy and formatting, with all four frozen repair hashes matching.
Evidence/document checks and 52 checker controls pass. A fresh full core run is
now in progress under `/tmp/pertylizer-10d-track-mode-core-gate`; its receipt is
not yet accepted. Do not reuse the prior snapshot's passing result for this
changed code. No staging/commit or original phase-exit acceptance occurred.


## Whole-value source inventory failure found by full Model regression

Two actual complete-producer failures are repaired in the isolated tree:
discarded return owners and unknown instrument/patch subtrees now report their
whole-value loss and dependent leaves. All 44 complete controls, 27 existing
component controls, six actual corpus controls and clean Clippy/formatting pass;
the independent production read has no blocking defect.

The broader Model run then found the exact source-operation inventory mismatch
(385 passed, one failed). It exposed the earlier track_set registration missing
in main as well as the two new return/unknown references. A direct main unit
invocation independently reproduced the missing track_set entry. The ongoing
core attempt was [deliberately stopped](reviews/phase-10d-track-mode-core-stopped.txt)
after that proof; its six passing commands are not a core gate. The isolated
inventory now adds exactly track_set and return_set once each and increases
instruments from one to two. A focused inventory read and full Model rerun are
pending before any promotion. No production/schema/dependency approval or phase
exit is inferred.


## Return/unknown losses and exact operation registry reviewed and promoted

The focused inventory read found no blocking defect: exactly the three already
reviewed whole-value operations are registered without changing the scanner or
admitting a blanket retained-value operation. The complete isolated Model rerun
passed 1923 tests across 106 result suites with five ignored, zero failures and
clean Clippy/formatting. The earlier 44 complete, 27 component and six corpus
controls also pass. The [promotion receipt](reviews/phase-10d-owner-loss-promotion.txt)
records five guarded copied paths and backups. Current main core verification
remains due. No pending native format/shipping-edge proposal, staging, commit
or original 10D exit is accepted.


## Corrected combined report/registry snapshot passes all core commands

The new [core receipt](reviews/phase-10d-owner-loss-core-result.txt) records 19
sequential commands with exit zero and no diagnostic warnings/errors, with
per-log SHA256 values. It includes the promoted track/return/unknown report
repairs and exact source-operation registrations. Earlier failed/stopped runs
remain archived. The separate isolated instrument unit-payload repair is not
covered. The full 32-command configuration/MSRV gate, original phase exit,
product integration, durable recovery and all pending approvals remain open.
Nothing was staged/committed, and no shipping edge or native format was changed.


## Typed instrument unit payloads repaired, reviewed and promoted

A real complete-producer failure for valid `{"Polyphonic":null}` exposed an
unreported payload leaf in instrument allocation/stealing. The final fix reuses
the existing typed unit-variant path helper only for successfully decoded input;
it adds one checked projection and leaves rejected/defaulted values and partial
V4 output intact. Three new controls cover all nine variants, object/string
native-document equality, rejection/fallback and escaped source keys. The final
focused read has no blocking defect.

The [final receipt](reviews/phase-10d-instrument-unit-tests.txt) records 1926 full
Model tests across 106 result suites, five ignored, zero failures; clean Clippy/
formatting; the actual V1 source oracle and six corpus controls. Three guarded
paths are promoted with backups. Earlier 19-command passing core excludes this
repair; current core verification remains due. The three concrete approval
questions for application edge, archive edges and native format 3 are unanswered;
no dependent implementation or contract change is authorized by elapsed time.
All original 10D product/recovery/source-law and phase-exit obligations remain.


Post-promotion main verification passes all 47 complete controls, Model all-target
Clippy and formatting, plus evidence/docs and 52 checker controls. The three
frozen repair hashes match main. A new full core run is starting under
`/tmp/pertylizer-10d-instrument-unit-core-gate`; its terminal result remains open.
No further Rust inputs will change during that run. Application/archives/format
approval questions remain unanswered, and elapsed time grants no authorization.


## Instrument unit-payload repair passes all core commands

The [new core receipt](reviews/phase-10d-instrument-unit-core-result.txt) records
19 sequential commands with exit zero, clean diagnostics and per-log hashes.
It covers all promoted source/report/resource/operation-registry fixes, including
the shared typed instrument enum payload projection. The separate resampled PCM
reference harness remains isolated and excluded. That method has an independent
design read without blocker; its four observer controls, full mixed sampler
bridge and actual 28-project corpus pass, including comparisons of all 18
compiled images. Implementation review and default full Model regression remain
pending. The full original phase scope and three unanswered approval questions
remain unchanged; no format/dependency/staging/commit action occurred.


## Resampled canonical PCM witness repaired, reviewed and promoted

The [reference method](phase-10d-resampled-pcm-reference-method.md) now compares
all 18 actual compiled corpus images, including the nine resampled images, with
an independently structured integer phase/weighted-f64 reference and reviewed
rounding-cell bound. Source-grid/flat values retain exact bits. The first
implementation read found a false upper-length control; a correct-prefix plus
extra-frame mutation now reaches the independent length guard. A fifth control
exercises the arithmetic envelope and finite outer cells. The focused reread
has no blocker and independently counts the 28/18/9/9 metadata result.

Full default Model passes 1931 tests across 106 result suites with five ignored;
mixed sampler bridge passes 261 with three ignored. Both Clippy profiles, format
and six actual corpus controls pass. The [promotion receipt](reviews/phase-10d-resampled-reference-promotion.txt)
records two guarded copied test paths and backup. No production/protocol/native
meaning or shipping dependency changed. New source hashes distinguish this
stronger witness from historical metadata-only outcomes. Current complete gate,
production integration, original phase exit and unanswered approvals remain open.


The promoted reference passes all five main controls, all-target default Model
Clippy and formatting; frozen two-path hashes match. Evidence/docs, 52 checker
controls and diff check pass. A new complete 32-command repository/configuration/
MSRV/consumer run starts under `/tmp/pertylizer-10d-resampled-reference-complete-gate`.
No terminal result or phase exit is accepted yet. Rust inputs remain frozen for
that run. All three application/archive/format approval questions are unanswered;
no manifest, lockfile or dependent contract implementation was changed.


## Complete current repository gate passes all 32 commands

The [new complete receipt](reviews/phase-10d-resampled-reference-complete-result.txt)
records all 32 commands with exit zero, clean diagnostics and individual log
hashes, including configuration, mixed application, MSRV and standalone consumer
checks. It covers the promoted source/report/resource/instrument-unit/PCM witness
snapshot. The separate placement-loop unit control found a valid source form
that still fails Report/ProjectCoverage and is excluded from this gate.
All original product/recovery/source-law/format/example obligations remain;
three specific approval questions are unanswered. No native contract, shipping
edge, staging, commit or phase exit is authorized by these passing commands.


## Approved production archive promotion — 2026-11-11

The maintainer approved the application/model dependency, archive dependency and
native V3 publication requests. This bounded slice promotes the existing archive
codec to `synth_project_v2::archive`, retaining native V2 meaning and legacy
conversion dispatch. Format V3 and application authority integration remain later
implementation work under those approvals.

The falsifier is a changed archive acceptance, decoded document/assets or emitted
native format caused by the move. The existing 25 codec controls move with the
production implementation; an application integration control uses its public
API. Internal ZIP directory/member structures remain private. Encoding requires
fresh empty output and callers retain partial-output cleanup and atomic file
publication ownership. Fixture lockfiles use the main workspace's existing
library versions. No new external version or system-library backend is selected.

Complete repository verification and an independent read are in progress. No
phase exit, recovery enablement or application file-handler delivery is claimed.


The [initial independent read](reviews/phase-10d-production-archive-review.txt)
found fixture version drift, obsolete development dependencies, stale status and
missing archive dependency controls. Those were repaired. The
[focused read](reviews/phase-10d-production-archive-focused-review.txt) confirms
the code/manifest/control repairs and found two remaining historical-status
contradictions. Those status-only corrections received author self-audit and
passing documentation checks plus all 52 checker controls.

The first complete test run exposed incomplete transitive entries in the two
fixture lockfiles after version alignment. Cargo regenerated those entries
offline; both normal/build graphs now resolve with `--locked --offline`, and
all external fixture package versions match the workspace. The only Rust-input
snapshot changes were those two lockfiles. A fresh complete gate is running;
the stopped and failed runs are not delivery evidence.


The [final promotion receipt](reviews/phase-10d-production-archive-quality-result.txt)
records all 32 complete repository gate commands passing without diagnostic
warnings or errors. The [machine receipt](reviews/phase-10d-production-archive-quality-results.json)
retains command outcomes, elapsed times and individual log hashes; the
[source snapshot](reviews/phase-10d-production-archive-source.sha256) remained
unchanged throughout the successful run. This includes all eight JSON feature
unions, the 25 moved archive controls, application consumer and new dependency
boundary control, mixed configurations, MSRV and both locked standalone consumers.
The approved archive promotion is qualified. Application file authority, native
V3 recovery, original Phase 10D exit, staging and commit remain separate.

## Recovery continuation provenance refresh — 2026-11-13

The earlier `4481f65e` catalogue revision above is historical. The explicit
regeneration after Rust 1.100 boolean-lint repairs in Script allocation guards
produces source revision `0230ddbe547b3b5e371447051205eaa7ae6ab48887938b42a9b28aab866c4f7c`.
The [refresh receipt](reviews/phase-10d-recovery-catalogue-refresh.json) checks the
actual hashes and confirms identical module constructor/parameter/port data.
Two source hashes and their derived revision change. The generator also records
current Cargo.lock and Cargo.toml snapshots: the lock reflects the previously
approved archive-dependency promotion and Windows same-file dependency, and the
root manifest removes an unused workspace description for Rust 1.100. Neither
snapshot is attributed to the two Script edits alone. The
[review](reviews/phase-10d-recovery-gate-inventory-review.txt) accepts the boundary
inventory repair and requested this explicit provenance explanation. Historical
receipts keep their original values. The interrupted complete gate failed at the
stale inventory and catalogue checks; the repaired complete gate is running.
