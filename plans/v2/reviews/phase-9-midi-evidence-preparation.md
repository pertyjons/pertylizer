# Isolated MIDI evidence preparation

Status: implemented and verified for isolated Linux synthetic controls and the
probe-owned virtual diagnostic. No physical collection is authorized by this
preparation method. This is EVD-0016
preparation, not a native V2 event adapter, a selected estimator or physical
clock qualification.

## Requirement and question

The repeated autonomous audit found that Phase 9's isolated MIDI evidence path
has not been built. ADR-0022 permits isolated EVD-0016 probes while forbidding
new production host-timestamp consumers. Prepare an executable, bounded probe,
a strict offline analyzer and discriminating synthetic controls. Have the
method independently reviewed before any timestamp observation, including the
private virtual diagnostic. This review covers implementation, synthetic controls
and that virtual diagnostic only; it authorizes no physical capture. A separate
physical collection method must be independently reviewed before collection,
with predeclared counts, cadence, duration, retention, candidate estimator/analysis,
uncertainty terms and actual reference apparatus under ADR-0022 and PROCESS.md.

Can the selected connection's native MIDI callback timestamps and independent
samples of its actual ALSA queue clock be retained against one explicit observer
clock, with truthful identity, units, callback-side retention and source
provenance? Loss before the callback is unobservable through this midir API and
must be recorded as unavailable, never zero. The probe must
not mistake callback arrival time for an independently observed source clock.

## Falsifiers and stopping rule

- **M1: silent callback-side loss or truncation.** Every publication that reaches
  our callback is retained or explicitly counted as outside the finite window,
  dropped by our buffer, truncated by our payload bound or faulted. Callback-side
  completeness must never imply complete native delivery: midir/ALSA overruns,
  read errors and decode skips before the callback remain unobserved. Calling
  native delivery complete or reporting its unknown loss as zero blocks acceptance.
- **M2: wrong connection clock.** A source/port/queue or connection-generation
  mismatch, ambiguous discovery, non-real timestamp mode or reused native IDs
  must not be accepted as the selected connection's clock.
- **M3: units or origins conflated.** Native microseconds, queue nanoseconds,
  observer nanoseconds and their clock domains remain distinct. Joining traces
  with different or unknown observer domains, or aligning their first samples
  to invent an offset, blocks acceptance.
- **M4: arrival used as a bridge.** Two worlds with the same driver timestamps
  and callback arrival observations but different clock offsets and transport
  delays cannot establish one mapping. A callback-arrival fit or extra arrival
  samples must never substitute for independent clock observations.
- **M5: callback work escapes its bound.** Per-message heap allocation/free,
  locking, output I/O, logging or unbounded payload retention in the collector
  callback blocks acceptance. The isolated observer-clock read is measurement
  work, not a production audio callback or a zero-overhead claim.
- **M6: ambiguous artifacts.** Unknown, missing or invalid fields, overflowing
  arithmetic, duplicate identities, sequence holes without attribution, or an
  interrupted file accepted as complete blocks acceptance.
- **M7: false timing conclusion.** Missing clock freshness, physical reference,
  clock-domain evidence or native liveness cannot become zero uncertainty or a
  supported hardware mapping. Declaration fields are not independent proof.
- **M8: unreproducible source.** A dirty/changed source, wrong dependency profile
  or executable/source mismatch must not yield a clean, reproducible observation
  artifact.
- **M9: unsettled ending or ignored observable failure.** An error exposed by our
  source/query/writer operations cannot disappear behind callback-side success.
  The ignored midir queue-start/cleanup sub-results are unobserved, not successful;
  query running state separately. Keep recorder storage/counters outside midir
  userdata so a handler/join panic cannot erase the retained prefix. Surviving
  prefixes and an observed close return do not prove native cleanup or quiescence.

A false claim, uncontrolled loss, identity/clock hole or method incapable of
supporting its stated acquisition question blocks acceptance. Optional detail
does not. This method establishes observation preparation only; F10/F11 and
all existing EVD-0016 physical/platform gates remain unchanged.

## Pinned safe source access

The initial lock resolved midir 0.11.0, alsa 0.11.0 and rustix 1.1.4. The Linux
midir source allocates its own locked ALSA queue and configures the receiving port for real
timestamps from that queue, starts the queue and supplies callbacks with ALSA
real-time event values truncated to microseconds. The callback value is not
an engine SampleTime and is not known to be a physical wire-edge time.

