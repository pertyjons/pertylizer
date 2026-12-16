# EVD-0030: Local delivery under output pressure

| Field | Value |
|---|---|
| ID | EVD-0030 |
| Status | Complete |
| Phase | 10E |
| Created | 2026-12-16 |
| Last reviewed | 2026-12-16 |
| Supersedes | — |
| Superseded by | — |
| Source revision | `63171072ddabb1ee63466cbc364660c089be671c` |
| Retention | Permanent |
| Related | ADR-0039, ADR-0109, CAP-0017, LIMIT-0017, MCP-02 |
| Artifacts | [Local prototype](probe.py) |

## Question and falsifier

Can one local client retain a bounded set of ordered outcomes while a
stalled stdout consumer cannot prevent an independent owner action? Reject
the candidate on a lost or reordered successful control reply, admission
past capacity, effects from denied or cancelled work, a stalled owner,
premature or missing disconnect, loss of a committed effect, or state
leaking across connections. A failed control or absent observation is
inconclusive. Require every control and challenge to pass for support.

## Inputs and controls

Linux 7.3.8-300.fc45.x86_64, Python 3.15.2 standard library, one process, one nonblocking pipe writer
and one reader. Use fresh pipes and the same synthetic payloads, limits
and single-threaded event pump. No audio, GUI, network or project files.
First drain the filler before sending replies and require exact output
and reusable capacity. Then leave the filler unread. In both runs perform
one synthetic edit, ordered reads and a local owner action. First qualify every recognized action and an edit pair
with full grants before running negative authorization checks.

## Method

Run once per source revision. Count bytes and outcomes directly. Fill a
Linux pipe to its reported capacity and confirm it refuses one more byte.
Check admission to 32 slots, oversize refusal, reply reservation through
write completion, and FIFO output. In the stalled arm exercise a new
admission and an independent owner action after a blocked write, then
advance a controlled monotonic clock to just before and exactly at the
deadline. Close the writer and verify EOF after draining the filler.
Check refusal of a second client, revocation, cancellation, stale work
and fresh session isolation separately. Vary document lifetime, enclosing
revision and second member revision independently. Force a short write
with a one-page pipe and compare the reassembled bytes. A ten-second
watchdog covers the entire probe, including the owner edit after a full
pipe write attempt. Reject a hang in the challenge after a working control.
The watchdog is a liveness check only. No statistical or latency claim.

## Reproduction

```sh
python3 -B plans/v2/evidence/phase-10e/probe.py
cargo test --locked -p pertylizer-studio --bin pertylizer-studio delivery_checks::
```

## Results

The committed prototype printed these results. Sizes are in bytes.

```text
permitted controls passed
control pipe 65536 queued 2097152 replies 524288 undelivered 0
stall pipe 65536 queued 2097152 replies 524288 undelivered 32
single stalled reply blocks admission until drained
partial first write 4096 total 16384
authorization, cancellation, reconnect and broken pipe passed
```

The draining control delivered all 32 distinct replies in order. With
no reader progress, the independent local edit succeeded, no further
request entered, and the writer remained open at 4,999 simulated ms.
At 5,000 ms the reader drained only the filler before EOF. Both edits
survived. The separate one-reply case resumed after drain. Partial
delivery kept the slot and reproduced the complete reply.

Both existing Studio mailbox tests passed on the same revision. They
cover actual edit and read ordering, refusal, cancellation by dropped
receiver, replacement and the survival of a committed edit. They do
not use this prototype.

## Limitations

This tests a local custody model and Linux pipe behavior. It cannot
establish rmcp framing, actual transport shutdown, real-time performance,
resource sizing for musical projects, or production authorization.
The model counts admission refusals without sending refusal frames.
It drains a partial reply promptly and tests expiry on a fully blocked
pipe. It does not test expiry during trickling progress, hangup behind
unread data, or actual host document custody after disconnect. Synthetic
reconnection checks handle isolation only. The Studio mailbox tests
are a separate check on the current implementation.

## Conclusion

Supported for the bounded local prototype. The observed counts support
testing this policy in a host adapter. They establish neither an optimum
capacity nor a delivery guarantee for the existing Studio endpoint.
