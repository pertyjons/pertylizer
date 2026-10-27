# Phase 10B external MCP client probe, method v2

Status: Draft method and executable controls; no v2 collection has run. Source
must be reviewed and committed before collection. This directory contains only
the method and harness; it does not allocate an EVD identifier or open a gate.

## Question, scope and falsifiers

Can one specified Claude CLI version/model/settings on this Linux machine
receive the actual result of one read-only MCP call lasting at least 125 seconds?
Can the method distinguish that completion from deliberate interruption after
the server really started the call? Client prose, elapsed CLI wall time, PID
presence and the server's start alone do not demonstrate successful completion.

The normal observation is supported only if the real controlled-termination run
passes first, both runs expose solely the same fixture tool with no slash
commands and the exact requested model, and the normal run has exactly one
matching server start, a matching completion at least 125 seconds after the
worker's retained start, an actual matching response send, one successful client
tool-result payload with at least 125 seconds, a successful final client result
and exit zero. No cancellation/failed response or live retained process qualifies.
No duplicate invocation, retry, client-generated status text or unavailable
transport is converted into a passing observation.

The real control must show one actual matching server call started, followed by
SIGTERM to the **client alone** at least three seconds later and before the
125-second deadline, no server completion or successful client tool result, and actual
stdin EOF, cancellation notification, server signal or terminal server process
state **before runner cleanup starts**. If the disconnect effect is absent,
the summary must say the control failed and skip normal collection. Merely
seeing a sleeping PID must fail that control. This observes disconnection or
process termination; it does not establish that the client sent an MCP cancel.

The fixture deliberately continues a pending wait after stdin EOF, cooperatively
stops on explicit MCP cancellation, and exits immediately on SIGTERM/SIGINT.
Those policies are recorded server behavior, not inferred client guarantees.
The runner never supplies its own cleanup signals as the control's evidence.
A zombie has terminated and cannot execute more work; its PID still exists.
It is recorded as `Z`, never described as a live waiting worker. Only its parent
can reap it; the harness makes no promise to reap another parent's child.

A matching client `tool_result` with explicit `is_error: true`, such as
`Connection closed`, is retained as a transport/tool error and does not count as
successful completion. A result without an explicit error marker, even an
unrecognized payload, fails the disconnect control. An error result alone does
not prove disconnect; the separate pre-cleanup observation is still required.

## Source freeze and collection order

The preliminary material under `/tmp/pertylizer-10b-mcp-client-probe/` remains
unchanged. Its normal-before-control order is unqualified preliminary material,
not accepted evidence. No v2 script reads those artifacts or reuses their outputs.

1. Run only the offline synthetic self-check while preparing the method:

   ```bash
   python3 -B plans/v2/evidence/phase-10b/mcp-client-probe/runner.py --self-check
   ```

   It needs no client installation, live credentials, network or wait. Synthetic
   traces test parser/summary falsifiers: absent/duplicate start, no completion,
   prose without a tool result, early completion, an extra builtin, leaked process,
   absent disconnect, cleanup-created disconnect, PID presence versus zombie,
   an unexpectedly completed control, accepted matching disconnect errors, rejected
   foreign error results and normal-run error results. These are method controls only and
   **claim no actual client behavior**. No result directory is created.
2. Review and commit `server.py`, `runner.py` and this method, retaining that
   exact source revision. Runner refuses collection unless each file's bytes
   equal its committed HEAD blob. Unrelated worktree state is recorded; it is
   outside this project-independent probe. Root owns the source commit and
   any evidence register/record allocation.
3. After explicit authorization to collect, supply a **new absolute output path**
   and an **exact model ID**, for example:

   ```bash
   python3 -B plans/v2/evidence/phase-10b/mcp-client-probe/runner.py \
     --output /tmp/pertylizer-10b-mcp-client-probe-v2-NEW-RUN \
     --model claude-opus-5-5
   ```

   This is a template, not a result or a promise that the example model is
   installed/available. The runner refuses any existing output directory,
   including an empty one, and never overwrites preliminary or previous results.
