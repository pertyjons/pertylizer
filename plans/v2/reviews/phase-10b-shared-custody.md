# Phase 10B shared recording custody seam

Status: verified note-only refactor, 2026-10-28, under the core Rust gate and
independent review below.
The only implemented canonical context remains note recording.
No audio custody, mapped producer/consumer or phase exit is accepted here.

The bounded `RecordingOwner` now uses `CaptureBackend::Context` and its sealed
`RecordingContext` laws for draft validation, owned projection and ordinary
candidate preparation. The existing note mapping and pre-admission preparation
bound live in `recording/notes.rs`. A backend cannot define a new canonical
context outside the domain crate or replace the common publication protocol.

Open-lifetime checks, original-tempo acknowledgement, snapshot entitlements,
quality/version observations, fixed attempt input, acknowledgement, successor
admission, disposal and runtime access remain shared. The final successful
source loan still encloses canonical publication and historical-result storage;
scheduling follows storage and source-loan release. Replays still report current
quality independently from immutable history, including observation outages.

Backend arm preparation receives the actual serial owner's immutable
`ApplicationRead`. The owner obtains and passes its own observation; the value
is cloneable and is not itself a source capability. This guarantees the origin
of this argument when called through the owner, not when a backend is invoked
directly. It makes the observation available for the future mapped backend;
it does not implement that backend's real program/activation authority check.
Retained backend counts use `CaptureRowCount`. Replies borrow the context's
optional owned projection, instead of assuming every projection is a note slice.
All local note consumers have been updated with the clean Rust API break.

Note-draft construction uses fallible exact reservation and checks the granted
capacity against the same combined projection entitlement before populating the
vector. The added adversarial witness constructs a sparse, over-reserved owned
projection and directly calls the sealed note policy, verifying requested-budget
refusal before any draft allocation. It does not inject allocator over-grants;
the separate granted-capacity guard received author/independent code review.
The source fixture also checks the shared frozen document identity, revision,
current editing revision and runtime session instance. Twelve serial-custody
tests and the actual native recorder witness exercise lost acknowledgement,
retries, late quality, publication fences and failures; the additional direct
note-policy test covers the capacity refusal.

All 19 core Rust gate commands passed without compiler warnings on unchanged
source hashes. The [author-annotated receipt](phase-10b-shared-custody-quality-results.json)
records terminal commands, outcomes and log/source hashes. The
[independent read](phase-10b-shared-custody-review.txt) found no blocking code
defect and identified C1–C3 documentation/test repairs plus open audio contracts.
The [focused read](phase-10b-shared-custody-rereview.txt) confirmed the code repairs
and identified stale method-status summaries. The final core run also repairs
a test's private-method visibility mistake caught by the preceding run. The
[final reread](phase-10b-shared-custody-final-rereview.txt) confirms that public
immutable-document identity and revision/runtime checks support the corrected
claim, and that all method-status summaries retain the audio blockers. Its
minor NOW antecedent finding received author self-audit. The reader authored no
change and delegated nothing; invocation restrictions are recorded in the
receipt. Superseded runs do not qualify the final code.

The core Rust gate applies to this admission/API refactor: no feature,
dependency, build configuration, persisted format or supported wire contract
changes. Independent consultation of the
[audio custody frame](../phase-10b-audio-custody-frame.md) found unresolved
authority contracts M1/M2: program/activation delivery and the concrete
unforgeable evidence boundary. Dependent audio implementation is forbidden
until those contracts are framed and independently reread. The lease-backed
primitive, pre-edit resource reservation, shared material builder and mixed-kind
registry requirements M3–M5 are explicit future prerequisites, not implemented
functionality or whole-method acceptance.
Audio still must join this same registry, including eventual mixed note/audio
row kinds; a disconnected second protocol cannot qualify it.

The [10B completion frame](../phase-10b-completion-frame.md) and all its work and
exits remain required. Actual mapped `ImportRecordedAudio`, incomplete recovery,
audio replace, concrete job consumers and all 10C–10E obligations remain open.
