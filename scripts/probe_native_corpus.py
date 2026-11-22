#!/usr/bin/env python3
"""Render follow-up controls beside a completed compare_native_corpus.py run."""

import argparse
import copy
import hashlib
import json
import os
import subprocess
import tempfile
from pathlib import Path

import compare_native_corpus as base

SHARED = "shared-instrument-tracks"
TEMPO = "tempo-map-arrangement"


def variants(project, name):
    def subset(indices):
        candidate = copy.deepcopy(project)
        pattern = candidate["song"]["patterns"][0]
        pattern["notes"] = [pattern["notes"][i] for i in indices]
        return candidate

    if name == base.SUB:
        for label, solo in base.cases(project, name):
            if label in ("pre-filter-0", "carrier-0"):
                candidate = copy.deepcopy(project)
                candidate["instruments"] = solo["instruments"]
                yield f"sequence-{label}", candidate
        for i in range(1, 4):
            yield f"pair-{i}", subset([i - 1, i])
    elif name == base.POLY:
        for offset in (-1, 0, 1):
            for voices in (4, 8):
                candidate = copy.deepcopy(project)
                candidate["instruments"][0]["max_voices"] = voices
                for note in candidate["song"]["patterns"][0]["notes"]:
                    note["duration"] += offset
                yield f"tie-{offset}-{voices}", candidate
        for i in range(8):
            candidate = subset([i])
            candidate["instruments"][0]["max_voices"] = 1
            yield f"poly-solo-{i}", candidate
    elif name == base.MOD:
        for label, start, amount in [
            ("phase-aligned", 1920, 0.7),
            ("phase-shifted", 2160, 0.7),
            ("phase-zero", 2160, 0),
            ("phase-aligned-zero", 1920, 0),
            ("long-full", 0, 0.7),
            ("long-half", 0, 0.35),
            ("long-zero", 0, 0),
        ]:
            candidate = subset([0] if not start else [0, 1])
            candidate["instruments"][0]["max_voices"] = 1
            pat = candidate["song"]["patterns"][0]
            pat["length"] = 3840 if start else 8640
            pat["notes"][0]["duration"] = 7680 if not start else 960
            if start:
                pat["notes"][1].update(
                    start=start, pitch=pat["notes"][0]["pitch"], duration=1440
                )
            matrix = next(
                m
                for m in candidate["instruments"][0]["patch"]["modules"]
                if m["id"] == "mmx-1"
            )
            matrix["parameters"]["slot_1_amount"] = amount
            yield label, candidate
    elif name == base.FX:
        yield name, project
        incomplete = copy.deepcopy(project)
        incomplete["instruments"][0]["patch"]["settings"]["effect_chain_order"].pop()
        yield "incomplete-legacy", incomplete
    elif name == SHARED:
        yield name, project
        for i in range(2):
            candidate = copy.deepcopy(project)
            candidate["song"]["arrangement"] = candidate["song"]["arrangement"][
                i : i + 1
            ]
            yield f"track-{i}", candidate
        for voices in (1, 8):
            for part in (0, 1, 2):
                candidate = copy.deepcopy(project)
                candidate["instruments"][0]["max_voices"] = voices
                candidate["song"]["tracks"][1]["volume"] = 1.0
                if part < 2:
                    candidate["song"]["arrangement"] = candidate["song"]["arrangement"][
                        part : part + 1
                    ]
                yield f"unity-{voices}-{part}", candidate
        for i in range(3):
            candidate = copy.deepcopy(project)
            candidate["instruments"][0]["max_voices"] = 1
            if i < 2:
                candidate["song"]["arrangement"] = candidate["song"]["arrangement"][
                    i : i + 1
                ]
            yield f"one-voice-tracks-{i}", candidate
    elif name == TEMPO:
        yield name, project
        for i in range(6):
            yield f"tempo-note-{i}", subset([i])


def generate(root):
    target = Path(
        json.loads(
            subprocess.check_output(
                ["cargo", "metadata", "--format-version", "1", "--no-deps"],
                cwd=base.ROOT,
            )
        )["target_directory"]
    )
    base.run("cargo", "build", "-p", "pertylizer", "--bin", "pertylizer")
    binary = target / "debug" / ("pertylizer.exe" if os.name == "nt" else "pertylizer")
    names = []
    for entry in base.read(base.CORPUS / "manifest.json")["cases"]:
        source = base.CORPUS / entry["input"]
        raw = source.read_bytes()
        assert hashlib.sha256(raw).hexdigest() == entry["sha256"]
        for label, project in variants(json.loads(raw), source.stem):
            case = root / label
            case.mkdir()
            names.append(label)
            if label == source.stem:
                (case / "source.ptz").write_bytes(raw)
            else:
                base.save(case / "source.ptz", project)
            opts = entry["render"]
            base.run(
                binary,
                "render",
                "--input",
                case / "source.ptz",
                "--output",
                case / "v1.wav",
                "--sample-rate",
                str(opts["sample_rate"]),
                "--bit-depth",
                opts["bit_depth"],
                "--seconds",
                str(4.5 if label.startswith("long-") else opts["seconds"]),
                "--tail-seconds",
                str(opts["tail_seconds"]),
                "--result-json",
                case / "v1.json",
                stdout=subprocess.DEVNULL,
            )
    base.save(root / "cases.json", names)
    base.run(
        "cargo",
        "test",
        "-p",
        "synth_project_v2",
        "--test",
        "sampler_runtime_bridge",
        "owned_patch_cases::comparison::render_native_corpus_comparison",
        "--",
        "--exact",
        "--ignored",
        env={**os.environ, "PERTYLIZER_COMPARISON_DIR": str(root)},
    )


if __name__ == "__main__":
    import native_corpus_measurements

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    args = parser.parse_args()
    baseline = args.baseline.resolve()
    base.read(baseline / "measurements.json")
    root = Path(tempfile.mkdtemp(prefix="native-probes-", dir=baseline.parent))
    print(root, flush=True)
    provenance = native_corpus_measurements.run_provenance(baseline)
    generate(root)
    native_corpus_measurements.analyze(root, baseline, provenance)
    print(root / "measurements.json")
