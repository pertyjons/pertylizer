#!/usr/bin/env python3
"""Control-first external-client MCP probe; --self-check never starts a client."""
import argparse
import copy
import datetime
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
SOURCE_FILES = ("server.py", "runner.py", "method.md")
TOOL = "mcp__wait_probe__wait_125_seconds"
WAIT_NS = 125_000_000_000
OUTER_SECONDS = 300
DISCONNECT_AFTER_NS = 3_000_000_000
OBSERVE_SECONDS = 5
TIMEOUT_ENV = ("MCP_TIMEOUT", "MCP_TOOL_TIMEOUT", "MCP_SERVER_REQUEST_TIMEOUT",
               "CLAUDE_CODE_MAX_MCP_OUTPUT_TOKENS", "ANTHROPIC_MODEL",
               "ANTHROPIC_DEFAULT_OPUS_MODEL", "ANTHROPIC_DEFAULT_SONNET_MODEL",
               "ANTHROPIC_DEFAULT_HAIKU_MODEL", "CLAUDE_CODE_SUBAGENT_MODEL")


def stamp():
    return {"utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "monotonic_ns": time.monotonic_ns()}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, value):
    with path.open("x", encoding="utf-8") as output:
        json.dump(value, output, sort_keys=True, indent=2)
        output.write("\n")


def parse_rows(data, partial=False):
    lines = data.splitlines(keepends=True)
    result = []
    for index, line in enumerate(lines):
        if partial and index == len(lines) - 1 and not line.endswith(b"\n"):
            continue
        row = json.loads(line)
        if not isinstance(row, dict):
            raise ValueError("JSONL trace row must be an object")
        result.append(row)
    return result


def read_rows(path, partial=False):
    return parse_rows(path.read_bytes(), partial) if path.exists() else []


def proc_snapshot(pid):
    """PID presence alone does not imply a live, working, or owned process."""
    row = {**stamp(), "pid": pid}
    try:
        stat = Path(f"/proc/{pid}/stat").read_text()
        fields = stat[stat.rfind(")") + 2:].split()
        row.update(pid_present=True, state=fields[0], start_ticks=fields[19],
                   ppid=int(fields[1]), pgid=int(fields[2]))
        row["cmdline"] = Path(f"/proc/{pid}/cmdline").read_bytes().decode(
            "utf-8", errors="replace").split("\0")[:-1]
        row["wait_channel"] = Path(f"/proc/{pid}/wchan").read_text().strip()
        row["io"] = Path(f"/proc/{pid}/io").read_text()
    except FileNotFoundError:
        row.update(pid_present=False, state="absent")
    except PermissionError as error:
        row["observation_error"] = repr(error)
    return row


def tool_blocks(rows, kind):
    return [block for row in rows for block in row.get("message", {}).get("content", [])
            if isinstance(block, dict) and block.get("type") == kind]


def summarize(tag, events, client, observer, exit_code, cleanup_ok):
    """Strict absence/presence falsifiers; client prose is never completion evidence."""
    failures = []
    starts = [row for row in events if row.get("event") == "call_started"]
    completions = [row for row in events if row.get("event") == "call_completed"]
    inits = [row for row in client if row.get("type") == "system" and
             row.get("subtype") == "init"]
    uses = tool_blocks(client, "tool_use")
    results = tool_blocks(client, "tool_result")
    if len(starts) != 1 or starts[0].get("run_tag") != tag:
        failures.append("expected exactly one actual server start with matching tag")
    if len(inits) != 1 or inits[0].get("tools") != [TOOL] or inits[0].get("slash_commands") != []:
        failures.append("client must expose sole probe tool and no slash commands")
    if len(uses) != 1 or uses[0].get("name") != TOOL or uses[0].get("input") != {"run_tag": tag}:
        failures.append("expected exactly one matching client tool use")
    if any(row.get("event") in ("call_refused", "invalid_input") for row in events):
        failures.append("fixture refused a call or received invalid input")
    if not cleanup_ok:
        failures.append("live owned process remains or process identity is unresolved")
    actions = [row for row in observer if row.get("event") == "control_sigterm_client"]
    cleanup = next((row["monotonic_ns"] for row in observer
                    if row.get("event") == "cleanup_begin"), None)
    if tag == "disconnect":
        if completions or any(row.get("is_error") is not True for row in results):
            failures.append("controlled interruption must have no successful or unclassified tool result")
        if results and (not uses or any(row.get("tool_use_id") != uses[0].get("id") for row in results)):
            failures.append("disconnect error result does not match the actual client invocation")
        if len(actions) != 1 or not starts or not (
                DISCONNECT_AFTER_NS <= actions[0]["monotonic_ns"] -
                starts[0]["monotonic_ns"] < WAIT_NS):
            failures.append("termination must follow real start and precede completion deadline")
        termination = actions[0]["monotonic_ns"] if actions else None
        # Runner cleanup cannot supply the control's disconnect evidence.
        disconnected = termination is not None and cleanup is not None and any(
            termination <= row["monotonic_ns"] < cleanup and row.get("event") in
            ("stdin_eof", "server_signal", "mcp_cancel_received") for row in events)
        terminal = termination is not None and cleanup is not None and any(
            termination <= row["monotonic_ns"] < cleanup and
            row.get("event") == "server_process_snapshot" and
            row.get("state") in ("Z", "X", "absent") for row in observer)
        if not (disconnected or terminal):
            failures.append("no actual disconnect/terminal observation before runner cleanup")
    else:
        if actions or exit_code != 0 or len(completions) != 1:
            failures.append("normal client must finish successfully with one server completion")
        if len(completions) == 1 and starts:
            completed = completions[0]
            if (completed.get("request_id") != starts[0].get("request_id") or
                    completed.get("run_tag") != tag or
                    completed.get("elapsed_ns", 0) < WAIT_NS or
                    completed["monotonic_ns"] - starts[0].get("started_ns", starts[0]["monotonic_ns"]) < WAIT_NS):
                failures.append("completion is too early or belongs to a different request")
            sent = [row for row in events if row.get("event") == "response_sent" and
                    row.get("request_id") == completed.get("request_id") and
                    row["monotonic_ns"] >= completed["monotonic_ns"]]
            if len(sent) != 1:
                failures.append("missing actual matching completion response send")
        payload = None
        if len(results) == 1 and uses and results[0].get("tool_use_id") == uses[0].get("id"):
            content = results[0].get("content", [])
            try:
                if len(content) == 1 and content[0].get("type") == "text":
                    payload = json.loads(content[0]["text"])
            except (ValueError, KeyError, TypeError):
                pass
        if (results and results[0].get("is_error")) or not isinstance(payload, dict) or not (
                payload.get("status") == "completed" and payload.get("run_tag") == tag and
                isinstance(payload.get("waited_ns"), int) and payload["waited_ns"] >= WAIT_NS and len(completions) == 1 and
                payload["waited_ns"] == completions[0].get("elapsed_ns")):
            failures.append("no matching successful actual client tool-result payload")
        if any(row.get("event") in ("mcp_cancel_received", "worker_cancelled",
                                    "response_write_failed") for row in events):
            failures.append("normal invocation cancelled or response failed")
        finals = [row for row in client if row.get("type") == "result"]
        if len(finals) != 1 or finals[0].get("is_error") is not False:
            failures.append("missing successful final client result")
    return {"case": tag, "qualified_observation": not failures,
            "failures": failures, "server_starts": len(starts),
            "server_completions": len(completions), "client_exit_code": exit_code,
            "client_error_results": [row for row in results if row.get("is_error") is True],
            "observed_model": inits[0].get("model") if len(inits) == 1 else None,
            "cleanup_ok": cleanup_ok}


def self_check():
    # Synthetic parser controls only; no client binary, network, clock waiting or credentials.
    init = {"type": "system", "subtype": "init", "tools": [TOOL],
            "slash_commands": [], "model": "synthetic-model"}
    use = {"type": "assistant", "message": {"content": [{"type": "tool_use",
           "id": "use1", "name": TOOL, "input": {"run_tag": "normal"}}]}}
    result = {"type": "user", "message": {"content": [{"type": "tool_result",
              "tool_use_id": "use1", "content": [{"type": "text", "text": json.dumps({
              "status": "completed", "run_tag": "normal", "waited_ns": WAIT_NS})}]}]}}
    events = [{"event": "call_started", "run_tag": "normal", "request_id": 4,
               "monotonic_ns": 1}, {"event": "call_completed", "request_id": 4, "run_tag": "normal",
               "elapsed_ns": WAIT_NS, "monotonic_ns": WAIT_NS + 1},
              {"event": "response_sent", "request_id": 4, "monotonic_ns": WAIT_NS + 2}]
    client = [init, use, result, {"type": "result", "is_error": False}]
    checks = []
    if parse_rows(b'{"event":"synthetic"}\n') != [{"event": "synthetic"}]:
        raise RuntimeError("synthetic JSONL parser failed")
    if parse_rows(b'{"event":"synthetic"}\n{"partial":', partial=True) != [{"event": "synthetic"}]:
        raise RuntimeError("partial final line handling failed")
    for malformed in (b'not-json\n', b'[]\n', b'{"partial":'):
        try:
            parse_rows(malformed)
        except ValueError:
            continue
        raise RuntimeError("malformed complete trace was accepted")
    checks.append("strict JSONL parser and partial-read boundary")

    def expect(name, tag, ev, cli, obs, code, cleanup, wanted):
        actual = summarize(tag, ev, cli, obs, code, cleanup)["qualified_observation"]
        if actual != wanted:
            raise RuntimeError(f"synthetic control failed: {name}: {actual} != {wanted}")
        checks.append(name)

    expect("normal complete", "normal", events, client, [], 0, True, True)
    expect("missing real start", "normal", events[1:], client, [], 0, True, False)
    expect("server completion absent", "normal", events[:1], client, [], 0, True, False)
    expect("client prose cannot replace result", "normal", events, client[:2] + client[3:], [], 0, True, False)
    early = copy.deepcopy(events)
    early[1]["elapsed_ns"] = WAIT_NS - 1
    expect("early completion", "normal", early, client, [], 0, True, False)
    duplicate = events + [events[0]]
    expect("duplicate invocation", "normal", duplicate, client, [], 0, True, False)
    leaked = copy.deepcopy(client)
    leaked[0]["tools"].append("Bash")
    expect("extra built-in", "normal", events, leaked, [], 0, True, False)
    expect("process leak", "normal", events, client, [], 0, False, False)
    dc_events = [{"event": "call_started", "run_tag": "disconnect", "request_id": 4,
                  "monotonic_ns": 1}, {"event": "stdin_eof", "monotonic_ns": 4_000_000_001}]
    dc_client = copy.deepcopy(client[:2])
    dc_client[1]["message"]["content"][0]["input"] = {"run_tag": "disconnect"}
    obs = [{"event": "control_sigterm_client", "monotonic_ns": 3_000_000_001},
           {"event": "cleanup_begin", "monotonic_ns": 8_000_000_001}]
    expect("disconnect observed before cleanup", "disconnect", dc_events, dc_client, obs, -15, True, True)
    dc_error = {"type": "user", "message": {"content": [{"type": "tool_result",
                "tool_use_id": "use1", "is_error": True, "content": "Connection closed"}]}}
    expect("disconnect transport error is not completion", "disconnect", dc_events,
           dc_client + [dc_error], obs, -15, True, True)
    expect("disconnect successful result refuses", "disconnect", dc_events,
           dc_client + [result], obs, -15, True, False)
    expect("normal transport error refuses", "normal", events,
           client[:2] + [dc_error] + client[3:], [], 0, True, False)
    wrong_error = copy.deepcopy(dc_error)
    wrong_error["message"]["content"][0]["tool_use_id"] = "foreign-use"
    expect("disconnect foreign error refuses", "disconnect", dc_events,
           dc_client + [wrong_error], obs, -15, True, False)
    expect("missing disconnect", "disconnect", dc_events[:1], dc_client, obs, -15, True, False)
    after = copy.deepcopy(dc_events)
    after[1]["monotonic_ns"] = 9_000_000_001
    expect("cleanup cannot create control success", "disconnect", after, dc_client, obs, -15, True, False)
    presence = obs[:1] + [{"event": "server_process_snapshot", "monotonic_ns": 4_000_000_001,
                          "pid_present": True, "state": "S"}] + obs[1:]
    expect("PID presence is not disconnect", "disconnect", dc_events[:1], dc_client, presence, -15, True, False)
    zombie = copy.deepcopy(presence)
    zombie[1]["state"] = "Z"
    expect("zombie is terminal not live", "disconnect", dc_events[:1], dc_client, zombie, -15, True, True)
    expect("control completed unexpectedly", "disconnect", dc_events + events[1:2], dc_client, obs, -15, True, False)
    return {"kind": "synthetic_only", "checks": checks, "count": len(checks), "passed": True}


def source_manifest():
    root = Path(subprocess.check_output(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True).strip())
    revision = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
    files = {}
    for name in SOURCE_FILES:
        path = HERE / name
        relative = path.relative_to(root).as_posix()
        committed = subprocess.check_output(["git", "-C", str(root), "show", f"{revision}:{relative}"])
        if committed != path.read_bytes():
            raise RuntimeError(f"source is not frozen at HEAD: {relative}")
        files[relative] = digest(path)
    return {"git_revision": revision, "source_sha256": files,
            "unrelated_worktree_status": subprocess.check_output(
                ["git", "-C", str(root), "status", "--short", "--untracked-files=all"], text=True)}


def run_case(base, tag, common, environment):
    directory = base / tag
    directory.mkdir()
    event_path = directory / "server-events.jsonl"
    config = {"mcpServers": {"wait_probe": {"command": sys.executable, "args": [
        str(HERE / "server.py"), "--events", str(event_path),
        "--stderr", str(directory / "server.stderr.txt")]}}}
    config_path = directory / "mcp.json"
    write_json(config_path, config)
    prompt = ('Call mcp__wait_probe__wait_125_seconds exactly once with run_tag "' + tag +
              '". This is a read-only transport measurement and the tool takes 125 seconds. '
              'Await the actual result. Do not guess, retry, delegate, use another tool, '
              'or stop early. After receiving the result, report its status briefly.')
    command = [common["client_executable"], "-p", prompt, "--model", common["requested_model"],
               "--tools", "", "--allowedTools", TOOL, "--strict-mcp-config", "--mcp-config",
               str(config_path), "--disable-slash-commands", "--no-session-persistence",
               "--output-format", "stream-json", "--verbose", "--permission-mode", "dontAsk",
               "--setting-sources", ""]
    manifest = {**common, "case": tag, "command": command, "mcp_config": config,
                "cwd": str(directory), "started": stamp(), "mcp_config_sha256": digest(config_path)}
    observer = []
    server_identity = None
    process = None
    cleanup_ok = False
    with (directory / "runner-events.jsonl").open("x", encoding="utf-8", buffering=1) as trace:
        def log(event, **fields):
            row = {**stamp(), "event": event, **fields}
            observer.append(row)
            trace.write(json.dumps(row, sort_keys=True) + "\n")
            trace.flush()

        def observe():
            nonlocal server_identity
            for event in read_rows(event_path, partial=True):
                if event.get("event") == "server_started" and server_identity is None:
                    snap = proc_snapshot(event["pid"])
                    if snap.get("pid_present") and str(HERE / "server.py") in snap.get("cmdline", []):
                        server_identity = (event["pid"], snap.get("start_ticks"))
            if process is not None:
                log("client_process_snapshot", **proc_snapshot(process.pid))
                log("client_output_sizes", stdout_bytes=(directory / "client.stdout.jsonl").stat().st_size,
                    stderr_bytes=(directory / "client.stderr.txt").stat().st_size)
            if server_identity is not None:
                log("server_process_snapshot", **proc_snapshot(server_identity[0]))

        def signal_server(signum):
            if server_identity is None:
                return
            pid, start_ticks = server_identity
            snap = proc_snapshot(pid)
            if not snap.get("pid_present") or snap.get("state") in ("Z", "X"):
                return
            if snap.get("start_ticks") != start_ticks or str(HERE / "server.py") not in snap.get("cmdline", []):
                log("cleanup_identity_refused", observation=snap)
                return
            log("cleanup_signal_server", pid=pid, signal=signum)
            try:
                os.kill(pid, signum)
            except ProcessLookupError:
                log("cleanup_server_already_absent", pid=pid)

        try:
            with (directory / "client.stdout.jsonl").open("x") as out, (directory / "client.stderr.txt").open("x") as err:
                process = subprocess.Popen(command, cwd=directory, env=environment,
                                           stdout=out, stderr=err, start_new_session=True)
                manifest["client_pid"] = process.pid
                write_json(directory / "manifest.json", manifest)
                log("client_spawned", pid=process.pid)
                deadline = time.monotonic() + OUTER_SECONDS
                controlled = False
                while True:
                    observe()
                    rows = read_rows(event_path, partial=True)
                    started = next((row for row in rows if row.get("event") == "call_started"), None)
                    if tag == "disconnect" and started is not None and not controlled and (
                            time.monotonic_ns() - started["monotonic_ns"] >= DISCONNECT_AFTER_NS):
                        if process.poll() is not None:
                            log("client_exited_before_control")
                            break
                        log("control_sigterm_client", pid=process.pid)
                        process.send_signal(signal.SIGTERM)
                        controlled = True
                        end_observe = time.monotonic() + OBSERVE_SECONDS
                        while time.monotonic() < end_observe:
                            observe()
                            time.sleep(0.05)
                        break
                    if process.poll() is not None:
                        log("client_exited", exit_code=process.returncode)
                        break
                    if time.monotonic() >= deadline:
                        log("outer_deadline_exceeded")
                        break
                    time.sleep(0.1)
        finally:
            log("cleanup_begin")
            if process is not None and process.poll() is None:
                log("cleanup_sigterm_client", pid=process.pid)
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    log("cleanup_sigkill_client", pid=process.pid)
                    process.kill()
                    process.wait(timeout=5)
            # Discover a server that started just before a client failure, then clean only
            # the exact observed PID/start identity, never a numeric PID based on presence.
            observe()
            signal_server(signal.SIGTERM)
            until = time.monotonic() + 3
            while server_identity is not None and time.monotonic() < until:
                snap = proc_snapshot(server_identity[0])
                log("server_process_snapshot", **snap)
                if not snap.get("pid_present") or snap.get("state") in ("Z", "X"):
                    break
                time.sleep(0.05)
            signal_server(signal.SIGKILL)
            until = time.monotonic() + 3
            while server_identity is not None and time.monotonic() < until:
                snap = proc_snapshot(server_identity[0])
                log("server_process_snapshot", **snap)
                if not snap.get("pid_present") or snap.get("state") in ("Z", "X"):
                    break
                time.sleep(0.05)
            observe()
            server_events = read_rows(event_path, partial=True)
            launched = [row for row in server_events if row.get("event") == "server_started"]
            cleanup_ok = process is not None and process.poll() is not None and (
                not launched or server_identity is not None and (
                    not proc_snapshot(server_identity[0]).get("pid_present") or
                    proc_snapshot(server_identity[0]).get("state") in ("Z", "X")))
            log("cleanup_complete", cleanup_ok=cleanup_ok,
                note="zombie is terminal; this process cannot reap another parent's child")
    code = process.returncode if process is not None else None
    write_json(directory / "outcome.json", {"ended": stamp(), "exit_code": code, "cleanup_ok": cleanup_ok})
    summary = summarize(tag, read_rows(event_path), read_rows(directory / "client.stdout.jsonl"), observer, code, cleanup_ok)
    write_json(directory / "summary.json", summary)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-check", action="store_true")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--model", help="Exact client model ID, mandatory for collection")
    parser.add_argument("--client", default="claude")
    args = parser.parse_args()
    controls = self_check()
    if args.self_check:
        if args.output or args.model:
            parser.error("--self-check does not collect or write results")
        print(json.dumps(controls, sort_keys=True))
        return
    if args.output is None or not args.model:
        parser.error("collection requires --output FRESH_ABSOLUTE_PATH --model EXACT_MODEL_ID")
    base = args.output
    if not base.is_absolute():
        parser.error("--output must be absolute")
    if base.exists():
        parser.error("output already exists; never overwrite prior evidence")
    provenance = source_manifest()
    executable = shutil.which(args.client)
    if executable is None:
        parser.error("client executable unavailable")
    environment = os.environ.copy()  # Capture once; pass the same environment to both cases.
    version = subprocess.check_output([executable, "--version"], text=True, env=environment, timeout=30).strip()
    common = {**provenance, "client_executable": executable,
              "client_executable_sha256": digest(Path(executable).resolve()),
              "client_version": version, "requested_model": args.model,
              "python_executable": sys.executable, "python_version": sys.version,
              "platform": os.uname()._asdict() if hasattr(os.uname(), "_asdict") else list(os.uname()),
              "environment_names": sorted(environment),
              "timeout_and_model_environment": {name: environment.get(name) for name in TIMEOUT_ENV},
              "settings": {"builtin_tools": [], "allowed_tools": [TOOL], "slash_commands": False,
                           "setting_sources": [], "session_persistence": False},
              "outer_deadline_seconds": OUTER_SECONDS, "wait_ns": WAIT_NS,
              "control_after_start_ns": DISCONNECT_AFTER_NS,
              "post_control_observe_seconds": OBSERVE_SECONDS}
    base.mkdir()  # Exclusive; a concurrent creator makes this fail, never reuse a directory.
    write_json(base / "self-check.json", controls)
    write_json(base / "collection-manifest.json", {**common, "started": stamp(), "order": ["disconnect", "normal"]})
    control = run_case(base, "disconnect", common, environment)
    results = [control]
    if control["qualified_observation"] and control["observed_model"] == args.model:
        results.append(run_case(base, "normal", common, environment))
    final_provenance = source_manifest()
    unchanged = (provenance["git_revision"] == final_provenance["git_revision"] and
                 provenance["source_sha256"] == final_provenance["source_sha256"] and
                 common["client_executable_sha256"] == digest(Path(executable).resolve()))
    write_json(base / "final-provenance.json", {**final_provenance, "unchanged": unchanged})
    models = [row["observed_model"] for row in results]
    qualified = (len(results) == 2 and all(row["qualified_observation"] for row in results)
                 and models == [args.model, args.model] and unchanged)
    summary = {"completed": stamp(), "cases": results,
               "same_requested_and_observed_model": models == [args.model, args.model],
               "source_and_client_unchanged": unchanged,
               "qualified_observation": qualified,
               "normal_skipped_because_control_failed": len(results) == 1,
               "scope": "one version/model/settings on this machine; no universal timeout/cancellation guarantee"}
    write_json(base / "summary.json", summary)
    hashes = {str(path.relative_to(base)): digest(path) for path in sorted(base.rglob("*")) if path.is_file()}
    write_json(base / "artifact-sha256.json", hashes)
    print(json.dumps(summary, sort_keys=True))
    if not qualified:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
