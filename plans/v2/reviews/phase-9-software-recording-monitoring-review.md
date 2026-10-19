# Software mixed note recording and monitor controls

This delivery covers the maintainer's selected normalized software keyboards
and existing master tap in the actual `v2-mixed-app` route. It does not accept
Phase 9, external PCM, project insertion/projection, production capacity,
physical timing or native-device quiescence.
[ADR-0094](../decisions/ADR-0094-software-mixed-recording-and-monitoring.md)
owns the accepted software boundary and corresponding current specification
amendments.

## Observable controls

The application controls exercise real saved-project lowering and the owning
switch/control/audio paths. Both keyboard sources publish before voice
admission. The voice-capacity control must actually retain an input whose sound
onset is refused, with Arrival raw time distinct from sound's forward estimate.
No project digest changes from capture or monitoring. Generated focus closures
are distinguishable from performed releases; repeats and unmatched releases do
not create packet gaps or leaked raw holds.

At 44.1, 48, 96 and 192 kHz, recorded/observed audio is compared bit for bit with
an unrecorded/unobserved application reference under 1, 63, 64, 255, 256, 511 and
1024-frame callbacks. Every callback measures allocations and deallocations.
Real threads, a stalled control consumer, held input and a plan edit exercise
owning queues rather than a serialized mock. A stalled master reader must count
lost frames, and disabled/reopened subscriptions must receive fresh valid data.

Fixed continuation must produce a successor plan/generation without replacing
the capture session. A changed voice program must reset sound, end the old tap
and reopen a fresh tap while the raw onset/release keep one monotone capture
epoch. A late refused reset must retain the old tap's plan/generation and leave
it unended until an actual retry installs. An unacknowledged observation
installation must not park a sound edit. Paused/looping/seek performances remain
raw session data without fabricated song positions.

The actual 4097th raw event must exhaust the declared 4096-cell ordinary store,
latch the complete host silent and retain all 4096 admitted records. Filling
both result slots refuses another arm without replacing sound or prior takes.
Four closed result owners fill the switch's declared registry; explicit owner
transfer frees one place without mutating the transferred data. Reopening uses
fresh session/source ownership.

Quiescent removal covers zero, one and several callbacks after a captured onset.
Available real sound reports are recovered without a final GUI poll; normal
stops remain complete even when sound metadata is unresolved. Remaining metadata
is explicitly unresolved at shutdown and may have sounded. A returned audio
owner racing the first GUI drain is joined after observing backend destruction. Backend field destruction must
also retain interrupted raw payload, but report failed sound/observation custody
instead of fabricating an owning audio return or native fence.

Core controls reject simulated provenance and fixture source rebinding for the
software recorder; source identity remains checked. A pending sound packet
prevents sealing until its separate refusal resolves. Ordinary/loop projection
refuse the session context, and initial held/controller snapshots remain
available. Closed contexts retain their prepared frame rate after a device
change; a mismatched arm rate refuses without consuming a take. Classified late
interruption preserves pending sound metadata, and repeated closure seals after
resolution or explicit shutdown uncertainty. Requested Rust layout accounting includes the complete preallocated
sound-outcome sidecar; a grant one byte below that actual charge refuses before
input admission. The supplemental common admission likewise rejects an
insufficient shared grant. No callback-purity allowlist exception is introduced.

## Qualification and verification boundary

The finite raw performance has no canonical project destination/revision or
musical mapping. Tap reads label a plan and generation, count loss, and have no
sample-time alignment or device-output claim. Supplemental payload grants
exclude separately admitted sound plans/renderers, allocator bookkeeping and
compiler/process heap. No CPU coefficient or production deadline is inferred.

The complete 24-command repository gate passed, including the evidence simulator,
checker tests, default/headless/all-feature configurations, Rust 1.98 and explicit
mixed GUI/core coverage. All 17 new application integration controls, eight core
software-recorder controls, supplemental admission and 14 callback-purity checks
passed. Fresh read-only Claude review covered the uncommitted code and exact
specification/acceptance artifact; no blocking findings remain. These controls
and checks do not select production limits or accept Phase 9.
