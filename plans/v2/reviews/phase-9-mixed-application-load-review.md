# Combined mixed application load and endurance controls

## Question and predeclared falsifiers

Can the actual default-off `v2-mixed-app` owner sustain compiled playback, both
normalized keyboard sources, raw note recording, master monitoring, transport
and repeated plan replacement together, while keeping its declared bounds?
This is a software experiment, not Phase 9 acceptance, production capacity
selection, a device deadline or a physical input/output measurement.

The controlled workload must execute both compatible master edits and changed
voice resets, pause/play, seek/loop, monitor disable/reopen, a stalled control
consumer, repeated complete takes and explicit closed-owner transfer. Compare
its samples bit for bit with a second application owner receiving the same
sound inputs and edits with recording and monitoring disabled. A missing admitted
publication inside the capture window, pending metadata on a sealed take, stale monitor plan, missing
required operation, changed reference samples, callback allocation/deallocation,
undeclared notice, failed joined custody or growing retained-owner count fails.
Record grants and sampled source-stage/protected-release pressure separately;
those samples do not measure every ring or a whole-process heap high-water mark.

Negative controls must combine recording and observation with real voice
refusal, source staging pressure, raw storage exhaustion and retained-result
limits. Overload must remain visible, preserve accepted raw input and respect
the existing terminal fault scope. These controls do not change capacities.

A separate opt-in release replay records callback-only elapsed observations,
callback frame/rate denominators, median/p99/maximum, environment and a source/
project fingerprint. It uses the same deterministic workload but no reference
renderer or allocation-counter wrapper in the measured callback. Compilation,
control work, queue waiting, hashing and reporting stay outside that interval.
Allocation-checked replay supplies separate correctness evidence. Instrumented
and timed runs are distinct: observed maxima are not worst-case bounds, and
callback wall time under this synthetic fixture does not qualify production.

## Verification status

All four deterministic controls and the explicit release replay passed. The
complete 24-command repository gate also passed, including the deterministic
evidence simulator, 41 documentation-checker controls, workspace build/tests,
Clippy, mixed/headless/GUI configurations and Rust 1.98. Fresh read-only Claude
review covered the uncommitted harness and method, with focused rereads of the
monitor-freshness repairs and the final retained observations. No blocking
review finding remains. These checks do not qualify production or accept Phase 9.

## Workload and measurement boundary

The saved `subtractive-voice` project drives the actual application switch and
lowerer. Each session records 32 normalized keyboard events across eight edits
(six compatible master changes and two changed-program resets), then re-arms
for another two events while retaining the first result. The third arm must
refuse. Pause/play, loop selection, seek, monitor disable/reopen and a 96-callback
control stall occur during the first take. Capture starts only after an actual
observed engine-clock advance: buffered subquantum callbacks can legitimately
leave that clock unchanged. Input before the arm window is not a lost record.

Each warmup must produce nonzero confirmed-plan output before any live note,
so later live sound cannot mask missing compiled playback. Seek checks the
callback-adopted anchor position. After every edit, after the control stall and
after reopening, monitoring must complete two distinct real read requests and
supply nonempty current-plan frames within 14 stepped callbacks. Two completions
exclude the one read that could already have been pending. This yields ten
required monitoring checkpoints per session. A separate negative control
pauses cold monitor-read submission and reconciliation while preserving the
nonempty cached view and
requires the freshness check to fail. It then resumes reads and requires
recovery; disabling and reopening monitoring is checked separately. The fault
injection exists only in test builds.

The checked arm compares every sample's bits against a separate unrecorded,
unmonitored application owner on the same stepped worker thread. Both owners
receive identical sound input, edits and transport commands. Bounded command/
reply queues synchronize the driver outside callback execution. This proves
cross-thread owning transport under a deterministic schedule, not arbitrary
simultaneous control/audio interleavings. Existing concurrent controls remain
required. Each source snapshot checks staged plus protected cells against its
32-cell grant. Sampled tombstones, monitor loss/backlog, raw requested-layout
bytes and the 37-MiB supplemental reservation are reported separately. The
reservation excludes sound owners, compiler heap and allocator bookkeeping;
it is not a measurement of resident memory or whole-process peak allocation.

