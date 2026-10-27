# Phase 10A approved model breaks

Status: user-approved source integration verified, 2026-10-25; full Phase 10A remains open.

## Authorization and scope

The user explicitly approved all six numbered API/format breaks after receiving
concrete descriptions and links to their prepared artifacts. Approval covers the
following combined persisted/Rust changes and clear rejection of incompatible
older prototype input without migration. It does not approve unsafe code, a
shipping dependency, a release, a merge or unrelated contract changes.

| Scope | Approved change | Prepared evidence |
|---|---|---|
| 1. Script definitions | Required version 2 with checked parameter history/values and binding rows in root and hidden ModMatrix Script definitions; updated constructors/error payloads; unversioned and values-only v1 definitions reject | [Script binding integration](reviews/phase-10a-script-binding-integration-quality-results.json) |
| 2. Mod Grid root | Required root `mod_grids`, including an explicit empty collection; integrated identity, role, copy and validation traversal | [Root proposal](reviews/phase-10a-mod-grid-root-proposal-quality-results.json) |
| 3. Chord and group color | Required `All`/`Prefix` chord selection preserving the complete interval bank and requested prefix; nullable group color preserving authored absence | [Field fixes](reviews/phase-10a-canonical-field-fixes-proposal-quality-results.json) |
| 4. Arpeggiator octaves | Retain requested u8 octave values 0 through 255; effective playback saturates to 1 through 4 without rewriting the stored request | [Octave proposal](reviews/phase-10a-arp-octave-request-proposal-quality-results.json) |
| 5. Parameter references | Closed Native-key/owner-local Script-ID selectors across automation, relative targets and modulation; updated validation, semantic resolution, copy and consumers | [Parameter integration](reviews/phase-10a-parameter-reference-integration-results.json) |
| 6. Editor scope | Required checked GraphLayout version 2 and Graph/Instrument scope, allowing a retained instrument group across voice and channel graphs; old unversioned graph-only input rejects | [Editor proposal](reviews/phase-10a-editor-surface-proposal-quality-results.json) |

The selector and required-root changes keep the unfinished Project prototype
unversioned, as explicitly proposed in the [parameter boundary](inventories/parameter-reference-boundary.md).
Closed tags and required fields make incompatible old input fail rather than
silently acquiring another meaning. Script definitions and GraphLayout each
carry their own version 2. No existing native-file envelope version changes;
the native-file envelope belongs to Phase 10D. Existing valid octave values retain
their meaning; the new representation additionally preserves the raw request.
No compatibility reader or migration is required by this approval.

Earlier records saying these six scopes await approval are historical evidence
of their state before this authorization. This record supersedes that approval
status only. Their limited conformance claims and unresolved full-phase work
remain in force. The six approvals do not close any master criterion by themselves.

## Integration method and falsifier

Script v2 already exists in the uncommitted draft. Apply the Root, Chord/color,
Arp and Parameter patches, then the editor variant composed with those changes,
then the library-graph, note-config and note-pool integration supplements in that
order. Do not apply the alternative standalone editor patch as well. Retain the
original nine proposal/supplement artifacts byte for byte as evidence.

The current complete Rust source is byte-identical to the already verified
all-proposals private composition. Recheck that equivalence against all Rust
files, then run the complete repository and normal-consumer gates on the actual
integrated worktree. A prior private run does not replace the current repository
gate. Review the integrated delta and final evidence under the established
fresh-context same-family branch-only waiver while qualifying readers remain
unavailable. That waiver cannot qualify merge or release.

Wrong patch composition, a lost authored value/ID/reference, incompatible old
input silently accepted as a changed contract, disagreement with the previously
verified composition, a failed gate or a consequential review defect blocks
integration acceptance. Optional implementation detail does not block it.
Do not reinterpret previously qualified narrower witnesses as full V1/compiler,
identity, sampler or Phase 10A completion.

## Adjacent work

The in-progress Delay mode/tempo work is preserved separately in the local task
artifacts and removed from this integration's source inputs. Its design reader
found unresolved scheduled-tail and inverse-tempo arithmetic questions; those
are not authorized or qualified by the six model approvals. Resume that work
against the approved model after this integration is verified. All remaining
Work/S007/P07 and the full Phase 10A completion audit still bind. No stage,
commit, merge or push occurs in this integration.

## Recorded integration result

The [quality record](reviews/phase-10a-approved-model-integration-quality-results.json)
retains authorization, exact patch order, source equivalence, review and command
receipts. All 1,225 Rust files match the previously qualified full composition;
eight unchanged-composition checks are reused with that explicit proof. The
actual integrated worktree separately passes all 39 repository/conformance
commands without warnings. Initial direct checks pass 320 document tests,
74 actual bridge tests and 152 application parameter tests; full normal-consumer
and configuration coverage runs in the complete gate. The fresh code read found
no consequential defects. No listed approval remains pending; full-phase
qualification and the three open master criteria remain unproven.
