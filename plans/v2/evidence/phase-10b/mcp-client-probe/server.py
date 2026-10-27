#!/usr/bin/env python3
"""Single-tool, project-independent MCP stdio fixture; Python standard library only."""
import argparse
import datetime
import json
import os
import signal
import sys
import threading
import time

WAIT_NS = 125_000_000_000
TOOL = "wait_125_seconds"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--events", required=True)
    parser.add_argument("--stderr", required=True)
    args = parser.parse_args()
    # Exclusive creation prevents accidental mixing of separate server instances.
    sys.stderr = open(args.stderr, "x", encoding="utf-8", buffering=1)
    event_file = open(args.events, "x", encoding="utf-8", buffering=1)
    # Reentrant because a Python signal can interrupt main-thread logging.
    log_lock = threading.RLock()
    stdout_lock = threading.Lock()
    disconnected = threading.Event()
    pending = {}
    workers = []
    admitted = False

    def log(event, **fields):
        row = {
            "utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "monotonic_ns": time.monotonic_ns(), "pid": os.getpid(),
            "pgid": os.getpgrp(), "event": event, **fields,
        }
        with log_lock:
            event_file.write(json.dumps(row, sort_keys=True) + "\n")
            event_file.flush()

    def send(value):
        try:
            with stdout_lock:
                sys.stdout.write(json.dumps(value, separators=(",", ":")) + "\n")
                sys.stdout.flush()
            log("response_sent", request_id=value.get("id"))
        except (BrokenPipeError, OSError) as error:
            log("response_write_failed", request_id=value.get("id"), error=repr(error))

    def stop(signum, _frame):
        log("server_signal", signal=signum)
        # Stop the entire fixture, including a non-daemon waiting worker.
        os._exit(128 + signum)

    def wait_tool(request_id, tag, cancel):
        began = time.monotonic_ns()
        log("call_started", request_id=request_id, run_tag=tag,
            started_ns=began, wait_ns=WAIT_NS)
        eof_logged = False
        while True:
            if disconnected.is_set() and not eof_logged:
                log("worker_continues_after_stdin_eof", request_id=request_id)
                eof_logged = True
            remaining = (began + WAIT_NS - time.monotonic_ns()) / 1_000_000_000
            if remaining <= 0:
                break
            if cancel.wait(min(0.1, remaining)):
                log("worker_cancelled", request_id=request_id)
                send({"jsonrpc": "2.0", "id": request_id, "result": {
                    "isError": True, "content": [{"type": "text", "text":
                    "Explicit MCP cancellation observed"}]}})
                return
        elapsed = time.monotonic_ns() - began
        log("call_completed", request_id=request_id, run_tag=tag, elapsed_ns=elapsed)
        send({"jsonrpc": "2.0", "id": request_id, "result": {"content": [{
            "type": "text", "text": json.dumps({"run_tag": tag,
            "status": "completed", "waited_ns": elapsed})}]}})

    for signum in (signal.SIGTERM, signal.SIGINT):
        signal.signal(signum, stop)
    log("server_started", python=sys.version, wait_ns=WAIT_NS,
        eof_policy="continue_existing_wait", cancellation_policy="cooperative_stop")
    for line in sys.stdin:
        try:
            request = json.loads(line)
            method = request.get("method")
            request_id = request.get("id")
            params = request.get("params") or {}
        except (ValueError, AttributeError) as error:
            log("invalid_input", error=repr(error))
            continue
        log("request_received", method=method, request_id=request_id)
        if method == "initialize":
            log("initialize", protocol_version=params.get("protocolVersion"),
                client_info=params.get("clientInfo"))
            send({"jsonrpc": "2.0", "id": request_id, "result": {
                "protocolVersion": params.get("protocolVersion", "2025-03-26"),
                "capabilities": {"tools": {}}, "serverInfo": {
                    "name": "phase10b-readonly-wait-probe-v2", "version": "2"}}})
        elif method == "tools/list":
            send({"jsonrpc": "2.0", "id": request_id, "result": {"tools": [{
                "name": TOOL, "description": "Read-only transport fixture: wait 125 seconds "
                "and return the actual completion. No project or application state is accessed.",
                "inputSchema": {"type": "object", "properties": {"run_tag": {
                    "type": "string", "enum": ["disconnect", "normal"]}},
                    "required": ["run_tag"], "additionalProperties": False},
                "annotations": {"readOnlyHint": True, "destructiveHint": False,
                                "idempotentHint": True, "openWorldHint": False}}]}})
        elif method == "tools/call":
            arguments = params.get("arguments") or {}
            tag = arguments.get("run_tag")
            if (admitted or params.get("name") != TOOL or
                    set(arguments) != {"run_tag"} or tag not in ("normal", "disconnect")):
                log("call_refused", request_id=request_id)
                send({"jsonrpc": "2.0", "id": request_id, "error": {
                    "code": -32602, "message": "One valid probe invocation per server only"}})
                continue
            admitted = True
            cancel = threading.Event()
            pending[request_id] = cancel
            worker = threading.Thread(target=wait_tool, args=(request_id, tag, cancel))
            workers.append(worker)
            worker.start()
        elif method == "notifications/cancelled":
            log("mcp_cancel_received", params=params)
            cancel = pending.get(params.get("requestId"))
            if cancel is not None:
                cancel.set()
        elif method == "ping":
            send({"jsonrpc": "2.0", "id": request_id, "result": {}})
        elif request_id is not None:
            send({"jsonrpc": "2.0", "id": request_id, "error": {
                "code": -32601, "message": "Unsupported fixture method"}})
    disconnected.set()
    log("stdin_eof")
    for worker in workers:
        worker.join()
    log("server_exiting")


if __name__ == "__main__":
    main()
