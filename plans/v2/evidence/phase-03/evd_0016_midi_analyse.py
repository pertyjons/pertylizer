#!/usr/bin/env python3
"""Offline analyzer for EVD-0016 isolated MIDI observation artifacts.

Standard library only. It validates the closed, versioned
``pertylizer.evd-0016.midi-observation`` v1 artifact written by the
``evd_0016_midi_timestamps`` example and reports four separate things:
artifact validity, callback-side retention, unobserved native delivery and
missing qualification inputs. Pre-callback loss is never zero, queue-status
success is never freshness, callback arrival is never a clock bridge, and no
input can produce a supported hardware-timing verdict.

This analyzer is independent of the frozen EVD-0016 audio CSV analyzer.

Usage:
  evd_0016_midi_analyse.py ARTIFACT
  evd_0016_midi_analyse.py --join ARTIFACT ARTIFACT
  evd_0016_midi_analyse.py --self-test
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import sys
import unittest
from pathlib import Path


SCHEMA = "pertylizer.evd-0016.midi-observation"
SCHEMA_VERSION = 1
MAX_ARTIFACT_BYTES = 128 * 1024 * 1024
MAX_LINE_BYTES = 8_192
MAX_CALLBACK_WINDOW = 262_144
MAX_PAYLOAD_PREFIX = 64
MAX_QUERY_CAPACITY = 65_536
MAX_SUBSCRIBERS = 64
MAX_TEXT_BYTES = 256
MAX_LINES = 2 + MAX_CALLBACK_WINDOW + MAX_QUERY_CAPACITY
REVIEWED_LIBRARIES = {"midir": "0.11.1", "alsa": "0.11.0", "rustix": "1.1.6"}
PREVIOUS_REVIEWED_LIBRARIES = {"midir": "0.11.0", "alsa": "0.11.0", "rustix": "1.1.4"}
U64_MAX = 2**64 - 1
TIMING_VERDICT = "Inconclusive"
FIXTURE = Path(__file__).with_name("evd_0016_midi_synthetic_fixture.jsonl")
HANDLER_PANIC_FIXTURE = Path(__file__).with_name("evd_0016_midi_synthetic_handler_panic_fixture.jsonl")
PRE_BINDING_PANIC_FIXTURE = Path(__file__).with_name("evd_0016_midi_synthetic_pre_binding_panic_fixture.jsonl")


class ArtifactError(ValueError):
    """The artifact is not a valid v1 MIDI observation artifact."""


# --- closed schema ----------------------------------------------------------


class Spec:
    def check(self, value, path: str) -> None:
        raise NotImplementedError


class Int(Spec):
    def __init__(self, low: int, high: int) -> None:
        self.low, self.high = low, high

    def check(self, value, path: str) -> None:
        if type(value) is not int or not self.low <= value <= self.high:
            raise ArtifactError(f"{path}: expected integer in {self.low}..={self.high}")


U64 = Int(0, U64_MAX)
U8 = Int(0, 255)
I32 = Int(-(2**31), 2**31 - 1)


class Bool(Spec):
    def check(self, value, path: str) -> None:
        if type(value) is not bool:
            raise ArtifactError(f"{path}: expected boolean")


class Literal(Spec):
    def __init__(self, value) -> None:
        self.value = value

    def check(self, value, path: str) -> None:
        if type(value) is not type(self.value) or value != self.value:
            raise ArtifactError(f"{path}: expected {self.value!r}")


class OneOf(Spec):
    def __init__(self, *values: str) -> None:
        self.values = frozenset(values)

    def check(self, value, path: str) -> None:
        if type(value) is not str or value not in self.values:
            raise ArtifactError(f"{path}: expected one of {sorted(self.values)}")


class Text(Spec):
    def check(self, value, path: str) -> None:
        if (
            type(value) is not str
            or not 1 <= len(value) <= MAX_TEXT_BYTES
            or any(not (" " <= character <= "~") for character in value)
        ):
            raise ArtifactError(f"{path}: expected 1..={MAX_TEXT_BYTES} printable ASCII characters")


class Hex(Spec):
    def __init__(self, digits: int, exact: bool = True) -> None:
        self.digits, self.exact = digits, exact

    def check(self, value, path: str) -> None:
        valid = (
            type(value) is str
            and all(character in "0123456789abcdef" for character in value)
            and len(value) % 2 == 0
            and (len(value) == self.digits if self.exact else len(value) <= self.digits)
        )
        if not valid:
            raise ArtifactError(f"{path}: expected lowercase hex ({self.digits} digits)")


class Obj(Spec):
    def __init__(self, **fields: Spec) -> None:
        self.fields = fields

    def check(self, value, path: str) -> None:
        if type(value) is not dict:
            raise ArtifactError(f"{path}: expected object")
        missing = sorted(set(self.fields) - set(value))
        unknown = sorted(set(value) - set(self.fields))
        if missing:
            raise ArtifactError(f"{path}: missing required fields {missing}")
        if unknown:
            raise ArtifactError(f"{path}: unknown fields {unknown}")
        for name, spec in self.fields.items():
            spec.check(value[name], f"{path}.{name}")


class Tagged(Spec):
    def __init__(self, tag: str, variants: dict[str, Obj]) -> None:
        self.tag, self.variants = tag, variants

    def check(self, value, path: str) -> None:
        if type(value) is not dict or type(value.get(self.tag)) is not str:
            raise ArtifactError(f"{path}: expected object tagged by {self.tag!r}")
        variant = self.variants.get(value[self.tag])
        if variant is None:
            raise ArtifactError(f"{path}.{self.tag}: unknown variant {value[self.tag]!r}")
        Obj(**{self.tag: Literal(value[self.tag])}, **variant.fields).check(value, path)


class ListOf(Spec):
    def __init__(self, item: Spec, maximum: int) -> None:
        self.item, self.maximum = item, maximum

    def check(self, value, path: str) -> None:
        if type(value) is not list or len(value) > self.maximum:
            raise ArtifactError(f"{path}: expected list of at most {self.maximum}")
        for index, item in enumerate(value):
            self.item.check(item, f"{path}[{index}]")


REASONS = OneOf(
    "not-exposed-by-safe-api",
    "read-failed",
    "synthetic-control",
    "unsupported-platform",
    "unattributed",
    "not-applicable",
)


def avail(inner: Spec) -> Tagged:
    """A required value that is observed or explicitly unavailable, never null or zero."""
    return Tagged(
        "state",
        {
            "observed": Obj(value=inner),
            "unavailable": Obj(reason=REASONS, detail=Text()),
        },
    )


DIGEST = Hex(64)
BINDING_FAILURE = OneOf(
    "interrupted",
    "enumeration-failed",
    "no-receiver",
    "ambiguous",
    "timestamping-disabled",
    "not-real-time",
    "identifier-range",
    "changed",
)
FAILURE_STAGE = OneOf(
    "binding", "stimulus-start", "queue-query", "before-close-query", "cold-side-panic"
)
ADDRESS = Obj(client=U8, port=U8)
SNAPSHOT = Obj(
    senders=ListOf(ADDRESS, MAX_SUBSCRIBERS),
    completeness=Literal("alsa-iterator-stops-at-first-error"),
)
SOURCE_SNAPSHOT = Obj(
    head=avail(Text()),
    status_entries=avail(U64),
    status_sha256=avail(DIGEST),
    source_sha256=avail(DIGEST),
)
HEADER = Obj(
    kind=Literal("header"),
    schema=Literal(SCHEMA),
    schema_version=Literal(SCHEMA_VERSION),
    profile=OneOf("synthetic-control", "virtual-diagnostic"),
    run_id=Hex(32),
    connection_generation=Int(1, U64_MAX),
    limits=Obj(
        callback_window=Int(1, MAX_CALLBACK_WINDOW),
        storage_capacity=Int(1, MAX_CALLBACK_WINDOW),
        payload_prefix_bytes=Int(1, MAX_PAYLOAD_PREFIX),
        query_capacity=Int(1, MAX_QUERY_CAPACITY),
        query_interval_us=U64,
        deadline_us=U64,
    ),
    observer=Obj(
        clock=OneOf("linux-clock-monotonic", "synthetic"),
        boot_id=avail(Text()),
        time_namespace=avail(Text()),
        timens_monotonic_offset=avail(Text()),
        resolution_ns=avail(U64),
        domain=avail(Text()),
    ),
    source=Obj(
        selection=OneOf("probe-owned-virtual-fixture", "synthetic-fake"),
        per_event_sender=Literal("unobserved-callback-omits-sender"),
        subscribers_at_bind=avail(SNAPSHOT),
    ),
    binding=Tagged(
        "state",
        {
            "bound": Obj(
                receiver=ADDRESS,
                timestamp_queue=U8,
                timestamping=Literal(True),
                timestamp_real=Literal(True),
                discovery=Literal("unique-run-label-and-timestamp-flags"),
            ),
            "refused": Obj(failure=BINDING_FAILURE, detail=Text()),
        },
    ),
    input_config=Obj(ignore_sysex=Bool(), ignore_time=Bool(), ignore_active_sense=Bool()),
    library=Obj(
        midir=Text(),
        alsa=Text(),
        rustix=Text(),
        callback_timestamp=Literal("alsa-queue-real-time-truncated-to-microseconds"),
        callback_payload=Literal("library-decoded-callback-bytes-not-wire-trace"),
        sysex_timestamp=Literal("final-aggregated-chunk"),
        pre_callback_loss=Literal("unobserved"),
        decode_skips=Literal("unobserved"),
        queue_init_drain_result=Literal("ignored-by-library-unobserved"),
        queue_start_result=Literal("ignored-by-library-unobserved"),
        cleanup_results=Literal("ignored-by-library-unobserved"),
    ),
    unestablished=Obj(
        queue_status_freshness=Literal("unestablished"),
        stamp_query_equivalence=Literal("unestablished"),
        query_non_perturbation=Literal("unestablished"),
        native_wire_time=Literal("unobserved"),
        physical_reference=Literal("absent"),
    ),
    environment=Obj(
        kernel_release=avail(Text()),
        libasound_runtime_version=avail(Text()),
        libasound_build_version=avail(Text()),
    ),
    provenance=Obj(
        build_commit=avail(Text()),
        build_tree_dirty=avail(Bool()),
        embedded_source_sha256=DIGEST,
        runtime_start=SOURCE_SNAPSHOT,
        runtime_end=SOURCE_SNAPSHOT,
        build_profile=OneOf("debug", "release"),
        panic_strategy=OneOf("unwind", "abort"),
        toolchain=avail(Text()),
        source_state=OneOf("clean-committed", "dirty", "executable-source-mismatch", "unattributed"),
    ),
    fixture=avail(
        Obj(
            control_messages=Int(1, 16_384),
            sysex_messages=Literal(1),
            sysex_length=Int(4, 65_535),
            spacing_us=U64,
            content_rule=Literal("cc14-sequence-then-sysex-v1"),
            delivery=Literal("direct-to-receiver-port-only"),
        )
    ),
)
CALLBACK = Obj(
    kind=Literal("callback"),
    sequence=U64,
    connection_generation=Int(1, U64_MAX),
    native_us=U64,
    payload_length=U64,
    payload_prefix=Hex(2 * MAX_PAYLOAD_PREFIX, exact=False),
    observer_entry_ns=U64,
    observer_exit_ns=U64,
)
QUERY = Obj(
    kind=Literal("queue-query"),
    sequence=U64,
    phase=OneOf("running", "before-close"),
    observer_before_ns=U64,
    observer_after_ns=U64,
    result=Tagged(
        "state",
        {
            "observed": Obj(queue=U8, real_time_ns=U64, tick=U64, running=Bool(), events=U64),
            "failed": Obj(alsa_result_code=I32),
        },
    ),
)
COUNTERS = Obj(
    invocations=U64,
    retained=U64,
    dropped_storage_full=U64,
    outside_window=U64,
    after_stop=U64,
    record_faults=U64,
    truncated_payloads=U64,
    observer_backsteps=U64,
)
FOOTER = Obj(
    kind=Literal("footer"),
    end=Obj(
        acquisition=Tagged(
            "state",
            {
                "completed": Obj(stop_reason=OneOf("target-reached", "deadline-elapsed")),
                "failed": Obj(stage=FAILURE_STAGE, detail=Text()),
            },
        ),
        callback_side=COUNTERS,
        binding_recheck=Tagged(
            "state",
            {
                "unchanged-before-close": Obj(),
                "failed": Obj(failure=BINDING_FAILURE, detail=Text()),
                "not-performed": Obj(detail=Text()),
            },
        ),
        subscribers_before_close=avail(SNAPSHOT),
        queries=Obj(attempted=U64, observed=U64, failed=U64, skipped_capacity=U64),
        termination=Obj(
            close=Tagged("state", {"returned": Obj(), "panicked": Obj(message=Text())}),
            native_cleanup=Literal("ignored-by-library-unobserved"),
            native_quiescence=Literal("unproven"),
        ),
        fixture_delivery=avail(Obj(sent=U64, send_failures=U64, first_failure_code=avail(I32))),
    ),
    callback_records=U64,
    query_records=U64,
    lines_before_footer=U64,
    sha256_before_footer=DIGEST,
)


# --- parsing ----------------------------------------------------------------


def _reject_duplicates(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ArtifactError(f"duplicate key {key!r}")
        result[key] = value
    return result


def _reject_float(text: str):
    raise ArtifactError(f"non-integer number {text}")


def _reject_constant(text: str):
    raise ArtifactError(f"non-finite constant {text}")


def canonical(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def parse_line(raw: bytes, number: int) -> dict:
    if len(raw) + 1 > MAX_LINE_BYTES:
        raise ArtifactError(f"line {number}: exceeds {MAX_LINE_BYTES} bytes")
    try:
        text = raw.decode("ascii")
    except UnicodeDecodeError as error:
        raise ArtifactError(f"line {number}: not ASCII: {error}") from None
    try:
        value = json.loads(
            text,
            object_pairs_hook=_reject_duplicates,
            parse_float=_reject_float,
            parse_constant=_reject_constant,
        )
    except json.JSONDecodeError as error:
        raise ArtifactError(f"line {number}: malformed JSON: {error}") from None
    if type(value) is not dict:
        raise ArtifactError(f"line {number}: expected an object")
    if canonical(value) != text:
        raise ArtifactError(f"line {number}: not canonical serialization")
    return value


def parse(data: bytes) -> tuple[dict, list[dict], list[dict], dict]:
    if len(data) > MAX_ARTIFACT_BYTES:
        raise ArtifactError(f"artifact exceeds {MAX_ARTIFACT_BYTES} bytes")
    if not data.endswith(b"\n"):
        raise ArtifactError("artifact does not end with a complete line")
    raw_lines = data[:-1].split(b"\n")
    if len(raw_lines) < 2:
        raise ArtifactError("artifact needs a header and a footer")
    if len(raw_lines) > MAX_LINES:
        raise ArtifactError(f"artifact exceeds {MAX_LINES} lines")
    values = [parse_line(raw, number) for number, raw in enumerate(raw_lines, start=1)]
    kinds = [value.get("kind") for value in values]
    if kinds[0] != "header":
        raise ArtifactError("line 1 is not the header")
    if kinds[-1] != "footer":
        raise ArtifactError("final line is not the footer: the artifact is partial")
    header, footer = values[0], values[-1]
    HEADER.check(header, "header")
    FOOTER.check(footer, "footer")
    body = values[1:-1]
    callbacks, queries = [], []
    for number, value in enumerate(body, start=2):
        if value.get("kind") == "callback":
            if queries:
                raise ArtifactError(f"line {number}: callback after query records")
            CALLBACK.check(value, f"line {number}")
            callbacks.append(value)
        elif value.get("kind") == "queue-query":
            QUERY.check(value, f"line {number}")
            queries.append(value)
        else:
            raise ArtifactError(f"line {number}: unexpected kind {value.get('kind')!r}")
    footer_offset = len(data) - len(raw_lines[-1]) - 1
    digest = hashlib.sha256(data[:footer_offset]).hexdigest()
    if footer["sha256_before_footer"] != digest:
        raise ArtifactError("footer digest does not match the preceding bytes")
    if footer["lines_before_footer"] != len(values) - 1:
        raise ArtifactError("footer line count does not match")
    if footer["callback_records"] != len(callbacks) or footer["query_records"] != len(queries):
        raise ArtifactError("footer record counts do not match")
    return header, callbacks, queries, footer


# --- semantic validation ----------------------------------------------------


def observed(value):
    return value["value"] if value["state"] == "observed" else None


def derive_source_state(provenance: dict) -> str:
    def complete(snapshot: dict):
        parts = tuple(observed(snapshot[key]) for key in ("head", "status_entries", "status_sha256", "source_sha256"))
        return None if any(part is None for part in parts) else parts

    commit = observed(provenance["build_commit"])
    dirty = observed(provenance["build_tree_dirty"])
    first, last = complete(provenance["runtime_start"]), complete(provenance["runtime_end"])
    if commit is None or dirty is None or first is None or last is None:
        return "unattributed"
    if first != last or first[3] != provenance["embedded_source_sha256"] or first[0] != commit:
        return "executable-source-mismatch"
    if first[1] > 0 or dirty:
        return "dirty"
    return "clean-committed"


def derive_domain(observer: dict):
    if observer["clock"] != "linux-clock-monotonic":
        return None
    parts = [observed(observer[key]) for key in ("boot_id", "time_namespace", "timens_monotonic_offset")]
    if any(part is None for part in parts):
        return None
    return "linux-monotonic/boot={}/timens={}/offset={}".format(*parts)


def check_snapshot(snapshot: dict, path: str) -> None:
    value = observed(snapshot)
    if value is not None:
        keys = [(sender["client"], sender["port"]) for sender in value["senders"]]
        if keys != sorted(set(keys)):
            raise ArtifactError(f"{path}: senders are not sorted and unique")


def validate(header: dict, callbacks: list[dict], queries: list[dict], footer: dict) -> None:
    limits = header["limits"]
    window, prefix_bytes = limits["callback_window"], limits["payload_prefix_bytes"]
    if limits["storage_capacity"] > window:
        raise ArtifactError("storage capacity exceeds the callback window")
    versions = {name: header["library"][name] for name in REVIEWED_LIBRARIES}
    if versions not in (REVIEWED_LIBRARIES, PREVIOUS_REVIEWED_LIBRARIES):
        raise ArtifactError(f"library combination {versions} has not been reviewed")

    provenance = header["provenance"]
    if derive_source_state(provenance) != provenance["source_state"]:
        raise ArtifactError("recorded source state contradicts its provenance inputs")
    observer = header["observer"]
    domain = derive_domain(observer)
    if observed(observer["domain"]) != domain:
        raise ArtifactError("recorded observer domain contradicts its attribution inputs")
    if observer["clock"] == "synthetic" and observer["domain"].get("reason") != "synthetic-control":
        raise ArtifactError("synthetic clock must leave its domain unavailable as synthetic-control")
    check_snapshot(header["source"]["subscribers_at_bind"], "subscribers_at_bind")
    end = footer["end"]
    check_snapshot(end["subscribers_before_close"], "subscribers_before_close")

    profile = header["profile"]
    if profile == "synthetic-control":
        coherent = (
            observer["clock"] == "synthetic"
            and header["source"]["selection"] == "synthetic-fake"
            and header["fixture"]["state"] == "unavailable"
            and end["fixture_delivery"]["state"] == "unavailable"
        )
    else:
        coherent = (
            observer["clock"] == "linux-clock-monotonic"
            and header["source"]["selection"] == "probe-owned-virtual-fixture"
            and header["fixture"]["state"] == "observed"
        )
    if not coherent:
        raise ArtifactError(f"profile {profile} contradicts its clock, selection or fixture")

    binding = header["binding"]
    acquisition = end["acquisition"]
    recheck = end["binding_recheck"]
    bound = binding["state"] == "bound"
    completed = acquisition["state"] == "completed"
    # The session's only refused-binding outcomes: a binding result fails the
    # binding stage; a panic before any result leaves "interrupted" with the
    # cold-side-panic stage. A bound run cannot fail at binding.
    stage = acquisition.get("stage")
    if bound:
        if stage == "binding":
            raise ArtifactError("binding outcome contradicts the acquisition stage")
    elif binding["failure"] == "interrupted":
        if stage != "cold-side-panic":
            raise ArtifactError("an interrupted binding is recorded only with a cold-side panic")
    elif stage != "binding":
        raise ArtifactError("binding outcome contradicts the acquisition stage")
    if recheck["state"] == "failed" and recheck["failure"] == "interrupted":
        raise ArtifactError("a binding recheck cannot be interrupted; a settlement panic leaves it not performed")
    if not bound and (
        queries
        or recheck["state"] != "not-performed"
        or header["source"]["subscribers_at_bind"]["state"] != "unavailable"
        or end["subscribers_before_close"]["state"] != "unavailable"
    ):
        raise ArtifactError("a refused binding cannot carry queries, a recheck or subscriber snapshots")
    if bound and completed and recheck["state"] == "not-performed":
        raise ArtifactError("a completed bound run must record its binding recheck")

    validate_callbacks(header, callbacks, end["callback_side"])
    validate_queries(header, queries, end, bound, completed)

    delivery = end["fixture_delivery"]
    plan = observed(header["fixture"])
    if plan is not None:
        report = observed(delivery)
        if report is None:
            if delivery["reason"] not in ("read-failed", "not-applicable"):
                raise ArtifactError("virtual diagnostic lacks a fixture delivery report")
            if delivery["reason"] == "not-applicable" and completed:
                raise ArtifactError("a completed virtual run must report its fixture delivery")
        else:
            if report["sent"] + report["send_failures"] != plan["control_messages"] + plan["sysex_messages"]:
                raise ArtifactError("fixture delivery does not account for every generated message")
            if (report["first_failure_code"]["state"] == "observed") != (report["send_failures"] > 0):
                raise ArtifactError("first fixture failure code contradicts the failure count")


def validate_callbacks(header: dict, callbacks: list[dict], counters: dict) -> None:
    """Reconciles retained records with the recorder's outcome order.

    One producer thread assigns sequences in order. The stop flag is monotonic,
    so after-stop outcomes are the final suffix of invocations; before it,
    sequences at or beyond the window are outside-window. Given balanced
    totals and that outside-window count, the holes below both bounds equal
    the storage drops plus record faults, and no retained sequence may lie at
    or beyond either bound.

    A storage drop needs a full ring. Only successful pushes raise occupancy
    and draining only lowers it, so a drop at sequence s needs at least
    storage_capacity retained records with smaller sequences. Record faults
    never touch the ring and may fill any hole. A trace is therefore feasible
    exactly when the holes preceded by at least storage_capacity retained
    records number at least the drops: drops go there, faults elsewhere.
    """
    limits = header["limits"]
    window, prefix_bytes = limits["callback_window"], limits["payload_prefix_bytes"]
    accounted = sum(
        counters[key] for key in ("retained", "dropped_storage_full", "outside_window", "after_stop", "record_faults")
    )
    if accounted != counters["invocations"]:
        raise ArtifactError("callback-side counters do not account for every invocation")
    if counters["retained"] != len(callbacks):
        raise ArtifactError("retained counter differs from callback records")
    first_after_stop = counters["invocations"] - counters["after_stop"]
    if counters["outside_window"] != max(0, first_after_stop - window):
        raise ArtifactError("outside-window count contradicts the window and after-stop suffix")
    in_window = min(first_after_stop, window)
    if counters["observer_backsteps"]:
        raise ArtifactError("observer clock stepped backwards")

    generation = header["connection_generation"]
    previous_sequence = previous_reading = None
    truncated = 0
    for record in callbacks:
        sequence = record["sequence"]
        if previous_sequence is not None and sequence <= previous_sequence:
            raise ArtifactError("callback sequences are not strictly increasing")
        if sequence >= in_window:
            raise ArtifactError(f"callback {sequence} lies outside the window or after the stop suffix")
        if record["connection_generation"] != generation:
            raise ArtifactError(f"callback {sequence} belongs to another connection generation")
        if len(record["payload_prefix"]) // 2 != min(record["payload_length"], prefix_bytes):
            raise ArtifactError(f"callback {sequence} prefix length contradicts its payload length")
        truncated += record["payload_length"] > prefix_bytes
        if record["observer_entry_ns"] > record["observer_exit_ns"]:
            raise ArtifactError(f"callback {sequence} observer bracket is inverted")
        # One serial callback thread: each entry follows the previous exit.
        if previous_reading is not None and record["observer_entry_ns"] < previous_reading:
            raise ArtifactError(f"callback {sequence} observer entry steps backwards")
        previous_sequence, previous_reading = sequence, record["observer_exit_ns"]
    if truncated != counters["truncated_payloads"]:
        raise ArtifactError("truncation counter differs from retained payload lengths")

    sequences = [record["sequence"] for record in callbacks]
    if not storage_drops_feasible(sequences, in_window, limits["storage_capacity"], counters["dropped_storage_full"]):
        raise ArtifactError(
            "storage drops exceed the holes preceded by a full ring's worth of retained records"
        )


def storage_drops_feasible(sequences: list[int], in_window: int, capacity: int, dropped: int) -> bool:
    """Whether ``dropped`` of the holes among sorted retained ``sequences``
    below ``in_window`` can be storage drops; see ``validate_callbacks``."""
    drop_eligible = next_sequence = 0
    for retained_before, sequence in enumerate(sequences):
        if retained_before >= capacity:
            drop_eligible += sequence - next_sequence
        next_sequence = sequence + 1
    if len(sequences) >= capacity:
        drop_eligible += in_window - next_sequence
    return dropped <= drop_eligible


def validate_queries(header: dict, queries: list[dict], end: dict, bound: bool, completed: bool) -> None:
    limits = header["limits"]
    summary = end["queries"]
    if summary["attempted"] != len(queries) or summary["observed"] + summary["failed"] != summary["attempted"]:
        raise ArtifactError("query summary does not account for every query record")
    if summary["attempted"] > limits["query_capacity"] or (
        summary["skipped_capacity"] and summary["attempted"] != limits["query_capacity"]
    ):
        raise ArtifactError("query capacity accounting is inconsistent")
    queue = header["binding"].get("timestamp_queue")
    previous_reading, closing = None, False
    observed_count = 0
    for index, record in enumerate(queries):
        if record["sequence"] != index:
            raise ArtifactError("query sequences are not contiguous from zero")
        if record["observer_before_ns"] > record["observer_after_ns"]:
            raise ArtifactError(f"query {index} observer bracket is inverted")
        # One serial cold-side thread: each query starts after the previous one.
        if previous_reading is not None and record["observer_before_ns"] < previous_reading:
            raise ArtifactError(f"query {index} observer bracket steps backwards")
        previous_reading = record["observer_after_ns"]
        if record["phase"] == "before-close":
            if closing:
                raise ArtifactError("more than one before-close query")
            closing = True
        elif closing:
            raise ArtifactError("running query after the before-close query")
        if record["result"]["state"] == "observed":
            observed_count += 1
            if record["result"]["queue"] != queue:
                raise ArtifactError(f"query {index} observed queue {record['result']['queue']}, not bound {queue}")
    if observed_count != summary["observed"]:
        raise ArtifactError("observed query count differs from query records")
    if bound and completed:
        # The session always attempts a running query first (capacity >= 1)
        # and a closing query unless the capacity is exhausted.
        if not queries or queries[0]["phase"] != "running":
            raise ArtifactError("a completed run is missing its mandatory running query")
        capacity_exhausted = summary["attempted"] == limits["query_capacity"] and summary["skipped_capacity"] > 0
        if not closing and not capacity_exhausted:
            raise ArtifactError("a completed run is missing its mandatory before-close query")


# --- analysis ---------------------------------------------------------------


def fixture_matches(header: dict, callbacks: list[dict], invocations: int):
    plan = observed(header["fixture"])
    if plan is None:
        return "not-applicable"
    prefix_bytes = header["limits"]["payload_prefix_bytes"]
    expected: dict[tuple[int, str], int] = {}
    for index in range(plan["control_messages"]):
        expected[(3, bytes([0xB0, (index >> 7) & 0x7F, index & 0x7F]).hex())] = index
    length = plan["sysex_length"]
    sysex = bytes([0xF0, 0x7D, *[index % 128 for index in range(length - 3)], 0xF7])
    expected[(length, sysex[:prefix_bytes].hex())] = plan["control_messages"]
    seen: set[int] = set()
    duplicates = unidentified = 0
    for record in callbacks:
        key = (record["payload_length"], record["payload_prefix"])
        if key not in expected:
            unidentified += 1
        elif expected[key] in seen:
            duplicates += 1
        else:
            seen.add(expected[key])
    generated = plan["control_messages"] + plan["sysex_messages"]
    return {
        "generated": generated,
        "retained_matched": len(seen),
        "retained_duplicates": duplicates,
        "retained_unidentified": unidentified,
        "per_event_sender": "unobserved",
        "never_reached_callback_lower_bound": max(0, generated - invocations),
        "cause_of_absence": "unobserved",
    }


def stimulus_delivery(header: dict, end: dict):
    """Surfaces the fixture sender's own observable outcome."""
    plan = observed(header["fixture"])
    if plan is None:
        return "not-applicable"
    delivery = end["fixture_delivery"]
    report = observed(delivery)
    if report is None:
        return {"report": "unavailable", "reason": delivery["reason"], "detail": delivery["detail"],
                "delivered_all": False}
    return {
        "report": "observed",
        "generated": plan["control_messages"] + plan["sysex_messages"],
        "sent": report["sent"],
        "send_failures": report["send_failures"],
        "first_failure_code": observed(report["first_failure_code"]),
        "delivered_all": report["send_failures"] == 0,
    }