The November 2026 dependency review compared the Linux ALSA backend in midir
0.11.1 with 0.11.0 and the clock wrappers in rustix 1.1.6 with 1.1.4.
The midir backend matches after line-ending normalization. The rustix clock
API, Linux raw time syscalls, vDSO wrappers and libc time syscalls match
byte-for-byte. The probe continues to use alsa 0.11.0. The analyzer accepts
both reviewed triples and rejects combinations assembled across them.
These source checks do not establish a new physical timing observation.

The existing safe alsa API exposes client/port enumeration, a port's
`get_timestamping`, `get_timestamp_real` and `get_timestamp_queue`, plus
`Seq::get_queue_status` and `QueueStatus::get_real_time`. These permit independent
queue observations from a cold observer thread without adding unsafe code or
patching either dependency. Binding must identify the probe's own receiving
port and retain its actual runtime client/port/queue IDs for the connection's
lifetime. Unique probe-created discovery labels are not persistent identity;
ambiguity, missing flags or changed identity refuses the binding. Zero-valued
port/queue IDs and timestamps are not unavailable sentinels: preserve valid
zero values and represent missing access separately.

midir logs input overrun/read errors and silently skips decode failures before
calling the consumer. The safe API supplies no corresponding complete loss
report. Record configured ignore flags; callback payloads and SysEx timestamps
are the library's decoded/aggregated values, not an unmodified wire trace. Its start/cleanup implementation also ignores some sub-results and a
join panic may prevent userdata from returning. These limitations remain explicit
in the artifact. Recorder-owned queue/counter storage must survive outside that
userdata, and a third-party failure cannot turn an unfinalized file into success.

`get_queue_status` alone does not establish a freshness or physical-age bound.
Retain query brackets and actual returned values; mark unestablished freshness
explicitly. A successful safe call is not evidence of a current physical clock.
The callback also omits the native event sender address. Connection attribution
means arrival at this probe's receiving port; a subscription snapshot does not
prove each event's sender. Retain that unavailable observation explicitly.

No source-counter getter or kernel observation absent from the safe API is
invented. Source fingerprints, resolved versions and supported build features
must be recorded and checked before collection. Record the running kernel and
libasound version where safely observable; distinguish build metadata from an
unavailable runtime version. The queue is owned and locked, not inaccessible
to every other client; a foreign-client status query may fail and must be tested.

## Acquisition method

1. Build a non-shipping `pertylizer` example with its controls enabled under the
   repository test gate. Do not add native/system dev-dependencies to
   `synth_engine_v2`; its evidence simulator must stay system-library-free. Do not change V1 MIDI handling, application GUI/input dispatch,
   Sound Core, the existing audio artifact semantics or its frozen analyzer.
   Linux-only development edges to the already resolved alsa/rustix crates may
   expose their existing safe APIs; no new shipping dependency is needed.
2. List endpoints without recording events. Selection keeps the actual selected
   midir port object from that enumeration. Names and row order are display or
   selection information, never persisted source identity. Record a fresh run
   and connection identity independently of reused native numeric IDs.
3. Allocate the bounded single-producer event storage before opening the input.
   Each callback copies a bounded payload prefix and records the original length,
   native timestamp, connection/sequence and observer acquisition bracket. It
   performs no serialization or logging. Payload truncation and exhaustion of
   our recorder buffer remain
   observable. Upstream midir/driver loss is separately unavailable; no zero
   or callback-complete flag may stand in for it. No
   low-value filter silently changes the callbacks admitted to the trace.
4. Independently identify the connection's timestamp queue and query it on the
   cold side, bracketing each query with the same observer clock used for callback
   observations. These query records remain distinct from event-arrival records.
   Missing or failed access is explicit and cannot be repaired by arrival data.
5. Use a named observer domain. On Linux, a safe CLOCK_MONOTONIC read with boot
   and time-namespace attribution permits an independently supplied reference
   to name that same domain. Clock resolution is not clock freshness. If the
   domain cannot be attributed, preserve that limitation and refuse a join.
6. Stop at the declared finite limit or visible fault. Close/join the connection
   on the cold side, drain external recorder storage and finalize callback-side
   loss/end counters. Ignored library sub-results stay unobserved; an observed
   close return proves neither native cleanup nor physical quiescence.
