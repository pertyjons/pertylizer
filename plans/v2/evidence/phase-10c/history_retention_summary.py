"""Normalize the exploratory EVD-0029 log; reject incomplete/mismatched runs."""
import argparse
import hashlib
import itertools
import json
from pathlib import Path

PHASES = ("open", "append", "undo_all", "redo_all", "cycle_1", "cycle_4",
          "cycle_16", "pin", "branch", "drop_pin", "drop_owner")
ASSET_PHASES = {
    "owner_first": ("open", "import", "pin", "undo_import", "discard_redo",
                    "drop_owner", "pin_read", "drop_pin", "empty"),
    "pin_first": ("open", "import", "pin", "undo_import", "discard_redo",
                  "drop_pin", "owner_read", "drop_owner", "empty"),
}
FIELDS = {"phase", "retained_bytes", "peak_bytes", "allocated_bytes", "allocations",
          "history_units", "history_position", "visible_assets"}


def observations(rows, phases):
    if not isinstance(rows, list) or len(rows) != len(phases):
        raise ValueError("incomplete phase list")
    for row, phase in zip(rows, phases):
        if not isinstance(row, dict) or set(row) != FIELDS or row["phase"] != phase:
            raise ValueError("unexpected observation schema/phase")
        if any(type(row[key]) is not int or row[key] < 0 for key in FIELDS - {"phase"}):
            raise ValueError("invalid observation count/byte value")
        if row["peak_bytes"] < row["retained_bytes"]:
            raise ValueError("peak is below retained bytes")
    return rows


def summarize(log):
    if "test result: ok. 1 passed; 0 failed; 0 ignored;" not in log:
        raise ValueError("matrix test did not finish successfully")
    cases, assets = {}, {}
    for line in log.splitlines():
        if line.startswith("HISTORY_RETENTION "):
            value = json.loads(line.removeprefix("HISTORY_RETENTION "))
            if set(value) != {"repetition", "case"}:
                raise ValueError("unexpected matrix record schema")
            case = value["case"]
            if set(case) != {"notes", "transactions", "pcm_frames", "observations"}:
                raise ValueError("unexpected case schema")
            key = (case["notes"], case["transactions"], case["pcm_frames"])
            if any(type(part) is not int for part in key):
                raise ValueError("invalid case coordinate")
            observations(case["observations"], PHASES)
            repetition = value["repetition"]
            if type(repetition) is not int or repetition not in (1, 2, 3):
                raise ValueError("invalid repetition")
            if repetition in cases.setdefault(key, {}):
                raise ValueError("duplicate matrix observation")
            cases[key][repetition] = case
        elif line.startswith("HISTORY_ASSET_LIFETIME "):
            value = json.loads(line.removeprefix("HISTORY_ASSET_LIFETIME "))
            if set(value) != {"drop_order", "repetition", "observations"}:
                raise ValueError("unexpected lifetime schema")
            order, repetition = value["drop_order"], value["repetition"]
            if order not in ASSET_PHASES or type(repetition) is not int or repetition not in (1, 2, 3):
                raise ValueError("invalid lifetime order/repetition")
            if (order, repetition) in assets:
                raise ValueError("duplicate lifetime repetition")
            assets[(order, repetition)] = observations(value["observations"], ASSET_PHASES[order])
    expected = set(itertools.product((1, 256, 2048), (0, 8, 32), (0, 262144, 2097152)))
    if set(cases) != expected or set(assets) != set(itertools.product(ASSET_PHASES, (1, 2, 3))):
        raise ValueError("incomplete experiment matrix")
    rows = []
    for key, repeats in sorted(cases.items()):
        if set(repeats) != {1, 2, 3} or not repeats[1] == repeats[2] == repeats[3]:
            raise ValueError("missing or nonidentical repetitions")
        data = repeats[1]["observations"]
        if data[-1]["retained_bytes"] or any(data[3]["retained_bytes"] != row["retained_bytes"]
                                              for row in data[4:7]):
            raise ValueError("lifetime/cycle control failed")
        additional = data[1]["retained_bytes"] - data[0]["retained_bytes"]
        rows.append(dict(notes=key[0], transactions=key[1], pcm_frames=key[2],
                         open_bytes=data[0]["retained_bytes"], append_bytes=data[1]["retained_bytes"],
                         additional_bytes=additional,
                         bytes_per_transaction=round(additional / key[1], 2) if key[1] else None,
                         undo_bytes=data[2]["retained_bytes"],
                         branch_bytes=data[8]["retained_bytes"],
                         after_pin_drop_bytes=data[9]["retained_bytes"],
                         highest_phase_peak_bytes=max(row["peak_bytes"] for row in data),
                         highest_phase_peak_phase=max(data, key=lambda row: row["peak_bytes"])["phase"],
                         phase_peak_bytes={row["phase"]: row["peak_bytes"] for row in data},
                         application_phase_peak_bytes=max(data[index]["peak_bytes"]
                                                          for index in (1, 2, 3, 4, 5, 6, 8))))
    lifetimes = {}
    for order in ASSET_PHASES:
        first = assets[(order, 1)]
        if not first == assets[(order, 2)] == assets[(order, 3)] or first[-1]["retained_bytes"]:
            raise ValueError("asset lifetime control failed")
        if first[5]["retained_bytes"] <= 8 * 1024 * 1024:
            raise ValueError("remaining holder lost asset custody")
        lifetimes[order] = first
    return dict(status="exploratory; no acceptance evidence", matrix_cases=27,
                repetitions=3, rows=rows, asset_lifetime=lifetimes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("source_receipt", type=Path)
    args = parser.parse_args()
    raw = args.log.read_bytes()
    receipt_bytes = args.source_receipt.read_bytes()
    receipt = json.loads(receipt_bytes)
    expected = {"status", "source_revision", "head", "captured_utc", "rustc", "platform",
                "profile", "command", "source_sha256", "exit_code", "output_sha256", "source_unchanged"}
    if set(receipt) != expected:
        raise ValueError("unexpected source receipt schema")
    if receipt["exit_code"] != 0 or receipt["source_unchanged"] is not True:
        raise ValueError("collection failed or source changed")
    if receipt["output_sha256"] != hashlib.sha256(raw).hexdigest():
        raise ValueError("log digest disagrees with collection receipt")
    report = summarize(raw.decode())
    if receipt["source_revision"] != "Pending":
        revision = receipt["source_revision"]
        if (not isinstance(revision, str) or len(revision) != 40
                or any(character not in "0123456789abcdef" for character in revision)
                or receipt["head"] != revision
                or receipt["status"] != "committed-source observation; acceptance requires independent review"):
            raise ValueError("invalid committed-source provenance")
        report.update(status="committed-source observation; acceptance requires independent review",
                      source_revision=revision)
    report.update(raw_log_sha256=hashlib.sha256(raw).hexdigest(),
                  source_receipt_sha256=hashlib.sha256(receipt_bytes).hexdigest())
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
