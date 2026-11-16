# Phase 10D named asset-closure diagnostics

Status: Implemented and independently reviewed; component checks pass.
Full core/repository delivery gates and Phase 10D exit remain open.

## Requirement and falsifier

The master-plan exit gate requires missing, corrupt and mismatched assets to be
named before playback or render. ADR-0017 selects embedded canonical assets;
source paths are inert provenance, so this work does not introduce external
relinking or a new persisted asset model. Existing asset leases/collection and
portable provenance policies retain their contracts.

Current `FormatError::AssetClosure` refuses unequal reference/manifest/payload
sets without identifying a member. The native archive host's early count check
likewise hides its later named missing-member error on ordinary missing payloads.
A missing referenced asset that returns only a generic set/count error is the
falsifier. Missing assets must not be repaired from source hints or yield a
partial successful open.

## Repair boundary

Replace the unit closure error with a typed asset ID and mismatch reason covering
reference/declaration/payload relations. Preserve the exact accepted sets and
closed persisted schemas. Readers compare references to declarations before
declarations to supplied payloads; each comparison names the smallest missing
asset ID before considering the smallest unexpected one. The writer compares
references directly to supplied payloads. Standalone
member validation uses the same manifest/payload diagnostic rule.

The development native ZIP host retains directory/path/descriptor validation
before lookup. Afterwards it may sort its existing directory entries by name
without allocating another index. Preflight all declared paths for named missing
members and reject named undeclared members before decoding asset payloads.
Archive metadata or asset order must not change which missing asset is named.
This is the existing qualified codec, not a second implementation or shipping
promotion. The pending dependency and native recovery/version proposals remain
unapplied.

## Required evidence

Check project read/write and standalone manifest closure errors for exact IDs,
typed reasons and readable diagnostics; retain existing wrong-version, invalid
declaration, digest/length/encoding and full round-trip controls. Exercise an
ordinary missing ZIP asset, equal-count missing/extra substitution, extra-only
entries and reordered directory input. ZIP membership refusals must happen before
any asset payload decode and must not produce a document. Review final uncommitted changes
independently; a nameless known-asset error, changed acceptance rule or preflight
bypass blocks acceptance. Optional diagnostic wording does not.

## Implementation checkpoint

`FormatError::AssetClosure` now includes `AssetId` and
`AssetClosureMismatch`. Project read/write and standalone member validation
use the shared missing-first set check. Existing tests pin all six mismatch
reasons, and the added controls check readable IDs, missing-before-extra priority
and deterministic unexpected-ID selection. Both standalone content kinds and
the existing two-asset PCM/original-source fixture check the missing ID.
The minimum-ID control compares two independently constructed unrelated assets.

The native archive host validates physical layout before sorting its existing
directory allocation by name. It preflights all declared paths, then undeclared
members, before any asset decoding. Binary search of admitted manifest paths is
valid because digest order also orders the fixed canonical path prefix/digest;
one digest cannot have two declarations, regardless of encoding suffix.
The new two-asset control corrupts the first payload but omits the second, with
and without an equal-count extra substitution and in both physical file orders.
It requires the exact missing path rather than a content error. An extra-only
case with the same corrupt payload requires the extra member's name.

All 38 model format/read/standalone controls pass: 15 project, 16 streaming-read
and seven standalone controls. All 25 archive controls pass, including the new
membership/predecode cases. The broad mixed-source model regression passes 1,947
controls across 106 suites (four ignored), including the current minimum-ID
control. Mixed-source all-target model Clippy, the headless archive target's
Clippy, fast documentation checks and all 52 checker units pass.
No native serialized bytes, source-path interpretation, manifest schema or
shipping dependency changed. Production archive promotion, durable recovery,
application integration and the complete original Phase 10D gate remain open.

## Independent review

The [uncommitted read](reviews/phase-10d-asset-diagnostics-review.txt) reports no
blocking defects and confirms unchanged acceptance sets, canonical path search
ordering, physical validation before sorting and membership refusal before asset
decode. Findings were read and reported before the sole repair: the misleading
insertion-order test is renamed to describe minimum-ID selection, and duplicate
equivalent-bank execution is removed. CanonicalAssets already sorts insertion,
so that control pins the selected ID rather than proving a new bank-order law.
This changes a control and its claim, not the reviewed production boundary;
author self-audit and affected checks apply under AGENTS.md.

The review also records that unexpected standalone payloads are exercised for
templates through the shared reader, while both kinds exercise missing payloads.
Length/content checks remain inside member loading before document publication;
the new early preflight proves membership only. The unrelated earlier tempo
precision test hunk retains its earlier scope and is not qualified by this read.
