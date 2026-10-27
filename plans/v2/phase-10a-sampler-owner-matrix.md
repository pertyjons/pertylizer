# Phase 10A sampler owner and context matrices

Status: bounded identity repair and matrices verified; no phase acceptance.

## Required scope and falsifier

The [runtime frame](phase-10a-sampler-runtime-integration.md) requires malformed
owner/map/slot combinations to refuse without changing a cursor. Existing tests
check foreign and missing addresses, but not the full product of equivalent
valid/other-existing/missing/extreme addresses. This continuation exercises the
actual plan collector and shared player, including positive controls and a
nonzero selected cursor. It does not replace saved-performance or P07 work.

For both singleton magnitude resolution and explicit FirstMatch collection,
combine parameter owner/address with prepared binding owner/node/slot. A
same-plan prepared slot for a different sampler must not be accepted merely
because a fabricated private binding repeats the expected node label. These
bindings are sealed publicly; these tests exercise internal corruption/refusal,
not a demonstrated public caller exploit. The valid compiler-issued binding
must still resolve. No published input or persisted format changes are needed.

If the existing guard accepts the mixed binding, use the parameter row's already
stored sampler-map identity as a constant-time independent witness. Retain that
identity for singleton trigger rows as well as FirstMatch rows. The write policy
still decides which rows require note context; singleton scalar/seek behavior
must remain unchanged. No new runtime table, operation scan, address arithmetic,
allocation or unsafe code is permitted. Consult this identity-boundary design
before applying a production repair.

For the actual kernel, cross context-map and selected-cursor map owner/address
with zone ordinal: own/foreign owner, intended/other-existing/one-past/extreme
map, and first/second/one-past/extreme zone. Test Miss and Cut separately across
context-map combinations. Invalid actions at a nonzero frame retain the valid
prefix and complete prior player state, then silence the remainder. Positive
selection and stop controls must execute, so universal rejection cannot pass.
Output canaries and the existing allocation/deallocation counter remain armed.
Missing/foreign resource owners and foreign/missing PCM addresses must refuse before any
controls or initial state advance; existing controls remain part of the evidence.

A mixed binding accepted, foreign map/zone resolved, invalid cursor mutation,
nonzero invalid remainder, damaged canary, allocation/deallocation, or rejected
positive control falsifies this witness. The finite product covers these stated
address classes, not every numerical bit pattern or every host concurrency path.

## Review and verification

Use the core Rust gate and direct matrix controls. Review the design and final
uncommitted repair in fresh read-only context. The established same-family
branch-only waiver applies because Claude remains quota-limited until October
26 and Gemini client/auth is unavailable; it cannot qualify merge or release.
Report findings before repairs. False claims, contradictions and contract holes
block this bounded acceptance; optional detail does not. Six pending contract
approval scopes remain pending. No stage, commit, merge or push.


## Recorded result

Both baseline regression tests failed: a fabricated private binding could keep
the genuine plan/node label and parameter row while using the other sampler's
valid prepared slot. Singleton magnitude resolution and FirstMatch collection
accepted it. Public binding fields remain sealed; this demonstrates internal
mixed-address acceptance, not a public fabrication route.

The compiler now retains each singleton trigger's owning map in the existing
optional parameter metadata, as it already did for FirstMatch. Both trigger
resolvers cross-check that map against the prepared record. FirstMatch also
requires the row's NoteContext policy. Singleton rows remain Scalar and produce
no context cut. No new table, allocation, scan or storage-layout change is needed.

Two plan matrices cover 600 parameter-owner/address and prepared-owner/node/slot
combinations per policy, including positive compiler-issued tuples. Three kernel
matrices cover 256 context/cursor owner/map/zone combinations, 16 Miss/Cut map
combinations and eight selected PCM-address owner/index combinations. Positive
controls execute; invalid timed contexts retain the valid prefix and entire
prior player state, silence the remainder and preserve output canaries. All
matrices count zero allocations/deallocations from their first runtime call.
PCM checks concern the tagged SampleSlot owner/index, not arbitrary borrowed
slice provenance. Earlier missing-resource entry controls also pass. Valid
stops clear player state while retaining an owner-valid cursor in idle, as the
runtime frame explicitly permits; no cursor is transferred across plans.

All twenty core-plus-explicit-unit/direct-matrix commands pass without warnings
on frozen inputs. Existing singleton audio/seek, multizone, storage, retirement,
GUI and mixed controls pass in the workspace and feature gates. Fresh design
consultation preceded production repair; the fresh uncommitted code read found
no consequential defects. Both use the established same-family branch-only
waiver, unavailable for merge/release. The [verification record](reviews/phase-10a-sampler-owner-quality-results.json)
retains regressions, commands, frozen inputs, preservation and review evidence.
The final evidence text received a separate bounded semantic read with no
consequential defects under the same branch-only waiver.

These are the stated finite address-class products, not every numerical bit
pattern, arbitrary resource-slice provenance, host concurrency path or full
saved-performance/P07 qualification. No persisted/wire contract, manifest,
feature, dependency or shipping edge changed. All six proposal approval scopes
remain pending and patch artifacts unchanged/unapplied. Five master criteria
remain checked and three open; no stage, commit, merge or push.
