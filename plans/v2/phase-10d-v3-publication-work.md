# Phase 10D native V3 publication witness

Status: Implemented and qualified for this bounded slice. Independent review
and all 32 complete repository gate commands pass on the final source.

## Scope

Implement the approved project-envelope version 3 publication witness before
native GUI writers or recovery storage become reachable. Preset/template
version 1 and authored project/asset meanings remain unchanged. Native version
2 is explicitly unsupported; V1 conversion remains separate and produces an
unsaved owner. This slice does not enable the recovery sidecar/cache protocol,
Windows durable writes or the GUI ownership transition.

The new PublicationId is a private 256-bit value with strict 64-character
lowercase hexadecimal serialization. It has no default or ordering semantics.
Its OS-random constructor reports entropy failure. Deterministic encoding takes
an explicitly supplied identity; the actual manual filesystem backend generates
one fresh identity before each Save, Save As or Export Copy attempt and retains
it throughout that attempt. It must fail before replacement if generation fails.
Fixed identity plus fixed content remains byte-deterministic; semantic project
digest remains independent of the identity.

Trusted decoded envelopes and archives retain publication metadata outside
ProjectDocument. LoadedProject retains optional file publication metadata
alongside the validated initial document, so non-native development backends can
still represent their actual absence of a V3 witness. Ordinary and managed
native open transfer that witness to private SaveHost session state. New/imported
owners have none. Recovery captures must not be promoted to manual witnesses.
Manual durable receipts carry the backend's optional witness; the native backend
always provides one. Save/Save As update the session witness only on durable
publication. Export Copy returns its new witness without changing the active
session's saved witness. Post-replacement durability failure invalidates saved metadata and clears its
current publication witness only when the replaced destination aliases the active
file. A failed Save As or Export Copy to a distinct destination retains the
incumbent source witness; the uncertain target gains no saved authority. A pre-replacement failure
leaves the previous witness and document owner intact. No authored edit carries
or mints a publication identity.

## Falsifiers and verification

Acceptance fails if V2 is silently treated as V3; any missing/unknown/duplicate
field or malformed publication is accepted; two separately initiated native
manual writes reuse a supplied identity; entropy failure changes destination
bytes; a failed/aborted open or replacement loses the incumbent; a recovery
capture becomes a manual witness; an export changes active saved authority;
failed durability grants target authority or retains current authority for a
replaced active file; or changing
only publication changes the semantic digest. Actual ZIP/PCM codecs and the
filesystem service must exercise these controls, including unchanged-content
repeated saves, reopens and directory-sync failure.

Update all repository-local codec callers, native envelope fixtures and active
format specifications together. Keep fixed test identities explicit in test
sources; never introduce an implicit production fallback. Required review is an
independent final uncommitted read over schema, metadata custody, writer and
consumer changes; the complete repository gate covers the resulting contract
across all configurations and eight JSON feature unions. Optional details do
not block, but a false claim, contradiction or unfilled contract hole does.

## Review and delivery status

The initial [review waiver](reviews/phase-10d-v3-publication-review-waiver.txt)
records the corrected distinct-target durability rule. After the usage limit
reset, the [independent Claude read](reviews/phase-10d-v3-publication-independent-review.txt)
found no blocking code defect. Its stale audit and native-marker fixture findings
were corrected with author self-audit: the audit now names V3 and the standalone
rejection test covers both V2 and V3. No contract or production repair resulted.
This cross-family read supersedes the V3 review waiver; earlier service repairs
retain their own recorded review status.
Targeted format/read-budget, application file service, SaveHost and managed
replacement tests pass. The [complete gate receipt](reviews/phase-10d-v3-publication-quality-result.txt)
records all 32 commands passing on the final V3 source snapshot. Prior V2 archive/service gate receipts do not qualify this
new persisted format. Recovery storage and GUI integration remain outstanding.

The first full run exposed a stale conversion-report test that used native
version 2 to exercise rejection of the current native format by the V1
converter. It now uses version 3; the production refusal behavior is unchanged.
All eight conversion-report tests pass. The repair received author self-audit;
it changes test input only, not the reviewed contract or production code.
The subsequent full gate ran under `/tmp/pertylizer-v3-publication-gate-final`; the failed
run under `/tmp/pertylizer-v3-publication-gate` is not passing evidence.
The [Windows library check](reviews/phase-10d-v3-publication-windows-check.txt)
passes for this production source, without claiming Windows runtime durability.

The independent review's additional V3 marker control was added during the
second gate's workspace test. Commands 1-7 were therefore rerun in full after
that repair; commands 8-32 already ran on the final source. The
[machine receipt](reviews/phase-10d-v3-publication-quality-results.json) identifies
each accepted log and hash. All 1,936 recorded source/configuration hashes match.
No staging, commit, recovery activation or Phase 10D exit follows from this slice.
