# Phase 10A sampler effective pitch state

Status: implemented and verified state invariant for the common sampler player. This implements a
required state invariant of the multizone design; it does not accept the sampler
exit, enable multizone admission, or replace the remaining context/order/seek/
resource/policy and Project-to-Core work.

## Falsifier and current evidence

The active generic player retains only the playback rate derived for its current
zone. It cannot recompute that rate when a different zone is resolved without
another pitch write. A test-only owner-checked cursor rebind can expose this:
retain the player between quanta, select another zone of the same prepared map
with another root/fine tune and PCM, and supply no scalar controls. The current
player reads the new PCM at the old zone's rate. This is not an admitted multizone
note-start route and must not be presented as one.

The change is wrong if a selected root/fine change uses the preceding zone's
rate, if it infers pitch by reversing a rounded rate, if the effective pitch
bypasses slot composition, if reset/resources failure lose their existing
behavior, if the state is undercharged, or if established singleton renders
change bits.

## Player invariant

Keep the last applied effective pitch as Frequency in NodeState::Sampler and
its quantum-local SamplerRun. Start and RESET use Frequency::ZERO. A scalar pitch
control stores its already composed Frequency, then derives rate with the
existing binary64 frequency-ratio/fine-factor arithmetic. It does not read a
key, reconstruct a base, recombine modulation, or derive pitch from rate.

After resolving and validating the current map/cursor/PCM at quantum entry,
derive the initial local rate from the stored pitch and resolved zone. This is
one fixed computation outside the sample loop. An unchanged zone/pitch repeats
exactly the old arithmetic, so rate caching cannot accumulate error. A future
frame-positioned selection must use the same computation after switching its
source; no production selection is added in this change.

Retain the rate field as a derived playback cache. Write both pitch and rate
back at quantum end. Missing/foreign map or PCM returns before either field or
any controls change, as today. Ordinary trigger and release do not reset pitch;
only RESET does. Extend the existing test-only state-control reader to report
the applied pitch. It is not a production state reconstruction authority.

Add Frequency to the registry's actual sampler state payload attribution and
update every repository-local state literal. This is a clean change to the
experimental Core Rust enum under the standing synth_engine_v2 API approval;
there is no persisted/wire field, unsafe code, shipping dependency or new
ownership/continuation eligibility. Fixed storage remains independent of zone
count; PCM/map ownership and continuation refusal remain unchanged.

## Verification and stopping rule

Use the same actual kernel/state with one and two zones. Check a non-twelve-tone
tuning, distinct roots/fine tune/PCM, rebind in both directions without a new
pitch write, and exact interpolation/rate against an independent arithmetic
oracle. Check sample-positioned pitch/retrigger/reset in the real renderer,
effective modulation plus per-note bend/override composition, and zero render
allocation. Keep the entire legacy sampler and loop-bound suites bit-exact,
resource-failure controls, registry bounds, source purity and the core gate.

A stale-rate output, lost effective pitch, unexplained rate rounding change,
resource mutation, false charge or unfilled ownership contract blocks this
invariant. This does not qualify a timed selection packet or a full multizone
consumer. All other Phase 10A obligations remain binding.

## Qualification record

The old player fails the new owner-checked root-rebind witness at quantum 1,
zone 1, frame 1. Three new tests now pass: 19-TET rebind in both directions
without another pitch write; pitch retention across idle/gate/off and clearing
on interior RESET; and actual renderer output/state under modulation, bends,
override and voice-steal reset. Every new render/kernel call is allocation-guarded.
All 22 existing sampler/loop-bound tests and four map tests remain green.

All 31 Main checks and eleven focused checks in each of four model compositions
pass. Both patch orders agree and exact standalone sources restore. Fresh design
and final-code readers report no defects under the same-family waiver (Claude
quota; Gemini client/authentication failure); these cannot qualify main merge or
release. The [verification record](reviews/phase-10a-sampler-pitch-quality-results.json)
retains source/log hashes and explicit limits. Master status stays five checked/
three open. Full timed multizone and Project-to-Core integration and all other
Phase 10A Work obligations remain binding.
