# Stable parameter-reference boundary

Status: user-approved and integrated into the uncommitted worktree, 2026-10-25.
See the [six-scope approval record](../phase-10a-approved-model-breaks.md).
The stable-reference exit remains open; this audit qualifies no whole-phase exit.

## Approved contract

`ParameterSelector` separates fixed native descriptor keys from retained,
owner-local Script IDs. The persisted forms are `{"native":"volume"}`
and `{"script":"0"}`. Script IDs retain strict canonical decimal-string encoding;
zero is a valid local ID. An explicit concrete owner or relative placement/track
binding supplies the Script identity. No name fallback exists.

The selector replaces strings in absolute project/track automation, track-owned
ThisTarget, pattern/clip Node targets, clip ThisTarget, ModMatrix parameter sources
and destinations, and Mod Grid absolute targets. Resolved clip targets retain
the typed selector. Existing Script-binding addresses keep their distinct native/
Script saved shape and reuse the same known-owner validation helper.

The user approved the required Mod Grid root and parameter selector together
with the other four scopes. Integration applies Root before ParameterSelector;
Script-v2, Chord/color, Arp and editor approvals retain their exact listed scope.

## Approved prototype-version decision

Keep this unfinished Project prototype change unversioned. The Root prototype
has no native-file envelope/version yet; adding that envelope belongs to 10D.
Closed, explicit selector tags make old string-valued fields fail at decode,
including native keys: they are never silently reinterpreted. Nine contextual
old-input rejection probes exercise all changed target families. Approval covers
this prototype-version decision and corresponding Rust field break without a
compatibility reader or migration. It assigns no new meaning to an existing
native-file version or serialized field.

## Validation and role preservation

Root identity/role and structural validation precede the new parameter checks.
A Script selector must identify a reserved ID in the explicitly selected Script's
retained history, even for a retired knob. Native names on Scripts, Script IDs
on non-Script owners and unreserved bound Script IDs fail with an owner/context
specific error. Native descriptor availability remains compiler admission.

Unassigned node slots and absent automation-track targets retain typed editing
intent without inventing an owner. Each subsequent explicit binding validates
that owner's history. Concrete nodes are checked even when the placement's
instrument does not own them; a valid such binding retains the preexisting
DifferentSourceOwner semantic refusal. Pattern ThisTarget and unsupported Mod
Grid relative targets remain refused. ModMatrix graph/ordinary-node restrictions
and Mod Grid DSP/Note Grid role checks remain in force.

## Constructive evidence and falsifiers

The normal-dependency consumer now has twenty tests, including six new tests.
One composed root puts active/retired Script IDs through all nine target families,
serialization/revalidation and semantic lookup. Eighteen isolated negative cases
check each family's exact native-name/unreserved-ID context and owner. Additional
checks cover explicit unbound intent, later binding refusal, old-string rejection
in every persisted family, different Script histories, atomic failed preparation
and real independent copy into a new project namespace. The source stays unchanged
and copied owners remap while local IDs remain local. Existing copy walkers need
no alternate rewriting route: the selector is an owner-local leaf copied with
its owning/bound Script. The central Script-binding checker is shared.

The implementation fails if any family accepts a key-only Script identity, an
unreserved ID resolves in a bound Script, a missing owner is guessed, graph roles
widen, copy changes the local namespace, old input is reinterpreted, or an invalid
publication changes revision/content. Optional implementation detail does not
block acceptance. This scope is authored identity and semantic target lookup;
no renderer or native-file reader is enabled by the change.

## Remaining qualification

The [integration record](../reviews/phase-10a-parameter-reference-integration-results.json)
retains all 29 primary repository checks, nine focused checks for each Arp and
combined Arp/Chord-color composition, source/log hashes and exact restoration.
Both parameter/Arp/color patch orders produce identical combined sources.
The primary has 79 changed Rust paths, Arp 81 and the combined composition 87,
with 46 other frozen inputs each. Main's 66 changed Rust paths remain unchanged.
All 497 Project tests, twenty consumer tests and fifteen boundary checks pass.
The V1 field inventories are unchanged; their legacy target-resolution gaps stay
unqualified, so this proposal claims no V1 importer or value-fidelity result.

A fresh same-family code reader found no blocking defect in the complete source.
Both design and code-review waivers are explicit because Claude exhausted its
quota and Gemini could not authenticate with its unsupported client. Neither
waiver can qualify a merge to main or release. The user has now approved the
parameter and Root breaks and their combined source is integrated. The complete independent stable-reference audit remains
a separate whole-exit obligation after this specific gap is repaired.
