# Phase 10B cold runtime storage ledger

Status: verified accounting component under the fresh-reader waiver below,
2026-10-28. No NativeProgram heap
quote, actual native backend, rendering/source authority or phase exit is
accepted by this accounting component.

RuntimeStorage implements one immutable shared byte limit and a typed one-to-three
program limit. Handles share the same ledger; equal public limits do not make
independent ledgers interchangeable. Program reservations identify private slot
generations and spend the Pending role before construction. The builder runs
outside the mutex after reservation. Readonly activation preflight and atomic
promotion use the same guard: Pending becomes Live and an old Live becomes
Retiring; an occupied Retiring role refuses without partial changes.

The typed non-cloneable reservation includes the actual inline retained-wrapper
header and the private compiler's separately established heap quote. The payload
is declared before its reservation, and no owned extraction or mutable payload
reference is exposed. Its nested payload destruction completes before the
reservation returns credit. The qualified host keeps this wrapper inline; any
external box/container must have a separate charge that survives its destruction.
This is owned Rust header/payload/capacity accounting, not allocator overhead or
physical process residency. Fixed shared ledger/slot headers are reported for
the recording backend's base charge, outside the program/native byte limit.

Supplementary native-storage reservations add their own header and charge the
same byte total and slot generation. The slot remains occupied until the last
program/native reservation is dropped, including handles held outside the
backend. Cold growth checks all arithmetic before changing any counter. Native
owners must be destroyed before their supplementary reservation; the private
host must implement and qualify that custody order. No method/destructor here
belongs on the real-time path. Cold worker transfer of a reservation is allowed;
this does not qualify actual native audio-worker transfer, retirement or join.

Poison is visible in snapshots and refuses new admission. Destructors recover
the private mutex solely to release their own checked credit; they never clear
poison or reset usage. Impossible accounting marks the ledger inconsistent and
blocks admission rather than panicking or subtracting a guessed amount. A
non-healthy snapshot never reports is_empty even if its byte count is zero.

Seventeen unit adversaries cover exact headers and a one-byte-short pre-builder
refusal, atomic role transitions, supplementary lifetime after program drop,
retirement retention, aggregate growth/refusal, payload destruction order,
shared-handle limits and cold worker drop, competing concurrent native grants,
poison, inconsistent counters, arithmetic/generation exhaustion, failed compiler
result ownership and partial-builder unwind. They also test equal-label foreign
ledgers and readonly activation preflight. These are accounting/ownership tests
with controlled payloads, not a NativeProgram allocation measurement.

The actual NativeProgram compiler still creates contexts, projected inputs,
dispositions, timing-site sets, native plans and preparation owners without the
complete before-construction byte quote required by the
[audio custody method](../phase-10b-audio-custody-frame.md). Existing compiler
resource rows and post-build table measurements do not establish that quote.
This ledger neither inspects nor automatically budgets arbitrary generic T
allocations: the selected private host must justify every quote, check granted
capacities before filling, use the same ledger throughout, and retain native
owners until actual cold destruction. Native source/capture storage remains
separately charged; no recording may be evicted to satisfy a program limit.

All 32 complete repository gate commands pass without warnings/errors on
unchanged hashes for the three modified Rust paths. The
[author-annotated receipt](phase-10b-runtime-storage-quality-results.json) records
commands, results, logs and hashes; final documentation has a separate fast gate.
The initial targeted Clippy warning was repaired before that frozen run.

The [Claude attempt](phase-10b-runtime-storage-claude-unavailable.txt) exited 1
because the five-hour quota was exhausted. Under the user's explicit fallback
preference and AGENTS.md's exception, the
[fresh GPT-6.1 Terra reader](phase-10b-runtime-storage-terra-review.txt) performed
its own read without authoring or delegation and found no defect. This is a
same-family fresh-reader waiver, not a different-family independent review;
there is no merge, release or phase exit. The report records the specific files,
guards and tests it inspected. The
[bounded artifact read](phase-10b-runtime-storage-artifact-review.txt) found no
defect in the command coverage, conclusions or waiver status. The reader did not
execute the tests or independently verify hashes/chronology.

No manifest, dependency edge, persisted meaning, wire contract or unsafe code
changes. All remaining 10B and 10C–10E requirements remain open under the
[completion frame](../phase-10b-completion-frame.md).