def acquisition_report(header: dict, queries: list[dict], end: dict) -> dict:
    """Whether the opened run succeeded, kept apart from artifact validity,
    callback-side retention and the always-unobserved native delivery."""
    acquisition, recheck = end["acquisition"], end["binding_recheck"]
    binding = header["binding"]
    close = end["termination"]["close"]
    stimulus = stimulus_delivery(header, end)
    reasons = []
    if binding["state"] != "bound":
        reasons.append(f"binding refused: {binding['failure']}")
    if acquisition["state"] == "failed":
        reasons.append(f"acquisition failed at {acquisition['stage']}: {acquisition['detail']}")
    elif acquisition["stop_reason"] != "target-reached":
        reasons.append(f"finite window ended by {acquisition['stop_reason']}")
    if recheck["state"] == "failed":
        reasons.append(f"binding lost before close: {recheck['failure']}")
    elif recheck["state"] == "not-performed":
        reasons.append("binding recheck not performed")
    if close["state"] != "returned":
        reasons.append(f"close panicked: {close['message']}")
    if stimulus != "not-applicable" and not stimulus["delivered_all"]:
        reasons.append("fixture stimulus was not fully delivered")
    return {
        "loop": acquisition["state"],
        "stop_reason": acquisition.get("stop_reason", "not-reached"),
        "failed_stage": acquisition.get("stage", "none"),
        "binding": binding["state"],
        "binding_recheck": recheck["state"] if recheck["state"] != "failed" else f"failed:{recheck['failure']}",
        "mandatory_queries": "checked" if binding["state"] == "bound" and acquisition["state"] == "completed"
        else "not-required-for-this-outcome",
        "queries_attempted": len(queries),
        "close": close["state"],
        "stimulus_delivery": stimulus,
        "native_cleanup": "ignored-by-library-unobserved",
        "native_quiescence": "unproven",
        "successful": not reasons,
        "unsuccessful_reasons": reasons,
    }


