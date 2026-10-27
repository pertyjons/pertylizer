# EVD-0028: External MCP client completion and controlled termination

| Field | Value |
|---|---|
| ID | EVD-0028 |
| Status | Complete |
| Phase | 10B |
| Created | 2026-10-27 |
| Last reviewed | 2026-10-27 |
| Supersedes | — |
| Superseded by | — |
| Source revision | 1c885473d8909d209fd155dd85f4623ba601ec96 |
| Retention | Permanent |
| Related | ADR-0028 |
| Artifacts | Committed method/harness under `mcp-client-probe/`; external raw collection identified below |

## Question and falsifier

Can the installed Claude CLI, with an exact model and isolated stdio fixture,
receive the actual response of a 125-second MCP invocation? Can the same method
distinguish deliberate client termination after an actual server start?

The [reviewed method v2](mcp-client-probe/method.md) owns the detailed falsifiers.
Supported requires its synthetic controls, successful real termination control
**first**, then a normal call with one matching start/completion/response and
actual successful client tool result, the exact requested model in both runs,
unchanged committed source/client hashes, and qualified process cleanup.
A failed control skips the normal measurement. Missing/malformed artifacts,
early/duplicate/unmatched completion, changed source, model mismatch or uncertain
cleanup yield Not supported or Inconclusive, never a supported pair. Transport
errors are not successful completions or proof of cooperative MCP cancellation.

## Inputs and controls

The source is frozen at the revision above. Independent Claude review and its
focused reread qualified this source before collection; no reviewer authored it.
The runner first executes 19 offline parser/summary controls, then the real
termination control, then the normal call only if the control qualifies. Both
live calls use the same executable, environment, explicit `claude-opus-5-5`
model and settings. Only the run tag/output directory and deliberate termination
differ. No Pertylizer state or synth endpoint is accessed. See the method for
exact isolation and process-identity rules.

## Method

Run the committed runner once into a fresh directory. It refuses overwritten
outputs or harness bytes differing from HEAD. Retain original raw traces and
all manifests/digests; do not edit a failed run into agreement. The preliminary
normal-before-control material remains excluded from acceptance. This is one
paired observation, not a repetition-based statistical or universal timeout
claim. Any method repair requires a new reviewed committed source and new run.

## Reproduction

```bash
python3 -B plans/v2/evidence/phase-10b/mcp-client-probe/runner.py --self-check
python3 -B plans/v2/evidence/phase-10b/mcp-client-probe/runner.py \
  --output /home/per/.local/share/pertylizer-evidence/EVD-0028/run-01 \
  --model claude-opus-5-5
```

## Results

Collection completed on 2026-10-27 at 20:02:07 UTC, runner exit 0. The
[compact original-data summary](EVD-0028-results.json) retains the source/client
hashes, exact per-artifact digest list and pair outcome. All 22 collected-file
hashes were checked against the original artifact manifest before summarizing.
The exact source matched HEAD at both ends. Unrelated edits during collection
are recorded separately and do not change the fixture source.

| Case, in actual order | Actual observation | Rule outcome |
|---|---|---|
| Disconnect control | One actual start; SIGTERM to client alone after 3.010442321 seconds; server recorded SIGINT 0.004318300 seconds later. Client exited 143 with a matching `Connection closed` error, no successful tool result and no server completion. Server process states were S then absent; cleanup qualified | Control supported before normal collection |
| Normal | One matching start, completion after 125.000094720 seconds, matching response sent and actual successful client tool result, then successful final response and exit 0. No retry/cancellation/error was observed. Process states were S then absent; cleanup qualified | Normal observation supported |

Both observed `claude-opus-5-5` under Claude Code 2.1.311. The client executable
hash, source revision and three harness source hashes remained unchanged.
Both cases exposed exactly the sole fixture tool and no builtins/slash commands.
These observations support only the bounded question above. They establish no
universal client timeout or application-job cancellation guarantee.

Original traces/manifests remain at
`/home/per/.local/share/pertylizer-evidence/EVD-0028/run-01/`. A deterministic
archive preserves the complete directory externally:

| Retained external artifact | Bytes | SHA-256 |
|---|---|---|
| `run-01.tar.gz` | 108633 | `b6efe865fc851bef3ee512baf487f044c321770bef552a402441b415b8b49c8a` |
| `preliminary-normal-first.tar.gz` | 19805 | `f6dcf1f37dd22015c88b32668c85b8d2f0c7193ceaf5859a5d203fc0e440e364` |

Both archives are stored in that EVD-0028 external parent directory. The latter
retains the original preliminary material solely for history and never qualifies
this pair. The run archive includes raw stdout/stderr, fixture and runner events,
commands, settings, environment names/nonsecret controls, process observations,
case/root summaries and source/client consistency checks. No authentication
secret value was intentionally collected; original bytes are retained externally
rather than copying large client traces into the repository.

## Limitations

The experiment covers one named client/model/settings on this Linux machine
and local stdio transport. It cannot establish universal timeout limits,
remote worker cancellation, GUI stop behavior, all clients, application job
correctness or durable job recovery. Client/service scheduling and authentication
are uncontrolled. A terminated/zombie process is not a live worker; PID presence
alone proves neither work nor cleanup ownership.

## Conclusion

Supported under the predeclared paired rule. The [independent result review](EVD-0028-review.txt)
inspected the original manifests, control/normal events, client results and
process observations and found no blocking evidence defects. Its separate job
contract findings were repaired and accepted in the
[focused contract reread](../../reviews/phase-10b-job-contract-rereview.txt).
ADR-0028 now cites this evidence for its bounded external-client premise. This record does not qualify application jobs,
recording or a Phase 10B exit by itself.
