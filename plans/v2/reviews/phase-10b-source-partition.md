# Phase 10B authored source partition storage

Status: verified partition component under fresh-reader waiver, 2026-10-28.
No phase exit.

The source-to-host partition now uses one exact fallible array, with typed
origin IDs, insertion ordinals and optional owned records. Sorting by ID and
ordinal preserves per-origin order without heap sort scratch. Complete
construction and work charging still precede host execution. A host take
reserves its exact output array and moves existing records and paths; repeated
or missing takes return absence as the former map removal did.

PreparedNoteSources::partition_storage_quote is allocation-free and checks the
material guard, layouts and aggregate arithmetic. For E ornamented records,
it counts E partition entries, E record slots summed over sequential host arrays,
and the sum of existing path lengths in EmissionStep slots. The host-array sum
is a conservative peak upper bound. It is not a claim of simultaneous host
arrays. Actual partition grants are checked; insertion cannot grow. The source
copy explicitly copies inline payloads and uses the existing fallible exact
occurrence path helper. Source input owners are retained separately.

The scope excludes later transform/merge arrays, branch copies and stable-sort
scratch, Script/VM state, diagnostics, clocks, lowering, native compilation and
the full runtime ledger grant. It adds no persisted field, shipping dependency
or unsafe code. Existing storage diagnostic text now says storage rather than
metadata because the same errors also cover this partition.

Five new library tests cover 32 count/placement/order/selection families,
complete old/new records and per-origin order, exact allocation totals,
repeated/missing takes, inline expression/glide payloads and nonempty paths.
The material/work matrix verifies original errors and charges, refusal before
allocation for short material caps and complete release of partial copies on
work refusal. Empty selection is allocation-free. Layout and aggregate overflow
are explicit. Shared reservation and occurrence-copy fault/over-grant tests run
in the same library. The frozen partition loop comes from 71504df5; its audit
matches exactly after whitespace and error-wrapper normalization, with only
caller/signature/return adaptation. No new partition algorithm acts as its own
semantic oracle.

The [quality receipt](phase-10b-source-partition-quality-results.json) records
all 19 exact core Rust gate commands, successful terminal results, frozen hashes
for the six Rust paths, log hashes, test summaries, oracle audit and reader
provenance. The project library has 123 passing tests, including the five new
ones. All core gate commands completed without warnings or errors. No feature,
dependency, build configuration or phase-exit change requires the additional
complete-gate configuration matrix for this component. The final
[document gate](phase-10b-source-partition-document-gate.json) covers the three
final Markdown documents separately. Gate durations are not performance data.

The [design read](phase-10b-source-partition-design-review.txt) found no blocking
defect or unresolved asymmetry. The
[code read](phase-10b-source-partition-code-review.txt) found no defect. Both
readers performed the read themselves, without edits, tests, delegation or synth
MCP. Their configured model was gpt-6.1-terra with fresh context; no independently
attested provider model metadata is claimed. Their tool-delivered completed
FINAL_ANSWER status has no numeric CLI exit code.

These are fresh same-family reviews under AGENTS.md's approved waiver, not
different-family independent reviews. The
[restricted Claude attempt](phase-10b-source-partition-claude-unavailable.txt)
terminated with exit 1 because its OAuth session expired and could not be
refreshed. The user's session instruction selects Terra fallback and prohibits
Gemini/agy. No merge or release is performed. Actual native compiler admission,
combined-host evidence, recording replace/recovery, job consumers, adapters and
10C–10E remain required work under the full Phase 10 objective.
