"""Non-shipping MCP-02 custody experiment. No network, SDK or project data."""
from collections import Counter, deque
from dataclasses import dataclass
import fcntl
import os
import signal

SLOTS = 32
REQUEST = 64 * 1024
REPLY = 16 * 1024
DEADLINE_MS = 5000
GRANTS = {
    "read": {"read"}, "edit": {"edit"}, "inspect": {"inspect"},
    "capture": {"capture"}, "click-edit": {"input", "edit"},
}


@dataclass(frozen=True)
class Work:
    document: object
    revision: int
    members: tuple
    payload: bytes = b"x"


class Owner:
    """The revision is the only simulated effect. Authority survives disconnect."""
    def __init__(self):
        self.document = object()
        self.revision = 0
        self.client = None

    def local_edit(self, expected):
        if self.revision != expected:
            return False
        self.revision += 1
        return True

    def connect(self, writer, *, studio=False):
        if self.client is not None:
            raise ConnectionRefusedError
        self.client = Session(self, writer, studio)
        return self.client


class Session:
    def __init__(self, owner, writer, studio):
        self.owner = owner
        self.writer = writer
        self.studio = studio
        self.grants = set()
        self.pending = deque()
        self.output = deque()
        self.deadline = None
        self.counts = Counter()

    def allowed(self, work):
        if self.owner.client is not self or not 1 <= len(work.members) <= SLOTS:
            return False
        if len(work.members) > 1 and ("batch" not in self.grants or
                                     any(action != "edit" for action, _ in work.members)):
            return False
        return all(action in GRANTS and GRANTS[action] <= self.grants
                   and (self.studio or action in ("read", "edit"))
                   for action, _ in work.members)

    def offer(self, work):
        if (self.deadline is not None or len(self.pending) + len(self.output) >= SLOTS
                or not 0 < len(work.payload) <= REQUEST or not self.allowed(work)):
            self.counts["refused"] += 1
            return False
        self.pending.append(work)
        return True

    def dispatch(self, *, cancelled=False, before_commit=lambda: None):
        work = self.pending[0]
        if not cancelled and self.allowed(work):
            before_commit()
        if self.owner.client is not self:
            return  # disconnect already accounted for the pending request
        if cancelled:
            status = "cancelled"
        elif not self.allowed(work):
            status = "denied"
        elif (work.document is not self.owner.document or work.revision != self.owner.revision
              or any(rev != work.revision for _, rev in work.members)):
            status = "stale"
        else:
            status = "ok"
            if work.members[0][0] in ("edit", "click-edit"):
                self.owner.revision += 1
        self.pending.popleft()
        self.counts[status] += 1
        header = f"{work.payload[0]} {status} {self.owner.revision}\n".encode()
        self.output.append(memoryview(header.ljust(REPLY, b".")))

    def disconnect(self):
        if self.owner.client is not self:
            return
        self.owner.client = None
        self.grants.clear()
        self.counts["cancelled"] += len(self.pending)
        self.counts["undelivered"] += len(self.output)
        self.pending.clear()
        self.output.clear()
        self.writer.close()

    def pump(self, now_ms):
        if self.deadline is not None and now_ms >= self.deadline:
            self.disconnect()
            return
        try:
            sent = os.write(self.writer.fileno(), self.output[0])
        except BlockingIOError:
            if self.deadline is None:
                self.deadline = now_ms + DEADLINE_MS
            return
        except BrokenPipeError:
            self.disconnect()
            return
        self.output[0] = self.output[0][sent:]
        if self.output[0] and self.deadline is None:
            self.deadline = now_ms + DEADLINE_MS
        if not self.output[0]:
            self.output.popleft()
            self.deadline = None


def pipe():
    read, write = os.pipe2(os.O_NONBLOCK)
    return os.fdopen(read, "rb", buffering=0), os.fdopen(write, "wb", buffering=0)


def pressure(stall):
    owner = Owner()
    reader, writer = pipe()
    with reader, writer:
        session = owner.connect(writer)
        session.grants.update(("read", "edit"))
        capacity = fcntl.fcntl(writer, fcntl.F_GETPIPE_SZ)
        filler = b"#" * capacity
        assert writer.write(filler) == capacity and writer.write(b"!") is None
        if not stall:
            assert reader.read(capacity) == filler
        edit = Work(owner.document, 0, (("edit", 0),))
        assert not session.offer(Work(owner.document, 0, edit.members, b"x" * (REQUEST + 1)))
        for index in range(SLOTS):
            revision = int(index != 0)
            action = "read" if index else "edit"
            assert session.offer(Work(owner.document, revision, ((action, revision),),
                                      bytes([index]) * REQUEST))
        queued = sum(len(work.payload) for work in session.pending)
        assert queued == SLOTS * REQUEST and not session.offer(edit)
        for _ in range(SLOTS):
            session.dispatch()
        reserved = sum(map(len, session.output))
        assert reserved == SLOTS * REPLY and not session.offer(edit)
        assert owner.revision == 1 and session.counts["ok"] == SLOTS
        session.pump(0)
        assert owner.local_edit(1) and owner.revision == 2
        if stall:
            assert session.deadline == DEADLINE_MS and not session.offer(edit)
            session.pump(DEADLINE_MS - 1)
            assert not writer.closed and len(session.output) == SLOTS
            session.pump(DEADLINE_MS)
            assert writer.closed and reader.read(capacity) == filler and reader.read(1) == b""
            assert session.counts["undelivered"] == SLOTS and owner.client is None
            assert not session.grants and not session.output and not session.offer(edit)
        else:
            received = bytearray()
            for tick in range(SLOTS * REPLY + 1):
                received.extend(reader.read(capacity) or b"")
                if not session.output:
                    break
                session.pump(tick)
            assert received == b"".join(f"{i} ok 1\n".encode().ljust(REPLY, b".")
                                        for i in range(SLOTS))
            assert session.offer(edit)
            session.disconnect()
            assert session.counts["cancelled"] == 1
        assert owner.revision == 2
        print("stall" if stall else "control", "pipe", capacity, "queued", queued,
              "replies", reserved, "undelivered", session.counts["undelivered"])


