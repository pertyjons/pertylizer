# Phase 10B confirmed runtime observation identity

Status: verified readonly component, 2026-10-28. No mapped audio
backend or Phase 10 exit is accepted.

The coordinator retains the complete host-confirmed Work rather than its
revision alone. `RuntimeObservation::audible_sequence` and `audible` are derived
from that same value. Recompiling the same revision receives a distinct checked
sequence; queued, compiling, prepared, installing and refused work preserve the
previous confirmed value. End observation clears both fields. This observation
records the generic host's confirmation; it does not prove native rendering or
PCM provenance, since the manual confirmation path remains available.

`RuntimeOwnerIdentity` retains the coordinator's existing strong private owner
Arc and compares allocation identity. It has no public constructor, default or
serialization. Retaining the strong owner prevents allocation reuse while any
observation can be compared. Different coordinators can have identical public
session, revision and confirmed-sequence labels but different owner identities.
`ApplicationRead::same_project_lifetime` compares the existing actual open-owner
capability, including across edits, rather than comparing public labels.

Three new tracker tests cover same-revision recompilation and each pending
stage/refusal/end/restart, independently confirmed foreign coordinators with
identical public tuples, and actual project lifetimes under deliberately equal
public labels. All eleven coordinator tests pass. The existing real compiler
and owning-session witnesses additionally check the recorded sequence after
successful software rendering/collection and host acknowledgement, preserve it
on actual compiler refusal, and leave it absent before first acknowledgement.
They do not independently bind that sequence to a native source. All three
feature-enabled application host tests passed before the final assertion
repairs; their final versions are covered by the complete gate below.

The [independent code read](phase-10b-runtime-identity-code-review.txt) found no
blocking defect. Its three low findings were repaired: compare both confirmed
foreign tuples, assert the old sequence throughout preparation and assert None
through initial real-host stages, and clarify host confirmation in the getter
documentation. The [focused reread](phase-10b-runtime-identity-code-rereview.txt)
found no defect in those repairs. Both readers used fresh Claude Code contexts,
read the uncommitted change themselves and delegated nothing. Invocation
restrictions and author-computed hashes are recorded in the quality receipt.

The initial complete run passed all 32 commands but predates the final test and
documentation repairs and is superseded. All 32 final complete-gate commands pass without compiler warnings or errors,
with unchanged hashes for the four modified Rust paths. The
[author-annotated receipt](phase-10b-runtime-identity-quality-results.json)
records commands, outcomes and log/source hashes. The
[final bounded reread](phase-10b-runtime-identity-final-review.txt) confirms the
command coverage and supported conclusions. Its two low documentation findings
received author self-audit: the future notice-matching predicate is explicitly
new work, and NOW lists the owner/lifecycle/evidence work as well. A separate
final fast documentation gate checks the final documentation payload. No manifest, dependency,
build configuration, persisted meaning, wire contract or unsafe code changed.

The [audio custody frame](../phase-10b-audio-custody-frame.md) separately records
its independent construction consultation. Its M1/M2 runtime delivery and
concrete host-evidence blockers are resolved at the method level only. The final
reader's narrower end-observation, pre-compilation quote, preserved full-Plan
work and slot-preflight findings are incorporated as requirements. A
[further focused read](phase-10b-audio-authority-repairs-review.txt) found the
needed borrowed coordinator preflight paths and stale component-status wording;
both are now explicit, without claiming their implementation. Actual
managed compilation/runtime storage, render/collect/confirmation entry points,
private native evidence, lease-backed primitive/material builder and the single
mixed note/audio registry remain required implementation. Incomplete recovery,
audio replace, concrete job consumers, adapters and all 10C–10E obligations
remain open under the [completion frame](../phase-10b-completion-frame.md).
