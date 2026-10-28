# Phase 10B engine-owned PCM source and capture

Status: verified nominal-source component, 2026-10-28, with the fresh-reader
waiver below. Retained musical
projection, Application mapping authority and audio transactions remain
required; no whole producer or phase exit is claimed.

`SessionControl::prepare_pcm_capture` admits immutable finite original PCM
against its actual private session binding. The source owns its own generation
and cursor. The serial owning renderer emits it only at fresh nominal quanta,
after due transport commands; carry-only delivery emits no source span.
The source, capture slab, descriptor reservation and fixed metadata are charged
separately against one session-wide recording grant. Prepared, attached and
cold-removed owners all retain byte/result entitlements until their payloads
are destroyed cold. Authorized successor controls share that custody ledger;
configuration cannot change while any owner remains retained.
The inline capability destroys its complete storage box, including the storage
header, before returning the entitlement. The session baseline conservatively
reserves inline-capability metadata for the configured result capacity.

Original bytes are staged before rendering and published only after that
quantum succeeds. Failed quanta retain tentative material separately from the
qualified prefix. Complete input survives later quantum or carry/output faults,
even when the outer output block is silenced. Complete certifies neither output
delivery nor a canonical musical map. Cold validation checks the retained
descriptor chain, source attribution, shape and exact selected endpoint.

Stopped replacement, running reset and structural continuation interrupt an
unfinished take at actual adoption. Old original samples and attribution remain
with the installed owner through fade and cold replacement collection until
explicit cold removal. A previously Complete source take stays Complete.
The session-family seal distinguishes a foreign owner from an authorized
successor with a changed full origin. Applied command identity witnesses
transport transitions independently of equal-looking final state.

Twelve new PCM tests exercise actual rendering across callback partitions,
signed-zero bit preservation, source offsets, cold frame/byte/descriptor
refusals, bad final input, missing/duplicate private emissions, invalid hot
samples, descriptor corruption, transport and replacement boundaries, nominal
scheduler faults, carry-only geometry faults and aggregate byte/result custody
after cold removal. The fault witness deliberately
overfills a cold test activation; the actual scheduler rejects it at nominal
quantum 128. Allocation guards cover the callback and adoption paths; all three
new hot files join the static purity region. This qualifies a serial software
owner, not a backend worker's transfer/return/join lifecycle or physical input.

All 32 complete repository gate commands passed without compiler warnings on
the final custody implementation. The earlier run is superseded; it does not
qualify the final source.
The [author-annotated receipt](phase-10b-pcm-source-quality-results.json)
records commands, outcomes, log hashes and matching gate-start/after-run source
hashes. The [receipt read](phase-10b-pcm-source-receipt-review.txt) verified the
hashes, counts, qualification boundary and remaining scope without finding a
concrete defect. A superseded run exposed correctly charged mixed-feature shell growth:
the shared positive test grant needed 32 KiB instead of 16 KiB. No production
budget check was weakened. The repaired transfer suite passes all 110 tests.

Claude was [unavailable](phase-10b-pcm-source-claude-unavailable.txt) because of
its five-hour usage limit. The user's requested GPT-6.1 Terra fallback performed
the [fresh read](phase-10b-pcm-source-terra-review.txt), authored no change and
delegated nothing. It initially reported no concrete defects in the eight
original PCM files. Author/spec audit then found that the byte grant needed
session-wide custody. The [focused custody read](phase-10b-pcm-source-custody-review.txt)
found premature return of the enclosing owner's header charge. An inline
capability over a separately destroyed storage box repaired that boundary;
the final focused reread found no remaining concrete defects and checked
shared admission, configuration reset and successor-control custody.
Both author and reader are in the GPT family: these are the repository's
explicit same-family waiver reads, not qualifying independent-family reviews.
The constructor-comment and positive-fixture-grant follow-ups received author
audit. This checkpoint is neither a merge nor a release.

The [consulted producer frame](../phase-10b-pcm-producer-frame.md) still requires
retained tempo/table projection with original endpoints and signed residuals,
actual Application compile/activation provenance, mapped canonical insertion,
audio replace and their witnesses. The [10B completion frame](../phase-10b-completion-frame.md)
retains every work item and all eight exits; all 10C–10E work remains required.