7. Write a new, separately versioned MIDI observation artifact, with closed
   schemas, required fields, explicit unavailable values, canonical serialization
   and source/build provenance. Do not reinterpret or overwrite old EVD-0016
   audio CSVs or existing files. Failed/truncated writes cannot pass validation.

## Offline analysis and references

The analyzer validates the artifact's schema, units, identities, limits, ending
and callback-side loss accounting. It distinguishes retained callback prefixes,
unobserved pre-callback/native delivery, incomplete acquisition and missing
qualification inputs. It never emits a Supported
hardware-timing verdict from these observations alone. In particular, queue
query success does not supply the missing freshness bound.

Paired references and independent bridge evidence must identify their actual
clock domain, acquisition method, uncertainty and connection/artifact binding.
Different observer roots cannot be joined by guessed offsets. The software must
make the missing inputs explicit rather than fabricate an estimator or accept a
caller-provided claim of qualification. Collecting the observation inputs does
not select the deferred mapping policy; ADR-0022 owns that later decision.

The separate physical method must also resolve, on its actual running kernel,
whether queue-status reads and event stamping compute equivalent queue time,
and how concurrent status queries affect the measured system. This preparation
records raw observations and those unestablished properties; it does not assume
that a common queue ID proves either equivalence or non-perturbation. No physical
capture entrypoint is authorized by this implementation/smoke method alone.


## Executable controls and delivery gate

Controls must exercise the actual recorder/serializer and analyzer with fake
source/clock providers. Cover valid finite prefixes, exact units, valid zero
native IDs/timestamps, invalid/duplicate or changed connection identities,
ambiguous discovery and unavailable clock modes, bad
brackets/backsteps, source/observer mismatch, queue pressure, oversized payloads,
source failure, late callbacks, join panic with surviving external storage,
unobserved upstream loss and ignored cleanup sub-results, malformed/partial artifacts,
source changes and the indistinguishable-arrival counterfactual in M4. Required
field and unknown-field rejection must be tested, including unavailable values.
Check actual recorder-callback allocation/free counts with the existing test
allocator. This does not qualify midir's decoder, OS delivery or the whole native
callback thread as allocation-free.

A Linux private virtual-port smoke test may exercise the real safe midir/ALSA
acquisition path after method review, with generated messages addressed only to
its own fixture endpoint. It must be labelled software/virtual observation,
not physical reference, engine Simulated provenance or final timing evidence.
It must not depend on, send to or listen to a user's physical instrument. A
missing backend is a visible refusal, not a passing native test.

The fast documentation gate should execute the Python artifact controls without
compiling native libraries; the existing system-library-free EVD-0016 simulator
closure remains unchanged. Run the evidence gate and the complete repository
gate for the harness/configuration changes, plus independent source review.
Method review precedes any timestamp collection, including a virtual diagnostic.

## Implementation and use

The [non-shipping example](../../../crates/pertylizer/examples/evd_0016_midi_timestamps.rs)
implements the bounded recorder, actual safe ALSA queue binding and cold-side
queries. Linux-only development edges expose alsa 0.11.0 and rustix 1.1.6;
there is no new shipping dependency or change to the simulator's dependency
closure. `test = true` makes the workspace test command execute its controls.
The [offline analyzer](../evidence/phase-03/evd_0016_midi_analyse.py) uses only
the Python standard library. The documentation/evidence gate now requires
Python 3.11 or later for `tomllib`.

After successful open, normal completion and contained unwind failures retain
observations and explicit binding, acquisition, before-close recheck and close
outcomes. A handler panic that removes the
receiving client cannot erase the surviving callback prefix or become an
unchanged binding. The report separates artifact validity, callback retention,
acquisition success, queue-query results and unobserved native delivery.
Acquisition success means the target window completed, the before-close recheck
found the same binding, close returned and any declared fixture delivered every
generated message. It does not require complete callback retention or imply
successful queue queries; those have their own counters and outcomes.

The Rust writer produces three cross-language controls:

- [Nominal](../evidence/phase-03/evd_0016_midi_synthetic_fixture.jsonl): a valid,
  successful diagnostic with incomplete callback retention.
- [Handler panic](../evidence/phase-03/evd_0016_midi_synthetic_handler_panic_fixture.jsonl):
  a valid failed diagnostic retaining callbacks, failed queries, the missing
  receiver and the caught close panic.
- [Pre-binding panic](../evidence/phase-03/evd_0016_midi_synthetic_pre_binding_panic_fixture.jsonl):
  a valid failed diagnostic with retained unbound callbacks, an early record
  fault, an interrupted binding and no queue observations.

