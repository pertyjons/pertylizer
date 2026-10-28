# Phase 10B identity working-copy and minter-split storage

Status: checked identity component under fresh-reader waiver, 2026-10-28.
No phase exit.

IdentityTable working copies now preflight both backing Layouts and reserve exact
fallible slot/span arrays through the existing checked storage helper. Copies
retain the original table ID, complete slot/range contents, generation ceiling
and retired/live/minted counters. They remain private commit-or-discard owners,
not public Clone. Quotation uses source lengths for new arrays; inherited source
capacities are a separate charge. A failed later reservation destroys earlier
copy storage and leaves the source intact. No new table ID is issued.

Fresh two-producer splitting retains every original geometry/freshness check
before allocation. It reserves and fills a new suffix array while the source is
still intact, then truncates/moves the inherited slot vector into the first
minter and moves the new vector into the second. Checked insertions cannot grow.
The shared helper inspects actual granted capacity and rejects an over-grant
before filling. Every split refusal returns a typed cause and the intact original
table; semantic partition refusal is distinct from storage failure.

The first minter keeps the source slot capacity, including spare capacity, as
the original split_off did. Additional backing is the new suffix's Slot Layout;
peak backing adds it to both inherited table arrays. Retained minter backing
adds it only to inherited slot capacity; the old producer-span array is destroyed
on success. Bounds exclude allocator overhead and inline headers. The copy's
additional backing and actual retained arrays reconcile through checked Layouts.
These are cold identity-array bounds, not a complete compiler/runtime grant or
performance result. Existing error payload owners and other caller allocations
remain outside this component.

Schedule stamping and activation construction propagate a separate typed identity
storage refusal without inventing an event index. The exhaustive rebasing match
preserves that index-free cause. Their original validation order and later
commit-or-discard boundaries remain unchanged. The mixed owner maps split storage
failure to ordinary identity compilation diagnostics and returns its original
target binding for retry. IDs, absolute spans, generation and mint/release/resolve
rules and all hot algorithms are unchanged. No unsafe code, dependency, persisted
format or wire meaning changes.

Five new private identity tests compare 400 generated working-copy states and
160 generated splits against frozen 07124ec6 bodies. They compare full state,
source and result capacities, and repeated split-minter mint/release/retirement
behavior. Adversaries cover empty/zero-width producers, malformed checked
endpoints, noncontiguous and oversized ranges, mismatched slot length, live,
retired and previously minted tables. Every positive reservation failure is
injected through the real helper. The existing safe library allocation-event
guard checks cleanup; live obligations and inherited spare capacity survive
refusal. A successful split reports one new allocation and destruction of the
old span allocation. Layout/capacity reconciliation checks its backing formulas.

Two further library tests cover callers. One injects schedule/activation copy
failures, compares the entire control's debug state before/after refusal, and
retries successfully with a held reservation. The mixed-owner test faults the suffix
reservation after fresh table construction, retains the same plan/spans and
retries in both producer orders. These private tests use event counts and actual
capacities; no independent private byte-counter measurement is claimed. Existing
public fresh-construction byte tests remain separate. Frozen bodies match their
parent exactly after canonical rustfmt and declared import/caller/type/visibility
adapters, preserving literal contents and original clone/split_off operations.

The [quality receipt](phase-10b-identity-copy-quality-results.json) retains all
19 successful final core commands, eleven Rust hashes, log hashes, qualified
library results, oracle audit and review provenance. The default synth_engine_v2
library run has 1144 passing tests and one pre-existing ignored test. The final
gate has no warnings or errors and includes deterministic simulator evidence.
The [document gate](phase-10b-identity-copy-document-gate.json) checks the final
three Markdown documents. No feature, dependency, build configuration or phase
exit change requires the additional complete-gate matrix.

The [design consultation](phase-10b-identity-copy-design-review.txt) found no
blocking defect and emphasized actual-capacity accounting. Existing exact-grant
checks and inherited-capacity witnesses satisfy that condition. The
[code review](phase-10b-identity-copy-code-review.txt) found no concrete defects.
Initial compilation required adding the index-free cause to the exhaustive
rebasing match and correcting a test import. A test nested-if Clippy warning was
repaired before code review; no allowance or allocator change was added. No
post-code-review Rust repair was needed.

Readers used configured gpt-6.1-terra with fresh context, without edits, tests,
delegation or synth MCP; no independently attested provider metadata is claimed.
Completed tool FINAL_ANSWERs have no numeric CLI status. These are same-family
waiver reads under AGENTS.md, not different-family independent reviews. The
[restricted Claude attempt](phase-10b-identity-copy-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The
user selected Terra fallback and prohibited Gemini/agy. No merge or release.

Lifecycle books, exact admission's remaining owners, the rest of the native
compiler/preparation inventory and full runtime grant, actual native combined-
host/private PCM qualification, recording replace/recovery, job consumers,
adapters and all 10C–10E obligations remain required under the full Phase 10 goal.
