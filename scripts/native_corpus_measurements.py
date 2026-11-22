"""Measurements for the follow-up native corpus controls."""

import hashlib
import math
import re
import subprocess
from functools import lru_cache

import compare_native_corpus as base

RATE = base.RATE
ARMS = ("v1", "v2")


@lru_cache(maxsize=24)
def pcm(root, name, arm):
    return base.load_pcm(root / name / f"{arm}.wav")[::2]


def level(samples):
    value = base.rms(samples)
    return 20 * math.log10(value) if value else None


def onset(samples):
    threshold = max(map(abs, samples)) * 1e-4
    return next(i for i, v in enumerate(samples) if abs(v) > threshold)


def spectral(root, old, baseline):
    size = 4096
    hann = [0.5 * (1 - math.cos(math.tau * i / (size - 1))) for i in range(size)]
    kernels = [
        [w * func(math.tau * k * i / size) for i, w in enumerate(hann)]
        for k in range(4, 8)
        for func in (math.cos, math.sin)
    ]

    def energy(signal, starts, shift=0):
        # Read from a virtually shifted signal. Samples before file start are zero.
        return sum(
            sum(
                w * (signal[i] if 0 <= i < len(signal) else 0)
                for i, w in enumerate(kernel, start + shift)
            )
            ** 2
            for start in starts
            for kernel in kernels
        )

    rows = []
    full = [pcm(old, base.SUB, a) for a in ARMS]
    hop_starts = range(0, len(full[0]) - size + 1, size // 2)
    total = [energy(x, hop_starts) for x in full]
    for i, note in enumerate(baseline["notes"]):
        edges = [note[a]["gate_on"] for a in ARMS]
        starts = [j for j in hop_starts if any(j <= edge < j + size for edge in edges)]
        groups = {"original": full}
        for label, name in [
            ("isolated", f"note-{i}"),
            ("bypass", f"pre-filter-{i}"),
            ("unity", f"carrier-{i}"),
        ]:
            groups[label] = [pcm(old, name, a) for a in ARMS]
        if i:
            groups["previous"] = [pcm(old, f"note-{i - 1}", a) for a in ARMS]
            groups["pair"] = [pcm(root, f"pair-{i}", a) for a in ARMS]
            groups["summed_solos"] = [
                [x + y for x, y in zip(prev, solo, strict=True)]
                for prev, solo in zip(
                    groups["previous"], groups["isolated"], strict=True
                )
            ]
        row = {}
        for label, signals in groups.items():
            values = [energy(x, starts) for x in signals]
            row[label] = {
                "delta_db": 10 * math.log10(values[1] / values[0]),
                "energy": values,
            }
        solo = groups["isolated"]
        audible = [onset(x) for x in solo]
        aligned = energy(solo[1], starts, audible[1] - audible[0])
        row["aligned_solo_db"] = 10 * math.log10(aligned / row["isolated"]["energy"][0])
        row["share"] = (row["original"]["energy"][1] - row["original"]["energy"][0]) / (
            total[1] - total[0]
        )
        rows.append(row)
    sequences = {}
    for name in ("sequence-pre-filter-0", "sequence-carrier-0"):
        values = [energy(pcm(root, name, a), hop_starts) for a in ARMS]
        sequences[name] = 10 * math.log10(values[1] / values[0])
    return {
        "whole_db": 10 * math.log10(total[1] / total[0]),
        "onsets": rows,
        "sequence_controls_db": sequences,
    }


def poly(root, old, baseline):
    rows = []
    base_waves = [pcm(old, base.POLY, a) for a in ARMS]
    for i in range(4):
        score = 44100 + 11025 * i
        audible = [baseline[base.POLY][a][4 + i][0] for a in ARMS]

        def deltas(waves, anchors):
            v1, v2 = waves
            t1, t2 = anchors
            return [
                base.db_ratio(
                    base.rms(v2[t2 + j : t2 + j + 441]),
                    base.rms(v1[t1 + j : t1 + j + 441]),
                )
                for j in range(-2205, 2205, 441)
            ]

        overlap = [pcm(old, "overlap", a) for a in ARMS]
        incoming = [baseline["overlap"][a][4 + i][0] for a in ARMS]
        lanes = {}
        for a, t in zip(ARMS, audible, strict=True):
            both = pcm(old, f"{base.POLY}-lane-{i}-{i}", a)
            earlier = pcm(root, f"poly-solo-{i}", a)
            later = pcm(root, f"poly-solo-{i + 4}", a)
            lanes[a] = {
                "earlier_and_incoming_dbfs": [
                    level(w[t : t + 441]) for w in (earlier, later, both)
                ],
                "old_alone_last_nonzero": max(k for k, x in enumerate(earlier) if x),
                "incoming_first_tagged": t,
                "incoming_alone_first_audible": onset(later),
                "last_victim_tagged_in_overlap": baseline["overlap"][a][i][1],
            }
        rows.append(
            {
                "score": deltas(base_waves, [score, score]),
                "overlap_score": deltas(overlap, [score, score]),
                "overlap_incoming": deltas(overlap, incoming),
                "incoming": deltas(base_waves, audible),
                "lane": lanes,
            }
        )
    ties = {}
    for offset in (-1, 0, 1):
        d = {}
        for arm in ARMS:
            four, eight = [pcm(root, f"tie-{offset}-{v}", arm) for v in (4, 8)]
            residual = base.rms([x - y for x, y in zip(four, eight, strict=True)])
            d[arm] = base.db_ratio(residual, base.rms(four)) if residual else None
        d["stolen_releases"] = [
            base.read(root / f"tie-{offset}-{v}" / "schedule.json")[
                "released_after_steal"
            ]
            for v in (4, 8)
        ]
        ties[offset] = d
    screen = {
        anchor: [max(map(abs, row[anchor])) <= 1.0 for row in rows]
        for anchor in ("score", "incoming", "overlap_score", "overlap_incoming")
    }
    return {"transitions": rows, "ties": ties, "within_1db_per_transition": screen}


def trace(path):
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
    return [
        (float(t), float(v))
        for t, v in re.findall(
            r"pts_time:([\d.e+-]+)\s+lavfi.aspectralstats.1.centroid=([\d.e+-]+)",
            output,
        )
    ]


def modulation(root):
    result = {}
    for label in ("long-zero", "long-half", "long-full"):
        result[label] = {
            "semitones": base.read(root / label / "schedule.json")["routes"][0][
                "semitones"
            ]
        }
        for arm in ARMS:
            values = [
                (t, v) for t, v in trace(root / label / f"{arm}.wav") if 0.25 < t < 3.85
            ]
            min_hz = min(v for _, v in values)
            max_hz = max(v for _, v in values)
            # Find peaks inside complete above-midrange excursions without a period prior.
            midpoint = (min_hz + max_hz) / 2
            peak = None
            peaks = []
            armed = False
            for t, v in values:
                if v <= midpoint:
                    if peak is not None:
                        peaks.append(peak[1])
                    peak = None
                    armed = True
                elif armed and (peak is None or v > peak[0]):
                    peak = (v, t)
            if label != "long-zero":
                assert len(peaks) >= 3
            result[label][arm] = {
                "min": min_hz,
                "max": max_hz,
                "peak_times": peaks if label != "long-zero" else [],
                "mean_period": (peaks[-1] - peaks[0]) / (len(peaks) - 1)
                if label != "long-zero"
                else None,
            }
    for label in ("long-half", "long-full"):
        row = result[label]
        row["endpoint_delta_semitones"] = {
            point: 12 * math.log2(row["v2"][point] / row["v1"][point])
            for point in ("min", "max")
        }
        row["period_within_hop"] = all(
            abs(row[a]["mean_period"] - 0.5) <= 1024 / RATE for a in ARMS
        )
        row["endpoints_within_semitone"] = all(
            abs(v) <= 1 for v in row["endpoint_delta_semitones"].values()
        )
    for arm in ARMS:
        phases = {}
        for label in (
            "phase-aligned",
            "phase-shifted",
            "phase-aligned-zero",
            "phase-zero",
        ):
            signal = pcm(root, label, arm)
            second = round(
                RATE * (1.125 if label in ("phase-shifted", "phase-zero") else 1)
            )
            # Local clocks; references are the first same-key note, either restarted
            # or advanced by one quarter-cycle (0.125 s at 2 Hz).
            traces = []
            for j, start in enumerate([0, round(RATE * 0.125), second]):
                p = root / label / f"{arm}-centroid-{j}.wav"
                base.write_mono(p, signal[start : start + int(0.35 * RATE)])
                traces.append([v for t, v in trace(p) if 0.08 < t < 0.28])
            phases[label] = [
                base.rms(
                    [math.log2(x / y) * 12 for x, y in zip(traces[2], ref, strict=True)]
                )
                for ref in traces[:2]
            ]
        result[arm + "_phase_error_semitones"] = phases
    result["partitions"] = base.read(root / "phase-shifted" / "partitions.json")
    return result


def analyze(root, old, provenance):
    baseline = base.read(old / "measurements.json")
    result = {
        "spectral": spectral(root, old, baseline),
        "poly": poly(root, old, baseline),
        "modulation": modulation(root),
    }
    fx = {}
    for label in (base.FX, "dry-inserts"):
        fx[label] = {
            a: [
                level(pcm(old, label, a)[round(RATE * lo) : round(RATE * hi)])
                for lo, hi in [
                    (0.60, 0.95),
                    (1.20, 1.45),
                    (1.70, 1.95),
                    (2.45, 2.70),
                    (3.20, 3.45),
                ]
            ]
            for a in ARMS
        }
    for label, ref in [("edited", "reverse-inserts"), ("undone", base.FX)]:
        assert (root / base.FX / f"{label}.wav").read_bytes() == (
            old / ref / "v2.wav"
        ).read_bytes()
    fx["invalid_native"] = (root / base.FX / "incomplete-order.txt").read_text()
    result["effects"] = fx
    names = base.read(root / "cases.json")
    result["refusals"] = {
        n: (root / n / "refusal.txt").read_text()
        for n in names
        if (root / n / "refusal.txt").exists()
    }
    result["shared"] = {}
    for prefix, names in [
        ("original", ["shared-instrument-tracks", "track-0", "track-1"]),
        (
            "one_voice",
            ["one-voice-tracks-2", "one-voice-tracks-0", "one-voice-tracks-1"],
        ),
        *((f"unity_{v}", [f"unity-{v}-{i}" for i in (2, 0, 1)]) for v in (1, 8)),
    ]:
        for a in ARMS:
            if any(n in result["refusals"] for n in names) and a == "v2":
                continue
            full, first, second = [pcm(root, n, a) for n in names]
            residual = base.rms(
                [x - y - z for x, y, z in zip(full, first, second, strict=True)]
            )
            result["shared"][prefix + a] = {
                "rms_dbfs": list(map(level, (full, first, second))),
                "sum_residual_db": base.db_ratio(residual, base.rms(full))
                if residual
                else None,
            }
    result["tempo"] = {}
    song = base.read(root / "tempo-map-arrangement" / "source.ptz")["song"]
    notes = song["patterns"][0]["notes"]
    for a in ARMS:
        if a == "v2" and "tempo-map-arrangement" in result["refusals"]:
            continue
        result["tempo"][a] = [onset(pcm(root, f"tempo-note-{i}", a)) for i in range(6)]
        full = pcm(root, "tempo-map-arrangement", a)
        full_onsets = []
        pitches = []
        for i, t in enumerate(result["tempo"][a]):
            start = max(0, t - 512)
            observed = start + onset(full[start : t + 3600])
            full_onsets.append(observed)
            assert observed == t
            samples = full
            crossings = [
                j - samples[j] / (samples[j + 1] - samples[j])
                for j in range(t + 882, t + 3087)
                if samples[j] <= 0 < samples[j + 1]
            ]
            hz = (len(crossings) - 1) * RATE / (crossings[-1] - crossings[0])
            pitches.append(69 + 12 * math.log2(hz / 440))
        assert all(
            abs(pitch - note["pitch"]) < 0.01
            for pitch, note in zip(pitches, notes, strict=True)
        )
        result["tempo"][a + "_full_onsets"] = full_onsets
        result["tempo"][a + "_midi"] = pitches
    if "v2" in result["tempo"]:
        result["tempo"]["schedule"] = base.read(
            root / "tempo-map-arrangement" / "schedule.json"
        )["events"]
        changes = song["tempo_changes"]
        assert changes[0]["tick"] == 0

        def expected(tick):
            seconds = 0.0
            for i, point in enumerate(changes):
                if point["tick"] >= tick:
                    break
                following = changes[i + 1] if i + 1 < len(changes) else None
                end = tick if following is None else min(tick, following["tick"])
                span = end - point["tick"]
                period = 60 / point["bpm"]
                mean_period = period
                if point["ramp"] and following is not None:
                    fraction = span / (following["tick"] - point["tick"])
                    mean_period += (60 / following["bpm"] - period) * fraction / 2
                seconds += span / 960 * mean_period
            return round(RATE * seconds)

        schedule = [e for e in result["tempo"]["schedule"] if e["kind"] == "on"]
        assert [e["frame"] for e in schedule] == [expected(n["start"]) for n in notes]
        assert [e["frame"] + 1 for e in schedule] == result["tempo"]["v2"]
        assert [e["key"] for e in schedule] == [n["pitch"] for n in notes]
    result["incomplete_legacy"] = {
        a: level(pcm(root, "incomplete-legacy", a))
        for a in ARMS
        if (root / "incomplete-legacy" / f"{a}.wav").exists()
    }
    result["incomplete_matches_complete"] = {
        a: (root / "incomplete-legacy" / f"{a}.wav").read_bytes()
        == (root / base.FX / f"{a}.wav").read_bytes()
        for a in result["incomplete_legacy"]
    }
    assert provenance == run_provenance(old), (
        "sources or checkout changed during comparison"
    )
    result["provenance"] = provenance
    base.save(root / "measurements.json", result)


def run_provenance(old):
    return {
        "baseline_summary_sha256": hashlib.sha256(
            (old / "measurements.json").read_bytes()
        ).hexdigest(),
        "revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=base.ROOT, text=True
        ).strip(),
        "status": subprocess.check_output(
            ["git", "status", "--short"], cwd=base.ROOT, text=True
        ).splitlines(),
        "source_digests": {
            name: hashlib.sha256((base.ROOT / name).read_bytes()).hexdigest()
            for name in (
                "scripts/compare_native_corpus.py",
                "crates/synth_project_v2/src/document.rs",
                "scripts/probe_native_corpus.py",
                "scripts/native_corpus_measurements.py",
                "crates/synth_project_v2/tests/support/owned_patch_comparison.rs",
                "crates/synth_project_v2/tests/support/owned_patch_cases.rs",
            )
        },
    }
