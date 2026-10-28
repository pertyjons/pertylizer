# Phase 10B canonical recorded-audio insertion primitive

Status: original canonical primitive verified on 2026-10-28 under the gate and
review below. Its five-step executor is superseded by the shared
[material builder](phase-10b-audio-material.md), verified under its separate gate.
No end-to-end recording or phase exit is claimed.

`ProjectOperation::InsertRecordedSampler` is a sole ordinary atomic operation.
Its original checked payload retained canonical PCM through an input asset bank.
The current lease ownership is qualified separately in the material report.
Both carry complete explicit sample defaults, one-zone map, sampler,
instrument/patch/channel settings and finite trigger intent. The selected track
must already exist as an unbound instrument track. A missing or wrong track
role, an already bound track and overflowing trigger end refuse. The checked
payload constructor refuses replace and a trigger outside the zone/instrument key or velocity
selection, or nonzero instrument transpose, before application preparation.

The original preparation expanded the single domain intent into five transaction
steps: import PCM/map, create an owned sampler instrument, bind the selected
track, create a neutral root-key trigger pattern and place that pattern. The
private dependency positions never escape the operation. One input operation
counts against the ordinary intent limit; that original expansion had a fixed
five-step bound. Operation-path errors name the public operation at position zero; missing
references retain their precise entity diagnostic path.
All twelve new domain IDs, the asset bank and the resulting project document
publish in one ordinary revision and one history unit. Existing track metadata,
mix, sends, automation and placements remain authored data.

The source is explicitly `Recorded` with no encoded-original-file reference.
Canonical bytes, including signed zero, are preserved. The operation does not
resample, normalize, truncate to crop length or replace the original source.
The map's explicit crop/settings are separate from that full payload. Sampler
play mode, direction, gain, pitch tracking, fine tuning, start offset and
velocity sensitivity are retained. Trigger duration is a positive explicit
musical choice independent of original PCM duration; OneShot/Sustain/Loop
behavior remains the explicit sampler setting. No positive duration is invented
from collapsed projected endpoints. The trigger has no note graph, expression,
glide, ornament or legato; its placement has neutral gain/transpose and no
inferred bindings or loop repetition.

Seven tests check complete authored settings and exact stereo PCM bits, all twelve
created identities, a single history unit, unchanged track intent, bound/missing/
automation-track refusals, constructor-level replace/selection refusal, overflow, invalid crop,
asset/history/preparation limits, private-position compound refusal, and a
prepared insertion invalidated by a later canonical edit. Failure leaves the
actual revision, allocation high-water, document, assets and history unchanged.
A cloned ordinary request is not a recording retry identity.

The name `ImportRecordedAudio` remains reserved for the future authorized
mapped recording transaction; this ordinary insertion primitive does not use
that name or grant its authority.

All 32 complete repository gate commands passed without compiler warnings on
unchanged source hashes. The [author-annotated receipt](phase-10b-audio-insertion-quality-results.json)
records terminal outcomes, source hashes and log digests. The initial
[preliminary same-family code read](phase-10b-audio-insertion-terra-review.txt) and
[preliminary same-family documentation read](phase-10b-audio-insertion-doc-review.txt)
by GPT-6.1 Terra found no defects
while Claude was [temporarily unavailable](phase-10b-audio-insertion-claude-unavailable.txt).
After its quota reset, the [independent Claude read](phase-10b-audio-insertion-claude-review.txt)
found missing trigger-selection guards, a reserved transaction-name/authority
conflict, replace-refusal timing and documentation/test inaccuracies. Constructor
checks now refuse nonselecting settings and replace before application
preparation; the primitive is named `InsertRecordedSampler`, preserving the
reserved mapped transaction name. Diagnostic-path wording and exact comparison of existing placements were
repaired. The [focused reread](phase-10b-audio-insertion-claude-rereview.txt)
qualifies those repaired boundaries. Both preliminary same-family reads are outside final acceptance. The final
reader authored no change and delegated nothing; the receipt records the
actual restricted invocation with no writing, shell, subagent or MCP tools.
The superseded gate does not qualify the repaired source. The
[receipt read](phase-10b-audio-insertion-receipt-review.txt) found no blocking
defect and requested the preliminary documentation classification and invocation
records, now repaired with author self-audit. It compared terminal records and
logs using read-only tools; it did not independently recompute hashes. The author
recomputed source, log and documentation hashes. Review chronology/source-scope
associations in the receipt are author-recorded, not independent attestations.

This primitive supplies no recorder source/quality authority, retained arm
snapshot, projection residual receipt or exactly-once recording custody. The
existing note-specialized `RecordingOwner` must be extended through its shared
prepare/reserve/publish protocol for audio. The Application host still must
retain and validate its actual compilation/activation tempo source; arbitrary
caller PCM or a mathematical map does not establish it. Canonical validity does
not qualify rendering or a backend worker's lifetime. Mapped producer/consumer
integration, audio replace and their witnesses remain required by the
[recording design](../phase-10b-recording-design.md),
[producer frame](../phase-10b-pcm-producer-frame.md) and
[10B completion frame](../phase-10b-completion-frame.md). All 10B exits and all
10C–10E obligations remain open.
