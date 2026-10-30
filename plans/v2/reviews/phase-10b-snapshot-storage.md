# Phase 10B canonical snapshot retained backing

Status: all 19 core commands and seven release/MSRV controls pass without
warnings; fresh design/code/evidence waiver reads complete; final document
gate recorded separately, 2026-10-30. No phase exit.

ProjectSnapshot::retained_storage_bytes borrows the complete actual ownership
closure. Typed checked bytes count the inline pin handle, content Arc body and
control header, canonical document descendants, retained encoded Box, selected
asset store and payload leases, and lifetime Arc. Vec/String use capacity;
Box/Arc bodies and descendants are charged separately. No shared allocation
receives credit merely because another pin retains it. Owner-only admitted
history and Script floors are not reachable from a snapshot and are excluded.
The traversal does not clone, serialize, execute sources, mint IDs or allocate.

The accounting unit is requested allocation Layout bytes plus one inline pin
header for its eventual owner, not allocator usable/resident bytes. The header
is charged even when a measurement fixture currently keeps the handle on stack. Allocator metadata, size-class slack and stack storage
are excluded. Arc layout is an explicit supported-build assumption matching
the repository's existing aligned two-counter model, not a portable std layout
guarantee. Isolated Arc::new allocation-request controls cover the exact three
reachable bodies: SnapshotContent, CanonicalAsset and (). A new toolchain or
target must pass the controls before using the quote for admission. Current and
Rust 1.98 debug/release runs are required here.

Every non-Copy schema struct destructures all fields without a rest pattern;
every non-Copy enum matches all variants and traverses every field. Explicit
scalar implementations require Copy, so a new heap-owning field cannot enter
one silently. A new Copy enum variant intentionally need not change the quote.
Macro-defined domain values and native definitions receive their implementations
in the defining macro. Private-field walkers live under their owning modules.

CanonicalAssets now uses a private sorted vector with observable capacity rather
than private BTreeMap node allocation layouts. Binary search preserves sorted
keys and cold insertion shifts entries. Public lookup/admission/reference and
lease semantics stay the same; insertion is now linear in asset count. The
complete parent store struct/debug implementation and all store methods are
frozen from c537592d with only the type rename/import adapters; the author audit
compares all Rust parse tokens after whitespace/comment normalization. Controls
compare sorted order, successful inserts and duplicate handling, lease identity,
get/lease diagnostics, batch admission, repeated reference selection, missing
and encoding error precedence, retained-history merging and collision refusal.
No manifest, feature, shipping dependency, unsafe or serialized meaning changes.

Independent allocation-counter controls compare actual retained requested bytes
with the quote for two real snapshots, including canonical sampler assets,
unused nested capacities and retained pins after owner drop. Separate store
controls count spare vector capacity and all payload bodies. Real authored
native configurations, Script, ModMatrix, Note Grid, Mod Grid and imported-origin
children are compared with independently measured decoding retention. Quote
calls allocate nothing; nested generic owners, repeated Arc pins, empty values
and arithmetic/layout refusal have direct controls.

The initial smoke test compile exposed one pre-existing white-box map fixture
that needed the new private vector shape, then a must-use AssetId in a new
measurement fixture. Both were repaired before the frozen final gates; neither
failed smoke run is acceptance evidence. The first runner-generation attempt
had a Python syntax error before running any gate command and was corrected.

Fresh Terra design review identified an unsupported portable Arc layout claim
and an overbroad Copy-enum evolution claim. The supported-build requested-byte
contract and narrowed heap-owning evolution falsifier resolve both; a focused
repair read found no additional blocker. The fresh final code read found no
concrete defect and independently ran six snapshot_storage-filter tests. That
filter excludes the asset-module tests; the wider snapshot_ controls and full
workspace gate cover those separately.

Final evidence review found no concrete defect after independently verifying
all fifty-one current/per-command source hashes and censuses, twenty-six command
log hashes and recorded results, the four twelve-test filtered runs, exact Arc
and actual retained-allocation controls, distinct-parent ignored rows, unchanged
fixture hashes and review artifacts. The reader reran the complete parent token
audit successfully. It did not rerun the gates; the final fast document gate is
recorded separately.

These are same-family waivers, not qualifying different-family independent
reviews. The user authorized fresh GPT-6.1 Terra fallback and prohibited Gemini/
agy. Claude's [recorded quota failure](phase-10b-lowering-lookup-claude-unavailable.txt)
is reused before its November 2 reset; no new Claude attempt is claimed.
Waivers do not qualify a merge or release.

The actual whole native construction/retention/host grant and its sealed ledger
consumer remain open. Existing recording pin_bytes is logical encoded-length
admission and is not relabeled physical by this change. Other 10B operations,
recording/adapters/jobs and all unfinished phase exits remain required. Finish
all 10B, then stop before 10C-E.

All final commands share fifty-one frozen Rust source hashes and stable source
censuses. The four default/release/current/MSRV snapshot_ filters run twelve tests
each: nine new controls and three pre-existing matching tests. Complete ignored
rows and reasons in the workspace and mixed-engine runs match the preceding
committed native Core component. Three existing input fixtures are byte-identical
to c537592d. The complete parent asset-store token audit also passes.

Artifacts: [quality results](phase-10b-snapshot-storage-quality-results.json),
[design read](phase-10b-snapshot-storage-design-review.txt) and
[code read](phase-10b-snapshot-storage-code-review.txt),
[evidence read](phase-10b-snapshot-storage-evidence-review.txt) and
[document gate](phase-10b-snapshot-storage-document-gate.json).
