#!/usr/bin/env python3
"""Run the four headless V1/native corpus comparisons. See corpus/v2-reference/README.md."""

import array
import copy
import hashlib
import itertools
import json
import math
import os
import re
import struct
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CORPUS = ROOT / "corpus/v2-reference"
RATE = 44_100
WINDOW = RATE // 100
SUB = "subtractive-voice"
POLY = "polyphonic-voice-stealing"
MOD = "mod-matrix"
FX = "instrument-inserts"


def save(path, data):
    path.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")


def read(path):
    return json.loads(path.read_bytes())


def run(*args, **kwargs):
    return subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def cases(project, name):
    yield name, project
    if name == SUB:
        for i, note in enumerate(project["song"]["patterns"][0]["notes"]):
            solo = copy.deepcopy(project)
            solo["song"]["patterns"][0]["notes"] = [note]
            yield f"note-{i}", solo
            held = copy.deepcopy(solo)
            held["song"]["patterns"][0]["notes"][0]["duration"] += 240
            yield f"gate-witness-{i}", held
            carrier = copy.deepcopy(solo)
            envelope = next(
                n
                for n in carrier["instruments"][0]["patch"]["modules"]
                if n["id"] == "env-1"
            )
            envelope["parameters"].update(attack=0.0, decay=0.0, sustain=1.0)
            yield f"carrier-{i}", carrier
            bypass = copy.deepcopy(solo)
            patch = bypass["instruments"][0]["patch"]
            patch["modules"] = [
                node for node in patch["modules"] if node["id"] != "flt-1"
            ]
            patch["connections"] = [
                edge
                for edge in patch["connections"]
                if "flt-1" not in (edge["from"][0], edge["to"][0])
            ]
            patch["connections"].append(
                {"from": ["osc-1", "out"], "to": ["amp-1", "in"]}
            )
            yield f"pre-filter-{i}", bypass
    elif name == POLY:
        for group in (POLY, "overlap", "releasing"):
            variant = copy.deepcopy(project)
            notes = variant["song"]["patterns"][0]["notes"]
            if group != POLY:
                for note in notes:
                    note["duration"] = 2160
                if group == "releasing":
                    notes[0]["duration"] = 1800
                yield group, variant
            for earlier, incoming in itertools.product(range(4), repeat=2):
                lane = copy.deepcopy(variant)
                lane["instruments"][0]["max_voices"] = 1
                lane["song"]["patterns"][0]["notes"] = [
                    notes[earlier],
                    notes[4 + incoming],
                ]
                yield f"{group}-lane-{earlier}-{incoming}", lane
            if group in (POLY, "overlap"):
                yield f"{group}-repeat", variant
                uncapped = copy.deepcopy(variant)
                uncapped["instruments"][0]["max_voices"] = 8
                yield f"{group}-eight-voices", uncapped
            for index in range(len(notes)):
                tagged = copy.deepcopy(variant)
                tagged["song"]["patterns"][0]["notes"][index]["pitch"] += 1
                yield f"{group}-key-{index}", tagged
    elif name == MOD:
        flat = copy.deepcopy(project)
        matrix = next(
            n for n in flat["instruments"][0]["patch"]["modules"] if n["id"] == "mmx-1"
        )
        matrix["parameters"]["slot_1_amount"] = 0.0
        yield "zero-depth", flat
    elif name == FX:
        reverse = copy.deepcopy(project)
        reverse["instruments"][0]["patch"]["settings"]["effect_chain_order"].reverse()
        yield "reverse-inserts", reverse
        for label, chain in [
            ("dry", []),
            ("distortion", ["dst-1"]),
            ("delay", ["dly-1"]),
        ]:
            dyad = copy.deepcopy(project)
            patch = dyad["instruments"][0]["patch"]
            patch["settings"]["effect_chain_order"] = chain
            patch["modules"] = [
                node
                for node in patch["modules"]
                if node["id"] not in ("dst-1", "dly-1") or node["id"] in chain
            ]
            if label == "dry":
                yield "dry-inserts", copy.deepcopy(dyad)
            dyad["song"]["patterns"][0]["notes"] = dyad["song"]["patterns"][0]["notes"][
                :2
            ]
            yield f"dyad-{label}", dyad
            for index, note in enumerate(dyad["song"]["patterns"][0]["notes"]):
                solo = copy.deepcopy(dyad)
                solo["song"]["patterns"][0]["notes"] = [note]
                yield f"dyad-{label}-{index}", solo


