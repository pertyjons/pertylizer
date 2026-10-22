# Phase 9 software qualification bundle

Status: Complete for software collection tooling and the retained four-control run.
The method below was committed before collection. It supplies reproducible software
controls and their raw results, not a Phase 9 exit or production qualification.

## Method and falsifiers

The Linux collector runs four existing controls in separate processes:
the release-mode real six-producer and combined mixed application load runners,
the 65,540-cycle single-owner identity/credit control across block partitions,
and the PCM overrun/starvation recovery control. The last two use the development
profile, preserving the workspace's overflow and debug assertions. The load runners cover four
rates; the identity fixture declares 48-kHz Mono and four available producers.
No result adds separate arm maxima or claims a simultaneous production workload.

The artifact retains each exact command, exit code, raw combined output and
SHA-256, the source commit and clean status before and after, compiler/Cargo
versions on PATH, platform, CPU count and selected build environment variables
(`RUSTFLAGS`, encoded flags, `RUSTC` and its wrapper selectors, `RUSTUP_TOOLCHAIN`,
and variables beginning `CARGO_BUILD_`, `CARGO_TARGET_` or `CARGO_PROFILE_`).
Effective compiler identity and ignored/global Cargo configuration are not attested;
every manifest declares this exclusion. Output must be a new directory
outside the checkout; existing artifacts are never overwritten. Source must be
clean at entry. A changed commit or dirty status at exit invalidates success.
Before/after checks cannot prove absence of an intervening edit that was reverted;
this limitation is explicit in every manifest. This is not a pinned benchmark.

Acceptance fails if a command exits unsuccessfully, descendants outlive its
successful leader, zero or multiple tests run,
the intended control is absent, a load runner lacks one of the four rates or
duplicates a rate, the six-producer software-only/cost-exclusion declaration or
application release/software-only declaration is absent, the identity fixture's
finite software-only declaration is absent, or source identity changes. The PCM
arm is validated by its exact named test and successful result. A failed arm or
catchable SIGINT/SIGTERM/SIGHUP stops collection and shuts down its complete
process group before a log checksum is claimed. Fencing is scoped to that group;
detached writers are not attested and every manifest requires rechecking log
hashes before evidence use. Unknown group shutdown leaves an explicit unstable
log with no checksum. Partial logs are retained and the
manifest is incomplete; a simultaneous source change remains a separate field.
Signals record stop requests rather than raising during ownership or manifest
transitions. They are checked during child waits and before starting each arm;
finalization completes once work is terminal. Preflight cancellation can refuse
collection before an artifact exists. Manifest replacement is atomic against
partial writes, but it is not a power-loss receipt: logs and directory entries
are not synchronized as one transaction. SIGKILL or power loss can leave missing,
running or inconsistent artifacts; log hashes must be verified before use.
Failure to write
the artifact is reported as an error, never inferred successful.

Every manifest declares `production_qualified: false` and
`physical_qualified: false`, including successful controls. Unknown CPU costs,
representative workloads, complete production partition selection, physical
timing and native fences retain their existing owners. Long-lived production
identity width selection is not inferred from a finite synthetic control.

## Commands

Inspect the exact commands without collection:

```bash
python3 -B scripts/run_v2_software_qualification.py --plan
```

After the method and implementation have passed independent review and the
source revision is committed, collect to a new external directory:

```bash
python3 -B scripts/run_v2_software_qualification.py --output /tmp/v2-software-qualification
```

The resulting version-1 `manifest.json` names all raw logs. A successful status
is `software_controls_passed`; it does not open a production gate. The existing
[producer load](phase-9-producer-load-review.md),
[application load](phase-9-mixed-application-load-review.md) and
[PCM recovery](phase-9-mixed-pcm-recovery-review.md) records own their fixture
contracts. The timing arms retain their release commands; correctness arms retain
their development-profile checks. The wrapper adds no workload or timing assertion.

## Verification

