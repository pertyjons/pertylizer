# Phase 10B renderer construction storage

Status: core/release/MSRV gates and fresh design/code/focused reads pass under
the documented same-family waivers; final evidence read passes, 2026-10-30.
No phase exit.

RendererStorageQuote inspects the borrowed compiled plan before renderer arrays
are constructed. It checks count/product/sum/layout arithmetic and composes the
existing live-registry and producer-runtime backing bounds. Local retention
covers all 21 fixed retained arrays and every scheduled history payload.
Construction additionally charges both per-record ramp scratch arrays. Headers,
allocator overhead/RSS, the passed Arc/plan and its sampler/PCM/source owners,
later mixed-partition binding and subsequent copies remain separate. No complete
native runtime grant is claimed.

Every local array uses one fallible exact reservation and guarded filling.
History retains its existing Box slice representation: conversion sees a full
exact-capacity Vec, so it needs no shrink allocation. Zero reservations allocate
nothing. Partial failures propagate typed stage/role errors and destroy owners
cold. The private shape uses the existing PreparationEntries newtype; primitive
counts remain confined to intermediate layout arithmetic. The earlier
maximum-block validation remains first; new layout refusal
can precede later identity or producer allocation failure. A failed candidate
publishes nothing and cannot mutate a separately sounding renderer. The hot
path, successful reports, ramps, Script seed rules and transfer representation
are unchanged. No shipping dependency, feature, unsafe or persisted/wire meaning
changes.

The complete d967b4da prepare_mixed body is frozen, with only its associated
function name/visibility changed. A test-only thread-local selector outside that
body routes actual ordinary and mixed owner construction through the reference;
it resets on unwinding. Parent extraction bytes are checked against Git and the
full normalized body is compared after its declared adapter.

Five controls pass on the final typed source. They measure allocation-free
quoting, actual peak/retained backing and exact capacities, all-field initial Debug parity, voice Script seeds and grouped
ramps, finite bit parity and positive audio, all renderer reservation ranks in
both failure modes, cold cleanup/unchanged caller state/old sound, separate
identity and producer failures, and zero/extreme arithmetic/layout refusal.
Mono witnesses use native mono oscillator/Script and latency paths; stereo
witnesses cover voices, feedback, delay, Scripts and actual combined runtime
parameter/internal producers. Existing stereo Mix ports are not coerced into a
mono output. Every positive renderer role is inventoried, and actual allocation
counts include history, scratch, registry and producer reservations. The six
stereo reservation sequences have 9, 26, 19, 23, 24 and 23 positive ranks, with
24 distinct roles; both failure modes reach the same first-success rank.
Twenty-seven mono/stereo/block/graph combinations measure quote and allocation
behavior. Seven nonempty layout/graph witnesses produce positive audio; empty
graphs deliberately remain silent.

Initial setup needed corrected identity import/error wrapping, Shape visibility,
OfflineEvent/identity-variant types and ScriptVoiceId comparison. The first
voice fixture declared an envelope edge as Audio instead of Control; the first
mono fixture reused a stereo Mix. The corrected witnesses respect existing
admission and do not weaken production rules. Author self-audit replaced raw
private shape fields with typed entry counts; final gates were restarted and
passed on those final hashes rather than reusing the earlier representation.

All 19 core commands and three release/MSRV controls pass without warnings or
errors against five frozen Rust source hashes. The default engine library has 1269 passed and
one ignored; the mixed library has 1414 passed and two ignored. Full ignored
names/reasons match the preceding committed warning component. Both targeted
release and MSRV filters run all five new controls. Gate receipts retain exact
source/log hashes and recorded terminal outcomes.

The author framed the method and falsifiers before implementation. Fresh Terra
design and code reads found no blocker. A focused code reread confirmed the
subsequent typed-count repair changes no bound. Final evidence review found no
concrete blocker after verifying current and per-command source hashes, all
22 log hashes and recorded outcomes, distinct-parent ignored rows, full parent
extraction/body parity and the allocation/failure/audio controls. The reader did
not rerun the gates; recorded terminal results remain the execution evidence.
Claude's recorded October 29 weekly quota remains unavailable before
November 2; the user authorized fresh GPT-6.1 Terra fallback and prohibited
Gemini/agy. These reads use same-family waivers, not qualifying different-family
independence, and cannot qualify a merge or release.

The complete compiler/renderer/shared/native grant, subsequent owners, native
source/host qualification and all other unfinished 10B work remain open. Finish
all 10B, then stop before 10C-E.

Artifacts: [quality results](phase-10b-renderer-storage-quality-results.json),
[design read](phase-10b-renderer-storage-design-review.txt),
[code read](phase-10b-renderer-storage-code-review.txt) and
[focused typed-count reread](phase-10b-renderer-storage-code-focused-review.txt),
[final evidence read](phase-10b-renderer-storage-evidence-review.txt) and
[document gate](phase-10b-renderer-storage-document-gate.json).