def timing_verdict(_report: dict) -> str:
    """No observation in this artifact class supplies a physical reference,
    a freshness bound or a domain bridge, so no input yields Supported."""
    return TIMING_VERDICT


def clock_binding(binding: dict, recheck: dict) -> dict:
    if binding["state"] != "bound":
        return {"state": "refused", "failure": binding["failure"], "detail": binding["detail"]}
    return {
        "state": "bound",
        "receiver": f"{binding['receiver']['client']}:{binding['receiver']['port']}",
        "queue": binding["timestamp_queue"],
        "identity_before_close": recheck["state"] if recheck["state"] != "failed" else f"lost:{recheck['failure']}",
        "connection": "arrival-at-probe-receiver; per-event sender unobserved",
    }


def analyse(data: bytes) -> dict:
    header, callbacks, queries, footer = parse(data)
    validate(header, callbacks, queries, footer)
    end = footer["end"]
    counters = end["callback_side"]
    observed_queries = [query["result"] for query in queries if query["result"]["state"] == "observed"]
    provenance = header["provenance"]
    complete_retention = counters["retained"] == counters["invocations"]
    report = {
        "artifact_validity": "valid",
        "schema": f"{SCHEMA}/v{SCHEMA_VERSION}",
        "profile": header["profile"],
        "run_id": header["run_id"],
        "source": {
            "state": provenance["source_state"],
            "reproducible": provenance["source_state"] == "clean-committed",
        },
        "observer_domain": observed(header["observer"]["domain"]) or "unattributed",
        "clock_binding": clock_binding(header["binding"], end["binding_recheck"]),
        "callback_side": {
            **{key: counters[key] for key in sorted(counters)},
            "retention": "complete" if complete_retention else "incomplete",
            "scope": "publications that reached the probe callback only",
        },
        "native_delivery": {
            "pre_callback_loss": "unobserved",
            "decode_skips": "unobserved",
            "completeness": "unobserved",
        },
        "acquisition": acquisition_report(header, queries, end),
        "queue_observations": {
            "class": "independent-queue-status-samples",
            "attempted": len(queries),
            "observed": len(observed_queries),
            "failed": len(queries) - len(observed_queries),
            "running_observed": any(result["running"] for result in observed_queries),
            "not_running_observed": any(not result["running"] for result in observed_queries),
            "freshness": "unestablished",
            "stamp_query_equivalence": "unestablished",
            "non_perturbation": "unestablished",
        },
        "arrival_mapping": "unidentifiable-from-callback-arrival",
        "fixture": fixture_matches(header, callbacks, counters["invocations"]),
        "qualification_inputs": {
            "physical_reference": "absent",
            "domain_bridge": "absent",
            "freshness_bound": "absent",
            "native_wire_time": "unobserved",
        },
    }
    report["timing_verdict"] = timing_verdict(report)
    return report