The collector passes 17 unit and process controls, and the complete repository
gate passed with 42 documentation-checker controls. It has controls for empty/wrong/ignored/multiple test
selection, missing and duplicated rate coverage, wrong qualification scope,
failed commands and invalid successful output with partial artifact retention,
source changes, dirty checkout, atomic manifest and overwrite refusal. Actual
process-tree controls interrupt the actual collector with SIGINT/SIGTERM/SIGHUP
and require a fence before accepting a log checksum. Additional
controls cover a request during spawn, a child group outliving its leader, and an
unfenced result without a claimed hash. The kernel group-probe control admits a
fence only on `ProcessLookupError` from `killpg(group, 0)`. An existing group,
permission failure or unknown OS error cannot authorize a hash. No `/proc`
state/listing is treated as an atomic snapshot: worker exec takeover or fork
churn can cross separate reads. Zombie-only groups also refuse the fence until
reaped; an incomplete run may therefore retain an unhashed log even after its
writers were killed. Real interruption controls accept that conservative result
and require the missing checksum. Their single-thread descendant writer holds
an exclusive kernel file lease throughout its heartbeat loop; reacquiring that
lease after shutdown proves the writer terminated, even if a zombie remains.
A quiet log alone supplies no such proof. The outliving-descendant control checks
the same termination observation and always cleans up on failure. Its paired
normal-completion arm reaps its descendant and requires a successful group fence.
With `terminate_group` replaced by a test-only no-op returning `False`, the
outliving-writer control failed on its held lease as required, then cleaned up.
Process controls establish group custody only on Linux;
portable plan checks do not establish it elsewhere. The
portable `--plan` path has no Linux process dependency. The repository
evidence gate and independent Claude method/implementation review passed;
the retained collection below verifies the command/output wiring against the
committed source. This completes the software tooling requirement, not a
production qualification or Phase 9 exit.


## Retained collection — 2026-10-20

The [manifest](phase-9-software-qualification-results/manifest.json) and its four
verbatim logs retain the first collection of this wrapper at source revision
`b2c81e61b84e5a41aea2095446910b53730cb9aa`. Collection ran from
19:55:19 to 20:01:17 UTC on Linux x86_64 with 24 available logical threads,
PATH queries reporting rustc/Cargo 1.99.0 and `CARGO_BUILD_JOBS=2`. Its exact
entry command was:

```bash
CARGO_BUILD_JOBS=2 python3 -B scripts/run_v2_software_qualification.py --output /tmp/phase9-software-qualification-b2c81e61
```

All four commands exited zero and each reported exactly one passed named
control with zero ignored results. The two load controls are marked `#[ignore]`
and were explicitly selected with `--ignored`. The manifest's before/after
source revisions match that commit and both
statuses are clean; `source_changed` is false. Its terminal status is
`software_controls_passed`. The four SHA-256 values were independently recomputed
from the raw bytes before evidence use, and retained copies were compared byte
for byte with the external collection. No result was selected for its elapsed
maximum. The main worktree's complete repository gate finished before collection.
Structural-engine development in another worktree continued; CPU isolation
and frequency control were not established.

| Control | Retained observation |
|---|---|
| [Six-producer load](phase-9-software-qualification-results/six_producer_load.log) | Four rates, 4,096 whole 64-frame callbacks per rate; all six producer classes observed, external peak 17 and combined peak 18 |
| [Mixed application load](phase-9-software-qualification-results/mixed_application_load.log) | Four rates; each checked and timed arm completed 32 sessions, 64 takes, 192 compatible installs, 64 reset installs and 320 monitor checkpoints per rate; each arm rendered 13,216,896 frames across 42,559 callbacks per rate |
| [Identity endurance](phase-9-software-qualification-results/identity_endurance.log) | 65,540 cycles at 48-kHz Mono; 208,921 receipts, 1,025 control-overload refusals, 65,539 stale-handle refusals and no audio refusals; four of six producer classes available |
| [PCM recovery](phase-9-software-qualification-results/pcm_recovery.log) | The exact overrun/starvation recovery control passed in the development profile |

Application counts cover the observed switch; the checked arm additionally
renders its independent reference. The raw load logs own every per-rate and
per-block-size duration and fixture,
source or executable fingerprint they report. These observations remain finite
synthetic software controls under concurrent development load. The manifest's
production and physical qualification fields remain false. The collection does
not select capacities, qualify long-lived identity widths, establish callback
deadlines or attest physical device behavior.