def stalled_single_reply():
    owner = Owner()
    reader, writer = pipe()
    with reader, writer:
        session = owner.connect(writer)
        session.grants.add("read")
        capacity = fcntl.fcntl(writer, fcntl.F_GETPIPE_SZ)
        assert writer.write(b"#" * capacity) == capacity
        request = Work(owner.document, 0, (("read", 0),))
        assert session.offer(request)
        session.dispatch()
        session.pump(0)
        assert not session.offer(request)
        assert reader.read(capacity) == b"#" * capacity
        while session.output:
            session.pump(1)
            assert reader.read(capacity)
        assert session.offer(request)
        session.disconnect()
    print("single stalled reply blocks admission until drained")


def partial_write():
    owner = Owner()
    reader, writer = pipe()
    with reader, writer:
        capacity = fcntl.fcntl(writer, fcntl.F_SETPIPE_SZ, 4096)
        assert capacity < REPLY, "Need a pipe smaller than one reply"
        session = owner.connect(writer)
        session.grants.add("read")
        request = Work(owner.document, 0, (("read", 0),))
        assert session.offer(request)
        session.dispatch()
        session.pump(0)
        remaining = len(session.output[0])
        assert 0 < remaining < REPLY and session.deadline == DEADLINE_MS
        assert not session.offer(request)
        received = bytearray(reader.read(capacity))
        for _ in range(REPLY):
            if not session.output:
                break
            session.pump(1)
            received.extend(reader.read(capacity))
        assert not session.output and session.deadline is None
        assert received == b"120 ok 0\n".ljust(REPLY, b".")
        assert session.offer(request)
        session.disconnect()
        print("partial first write", REPLY - remaining, "total", len(received))


def permitted():
    owner = Owner()
    reader, writer = pipe()
    with reader, writer:
        session = owner.connect(writer, studio=True)
        session.grants.update(("read", "edit", "inspect", "capture", "input", "batch"))
        for actions in (("read",), ("inspect",), ("capture",), ("click-edit",),
                        ("edit",), ("edit", "edit")):
            rev = owner.revision
            assert session.offer(Work(owner.document, rev, tuple((a, rev) for a in actions)))
            session.dispatch()
        assert session.counts["ok"] == 6 and owner.revision == 3
        session.disconnect()
    print("permitted controls passed")


def authorization():
    owner = Owner()
    reader, writer = pipe()
    with reader, writer:
        session = owner.connect(writer, studio=True)
        edit = Work(owner.document, 0, (("edit", 0),))
        assert not session.offer(edit)
        session.grants.add("edit")
        assert session.offer(edit)
        session.dispatch()
        assert owner.revision == 1
        try:
            owner.connect(writer)
        except ConnectionRefusedError:
            pass
        else:
            raise AssertionError("second client accepted")

        def work(*actions):
            return Work(owner.document, 1, tuple((action, 1) for action in actions))

        assert not session.offer(work("edit", "edit"))
        session.grants.update(("batch", "inspect"))
        assert session.offer(work("inspect"))
        session.dispatch()
        for denied in [("capture",), ("click-edit",), ("unknown",), ("edit", "capture")]:
            assert not session.offer(work(*denied))
        assert session.offer(work("edit", "edit"))
        session.dispatch(before_commit=lambda: session.grants.remove("edit"))
        assert session.counts["denied"] == 1
        session.grants.add("edit")
        assert session.offer(Work(owner.document, 1, (("edit", 1), ("edit", 0))))
        session.dispatch()
        assert session.offer(Work(owner.document, 0, (("edit", 0),)))
        session.dispatch()
        assert session.offer(work("edit"))
        owner.document = object()
        session.dispatch()
        assert session.counts["stale"] == 3 and owner.revision == 1
        assert session.offer(work("edit"))
        session.grants.remove("edit")
        session.dispatch()
        assert session.counts["denied"] == 2
        session.grants.add("edit")
        assert session.offer(work("edit"))
        session.dispatch(cancelled=True)
        assert session.offer(work("edit"))
        session.dispatch(before_commit=session.disconnect)
        assert session.counts["cancelled"] == 2 and owner.revision == 1

    reader, writer = pipe()
    with reader, writer:
        fresh = owner.connect(writer)
        assert not fresh.grants and not fresh.pending and not fresh.output
        fresh.grants.update(("input", "edit", "inspect"))
        assert not fresh.offer(work("inspect")) and not fresh.offer(work("click-edit"))
        session.grants.add("edit")  # simulate a stale caller retaining its grant
        assert not session.offer(work("edit"))
        fresh.grants.add("batch")
        assert fresh.offer(work("edit", "edit"))
        fresh.dispatch()
        reader.close()
        fresh.pump(0)
        assert fresh.counts["undelivered"] == 1 and owner.revision == 2
        assert owner.client is None
    print("authorization, cancellation, reconnect and broken pipe passed")


def timeout(_signum, _frame):
    raise TimeoutError("Delivery probe did not make progress within 10 seconds")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization")
    signal.signal(signal.SIGALRM, timeout)
    signal.alarm(10)
    permitted()
    pressure(False)
    pressure(True)
    stalled_single_reply()
    partial_write()
    authorization()
    signal.alarm(0)
