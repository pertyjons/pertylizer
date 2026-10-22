"""Linux process-group custody for the software qualification collector."""
from contextlib import contextmanager
from dataclasses import dataclass
import os
import signal
import subprocess
import time


class CollectionStopped(Exception):
    pass


@dataclass
class StopRequest:
    number: int | None = None

    def check(self):
        if self.number is not None:
            raise CollectionStopped(f"interrupted by {signal.Signals(self.number).name}")


INTERRUPTS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP) if hasattr(signal, "SIGHUP") else (
    signal.SIGINT, signal.SIGTERM)


def ignore_interruptions():
    for number in INTERRUPTS:
        signal.signal(number, signal.SIG_IGN)


@contextmanager
def managed_signals():
    previous = {number: signal.getsignal(number) for number in INTERRUPTS}
    request = StopRequest()

    def stop(number, _frame):
        # Signals request a stop; they never raise in an ownership/write transition.
        if request.number is None:
            request.number = number

    try:
        for number in INTERRUPTS:
            signal.signal(number, stop)
        yield request
    finally:
        for number, handler in previous.items():
            signal.signal(number, handler)


def group_exists(group):
    """Only the kernel's absence result proves a fence; zombies still count."""
    try:
        os.killpg(group, 0)
    except ProcessLookupError:
        return False
    except OSError:
        return True
    return True


def terminate_group(process):
    for number in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(process.pid, number)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=0.2 if number == signal.SIGTERM else 3)
        except subprocess.TimeoutExpired:
            pass
    deadline = time.monotonic() + 3
    while group_exists(process.pid) and time.monotonic() < deadline:
        time.sleep(0.01)
    return process.poll() is not None and not group_exists(process.pid)


@dataclass(frozen=True)
class Execution:
    returncode: int | None
    fenced: bool
    error: str | None = None


def run_logged(command, root, log, request):
    with log.open("wb") as output:
        process = None
        try:
            process = subprocess.Popen(command, cwd=root, stdout=output, stderr=subprocess.STDOUT,
                                       start_new_session=True)
            while True:
                request.check()
                try:
                    code = process.wait(timeout=0.05)
                    break
                except subprocess.TimeoutExpired:
                    continue
            request.check()
        except (Exception, KeyboardInterrupt) as error:
            # Repeated signals cannot interrupt bounded child shutdown or final retention.
            ignore_interruptions()
            if process is None:
                raise
            fenced = terminate_group(process)
            return Execution(process.poll(), fenced, str(error) or type(error).__name__)
        if group_exists(process.pid):
            ignore_interruptions()
            fenced = terminate_group(process)
            return Execution(code, fenced, "descendants outlived the command")
        return Execution(code, True)