The explicit release run performs 32 checked and 32 timed sessions at each of
44.1, 48, 96 and 192 kHz, with 1, 63, 64, 255, 256, 511 and 1024-frame callbacks.
The complete checked/timed audio hashes, callback counts and frame totals must
agree. Timed observations include setup, edit settlement, stopped transport,
control stalls and removal callbacks; they are a declared mixture, not an
isolated DSP-kernel benchmark. Quantiles use nearest-rank p50/p99 within each
callback-size group. Buffered callbacks need not do proportional DSP work; groups are not per-frame
CPU coefficients. Clock-bracketing overhead is included without subtraction. There is no
elapsed-time pass threshold.

The report includes runtime `rustc --version`, OS/architecture/parallelism, enabled application
feature flags, runtime Rust-flag environment, the test executable SHA-256 and a
working-tree snapshot SHA-256 over workspace Rust/manifests/lockfile, Cargo/toolchain configuration and the
saved project. Collection checks that source snapshot again at the end. The
snapshot and runtime compiler query are not embedded proof of every compiled input; the executable hash
identifies the actual binary. Preserve the build command and frozen source
state with the report. Observer clocks, output hashing, allocation wrappers and
reference rendering do not execute inside a timed `process` interval, but their
surrounding work and ordinary host scheduling can perturb subsequent samples.

The source-stage overload control uses both full 16-key tables, actual live-hold
refusals and 512 bend publications before protected releases. Both source lanes must actually reach their 32-cell combined staged/protected
charge, and the result must contain exact `StageFull` splits and live `Hold`
exhaustion reports. All 576 raw records must survive, and both source lanes
must eventually become empty.
The terminal control first installs monitoring and an edit, then exhausts raw
storage while combined output is demonstrably sounding: two callbacks must be silent, all 4096 accepted records must remain
available, and retirement must report the fault rather than successful custody.
The normal replay also exercises both retained-take slots and moves each closed
owner out before reopening. The existing four-owner registry control still owns
full-registry refusal coverage.

The application does not enable ADR-0093's authored-runtime or internal emitter
programs. Its separate six-class core calibration remains necessary; this
application replay does not substitute for simultaneous six-share reselection,
representative production projects, external PCM, physical timing or native
backend qualification.

## Commands

The ordinary feature gate runs the four deterministic controls; the longer
measurement is intentionally opt-in:

```bash
cargo test -p pertylizer --no-default-features --features v2-mixed-app \
  --lib lowering::tests::app::mixed_load
CARGO_BUILD_JOBS=2 cargo test -p pertylizer --release --no-default-features \
  --features v2-mixed-app --lib calibrate_combined_mixed_application_load \
  -- --ignored --nocapture --test-threads=1
```

Compilation and measurement are separate from the complete repository gate.
Run the elapsed replay without that gate running concurrently. The local run
makes no CPU isolation, frequency-governor, hardware or representative-workload
claim. A stopped, incomplete or failed run cannot supply passing evidence.


## Retained local observations

The [verbatim report](phase-9-mixed-application-load-results.txt) retains the final
successful release run after the strengthened falsifiers. At each rate, both
arms completed 32 sessions, 64 takes, 192 compatible installs, 64 reset installs,
320 mandatory fresh-monitor checkpoints and 1088 retained raw events. Each arm
executed 42559 switch callbacks and 13216896 frames per rate. Those totals cover
the observed owner; the checked arm additionally renders its independent
reference. These are generated workload counts, not simulated source/device
completeness claims.

The report owns the actual source/executable hashes, reservation, sampled queue
pressure, monitor losses and all per-size timing observations. The local Linux
x86_64 run queried rustc 1.99.0 and reported 24 available logical threads. The
build used the exact command above, without a concurrent repository gate. No
CPU affinity, governor control or representative device load was established.
Earlier replays were repeated to repair/strengthen correctness falsifiers;
there was no timing threshold or fastest-run selection. The final source
snapshot stayed unchanged during collection. No production limit or Phase 9
exit conclusion is derived from these observations.