def load_pcm(path):
    raw = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-"]
    )
    data = array.array("f")
    data.frombytes(raw)
    if sys.byteorder != "little":
        data.byteswap()
    return data


def write_mono(path, samples):
    data = array.array("f", samples)
    if sys.byteorder != "little":
        data.byteswap()
    raw = data.tobytes()
    fmt = struct.pack("<HHIIHH", 3, 1, RATE, RATE * 4, 4, 32)
    path.write_bytes(
        b"RIFF"
        + struct.pack("<I", 36 + len(raw))
        + b"WAVEfmt "
        + struct.pack("<I", len(fmt))
        + fmt
        + b"data"
        + struct.pack("<I", len(raw))
        + raw
    )


def rms(samples):
    return math.sqrt(sum(v * v for v in samples) / len(samples))


def db_ratio(value, reference):
    return 20 * math.log10(value / reference)


def changed_frames(reference, variant):
    assert len(reference) == len(variant)
    changed = [i for i, (a, b) in enumerate(zip(reference, variant)) if a != b]
    return [changed[0], changed[-1]] if changed else None


def measurements(samples, carrier, on, off):
    env = [
        rms(samples[i : i + WINDOW])
        for i in range(on, len(samples) - WINDOW + 1, WINDOW)
    ]
    peak = max(env)
    peak_i = env.index(peak)
    sustain = env[22 : (off - on) // WINDOW]
    level = sum(sustain) / len(sustain)
    decay = next(
        (
            i * 10
            for i in range(peak_i, (off - on) // WINDOW)
            if abs(env[i] - level) <= 0.005 * level
        ),
        None,
    )
    # Divide by the same oscillator/filter rendered at constant envelope gain.
    # This removes cycle-to-window beating without changing the gated source.
    held_frames = range(on, off - WINDOW + 1, WINDOW)
    gain = [
        rms(samples[i : i + WINDOW]) / rms(carrier[i : i + WINDOW]) for i in held_frames
    ]
    plateau = sum(gain[22:]) / len(gain[22:])
    gain_peak = gain.index(max(gain))
    decay_gain_ms = next(
        (
            i * 10
            for i in range(gain_peak, len(gain))
            if abs(gain[i] - plateau) <= 0.005 * plateau
        ),
        None,
    )
    # Release windows start exactly at the engine's own note-off.
    release = [
        rms(samples[i : i + WINDOW])
        for i in range(off, len(samples) - WINDOW + 1, WINDOW)
    ]
    lo, hi = on + RATE // 5, on + RATE // 3
    crossings = [
        i - samples[i] / (samples[i + 1] - samples[i])
        for i in range(lo, hi)
        if samples[i] <= 0 < samples[i + 1]
    ]
    hz = (len(crossings) - 1) * RATE / (crossings[-1] - crossings[0])
    max_abs = max(map(abs, samples))
    return {
        "hz": hz,
        "gate_on": on,
        "gate_off": off,
        "first_audible": next(
            i for i, v in enumerate(samples) if abs(v) > max_abs * 1e-4
        )
        if max_abs
        else None,
        "peak_ms": peak_i * 10,
        "rise90_ms": 10 * next(i for i, v in enumerate(env) if v >= 0.9 * peak),
        "raw_decay_ms": decay,
        "decay_gain_ms": decay_gain_ms,
        "gain_peak_ms": gain_peak * 10,
        "sustain_gain": plateau,
        "sustain_rms": level,
        "fall50_ms": 10
        * next(i for i, v in enumerate(env[peak_i:], peak_i) if v <= 0.5 * peak),
        "release_rms": rms(samples[off : off + RATE // 4]),
        "release50_ms": 10 * next(i for i, v in enumerate(release) if v <= 0.5 * peak),
        "release_end_ms": 10 * max(i for i, v in enumerate(release) if v > 0.01 * peak),
    }


def compare(binary, a, b, path):
    run(
        binary,
        "compare",
        "--reference",
        a,
        "--candidate",
        b,
        "--result-json",
        path,
        stdout=subprocess.DEVNULL,
    )
    return read(path)


def subtractive(root, binary):
    rows = []
    for index in range(4):
        directory = root / f"note-{index}"
        events = read(directory / "schedule.json")["events"]
        note = read(directory / "source.ptz")["song"]["patterns"][0]["notes"][0]
        tick_frames = RATE * 60 / (120 * 960)
        score_on = note["start"] * tick_frames
        score_off = (note["start"] + note["duration"]) * tick_frames
        gates = {
            "v1": (int(score_on // 256) * 256, None),
            "v2": tuple(e["frame"] for e in events),
        }
        row = {"midi": note["pitch"], "score_on": score_on, "score_off": score_off}
        for arm, (on, off) in gates.items():
            pcm = load_pcm(directory / f"{arm}.wav")[::2]
            witness = load_pcm(root / f"gate-witness-{index}" / f"{arm}.wav")[::2]
            release_effect = changed_frames(pcm, witness)[0]
            if arm == "v1":
                # The first changed sample in the longer-gate control locates
                # the actual release block, including near-boundary tick rounding.
                off = release_effect
                assert off % 256 == 0
                gates[arm] = (on, off)
            carrier = load_pcm(root / f"carrier-{index}" / f"{arm}.wav")[::2]
            row[arm] = measurements(pcm, carrier, on, off)
            if arm == "v1":
                assert row[arm]["first_audible"] == on + 2, (
                    "V1 gate-on block prediction failed"
                )

            row[arm]["first_release_difference"] = release_effect
        row["cents"] = 1200 * math.log2(row["v2"]["hz"] / row["v1"]["hz"])
        row["sustain_delta_db"] = db_ratio(
            row["v2"]["sustain_rms"], row["v1"]["sustain_rms"]
        )
        for label, case in [
            ("after", directory),
            ("before", root / f"pre-filter-{index}"),
        ]:
            # Same duration, anchored to each engine's gate; wholly within sustain.
            windows = [
                load_pcm(case / f"{arm}.wav")[::2][on + 11025 : on + 15435]
                for arm, (on, _) in gates.items()
            ]
            for mode in ("actual", "level-matched"):
                prefix = f"{label}-{mode}"
                for arm, window in zip(("v1", "v2"), windows):
                    gain = (
                        rms(windows[0]) / rms(window)
                        if mode == "level-matched"
                        else 1.0
                    )
                    write_mono(
                        directory / f"{prefix}-{arm}.wav", (s * gain for s in window)
                    )
                result = compare(
                    binary,
                    directory / f"{prefix}-v1.wav",
                    directory / f"{prefix}-v2.wav",
                    directory / f"{prefix}.json",
                )
                row[prefix] = result["spectrum"]["bands"]
        rows.append(row)
    return rows


def low_band_attribution(root, notes):
    """Partition the actual 4096-point Hann analysis frames, without splicing audio."""
    size = 4096
    window = [0.5 * (1 - math.cos(math.tau * i / (size - 1))) for i in range(size)]
    kernels = [
        [w * fn(math.tau * k * i / size) for i, w in enumerate(window)]
        for k in range(1, size // 2)
        if 40 <= k * RATE / size < 80
        for fn in (math.cos, math.sin)
    ]
    energies = {}
    totals = {}
    for arm in ("v1", "v2"):
        samples = load_pcm(root / SUB / f"{arm}.wav")[::2]
        sums = Counter()
        for i in range(0, len(samples) - size + 1, size // 2):
            frame = samples[i : i + size]
            if any(
                i <= n[a]["gate_on"] < i + size for n in notes for a in ("v1", "v2")
            ):
                region = "contains_onset"
            elif any(
                i <= n[a]["gate_off"] < i + size for n in notes for a in ("v1", "v2")
            ):
                region = "contains_release_edge"
            elif any(
                all(
                    n[a]["gate_on"] + RATE * 0.21 <= i and i + size <= n[a]["gate_off"]
                    for a in ("v1", "v2")
                )
                for n in notes
            ):
                region = "inside_sustain"
            else:
                region = "other"
            sums[region] += sum(
                sum(s * w for s, w in zip(frame, kernel)) ** 2 for kernel in kernels
            )
        totals[arm] = sum(sums.values())
        energies[arm] = dict(sums)
    delta = 10 * math.log10(totals["v2"] / totals["v1"])
    band = next(
        b
        for b in read(root / SUB / "compare.json")["spectrum"]["bands"]
        if b["low_hz"] == 40
    )
    assert abs(delta - band["delta_db"]) < 0.01
    return {
        "delta_db": delta,
        "fraction_of_excess_power": {
            key: (energies["v2"].get(key, 0) - energies["v1"].get(key, 0))
            / (totals["v2"] - totals["v1"])
            for key in sorted(energies["v1"].keys() | energies["v2"].keys())
        },
    }


def voice_assignments(root, group, arm):
    """Compare the summed audio for every bijection of incoming notes to four lanes."""
    reference = load_pcm(root / group / f"{arm}.wav")[::2]
    lanes = [
        [load_pcm(root / f"{group}-lane-{i}-{j}" / f"{arm}.wav")[::2] for j in range(4)]
        for i in range(4)
    ]
    reference_rms = rms(reference)
    scores = []
    for order in itertools.permutations(range(4)):
        tracks = [lane[j] for lane, j in zip(lanes, order, strict=True)]
        error = rms(
            [
                sample - a - b - c - d
                for sample, a, b, c, d in zip(reference, *tracks, strict=True)
            ]
        )
        scores.append((error, order))
    scores.sort()
    best, runner_up = (entry[0] for entry in scores[:2])
    assert best < reference_rms * 1e-5 and runner_up > 10 * best
    return [
        {
            "incoming_indices": order,
            "residual_to_signal_db": db_ratio(error, reference_rms) if error else None,
        }
        for error, order in scores
    ]


def centroid(path):
    output = subprocess.check_output(
        [
            "ffmpeg",
            "-v",
            "error",
            "-i",
            path,
            "-af",
            "aspectralstats=win_size=2048:overlap=0.5,ametadata=print:key=lavfi.aspectralstats.1.centroid:file=-",
            "-f",
            "null",
            "-",
        ],
        text=True,
    )
    frames = re.findall(
        r"pts_time:([\d.e+-]+)\s+lavfi.aspectralstats.1.centroid=([\d.e+-]+)", output
    )
    # Stable interior of each held note, excluding attack and release.
    return [
        (float(t), float(v))
        for t, v in frames
        if 0.18 < float(t) % 1 < 0.85 and float(t) < 2
    ]


def checkout_state():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT)

    untracked = git("ls-files", "--others", "--exclude-standard", "-z").split(b"\0")
    return {
        "revision": git("rev-parse", "HEAD").decode().strip(),
        "status": git("status", "--short", "--untracked-files=all")
        .decode()
        .splitlines(),
        "tracked_diff_sha256": hashlib.sha256(
            git("diff", "HEAD", "--binary")
        ).hexdigest(),
        "untracked_sha256": {
            os.fsdecode(path): hashlib.sha256(
                (ROOT / os.fsdecode(path)).read_bytes()
            ).hexdigest()
            for path in untracked
            if path
        },
    }


def main():
    checkout = checkout_state()
    build = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=ROOT
        )
    )
    target = Path(build["target_directory"])
    target.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="native-corpus-", dir=target))
    print(root, flush=True)
    run("cargo", "build", "-p", "pertylizer", "--bin", "pertylizer")
    binary = target / "debug" / ("pertylizer.exe" if os.name == "nt" else "pertylizer")
    names = []
    for entry in read(CORPUS / "manifest.json")["cases"]:
        source = CORPUS / entry["input"]
        if source.stem not in {SUB, POLY, MOD, FX}:
            continue
        original = source.read_bytes()
        assert hashlib.sha256(original).hexdigest() == entry["sha256"]
        settings = entry["render"]
        for name, project in cases(json.loads(original), source.stem):
            names.append(name)
            case = root / name
            case.mkdir()
            if name == source.stem:
                (case / "source.ptz").write_bytes(original)
            else:
                save(case / "source.ptz", project)
            run(
                binary,
                "render",
                "--input",
                case / "source.ptz",
                "--output",
                case / "v1.wav",
                "--sample-rate",
                str(settings["sample_rate"]),
                "--bit-depth",
                settings["bit_depth"],
                "--seconds",
                str(settings["seconds"]),
                "--tail-seconds",
                str(settings["tail_seconds"]),
                "--result-json",
                case / "v1.json",
                stdout=subprocess.DEVNULL,
            )
    # Independent native processes test determinism across a fresh host lifetime.
    for repeated in (False, True):
        save(
            root / "cases.json", [n for n in names if n.endswith("-repeat") == repeated]
        )
        run(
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
    save(root / "cases.json", names)
    summary = {
        "refusals": {
            n: (root / n / "refusal.txt").read_text()
            for n in names
            if (root / n / "refusal.txt").exists()
        }
    }
    if summary["refusals"]:
        save(root / "refusals.json", summary["refusals"])
        raise RuntimeError(
            f"Native comparison refused input. See {root / 'refusals.json'}"
        )
    for name in names:
        for filename in ("v1.wav", "v2.wav", "schedule.json"):
            if not (root / name / filename).is_file():
                raise FileNotFoundError(root / name / filename)
    for name in (SUB, POLY, MOD, FX):
        case = root / name
        compare(binary, case / "v1.wav", case / "v2.wav", case / "compare.json")
    summary["conversion_actions"] = {
        name: dict(
            Counter(
                row["action"]["kind"]
                for row in read(root / name / "conversion.json")["entries"]
            )
        )
        for name in (SUB, POLY, MOD, FX)
    }
    summary["notes"] = subtractive(root, binary)
    summary["low_band"] = low_band_attribution(root, summary["notes"])
    for group in (POLY, "overlap", "releasing"):
        summary[group] = {}
        for arm in ("v1", "v2"):
            path = root / group / f"{arm}.wav"
            base = load_pcm(path)[::2]
            summary[group][arm] = [
                changed_frames(
                    base, load_pcm(root / f"{group}-key-{n}" / f"{arm}.wav")[::2]
                )
                for n in range(8)
            ]
            summary[group][arm + "_assignments"] = voice_assignments(root, group, arm)
            if group in (POLY, "overlap"):
                assert (root / group / f"{arm}.wav").read_bytes() == (
                    root / f"{group}-repeat" / f"{arm}.wav"
                ).read_bytes()
                eight = load_pcm(root / f"{group}-eight-voices" / f"{arm}.wav")[::2]
                residual = rms([a - b for a, b in zip(base, eight, strict=True)])
                summary[group][arm + "_eight_voice_delta_db"] = (
                    db_ratio(residual, rms(base)) if residual else None
                )
        summary[group]["schedule"] = read(root / group / "schedule.json")
    for arm in ("v1", "v2"):
        assert summary["overlap"][arm + "_eight_voice_delta_db"] is not None
    for case, instances, steals in (("overlap", 4, 4), ("overlap-eight-voices", 8, 0)):
        schedule = read(root / case / "schedule.json")
        assert (schedule["voice_instances"], schedule["released_after_steal"]) == (
            instances,
            steals,
        )
    for name, control in ((MOD, "zero-depth"), (FX, "reverse-inserts")):
        summary[name] = {}
        for arm in ("v1", "v2"):
            a, b = (root / n / f"{arm}.wav" for n in (name, control))
            report = compare(binary, a, b, root / name / f"{arm}-control.json")
            summary[name][arm] = {
                "samples": report["samples"],
                "level": report["level"],
            }
            if name == MOD:
                summary[name][arm]["centroids"] = {
                    "saved": centroid(a),
                    "zero": centroid(b),
                }
    summary["post_sum"] = {}
    for arm in ("v1", "v2"):
        residuals = {}
        for label in ("dry", "distortion", "delay"):
            paths = [
                root / f"dyad-{label}{suffix}" / f"{arm}.wav"
                for suffix in ("", "-0", "-1")
            ]
            dyad, a, b = (load_pcm(p) for p in paths)
            residual = rms([x - y - z for x, y, z in zip(dyad, a, b, strict=True)])
            residuals[label] = (
                db_ratio(residual, rms(dyad)) if residual else "digital null"
            )
        summary["post_sum"][arm] = residuals
    summary["insert_tail"] = {
        arm: {
            variant: rms(load_pcm(root / variant / f"{arm}.wav")[2 * 2 * RATE :])
            for variant in (FX, "dry-inserts")
        }
        for arm in ("v1", "v2")
    }
    for tail in summary["insert_tail"].values():
        assert tail[FX] > 0 and tail["dry-inserts"] == 0
    poly = {arm: load_pcm(root / POLY / f"{arm}.wav")[::2] for arm in ("v1", "v2")}
    summary["poly_transition_envelope_db"] = [
        [
            db_ratio(rms(poly["v2"][i : i + WINDOW]), rms(poly["v1"][i : i + WINDOW]))
            for i in range(edge - 5 * WINDOW, edge + 5 * WINDOW, WINDOW)
        ]
        for edge in (44100, 55125, 66150, 77175)
    ]
    summary["provenance"] = {
        **checkout,
        "driver_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "native_host_sha256": hashlib.sha256(
            (
                ROOT / "crates/synth_project_v2/tests/support/owned_patch_comparison.rs"
            ).read_bytes()
        ).hexdigest(),
        "ffmpeg": subprocess.check_output(
            ["ffmpeg", "-version"], text=True
        ).splitlines()[0],
    }
    assert checkout_state() == checkout, "checkout changed during baseline render"
    save(root / "measurements.json", summary)
    print(root / "measurements.json")


if __name__ == "__main__":
    main()
