# Phase 10B sampler-bank and PCM storage

Status: checked sampler-bank/PCM component under code-review waiver, 2026-10-29.
No phase exit.

PreparedSampleStorageQuote separates the input Vec capacity, retained Arc slice
Layout and their construction overlap. The control header follows the supported
standard library's two-atomic Arc layout, including tail padding. Independent
public-constructor byte measurements exercise even/odd scalar counts, both channel
layouts, spare input capacity and rejection cleanup. The constructor validates
layout after the existing empty/ragged/length/finite/digest checks. PreparedSample's
stored fields and prepared_bytes method remain byte-for-byte unchanged. The
new backing accessor excludes inline headers. Ordinary Arc allocation retains
its existing infallible OOM behavior; no unsafe allocation code is introduced.
This is implementation-qualified backing accounting, not a stable Arc ABI promise
or allocator-metadata/RSS measurement.

The native conformance SamplerResourceBank uses a sorted AssetId/SampleRef array.
Its allocation-free constructor retains the capture. Full bank candidates reserve
at the captured sampling-definition count; per-map asset references, source leases,
zones and decoded headers reserve at zone count or actual new-lease count. Each
PCM buffer reserves exactly its scalar count and cannot grow while filling. Every
reservation checks Layout, actual granted capacity and empty output. The existing
payload-only PCM limit keeps its meaning, as do first-appearance SampleRefs,
source checks, selector/tuning checks and late sampler field checks.

Preparation builds a separate complete candidate. Existing PCM handles are cloned,
new PCM is moved, and cache entries are inserted into fixed sorted storage before
any accepted-bank field changes. No fallible work follows the first replacement.
Cold destruction releases old headers. A refusal preserves entries, SampleRefs,
payload totals and both accepted-array capacities. Warm/aliased PCM is not decoded
again and does not allocate another PCM payload.

SamplerBankStorageQuote reads borrowed metadata without leasing, decoding,
executing sources or issuing identities. It prices bank/staging arrays, old PCM,
new Arc PCM, maximum scalar staging and logical full canonical source leases.
Candidate handles retain a separate full old-PCM charge even where Arc physically
shares backing. Zone aliases/cache hits may be conservatively counted repeatedly.
Current bank and returned map accessors reconcile actual capacities. Captured
snapshot/assets, inline headers and later IR/plan/voice pins remain separate
required owners. No whole compiler peak is compared with this partial quote.

Four bank tests compare cold/warm/successive maps for both channel layouts against
the frozen bank, measure all six array Layouts and actual preparation/retention,
and fault all seven actual reservations in the one-new-asset fixture. Faults and
late semantic refusal leave no new backing and preserve accepted capacities.
Cache helper overflow/full/excess-grant guards and alias sharing are checked.
A native full-graph witness compares actual rendered audio and complete source
records under both mix policies and exclusive/mixed ownership. Public PCM tests
also run with Rust 1.98. These checks qualify this component, not the full native
host or private PCM runtime grant.

The frozen ea7c476a constructor, bank, native graph and source compilation match
their parent after canonical rustfmt with declared import, caller/type and
visibility adapters. The original bank's BTreeMap, growth and early capacity
behavior remain in the oracle; a read-only cache inspection method is added.
Its Core constructor is shared with production but independently compared against
the frozen Core constructor. Exact parent/current field and prepared_bytes text
comparisons additionally guard the unchanged representation/report meaning.

The [quality receipt](phase-10b-sampler-bank-storage-quality-results.json)
retains all 19 successful final core commands, fifteen Rust hashes, log hashes,
supplemental runs, parent-oracle audit and supported standard-library Arc audit.
Default engine library: 1163 passing tests and one pre-existing ignored test.
Native source integration: 121 passing by default and 127 in mixed mode. Both
public PCM storage tests and all 18 boundary tests pass, as do the public PCM
witnesses under Rust 1.98. The exact conformance list adds two explicit support
paths; dependency controls are unchanged. Final commands have no warnings/errors.
The [document gate](phase-10b-sampler-bank-storage-document-gate.json) separately
checks the three final Markdown documents and documentation-checker tests.
The additional complete repository matrix is not triggered by this component.

The [Claude design read](phase-10b-sampler-bank-storage-design-review.txt) found
no concrete blocker. Its optional clarifications about unchanged representation,
full-count candidates and resource-versus-semantic errors are reflected in the
frame and implementation. The restricted Claude code-review attempt terminated
with exit 1 because its five-hour limit was reached; the
[exact response](phase-10b-sampler-bank-storage-claude-unavailable.txt) is retained.
The user-authorized fresh configured gpt-6.1-terra
[code read](phase-10b-sampler-bank-storage-code-review.txt) found no concrete
defects. Under AGENTS.md this is the same-family review waiver, not a qualifying
different-family independent review. The reader made no edits, ran no tests and
did not delegate or use synth. No independently attested provider metadata is
claimed. A Clippy same-item-push warning in the new public test was fixed with
resize before code review; no allowance was added. A later boundary-test failure
exposed a misplaced entry in its explicit sorted test-support list. Moving that
entry after owned_patch_note_corpus is the complete repair; dependency predicates
and allowed paths are unchanged. The affected check and final source gate are rerun.

Core compilation and remaining shared-source/preparation owners, complete native
grant, actual combined-host/private PCM qualification, recording replace/recovery,
concrete jobs/adapters and every 10C–10E obligation remain required. No dependency,
feature, build configuration, persisted/wire meaning, merge or release changes.