def join(first: bytes, second: bytes) -> dict:
    """Two artifacts may share a timeline only through one attributed observer
    domain. No offset is ever estimated, from first samples or otherwise."""
    domains = [analyse(data)["observer_domain"] for data in (first, second)]
    joinable = domains[0] == domains[1] and domains[0] != "unattributed"
    return {
        "join": "same-attributed-observer-domain" if joinable else "join-refused",
        "domains": domains,
        "offset_estimate": "none",
        "timing_verdict": TIMING_VERDICT,
    }


# --- self-test --------------------------------------------------------------


def lines_of(data: bytes) -> list[dict]:
    return [json.loads(line) for line in data.decode("ascii").splitlines()]


def render(values: list[dict], refresh_footer: bool = True) -> bytes:
    """Re-renders mutated values; by default the footer is recomputed so a
    mutation exercises semantic validation rather than only the digest."""
    values = copy.deepcopy(values)
    body = "".join(canonical(value) + "\n" for value in values[:-1]).encode("ascii")
    footer = values[-1]
    if refresh_footer:
        footer["sha256_before_footer"] = hashlib.sha256(body).hexdigest()
        footer["lines_before_footer"] = len(values) - 1
        footer["callback_records"] = sum(value.get("kind") == "callback" for value in values)
        footer["query_records"] = sum(value.get("kind") == "queue-query" for value in values)
    return body + (canonical(footer) + "\n").encode("ascii")


