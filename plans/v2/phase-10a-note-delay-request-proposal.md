# Phase 10A Note Delay request proposal

Status: explicitly approved by the user on 2026-10-26 and applied to the active
worktree. The [integration record](phase-10a-approved-request-formats.md)
supersedes preapproval status in the private receipts. The isolated implementation
passes all 45 standalone and all 45 combined MIDI-composition checks. The final
private source/evidence receipt review found no consequential defects under the
standing branch-only waiver.

## Concrete contract

The [prepared patch](reviews/phase-10a-note-delay-request-proposal.patch) adds a
required Note Delay component version 2. Its existing delay and repeats members
now store the full decoded u32 spacing request and u8 repeat request:

```json
{"delay":{"version":2,"delay":4294967295,"repeats":255,"feedback":0.5}}
```

DelayTickRequest and DelayRepeatRequest retain these integers independently of
their derived active values. The previous unversioned component and unsupported
versions reject clearly. There is no migration or compatibility field. DSP
NodeDefinition::Delay and the broader unfinished Project envelope are unchanged.
The existing bounded DelayTicks and DelayRepeats Rust types retain their exact
invariants and become the explicit effective types.

| Stored request | Derived materialization |
|---|---|
| Spacing 0 | Dry only |
| Spacing 1 through 7680 | That exact active spacing |
| Spacing 7681 through u32::MAX | Dry only; never a clamped echo at 7680 |
| Repeats 0 through 16 | That exact effective count |
| Repeats 17 through 255 | At most 16 active echoes; raw request remains distinct |

This explicitly amends LIMIT-0045's earlier stored-field classification to a
request/effective-domain contract. The patch changes the resource register; the
historical S007 format-domain statement remains a record of the unversioned
prototype. The approved component contract now supersedes that statement's stored-range
interpretation. Active spacing and count bounds do not increase.

## Preserve valid native output

Existing native material deliberately retains full tails, zero-velocity echoes
and its running feedback products. It differs from V1's total 7680-tick product
cap, powi and gain cutoff. Those differences remain visible in the controlled
corpus. This proposal adds none of those V1 filters and changes no previous
valid native configuration's material, identity or work entitlement.

The materializer derives active values once before its bounded loop. A zero or
oversized spacing emits only the dry source; repeat 255 cannot allocate or emit
255 echoes. Occurrence validation uses the same effective entitlement and
rejects zero, inactive and above-16 echo ordinals. Copy and serialization retain
the version and raw requests, never the effective values.

The saved V1 projection retains raw values and their receipts, including absent
field defaults 480, 3 and 0.6. Source V1 tags and wire shape are unchanged. This
is source-data conversion into a changed native prototype, not a V1 file format
change or a claim of complete V1 kernel fidelity.

## Falsifier and evidence

A lost request, collapsed 17/255 storage, silently accepted old version, altered
old valid full tail or zero echo, oversized spacing creating a clamped echo,
255 runtime iterations, invalid occurrence ordinal, uncharged material/work,
silent partial preparation or rewritten retained source blocks acceptance.
Optional implementation detail does not.

The isolated 15-test Delay suite passes. It preserves the old in-domain material
expectations, tests every raw repeat request against actual V1 serde and kernel
at spacing 100, and verifies complete source projection and default receipts.
All active spacing values and their immediate boundaries are checked, with u32
bit extremes and maximum request round-trips. A new maximum-spacing kernel
control distinguishes dry-only from a clamp. The version-2 evidence corpus has
17 explicitly classified cases; former range-refusal rows now assert retained
or bounded material outcomes without rewriting their historical receipts.

Exact material and work allowance succeed for request 255 with the same notes,
identities and work as 16. One less material record or work unit refuses, followed
by a successful retry; the document remains unchanged. Full root validation,
reload and independent namespace copy retain u32::MAX and 255. Effective
occurrence tests reject ordinals 17 and 255 and every inactive spacing.

A real fresh ProjectFile source test preserves raw requests through the existing
owned sampler compiler/player and strict canonical reload. Spacing 100 with
repeat 255 produces the same 17 events as the actual V1 evaluator; maximum
spacing produces one dry event. Both render against an independent flattened
reference using the same imported DSP, tuning and PCM. This bounded witness does
not qualify the separate nested-history, dropping or general timing differences.

The component register gains two representable raw scalar addresses: 89
addressed paths and 15 gaps among 104 source paths. These counts describe field
addresses only. The register reserves the introduced version separately. Seven
Rust field controls and all 39 Python mutation controls pass; the latter prevent
claiming the introduced version as a V1 source leaf. The active register now contains these approved counts. They do not establish
whole-phase conversion or fidelity coverage.

The fresh design consultation and implementation read found no consequential
defect under the standing same-family branch-only waiver. The reader's optional
Python run encountered one read-only sandbox temporary-directory error; ordinary
external execution passes all controls. Both complete verification runs pass with no warnings or errors. The final
source/evidence receipt read verified all 228/230 Rust fingerprints, both patch
orders, exact outputs and active baseline preservation without finding a
consequential defect. This waiver cannot qualify main
or release.

## Approval and remaining scope

[AGENTS.md](../../AGENTS.md#project-phase-and-compatibility) requires explicit
approval for each API/persisted-format break. This required component version
and Rust field-type change are outside the six earlier approvals and the
[separate MIDI proposal](phase-10a-mod-midi-request-proposal.md). None is inferred
from another. The user specifically approved both proposals on 2026-10-26;
both exact patches are now applied to the active model.

Both patch orders applied cleanly and produced identical combined bytes
in a separate private composition. Both standalone reviewed copies remain
unchanged. Both patch orders are byte-identical across their 25-path union, and all 45
combined checks pass using a distinct disk-backed build directory. The
[verification record](reviews/phase-10a-note-delay-request-proposal-quality-results.json)
retains both complete runs, 228/230 Rust fingerprints, command/log hashes, failed
trials and preservation checks. Earlier shared-output and quota-interrupted
runs do not qualify these results.

This proposal does not complete whole 10A ownership/value/default conversion,
Mod Grid source conversion or all assigned S007/P07 fidelity. Their original
scope remains binding. No master checkbox, commit, merge or release is promoted.
