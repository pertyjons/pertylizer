# Phase 10A approved request formats

Status: both component format breaks explicitly approved and applied on 2026-10-26.
Current-worktree verification and final receipt review are recorded below.
Whole Phase 10A remains open.

## Authorization and contracts

The user explicitly approved both linked proposals after receiving their exact
contracts: Mod Grid MIDI CC version 2 and Note Delay version 2. This approval is
additional to the six breaks recorded in the
[earlier authorization](phase-10a-approved-model-breaks.md). None of these eight
scopes remains awaiting approval.

| Component | Approved stored contract | Effective behavior |
|---|---|---|
| [Mod Grid MIDI CC](phase-10a-mod-midi-request-proposal.md) | Required version 2, distinct Omni or full zero-based u8 channel request | Saturate only the derived channel index to 15; instrument channel contracts and runtime lowering refusals retain their meaning |
| [Note Delay](phase-10a-note-delay-request-proposal.md) | Required version 2, full u32 spacing and u8 repeat requests | Spacing 1 through 7680 is active; other requests are dry only. At most 16 effective repeats. Preserve valid native full tails, zero echoes and running products |

Older unversioned components and unsupported versions reject clearly. No
migration or compatibility reader is introduced. The unfinished Project envelope
retains its existing contract. The approved LIMIT-0045 request/effective
classification supersedes the historical S007 stored-range interpretation;
active spacing and repeat bounds do not increase. Neither unsafe code nor a
shipping dependency, merge, commit or release is part of this authorization.

## Integration and falsifier

Apply the exact MIDI patch followed by the exact Delay patch. Both original
artifacts remain unchanged. All 25 resulting paths must match the already
verified combined composition byte for byte. Preserve every unrelated baseline
file, HEAD and the empty index. Run the complete repository and existing
conformance gate on the actual worktree; the earlier private gates alone do not
qualify integration.

A lost request, silent reinterpretation of old data, changed valid native Delay
output, unbounded effective work, differing composition, unexplained baseline
change, failed command or consequential review defect blocks acceptance.
Optional future implementation detail does not.

## Verification and review

All 45 actual-worktree repository and conformance commands pass without warnings
or errors. All 230 changed/new Rust fingerprints match the tested snapshot. The
[quality record](reviews/phase-10a-approved-request-integration-quality-results.json)
retains command/log hashes, exact composition, all baseline hashes and the review.
The bounded code read found no defects and confirmed all 25 composition paths
and all 1,888 unrelated baseline files before status updates. The fast
documentation gate, all 52 checker tests and diff validation pass after the
status updates. The final metadata receipt read also found no defects and
verified the full command/hash, composition and preservation evidence. The final
fast documentation gate is repeated after recording that result. These bounded
checks do not authorize a phase exit.

The code review uses the standing fresh-context same-family branch-only waiver:
Claude's quota remains unavailable until the previously reported reset, and
Gemini authentication is unavailable. This is an approved gate exception rather
than an independent model-family review. It cannot qualify a merge to main or a
release. The reader performs the bounded review itself without delegation or
mutations. Read-only restrictions on an optional temporary-file Python control
do not replace ordinary external execution of all controls.

Private proposal records retain their original preapproval state as historical
evidence. This record supersedes that authorization status; it does not broaden
their conformance claims.

## Remaining work

The direct Note/Mod component register now has 89 addressed paths and 15 gaps
among 104 source paths. These counts describe addresses, not full conversion,
retained-value or behavioral coverage. Full Mod Grid source conversion,
complete ownership/value/default/conversion proof, assigned S007/P07 fidelity
and final whole-phase acceptance remain required. Master status stays seven
checked and one open. No stage, commit, merge or push occurs here.