Choose a new output path outside the checkout. For example:

```bash
cargo run -p pertylizer --example evd_0016_midi_timestamps -- list
cargo run -p pertylizer --example evd_0016_midi_timestamps -- \
  synthetic-control --scenario pre-binding-panic --output /tmp/evd16-midi-control.jsonl
python3 -B plans/v2/evidence/phase-03/evd_0016_midi_analyse.py \
  /tmp/evd16-midi-control.jsonl
cargo run -p pertylizer --example evd_0016_midi_timestamps -- \
  virtual-smoke --output /tmp/evd16-midi-virtual.jsonl
```

The synthetic command intentionally exercises a failed run. Analyzer exit zero
means its artifact is valid and reported; acquisition success remains a separate
result. The virtual command addresses only its own receiver and returns failure
when acquisition does not succeed. `capture` always refuses with exit code 2,
before opening a physical input. Existing output files are never overwritten.
The MIDI v1 schema is first introduced by this delivery; earlier uncommitted
candidate-format files remain preserved under their own source identity and fail
clearly against the final reader. The existing audio CSV and analyzer are unchanged.

## Implementation verification

The complete repository gate and the additional collector, mixed GUI Clippy,
mixed Rustdoc and headless example selections pass: 28 commands, without
warnings. All 21 implementation/control/configuration paths match the frozen
source-review candidate. The 35 Rust paths from the preceding CC delivery remain
unchanged, and all sixteen named original/follow-up controls pass in this run.
Raw commands, exits, source hashes and the comparison are retained in
`/tmp/phase9-midi-final2-integrated-gate/`.

The example passes 52 controls both in the workspace run and in its headless
selection. The analyzer passes 52 controls, with none skipped; the checker
passes 48. The storage-hole condition is compared against an exhaustive recorder
model over windows up to five, alongside the general capacity/publication/fault
argument and actual recorder-produced counterexamples. Focused mutations on
repair 1 (Rust and Python) and repair 2 (Python) discriminate the retained-prefix,
sequence, bracket, query, delivery and binding repairs. Ignored or non-executing
controls are not passing evidence.

A retained private virtual diagnostic from the repair 1 collector reported 513
retained callbacks, one explicit payload truncation and 142 successful independent
queue queries. It is labelled dirty source and remains evidence for its own
snapshot. Its native delivery is unobserved and its timing verdict Inconclusive.
Handler and observer panic behavior is exercised with fake providers; no native
ALSA or midir panic was induced. Runtime/build libasound and compiler versions
remain explicitly unavailable where the probe cannot observe them. Release
`panic = "abort"` cannot provide the unwind survival exercised by these controls.

A subsequent private virtual run from clean committed source
`cf196faf498bb47bf8a02c9c2f20698ead349035` passes collection and analysis with
exit zero and reports `clean-committed`. It retains 513 callbacks with one
explicit payload truncation and observes all 142 independent queue queries.
The fixture reports 513 sends and zero send failures; the before-close binding
is unchanged and close returns. Native delivery and cleanup remain unobserved,
quiescence unproven and timing Inconclusive. Raw artifacts and source metadata
are in `/tmp/phase9-midi-committed-cf196faf/`. No physical capture was performed.

## Review and remaining boundaries

Fresh independent Claude pre-build review found two blocking scope defects:
pre-callback loss was unobservable and physical collection needed a separate
method. After repair, a focused fresh read confirmed both closed and permits
implementation, synthetic controls and the probe-owned virtual diagnostic.
Status-copy corrections received the reader's explicit author self-audit
permission. Fresh Codex source review found retained-prefix, sequence-accounting,
clock-bracket, query-phase and delivery-report defects. Two focused rereads
verified the repairs, including storage-capacity feasibility and the actual
pre-binding panic's cross-language artifact. The final read reports no remaining
actionable defect in its focused scope; the complete integrated gate then passed.
The source and method reads did not delegate. The separate full autonomous
software audit is accepted against committed source `cf196faf`; this delivery
does not qualify any clock or accept the full Phase 9 exit.
No physical collection is part of this autonomous software delivery. It needs
a separate independently reviewed physical collection method with the declared
parameters above, plus an operator and actual reference. Endpoint presence alone
supplies no clock bridge or paired reference. Native V2 admission,
unsafe backend instrumentation, physical qualification and production selection
retain their existing prerequisites.