class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.fixture = FIXTURE.read_bytes()
        cls.values = lines_of(cls.fixture)

    def mutated(self, edit, refresh_footer: bool = True) -> bytes:
        values = copy.deepcopy(self.values)
        edit(values)
        return render(values, refresh_footer)

    def assertInvalid(self, data: bytes, fragment: str) -> None:
        with self.assertRaises(ArtifactError) as raised:
            analyse(data)
        self.assertIn(fragment, str(raised.exception))

    def test_committed_fixture_is_valid_and_inconclusive(self) -> None:
        report = analyse(self.fixture)
        self.assertEqual(report["artifact_validity"], "valid")
        self.assertEqual(report["timing_verdict"], "Inconclusive")
        self.assertEqual(report["native_delivery"]["completeness"], "unobserved")
        self.assertEqual(report["callback_side"]["retention"], "incomplete")
        self.assertEqual(report["queue_observations"]["freshness"], "unestablished")
        self.assertEqual(report["source"], {"state": "unattributed", "reproducible": False})

    def test_rerendering_is_byte_identical(self) -> None:
        self.assertEqual(render(self.values), self.fixture)

    def test_valid_zero_identifiers_and_timestamps_are_not_unavailable(self) -> None:
        report = analyse(self.fixture)
        self.assertEqual(report["clock_binding"]["queue"], 0)
        self.assertEqual(self.values[1]["native_us"], 0)
        self.assertEqual(report["clock_binding"]["receiver"], "128:0")

    def test_finite_prefix_units_and_complete_retention(self) -> None:
        def complete(values):
            counters = values[-1]["end"]["callback_side"]
            counters.update(invocations=4, dropped_storage_full=0, outside_window=0)
        report = analyse(self.mutated(complete))
        self.assertEqual(report["callback_side"]["retention"], "complete")
        self.assertEqual(report["native_delivery"]["pre_callback_loss"], "unobserved")
        self.assertEqual(report["timing_verdict"], "Inconclusive")

    def test_partial_truncated_and_empty_files_are_rejected(self) -> None:
        self.assertInvalid(self.fixture[:-1], "complete line")
        cut = self.fixture[: self.fixture.rindex(b"\n", 0, len(self.fixture) - 1) + 1]
        self.assertInvalid(cut, "footer")
        self.assertInvalid(b"", "complete line")
        self.assertInvalid(self.fixture.split(b"\n", 1)[0] + b"\n", "header and a footer")

    def test_digest_detects_edits_without_footer_refresh(self) -> None:
        def edit(values):
            values[1]["native_us"] = 1
        self.assertInvalid(self.mutated(edit, refresh_footer=False), "digest")
        def drop(values):
            del values[2]
        self.assertInvalid(self.mutated(drop, refresh_footer=False), "digest")

    def test_malformed_and_noncanonical_lines_are_rejected(self) -> None:
        lines = self.fixture.split(b"\n")
        spaced = b"\n".join([lines[0].replace(b":", b": ", 1), *lines[1:]])
        self.assertInvalid(spaced, "canonical")
        self.assertInvalid(b"{not json}\n" + self.fixture, "malformed")
        duplicated = lines[1][:-1] + b',"sequence":0}'
        self.assertInvalid(b"\n".join([lines[0], duplicated, *lines[2:]]), "duplicate key")
        self.assertInvalid(b"\n".join([lines[0], b"[]", *lines[1:]]), "object")
        self.assertInvalid(b"\n".join([lines[0], b'{"x":1.5}', *lines[1:]]), "non-integer")
        self.assertInvalid(b"\n".join([lines[0], b'{"x":NaN}', *lines[1:]]), "non-finite")
        self.assertInvalid(b"\n".join([lines[0], b"\xff", *lines[1:]]), "ASCII")
        self.assertInvalid(b"\n".join([lines[0], b"{" + b" " * MAX_LINE_BYTES + b"}", *lines[1:]]), "exceeds")

    def test_unknown_missing_and_mistyped_fields_are_rejected(self) -> None:
        cases = [
            (lambda v: v[0].update(qualified=True), "unknown fields"),
            (lambda v: v[0]["limits"].update(extra=1), "unknown fields"),
            (lambda v: v[0].pop("fixture"), "missing required"),
            (lambda v: v[0]["fixture"].pop("detail"), "missing required"),
            (lambda v: v[0].update(fixture=None), "tagged"),
            (lambda v: v[0]["fixture"].update(state="zero"), "unknown variant"),
            (lambda v: v[0]["fixture"].update(reason="trust-me"), "expected one of"),
            (lambda v: v[0]["observer"]["boot_id"].update(value="x"), "unknown fields"),
            (lambda v: v[1].update(native_us=-1), "integer"),
            (lambda v: v[1].update(native_us=True), "integer"),
            (lambda v: v[1].update(native_us=2**64), "integer"),
            (lambda v: v[1].update(payload_prefix="ABC0"), "hex"),
            (lambda v: v[1].update(payload_prefix="00" * 65), "hex"),
            (lambda v: v[1].pop("observer_exit_ns"), "missing required"),
            (lambda v: v[6]["result"].update(alsa_result_code=2**31), "integer"),
            (lambda v: v[-1]["end"]["termination"].update(native_quiescence="proven"), "expected"),
            (lambda v: v[0]["binding"].update(timestamp_queue=256), "integer"),
            (lambda v: v[0]["binding"].update(timestamping=1), "expected True"),
            (lambda v: v[1].update(kind="arrival"), "unexpected kind"),
        ]
        for edit, fragment in cases:
            with self.subTest(fragment=fragment):
                self.assertInvalid(self.mutated(edit), fragment)

    def test_old_and_future_versions_and_other_schemas_are_rejected(self) -> None:
        for version in (0, 2):
            self.assertInvalid(self.mutated(lambda v, n=version: v[0].update(schema_version=n)), "schema_version")
        self.assertInvalid(self.mutated(lambda v: v[0].update(schema="pertylizer.evd-0016.audio")), "schema")
        self.assertInvalid(self.mutated(lambda v: v[0].update(profile="physical-capture")), "profile")

    def test_unobserved_upstream_loss_cannot_be_claimed_zero_or_complete(self) -> None:
        for claim in (0, "complete", "zero"):
            with self.subTest(claim=claim):
                self.assertInvalid(
                    self.mutated(lambda v, c=claim: v[0]["library"].update(pre_callback_loss=c)), "pre_callback_loss"
                )
        self.assertInvalid(self.mutated(lambda v: v[0]["library"].update(cleanup_results="ok")), "cleanup_results")
        self.assertInvalid(
            self.mutated(lambda v: v[0]["unestablished"].update(queue_status_freshness="fresh")), "freshness"
        )

    def test_callback_side_accounting_must_balance(self) -> None:
        def unbalanced(values):
            values[-1]["end"]["callback_side"]["invocations"] = 8
        self.assertInvalid(self.mutated(unbalanced), "account for every invocation")
        def hidden_drop(values):
            counters = values[-1]["end"]["callback_side"]
            counters.update(dropped_storage_full=0, invocations=5)
        self.assertInvalid(self.mutated(hidden_drop), "outside-window")
        def missing_record(values):
            del values[2]
        self.assertInvalid(self.mutated(missing_record), "retained counter")
        def truncation(values):
            values[-1]["end"]["callback_side"]["truncated_payloads"] = 0
        self.assertInvalid(self.mutated(truncation), "truncation counter")

    def test_identity_and_generation_mismatches_are_rejected(self) -> None:
        self.assertInvalid(self.mutated(lambda v: v[2].update(connection_generation=2)), "generation")
        self.assertInvalid(self.mutated(lambda v: v[2].update(sequence=0)), "strictly increasing")
        self.assertInvalid(self.mutated(lambda v: v[5]["result"].update(queue=1)), "not bound")
        self.assertInvalid(self.mutated(lambda v: v[6].update(sequence=5)), "contiguous")

    def test_bad_brackets_and_backsteps_are_rejected(self) -> None:
        self.assertInvalid(self.mutated(lambda v: v[1].update(observer_exit_ns=999)), "inverted")
        self.assertInvalid(self.mutated(lambda v: v[2].update(observer_entry_ns=900, observer_exit_ns=905)), "backwards")
        self.assertInvalid(self.mutated(lambda v: v[5].update(observer_after_ns=1)), "inverted")
        self.assertInvalid(
            self.mutated(lambda v: v[-1]["end"]["callback_side"].update(observer_backsteps=1)), "backwards"
        )

    def test_payload_bound_is_enforced(self) -> None:
        self.assertInvalid(self.mutated(lambda v: v[3].update(payload_prefix="f07d01")), "prefix length")
        self.assertInvalid(self.mutated(lambda v: v[1].update(payload_length=2)), "prefix length")

    def test_query_phases_and_summary_are_checked(self) -> None:
        self.assertInvalid(self.mutated(lambda v: v[5].update(phase="before-close")), "before-close")
        self.assertInvalid(
            self.mutated(lambda v: v[-1]["end"]["queries"].update(observed=2, failed=0)), "observed query count"
        )
        self.assertInvalid(self.mutated(lambda v: v[-1]["end"]["queries"].update(skipped_capacity=1)), "capacity")

    def test_failed_queries_stay_failures_not_zero_time(self) -> None:
        report = analyse(self.fixture)
        self.assertEqual(report["queue_observations"]["failed"], 1)
        self.assertEqual(report["queue_observations"]["observed"], 1)

    def test_source_state_is_recomputed_not_trusted(self) -> None:
        self.assertInvalid(
            self.mutated(lambda v: v[0]["provenance"].update(source_state="clean-committed")), "source state"
        )
        digest = "1" * 64
        def provenance(state_edit):
            def edit(values):
                p = values[0]["provenance"]
                p["build_commit"] = {"state": "observed", "value": "abc"}
                p["build_tree_dirty"] = {"state": "observed", "value": False}
                p["embedded_source_sha256"] = digest
                for side in ("runtime_start", "runtime_end"):
                    p[side] = {
                        "head": {"state": "observed", "value": "abc"},
                        "status_entries": {"state": "observed", "value": 0},
                        "status_sha256": {"state": "observed", "value": "2" * 64},
                        "source_sha256": {"state": "observed", "value": digest},
                    }
                state_edit(p)
            return edit
        def clean(p):
            p["source_state"] = "clean-committed"
        self.assertEqual(analyse(self.mutated(provenance(clean)))["source"]["reproducible"], True)
        def dirty(p):
            for side in ("runtime_start", "runtime_end"):
                p[side]["status_entries"]["value"] = 3
            p["source_state"] = "dirty"
        self.assertEqual(analyse(self.mutated(provenance(dirty)))["source"], {"state": "dirty", "reproducible": False})
        def stale(p):
            p["embedded_source_sha256"] = "3" * 64
            p["source_state"] = "executable-source-mismatch"
        self.assertFalse(analyse(self.mutated(provenance(stale)))["source"]["reproducible"])
        def changed_during_run(p):
            p["runtime_end"]["source_sha256"]["value"] = "4" * 64
            p["source_state"] = "clean-committed"
        self.assertInvalid(self.mutated(provenance(changed_during_run)), "source state")

    def test_library_drift_is_rejected(self) -> None:
        self.assertInvalid(self.mutated(lambda v: v[0]["library"].update(midir="0.11.0")), "reviewed")
        historical = self.mutated(lambda v: v[0]["library"].update(PREVIOUS_REVIEWED_LIBRARIES))
        self.assertEqual(analyse(historical)["timing_verdict"], "Inconclusive")

    def test_profile_must_match_its_clock_and_selection(self) -> None:
        self.assertInvalid(self.mutated(lambda v: v[0].update(profile="virtual-diagnostic")), "profile")
        self.assertInvalid(
            self.mutated(lambda v: v[0]["source"].update(selection="probe-owned-virtual-fixture")), "profile"
        )

    def test_unknown_observer_domain_cannot_be_invented(self) -> None:
        def claim(values):
            values[0]["observer"]["domain"] = {"state": "observed", "value": "linux-monotonic/boot=x/timens=y/offset=0 0"}
        self.assertInvalid(self.mutated(claim), "observer domain")

    def test_attributed_domain_must_match_its_boot_and_namespace(self) -> None:
        values = self.virtual_values()
        values[0]["observer"]["boot_id"]["value"] = "11111111-1111-1111-1111-111111111111"
        self.assertInvalid(render(values), "observer domain contradicts")
        values = self.virtual_values()
        values[0]["observer"]["time_namespace"] = {
            "state": "unavailable", "reason": "read-failed", "detail": "denied",
        }
        self.assertInvalid(render(values), "observer domain contradicts")

    def test_joins_require_one_attributed_domain(self) -> None:
        result = join(self.fixture, self.fixture)
        self.assertEqual(result["join"], "join-refused")
        self.assertEqual(result["offset_estimate"], "none")
        attributed = self.virtual_values()
        same = join(render(attributed), render(attributed))
        self.assertEqual(same["join"], "same-attributed-observer-domain")
        other = copy.deepcopy(attributed)
        other[0]["observer"]["boot_id"]["value"] = "11111111-1111-1111-1111-111111111111"
        other[0]["observer"]["domain"]["value"] = derive_domain(other[0]["observer"])
        self.assertEqual(join(render(attributed), render(other))["join"], "join-refused")

    def virtual_values(self) -> list[dict]:
        """A virtual-diagnostic variant with an attributed domain and fixture."""
        values = copy.deepcopy(self.values)
        header = values[0]
        header["profile"] = "virtual-diagnostic"
        header["source"]["selection"] = "probe-owned-virtual-fixture"
        observer = header["observer"]
        observer["clock"] = "linux-clock-monotonic"
        observer["boot_id"] = {"state": "observed", "value": "00000000-0000-0000-0000-000000000000"}
        observer["time_namespace"] = {"state": "observed", "value": "time:[4026531834]"}
        observer["timens_monotonic_offset"] = {"state": "observed", "value": "0 0"}
        observer["domain"] = {"state": "observed", "value": derive_domain(observer)}
        header["fixture"] = {
            "state": "observed",
            "value": {
                "content_rule": "cc14-sequence-then-sysex-v1",
                "control_messages": 2,
                "delivery": "direct-to-receiver-port-only",
                "spacing_us": 500,
                "sysex_length": 6,
                "sysex_messages": 1,
            },
        }
        values[-1]["end"]["fixture_delivery"] = {
            "state": "observed",
            "value": {
                "first_failure_code": {"detail": "none", "reason": "not-applicable", "state": "unavailable"},
                "send_failures": 0,
                "sent": 3,
            },
        }
        return values

    def test_virtual_fixture_content_is_matched_by_generated_content(self) -> None:
        report = analyse(render(self.virtual_values()))
        fixture = report["fixture"]
        # b00000 and b00001 match controls 0 and 1; the 6-byte SysEx prefix f07d0102
        # does not match F0 7D 00 01 02 F7, and 903c40 is foreign content.
        self.assertEqual(fixture["generated"], 3)
        self.assertEqual(fixture["retained_matched"], 2)
        self.assertEqual(fixture["retained_unidentified"], 2)
        self.assertEqual(fixture["per_event_sender"], "unobserved")
        self.assertEqual(fixture["cause_of_absence"], "unobserved")

    def test_arrival_counterfactual_cannot_identify_offset_or_delay(self) -> None:
        """M4: two worlds share driver timestamps and arrival observations but
        differ in clock offset and delivery delay. Their artifacts and reports
        are identical, so any arrival-derived offset is wrong in one world."""
        natives = [0, 250, 1_000, 4_000]
        worlds = {"A": (1_000_000, 500_000), "B": (1_400_000, 100_000)}
        artifacts, reports = {}, {}
        for name, (offset, delay) in worlds.items():
            values = copy.deepcopy(self.values)
            for record, native in zip(values[1:5], natives):
                arrival = native * 1_000 + offset + delay
                record.update(native_us=native, observer_entry_ns=arrival, observer_exit_ns=arrival + 10)
            artifacts[name] = render(values)
            reports[name] = analyse(artifacts[name])
        self.assertEqual(artifacts["A"], artifacts["B"])
        self.assertEqual(reports["A"], reports["B"])
        self.assertEqual(reports["A"]["arrival_mapping"], "unidentifiable-from-callback-arrival")
        self.assertNotIn("offset", json.dumps(reports["A"]).replace("offset_estimate", ""))
        fitted = min(r["observer_entry_ns"] - r["native_us"] * 1_000 for r in lines_of(artifacts["A"])[1:5])
        self.assertNotEqual(worlds["A"][0], worlds["B"][0])
        self.assertTrue(fitted != worlds["A"][0] or fitted != worlds["B"][0])

    def test_no_input_produces_a_supported_verdict(self) -> None:
        variants = [self.fixture, render(self.virtual_values())]
        def everything_claimed(values):
            values[-1]["end"]["callback_side"].update(invocations=4, dropped_storage_full=0, outside_window=0)
            values[5]["result"]["running"] = True
        variants.append(self.mutated(everything_claimed))
        for data in variants:
            self.assertEqual(analyse(data)["timing_verdict"], "Inconclusive")
        self.assertEqual(timing_verdict({"declared": "Supported", "qualified": True}), "Inconclusive")
        self.assertInvalid(self.mutated(lambda v: v[0].update(timing_verdict="Supported")), "unknown fields")

    def test_close_panic_is_retained_and_incomplete(self) -> None:
        def panicked(values):
            values[-1]["end"]["termination"]["close"] = {"state": "panicked", "message": "Error when joining"}
        report = analyse(self.mutated(panicked))
        self.assertEqual(report["acquisition"]["close"], "panicked")
        self.assertFalse(report["acquisition"]["successful"])
        self.assertIn("close panicked: Error when joining", report["acquisition"]["unsuccessful_reasons"])
        self.assertEqual(report["acquisition"]["native_quiescence"], "unproven")

    # --- repair controls: failed-run retention (finding 1) ------------------

    def test_handler_panic_fixture_retains_prefix_and_failure_facts(self) -> None:
        """Rust rendered this from a handler panic whose unwinding removed the
        receiving port. Validity, retention, acquisition success and native
        delivery stay separate answers."""
        report = analyse(HANDLER_PANIC_FIXTURE.read_bytes())
        self.assertEqual(report["artifact_validity"], "valid")
        self.assertEqual(report["callback_side"]["retained"], 4)
        self.assertEqual(report["callback_side"]["retention"], "incomplete")
        self.assertEqual(report["native_delivery"]["completeness"], "unobserved")
        acquisition = report["acquisition"]
        self.assertEqual(acquisition["loop"], "completed")
        self.assertEqual(acquisition["binding_recheck"], "failed:no-receiver")
        self.assertFalse(acquisition["successful"])
        self.assertIn("binding lost before close: no-receiver", acquisition["unsuccessful_reasons"])
        self.assertIn("close panicked: Error when joining fake handler thread", acquisition["unsuccessful_reasons"])
        self.assertEqual(report["clock_binding"]["identity_before_close"], "lost:no-receiver")
        self.assertEqual(report["queue_observations"]["failed"], 2)
        self.assertEqual(report["timing_verdict"], "Inconclusive")

    def test_nominal_fixture_is_successful_with_incomplete_retention(self) -> None:
        report = analyse(self.fixture)
        self.assertTrue(report["acquisition"]["successful"])
        self.assertEqual(report["callback_side"]["retention"], "incomplete")
        self.assertEqual(report["native_delivery"]["completeness"], "unobserved")

    def refused_values(self) -> list[dict]:
        values = copy.deepcopy(self.values)
        values[0]["binding"] = {"state": "refused", "failure": "ambiguous", "detail": "2 ports"}
        values[0]["source"]["subscribers_at_bind"] = {
            "state": "unavailable", "reason": "not-applicable", "detail": "no binding was established",
        }
        end = values[-1]["end"]
        end["acquisition"] = {"state": "failed", "stage": "binding", "detail": "2 ports"}
        end["binding_recheck"] = {"state": "not-performed", "detail": "no binding was established"}
        end["subscribers_before_close"] = dict(values[0]["source"]["subscribers_at_bind"])
        end["queries"] = {"attempted": 0, "observed": 0, "failed": 0, "skipped_capacity": 0}
        return [value for value in values if value.get("kind") != "queue-query"]

    def test_refused_binding_record_is_valid_but_unbound_and_unsuccessful(self) -> None:
        report = analyse(render(self.refused_values()))
        self.assertEqual(report["clock_binding"]["state"], "refused")
        self.assertFalse(report["acquisition"]["successful"])
        self.assertEqual(report["callback_side"]["retained"], 4)

    def test_refused_binding_cannot_carry_queue_observations(self) -> None:
        values = self.refused_values()
        values.insert(5, copy.deepcopy(self.values[5]))
        values[-1]["end"]["queries"].update(attempted=1, observed=1)
        self.assertInvalid(render(values), "refused binding")
        values = self.refused_values()
        values[-1]["end"]["binding_recheck"] = {"state": "unchanged-before-close"}
        self.assertInvalid(render(values), "refused binding")

    def test_bound_runs_cannot_fail_at_binding_or_skip_the_recheck(self) -> None:
        def stage(values):
            values[-1]["end"]["acquisition"] = {"state": "failed", "stage": "binding", "detail": "x"}
        self.assertInvalid(self.mutated(stage), "binding outcome contradicts")
        def skipped(values):
            values[-1]["end"]["binding_recheck"] = {"state": "not-performed", "detail": "x"}
        self.assertInvalid(self.mutated(skipped), "binding recheck")

    # --- sequence holes (finding 2) -----------------------------------------

    def test_reviewer_hole_counterexample_is_rejected(self) -> None:
        """Retained [0,1,2,5], six invocations, two after-stop, no drops or
        faults: totals balance, yet stopping at 4 forbids retaining 5."""
        def holes(values):
            values[4]["sequence"] = 5
            values[-1]["end"]["callback_side"].update(
                invocations=6, dropped_storage_full=0, outside_window=0, after_stop=2)
        self.assertInvalid(self.mutated(holes), "after the stop suffix")

    def test_holes_must_match_window_and_stop_suffix(self) -> None:
        def wrong_suffix(values):
            values[-1]["end"]["callback_side"].update(dropped_storage_full=1, after_stop=1)
        self.assertInvalid(self.mutated(wrong_suffix), "outside-window count contradicts")
        def stopped_at_window(values):
            values[-1]["end"]["callback_side"].update(outside_window=0, after_stop=1)
        self.assertEqual(analyse(self.mutated(stopped_at_window))["artifact_validity"], "valid")
        def beyond_window(values):
            values[4]["sequence"] = 6
            values[-1]["end"]["callback_side"].update(dropped_storage_full=2, outside_window=0,
                                                      invocations=6)
        self.assertInvalid(self.mutated(beyond_window), "outside the window")
        def interior_fault_hole(values):
            values[4]["sequence"] = 4
            values[-1]["end"]["callback_side"].update(dropped_storage_full=1, record_faults=1)
        self.assertEqual(analyse(self.mutated(interior_fault_hole))["artifact_validity"], "valid")
        def fault_hole(values):
            values[-1]["end"]["callback_side"].update(dropped_storage_full=1, record_faults=1)
        self.assertEqual(analyse(self.mutated(fault_hole))["artifact_validity"], "valid")

    # --- storage-drop feasibility (repair 2) ---------------------------------

    def holes(self, sequences, dropped, faults, capacity=4) -> bytes:
        def edit(values):
            for record, sequence in zip(values[1:5], sequences):
                record["sequence"] = sequence
            values[0]["limits"]["storage_capacity"] = capacity
            values[-1]["end"]["callback_side"].update(dropped_storage_full=dropped, record_faults=faults)
        return self.mutated(edit)

    def test_reviewer_storage_hole_counterexample_is_rejected(self) -> None:
        """[0,1,2,4] with capacity 4, two drops, no faults: sequence 3 met a
        ring holding at most three records, so it cannot be a storage drop."""
        self.assertInvalid(self.holes([0, 1, 2, 4], 2, 0), "storage drops exceed")
        self.assertEqual(analyse(self.holes([0, 1, 2, 4], 1, 1))["artifact_validity"], "valid")

    def test_early_holes_need_faults_and_late_holes_may_be_drops(self) -> None:
        self.assertInvalid(self.holes([1, 2, 3, 4], 2, 0), "storage drops exceed")
        self.assertEqual(analyse(self.holes([1, 2, 3, 4], 1, 1))["artifact_validity"], "valid")
        self.assertEqual(analyse(self.holes([0, 1, 2, 3], 2, 0))["artifact_validity"], "valid")
        self.assertEqual(analyse(self.holes([0, 1, 2, 3], 0, 2))["artifact_validity"], "valid")
        self.assertInvalid(self.holes([0, 2, 3, 4], 2, 0), "storage drops exceed")

    def test_drop_feasibility_depends_on_storage_capacity(self) -> None:
        self.assertEqual(analyse(self.holes([1, 2, 3, 4], 1, 1, capacity=1))["artifact_validity"], "valid")
        self.assertInvalid(self.holes([1, 2, 3, 4], 2, 0, capacity=1), "storage drops exceed")
        self.assertEqual(analyse(self.holes([0, 2, 4, 5], 0, 2, capacity=1))["artifact_validity"], "valid")
        self.assertEqual(analyse(self.holes([0, 2, 3, 5], 2, 0, capacity=1))["artifact_validity"], "valid")
        self.assertInvalid(self.holes([0, 1, 2, 3], 2, 0, capacity=6), "storage drops exceed")

    def test_feasibility_matches_an_exhaustive_recorder_model(self) -> None:
        """Brute force over the recorder: before each in-window callback the
        consumer may drain any number of records; the callback then faults
        (always possible), is retained (ring not full) or is dropped (ring
        full). Every reachable and unreachable (retained set, drops) pair for
        small windows and capacities must match the analyzer's condition."""
        from itertools import combinations
        for window in range(1, 6):
            for capacity in range(1, window + 1):
                reachable = set()
                frontier = {(0, (), 0, 0)}  # (occupancy, retained, drops, position)
                for position in range(window):
                    successors = set()
                    for occupancy, retained, drops, _ in frontier:
                        for left in range(occupancy + 1):
                            successors.add((left, retained, drops, position + 1))
                            if left < capacity:
                                successors.add((left + 1, retained + (position,), drops, position + 1))
                            else:
                                successors.add((left, retained, drops + 1, position + 1))
                    frontier = successors
                reachable = {(retained, drops) for _, retained, drops, _ in frontier}
                for size in range(window + 1):
                    for retained in combinations(range(window), size):
                        for drops in range(window - size + 1):
                            with self.subTest(window=window, capacity=capacity, retained=retained, drops=drops):
                                self.assertEqual(
                                    storage_drops_feasible(list(retained), window, capacity, drops),
                                    (retained, drops) in reachable,
                                )

    def test_window_suffix_and_counter_ranges_still_bound_holes(self) -> None:
        self.assertInvalid(self.holes([0, 1, 2, 6], 2, 0), "outside the window")
        def overflow(values):
            values[-1]["end"]["callback_side"]["invocations"] = 2**64
        self.assertInvalid(self.mutated(overflow), "integer")

    # --- pre-binding cold-side panic (repair 2) -----------------------------

    def test_pre_binding_panic_fixture_is_valid_unbound_and_unsuccessful(self) -> None:
        report = analyse(PRE_BINDING_PANIC_FIXTURE.read_bytes())
        self.assertEqual(report["artifact_validity"], "valid")
        self.assertEqual(report["clock_binding"]["state"], "refused")
        self.assertEqual(report["clock_binding"]["failure"], "interrupted")
        self.assertEqual(report["queue_observations"]["attempted"], 0)
        self.assertEqual(report["callback_side"]["retained"], 4)
        self.assertEqual(report["callback_side"]["record_faults"], 1)
        self.assertEqual(report["callback_side"]["retention"], "incomplete")
        self.assertEqual(report["native_delivery"]["completeness"], "unobserved")
        acquisition = report["acquisition"]
        self.assertEqual(acquisition["failed_stage"], "cold-side-panic")
        self.assertFalse(acquisition["successful"])
        self.assertIn("binding refused: interrupted", acquisition["unsuccessful_reasons"])
        self.assertEqual(report["timing_verdict"], "Inconclusive")

    def pre_binding_values(self) -> list[dict]:
        return lines_of(PRE_BINDING_PANIC_FIXTURE.read_bytes())

    def test_recorder_produced_early_fault_hole_cannot_be_relabelled_a_drop(self) -> None:
        values = self.pre_binding_values()
        values[-1]["end"]["callback_side"].update(dropped_storage_full=2, record_faults=0)
        self.assertInvalid(render(values), "storage drops exceed")

    def test_refused_binding_and_stage_must_pair_as_the_session_emits(self) -> None:
        values = self.pre_binding_values()
        values[-1]["end"]["acquisition"]["stage"] = "binding"
        self.assertInvalid(render(values), "only with a cold-side panic")
        values = self.pre_binding_values()
        values[-1]["end"]["acquisition"]["stage"] = "queue-query"
        self.assertInvalid(render(values), "only with a cold-side panic")
        values = self.pre_binding_values()
        values[0]["binding"]["failure"] = "ambiguous"
        self.assertInvalid(render(values), "contradicts the acquisition stage")
        values = self.refused_values()
        values[-1]["end"]["acquisition"] = {"state": "failed", "stage": "cold-side-panic", "detail": "x"}
        self.assertInvalid(render(values), "contradicts the acquisition stage")

    def test_unbound_panic_record_cannot_claim_a_clock_or_queue(self) -> None:
        values = self.pre_binding_values()
        values.insert(5, copy.deepcopy(self.values[5]))
        values[-1]["end"]["queries"].update(attempted=1, observed=1)
        self.assertInvalid(render(values), "refused binding")
        values = self.pre_binding_values()
        values[0]["source"]["subscribers_at_bind"] = copy.deepcopy(self.values[0]["source"]["subscribers_at_bind"])
        self.assertInvalid(render(values), "refused binding")
        report = analyse(PRE_BINDING_PANIC_FIXTURE.read_bytes())
        self.assertNotIn("queue", report["clock_binding"])

    def test_recheck_cannot_be_interrupted(self) -> None:
        def interrupted(values):
            values[-1]["end"]["binding_recheck"] = {"state": "failed", "failure": "interrupted", "detail": "x"}
        self.assertInvalid(self.mutated(interrupted), "cannot be interrupted")

    # --- serial backsteps (finding 3) ---------------------------------------

    def test_entry_before_previous_exit_is_a_backstep(self) -> None:
        def callbacks(values):
            values[1].update(observer_entry_ns=1000, observer_exit_ns=2000)
            values[2].update(observer_entry_ns=1020, observer_exit_ns=1030)
        self.assertInvalid(self.mutated(callbacks), "entry steps backwards")
        def queries(values):
            values[6].update(observer_before_ns=1135, observer_after_ns=1160)
        self.assertInvalid(self.mutated(queries), "bracket steps backwards")
        def touching(values):
            values[6].update(observer_before_ns=1140)
        self.assertEqual(analyse(self.mutated(touching))["artifact_validity"], "valid")

    # --- mandatory query phases (finding 4) ---------------------------------

    def test_completed_runs_need_running_and_closing_queries(self) -> None:
        def none(values):
            del values[5:7]
            values[-1]["end"]["queries"] = {"attempted": 0, "observed": 0, "failed": 0, "skipped_capacity": 0}
        self.assertInvalid(self.mutated(none), "mandatory running query")
        def no_close(values):
            del values[6]
            values[-1]["end"]["queries"].update(attempted=1, failed=0)
        self.assertInvalid(self.mutated(no_close), "mandatory before-close query")
        def no_running(values):
            del values[5]
            values[5]["sequence"] = 0
            values[-1]["end"]["queries"].update(attempted=1, observed=0)
        self.assertInvalid(self.mutated(no_running), "mandatory running query")

    def test_capacity_exhaustion_is_the_only_closing_query_exception(self) -> None:
        def exhausted(values, skipped):
            del values[6]
            values[0]["limits"]["query_capacity"] = 1
            values[-1]["end"]["queries"].update(attempted=1, failed=0, skipped_capacity=skipped)
        self.assertEqual(analyse(self.mutated(lambda v: exhausted(v, 1)))["artifact_validity"], "valid")
        self.assertInvalid(self.mutated(lambda v: exhausted(v, 0)), "mandatory before-close query")

    def test_failed_runs_do_not_claim_mandatory_phases(self) -> None:
        def failed(values):
            del values[5:7]
            values[-1]["end"]["queries"] = {"attempted": 0, "observed": 0, "failed": 0, "skipped_capacity": 0}
            values[-1]["end"]["acquisition"] = {"state": "failed", "stage": "cold-side-panic", "detail": "x"}
        report = analyse(self.mutated(failed))
        self.assertEqual(report["acquisition"]["mandatory_queries"], "not-required-for-this-outcome")
        self.assertFalse(report["acquisition"]["successful"])

    # --- fixture delivery (finding 5) ---------------------------------------

    def test_virtual_run_with_full_delivery_is_successful(self) -> None:
        report = analyse(render(self.virtual_values()))
        self.assertTrue(report["acquisition"]["successful"])
        self.assertEqual(report["acquisition"]["stimulus_delivery"]["delivered_all"], True)

    def test_send_failures_are_surfaced_and_block_success(self) -> None:
        values = self.virtual_values()
        values[-1]["end"]["fixture_delivery"]["value"].update(
            sent=2, send_failures=1, first_failure_code={"state": "observed", "value": -11})
        report = analyse(render(values))
        stimulus = report["acquisition"]["stimulus_delivery"]
        self.assertEqual((stimulus["sent"], stimulus["send_failures"], stimulus["first_failure_code"]), (2, 1, -11))
        self.assertFalse(report["acquisition"]["successful"])
        self.assertIn("fixture stimulus was not fully delivered", report["acquisition"]["unsuccessful_reasons"])

    def test_unavailable_sender_report_is_surfaced_and_blocks_success(self) -> None:
        values = self.virtual_values()
        values[-1]["end"]["fixture_delivery"] = {
            "state": "unavailable", "reason": "read-failed", "detail": "fixture sender panicked"}
        report = analyse(render(values))
        self.assertEqual(report["acquisition"]["stimulus_delivery"]["report"], "unavailable")
        self.assertEqual(report["acquisition"]["stimulus_delivery"]["detail"], "fixture sender panicked")
        self.assertFalse(report["acquisition"]["successful"])

    def test_inconsistent_delivery_reports_are_rejected(self) -> None:
        values = self.virtual_values()
        values[-1]["end"]["fixture_delivery"]["value"]["sent"] = 2
        self.assertInvalid(render(values), "every generated message")
        values = self.virtual_values()
        values[-1]["end"]["fixture_delivery"]["value"].update(sent=2, send_failures=1)
        self.assertInvalid(render(values), "first fixture failure code")
        values = self.virtual_values()
        values[-1]["end"]["fixture_delivery"] = {
            "state": "unavailable", "reason": "not-applicable", "detail": "fixture never started"}
        self.assertInvalid(render(values), "must report its fixture delivery")

    def test_size_bounds_are_enforced_before_parsing(self) -> None:
        global MAX_ARTIFACT_BYTES
        saved = MAX_ARTIFACT_BYTES
        try:
            MAX_ARTIFACT_BYTES = len(self.fixture) - 1
            self.assertInvalid(self.fixture, "exceeds")
        finally:
            MAX_ARTIFACT_BYTES = saved


def self_test() -> int:
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Controls)
    result = unittest.TextTestRunner(stream=sys.stderr, verbosity=1).run(suite)
    if not result.wasSuccessful() or result.skipped or result.expectedFailures:
        print("EVD-0016 MIDI analyzer controls FAILED", file=sys.stderr)
        return 1
    print(f"EVD-0016 MIDI analyzer controls passed ({result.testsRun} controls, 0 skipped).")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("artifact", nargs="?", type=Path)
    group.add_argument("--join", nargs=2, type=Path, metavar="ARTIFACT")
    group.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    try:
        if args.join:
            report = join(args.join[0].read_bytes(), args.join[1].read_bytes())
        else:
            report = analyse(args.artifact.read_bytes())
    except (ArtifactError, OSError) as error:
        print(json.dumps({"artifact_validity": "invalid", "error": str(error)}, sort_keys=True))
        return 1
    print(json.dumps(report, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
