use super::source::{Fields, field, read};
use super::*;
use LegacyNoteConfigDisposition::{InterpretedV1, Retained};
use synth_project_v2::{
    note_grid::*,
    notes::{NoteVelocity, TickSpan},
    sampling::UnitValue,
};
fn record<T: Serialize>(
    rows: &mut Vec<LegacyNoteConfigField>,
    path: &str,
    raw: Option<&str>,
    value: &T,
    disposition: LegacyNoteConfigDisposition,
) -> ConfigResult<()> {
    rows.push(LegacyNoteConfigField {
        field: path.to_owned(),
        raw: raw.map(str::to_owned),
        projected: serde_json::to_string(value).map_err(|e| invalid(path, e.to_string()))?,
        disposition: if raw.is_none() {
            LegacyNoteConfigDisposition::Defaulted
        } else {
            disposition
        },
    });
    Ok(())
}
fn value<T: serde::de::DeserializeOwned + Serialize>(
    f: &Fields,
    key: &str,
    default: &str,
    rows: &mut Vec<LegacyNoteConfigField>,
) -> ConfigResult<T> {
    let raw = field(f, key);
    let v = read(raw.unwrap_or(default), key)?;
    record(rows, key, raw, &v, Retained)?;
    Ok(v)
}
fn unit(raw: &str, path: &str) -> ConfigResult<UnitValue> {
    let scalar =
        crate::legacy_json::parse_legacy_scalar(raw).map_err(|e| invalid(path, e.to_string()))?;
    UnitValue::try_from(synth_core::NormalizedValue::new(scalar).as_f32())
        .map_err(|e| invalid(path, e.to_string()))
}
fn unit_field(
    f: &Fields,
    key: &str,
    default: &str,
    rows: &mut Vec<LegacyNoteConfigField>,
) -> ConfigResult<UnitValue> {
    let raw = field(f, key);
    let v = unit(raw.unwrap_or(default), key)?;
    record(rows, key, raw, &v, InterpretedV1)?;
    Ok(v)
}
fn ticks(
    f: &Fields,
    key: &str,
    default: &str,
    rows: &mut Vec<LegacyNoteConfigField>,
) -> ConfigResult<TickSpan> {
    let raw = field(f, key);
    let source: u32 = read(raw.unwrap_or(default), key)?;
    let v = TickSpan::new(u64::from(source));
    record(rows, key, raw, &v, Retained)?;
    Ok(v)
}
fn seed(f: &Fields, rows: &mut Vec<LegacyNoteConfigField>) -> ConfigResult<NoteRandomSeed> {
    let raw = field(f, "seed");
    let source: u64 = read(raw.unwrap_or("0"), "seed")?;
    let v = NoteRandomSeed::new(source);
    record(rows, "seed", raw, &v, Retained)?;
    Ok(v)
}
fn named<T: serde::de::DeserializeOwned + Serialize>(
    f: &Fields,
    key: &str,
    default: &str,
    pairs: &[(&str, &str)],
    rows: &mut Vec<LegacyNoteConfigField>,
) -> ConfigResult<T> {
    let raw = field(f, key);
    let source: String = read(raw.unwrap_or(default), key)?;
    let mapped = pairs
        .iter()
        .find(|(a, _)| *a == source)
        .ok_or_else(|| invalid(key, "unknown source variant"))?
        .1;
    let v = read(&format!("\"{mapped}\""), key)?;
    record(rows, key, raw, &v, InterpretedV1)?;
    Ok(v)
}
fn chord_payload(
    intervals: Vec<ChromaticInterval>,
    count: LegacyChordCount,
    strum: TickSpan,
    direction: StrumDirection,
) -> ConfigResult<NoteGridConfig> {
    Ok(NoteGridConfig::Chord {
        intervals,
        selection: ChordSelection::Prefix(ChordPrefixCount::new(u32::from(count.get()))),
        strum,
        direction,
    })
}
fn chord(f: &Fields, rows: &mut Vec<LegacyNoteConfigField>) -> ConfigResult<NoteGridConfig> {
    let raw = field(f, "intervals");
    let bank: [i8; 8] = read(raw.unwrap_or("[0,4,7,0,0,0,0,0]"), "intervals")?;
    let intervals = bank
        .into_iter()
        .map(ChromaticInterval::new)
        .collect::<Vec<_>>();
    record(rows, "intervals", raw, &intervals, Retained)?;
    let raw = field(f, "count");
    let count: LegacyChordCount = read(raw.unwrap_or("3"), "count")?;
    record(rows, "count", raw, &count.get(), InterpretedV1)?;
    let strum = ticks(f, "strum", "0", rows)?;
    let direction = named(
        f,
        "direction",
        "\"Up\"",
        &[("Up", "up"), ("Down", "down")],
        rows,
    )?;
    chord_payload(intervals, count, strum, direction)
}
fn arp_rate(f: &Fields, rows: &mut Vec<LegacyNoteConfigField>) -> ConfigResult<ArpRate> {
    #[derive(Deserialize)]
    enum Rate {
        Quarter,
        QuarterDotted,
        QuarterTriplet,
        Eighth,
        EighthDotted,
        EighthTriplet,
        Sixteenth,
        SixteenthDotted,
        SixteenthTriplet,
        ThirtySecond,
        ThirtySecondDotted,
        ThirtySecondTriplet,
        Ticks(u32),
        MilliHz(u32),
    }
    let raw = field(f, "rate");
    let r: Rate = read(raw.unwrap_or("\"Sixteenth\""), "rate")?;
    let v = match r {
        Rate::Quarter => ArpRate::Quarter,
        Rate::QuarterDotted => ArpRate::QuarterDotted,
        Rate::QuarterTriplet => ArpRate::QuarterTriplet,
        Rate::Eighth => ArpRate::Eighth,
        Rate::EighthDotted => ArpRate::EighthDotted,
        Rate::EighthTriplet => ArpRate::EighthTriplet,
        Rate::Sixteenth => ArpRate::Sixteenth,
        Rate::SixteenthDotted => ArpRate::SixteenthDotted,
        Rate::SixteenthTriplet => ArpRate::SixteenthTriplet,
        Rate::ThirtySecond => ArpRate::ThirtySecond,
        Rate::ThirtySecondDotted => ArpRate::ThirtySecondDotted,
        Rate::ThirtySecondTriplet => ArpRate::ThirtySecondTriplet,
        Rate::Ticks(v) => ArpRate::Ticks(TickSpan::new(u64::from(v))),
        Rate::MilliHz(v) => ArpRate::MilliHertz(ArpMilliHertz::new(v)),
    };
    record(rows, "rate", raw, &v, InterpretedV1)?;
    Ok(v)
}
fn arp(
    source: &SavedLegacyNoteConfig,
    rows: &mut Vec<LegacyNoteConfigField>,
) -> ConfigResult<NoteGridConfig> {
    let f = &source.fields;
    let mode = named(
        f,
        "mode",
        "\"Up\"",
        &[
            ("Up", "up"),
            ("Down", "down"),
            ("UpDown", "up_down"),
            ("DownUp", "down_up"),
            ("AsPlayed", "as_played"),
            ("Random", "random"),
            ("Chord", "chord"),
            ("Custom", "custom"),
        ],
        rows,
    )?;
    let rate = arp_rate(f, rows)?;
    let raw = field(f, "octaves");
    let requested: u8 = read(raw.unwrap_or("1"), "octaves")?;
    let octaves = ArpOctaveRequest::new(requested);
    record(rows, "octaves", raw, &octaves, Retained)?;
    let gate = unit_field(f, "gate", "0.75", rows)?;
    let swing = unit_field(f, "swing", "0.0", rows)?;
    let velocity = named(
        f,
        "velocity",
        "\"AsPlayed\"",
        &[
            ("AsPlayed", "as_played"),
            ("RampUp", "ramp_up"),
            ("RampDown", "ramp_down"),
        ],
        rows,
    )?;
    let latch = value(f, "latch", "false", rows)?;
    let legato = value(f, "legato", "false", rows)?;
    let continuous_phase = value(f, "continuous_phase", "false", rows)?;
    let mut custom = Vec::new();
    for (index, raw) in source.values.iter().enumerate() {
        let v: i8 = read(raw.get(), &format!("custom[{index}]"))?;
        let v = ChromaticInterval::new(v);
        record(
            rows,
            &format!("custom[{index}]"),
            Some(raw.get()),
            &v,
            Retained,
        )?;
        custom.push(v);
    }
    record(rows, "custom", field(f, "custom"), &custom, Retained)?;
    Ok(NoteGridConfig::Arpeggiator(Arpeggiator {
        mode,
        rate,
        octaves,
        gate,
        swing,
        velocity,
        latch,
        legato,
        continuous_phase,
        custom,
    }))
}
fn euclidean(f: &Fields, rows: &mut Vec<LegacyNoteConfigField>) -> ConfigResult<NoteGridConfig> {
    let steps: u8 = value(f, "steps", "16", rows)?;
    let pulses: u8 = value(f, "pulses", "4", rows)?;
    let rotation: u8 = value(f, "rotation", "0", rows)?;
    let step_length = ticks(f, "step_len", "240", rows)?;
    let pitch: synth_core::MidiNote = value(f, "pitch", "60", rows)?;
    let pitch =
        synth_core_v2::MidiNote::new(pitch.as_u8()).map_err(|e| invalid("pitch", e.to_string()))?;
    let raw = field(f, "velocity");
    let default = serde_json::to_string(&synth_core::Velocity::MF)
        .map_err(|e| invalid("velocity", e.to_string()))?;
    let velocity = NoteVelocity::new(unit(raw.unwrap_or(&default), "velocity")?);
    record(rows, "velocity", raw, &velocity, InterpretedV1)?;
    Ok(NoteGridConfig::Euclidean {
        steps: EuclideanStepCount::new(u32::from(steps)),
        pulses: EuclideanPulseCount::new(u32::from(pulses)),
        rotation: EuclideanRotation::new(u32::from(rotation)),
        step_length,
        pitch,
        velocity,
    })
}
fn step_lfo(
    source: &SavedLegacyNoteConfig,
    rows: &mut Vec<LegacyNoteConfigField>,
) -> ConfigResult<NoteGridConfig> {
    let mut steps = Vec::new();
    for (index, raw) in source.values.iter().enumerate() {
        let path = format!("steps[{index}]");
        let v = unit(raw.get(), &path)?;
        record(
            rows,
            &path,
            field(&source.fields, "steps").map(|_| raw.get()),
            &v,
            InterpretedV1,
        )?;
        steps.push(v);
    }
    record(
        rows,
        "steps",
        field(&source.fields, "steps"),
        &steps,
        InterpretedV1,
    )?;
    Ok(NoteGridConfig::StepLfo {
        steps,
        step_length: ticks(&source.fields, "step_len", "240", rows)?,
    })
}
fn delay(f: &Fields, rows: &mut Vec<LegacyNoteConfigField>) -> ConfigResult<NoteGridConfig> {
    let raw = field(f, "delay_ticks");
    let ticks: u32 = read(raw.unwrap_or("480"), "delay_ticks")?;
    let delay = DelayTickRequest::new(ticks);
    record(rows, "delay_ticks", raw, &delay, Retained)?;
    let raw = field(f, "repeats");
    let requested: u8 = read(raw.unwrap_or("3"), "repeats")?;
    let repeats = DelayRepeatRequest::new(requested);
    record(rows, "repeats", raw, &repeats, Retained)?;
    Ok(NoteGridConfig::Delay {
        version: NoteDelayVersion,
        delay,
        repeats,
        feedback: unit_field(f, "feedback", "0.6", rows)?,
    })
}
pub(super) fn project(source: SavedLegacyNoteConfig) -> ConfigResult<LegacyNoteConfigProjection> {
    let f = &source.fields;
    let mut fields = Vec::new();
    let r = &mut fields;
    let config = match source.kind {
        LegacyNoteKind::ScaleQuantize => NoteGridConfig::ScaleQuantize {
            root: value(f, "root", "0", r)?,
            mask: value(f, "mask", "2741", r)?,
        },
        LegacyNoteKind::Chord => chord(f, r)?,
        LegacyNoteKind::Arpeggiator => arp(&source, r)?,
        LegacyNoteKind::Humanize => NoteGridConfig::Humanize {
            velocity: unit_field(f, "velocity", "0.15", r)?,
            gate: unit_field(f, "gate", "0.0", r)?,
            seed: seed(f, r)?,
        },
        LegacyNoteKind::Euclidean => euclidean(f, r)?,
        LegacyNoteKind::ProbabilityGate => NoteGridConfig::ProbabilityGate {
            probability: unit_field(f, "probability", "1.0", r)?,
            seed: seed(f, r)?,
        },
        LegacyNoteKind::NoteLfo => NoteGridConfig::NoteLfo {
            shape: named(
                f,
                "shape",
                "\"Sine\"",
                &[
                    ("Sine", "sine"),
                    ("Triangle", "triangle"),
                    ("Saw", "saw"),
                    ("Square", "square"),
                ],
                r,
            )?,
            period: ticks(f, "period", "960", r)?,
            phase: unit_field(f, "phase", "0.0", r)?,
            depth: unit_field(f, "depth", "1.0", r)?,
        },
        LegacyNoteKind::StepLfo => step_lfo(&source, r)?,
        LegacyNoteKind::Envelope => NoteGridConfig::Envelope {
            attack: ticks(f, "attack", "0", r)?,
            decay: ticks(f, "decay", "480", r)?,
            peak: unit_field(f, "peak", "1.0", r)?,
            trigger: named(
                f,
                "trigger",
                "\"SourceOnset\"",
                &[
                    ("SourceOnset", "source_onset"),
                    ("StreamOnset", "stream_onset"),
                ],
                r,
            )?,
        },
        LegacyNoteKind::Script => NoteGridConfig::Script {
            source: value(f, "source", "null", r)?,
        },
        LegacyNoteKind::Delay => delay(f, r)?,
        LegacyNoteKind::Ratchet => {
            let count: u8 = value(f, "count", "4", r)?;
            NoteGridConfig::Ratchet {
                step_length: ticks(f, "sub_ticks", "120", r)?,
                count: RatchetCount::new(u32::from(count)),
                decay: unit_field(f, "decay", "1.0", r)?,
            }
        }
    };
    Ok(LegacyNoteConfigProjection {
        config,
        receipt: LegacyNoteConfigReceipt { source, fields },
    })
}