4. Runner repeats its synthetic controls **before** launching a client, records
   those controls, then runs `disconnect` first. It runs `normal` only after
   control success and observed-model equality. Both use the same resolved
   client executable/hash, captured environment, explicit model and CLI settings;
   the run tag, output paths and deliberate termination are their differences.
   No control failure is repaired by proceeding with the normal measurement.
5. Each tool is fixed at 125 seconds; there is no fast live test or configurable
   shorter path masquerading as that measurement. The outer deadline is 300
   seconds from client launch, including initialization/model latency. A timeout,
   login/network/model error, malformed trace or mismatch is an unsuccessful or
   inconclusive observation, never evidence of a universal tool timeout.

## Isolation, artifacts and cleanup

The sole temporary stdio MCP server advertises one read-only tool. It reads no
synth server, project, application state, source file or external data and writes
only its own event/stderr files in the fresh output directory. Builtins are
removed with `--tools ''`; the one MCP tool is explicitly allowed, MCP config is
strict and contains only this fixture, slash commands and session persistence
are disabled, setting sources are empty, and the client's working directory is
the fresh case directory. The prompt prohibits retries/delegation; the observed
init tool list and actual tool-use count must confirm that isolation. This does
not disable the external service's authentication requirement.

Retain these original bytes, not only a prose interpretation:

- root collection manifest: exact committed revision and SHA256 of all three
  source files; client path/version/executable hash; Python/OS; explicit model,
  CLI settings, environment-variable names and listed timeout/model controls;
- per-case manifest: full argv, prompt, cwd, sole MCP config and config hash,
  launch timestamp and client PID; raw `client.stdout.jsonl`,
  `client.stderr.txt`, `server.stderr.txt` and `server-events.jsonl`;
- `runner-events.jsonl`: UTC and monotonic timestamps, client/server process
  snapshots, output byte-size observations, deliberate control and cleanup
  boundaries/signals; actual exit codes, case/root summaries and self-checks;
- final source/client consistency check and `artifact-sha256.json` for every
  collected file other than that digest manifest itself.

Do not record secret environment values. The full environment is captured once
in runner memory and supplied unchanged to both clients; only variable names
and an explicit nonsecret timeout/model whitelist are written. Authentication,
endpoint configuration and service scheduling are uncontrolled external factors;
results apply only to the recorded experiment and do not establish a portable
maximum timeout. Source/client hashes and HEAD must still match at the end.
Untracked runtime outputs and live credentials are never committed as harness
source. Large traces stay external under the repository artifact policy.

`/proc` observations retain state, parent/group, start ticks, command line,
wait channel and I/O counters, separate from PID presence. All source/server
trace events use UTC plus monotonic nanoseconds on the same host. Raw client
output retains its original bytes; byte-size observations bracket when that
output became visible without rewriting client timestamps. Polling is 100 ms
normally and 50 ms during the five-second post-control observation window.
These resolutions are limitations; no unseen fine-grained signal order is
inferred from them.

The client starts in its own session. After the real control window, or normal
exit/deadline, cleanup records its boundary, terminates/escalates a still-running
client, waits/reaps that direct child, then terminates/escalates the exact known
server only after checking `/proc` start identity and command. No repository
process or unrelated server is signalled. A live/unidentified remaining fixture
process fails cleanup qualification. A PID's presence alone never authorizes a
signal. Cleanup actions and observed terminal state remain in the trace.

## Interpretation and stopping rule

The synthetic control cannot replace the real disconnect control. The real
control cannot replace normal completion. Source hashes cannot replace actual
event records. A missing artifact, failed control, extra exposed tool, model
mismatch, early/duplicate/unmatched result, changed source/client, uncertain
cleanup or parser failure prevents qualification. Preserve the failed run in
its unique directory, diagnose the method separately, and use a new reviewed
source revision/new directory for any changed method. Never edit traces into
agreement or reuse a previous successful case to complete a failed pair.

Even a supported pair only reports this client's observation. It does not prove
server-side cancellation on disconnect, universal client timeout limits,
Application job correctness or all clients' behavior. ADR-0028 job admission,
retention and cancellation policy must stand on their own contract and tests.
The evidence gate, independent review and root's EVD record remain required
before these measurements can inform an accepted ADR or phase gate.
