use super::super::values::Wire;
use super::*;
use synth_project_v2::{
    note_grid::*,
    notes::{NoteVelocity, TickSpan},
    sampling::UnitValue,
};

pub(super) fn profile(tag: &str) -> Option<ProjectRecordKind> {
    Some(match tag {
        "Euclidean" => ProjectRecordKind::NoteEuclidean,
        "ProbabilityGate" => ProjectRecordKind::NoteProbability,
        "NoteLfo" => ProjectRecordKind::NoteLfo,
        "StepLfo" => ProjectRecordKind::NoteSteps,
        "NoteEnvelope" => ProjectRecordKind::NoteEnvelope,
        "NoteScriptTransform" => ProjectRecordKind::NoteScript,
        "NoteDelay" => ProjectRecordKind::NoteDelay,
        "Ratchet" => ProjectRecordKind::NoteRatchet,
        _ => return None,
    })
}
fn unit(
    state: &mut State,
    record: &ProjectSourceRecord,
    key: &str,
    path: String,
    default: &str,
) -> Result<UnitValue, ProjectPatternsError> {
    state
        .unit(record, key, path, default, true, false)?
        .ok_or(ProjectPatternsError::Context)
}
fn steps(
    state: &mut State,
    record: &ProjectSourceRecord,
    path: String,
    limit: LegacyNoteConfigEntries,
) -> Result<Vec<UnitValue>, ProjectPatternsError> {
    let field = record.field("steps")?;
    let rows = field
        .as_ref()
        .map(|f| bounded_array(f.raw(), limit.get()))
        .transpose();
    let rows = match rows {
        Ok(rows) => rows,
        Err(SourceArrayError::Limit) => return Err(ProjectPatternsError::GraphLimit),
        Err(SourceArrayError::Json(_)) => None,
    };
    let Some(rows) = rows else {
        state.reject_field(record, "steps")?;
        state.transfer(
            record,
            "steps",
            path,
            Some(if field.is_none() {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            }),
        )?;
        return Ok(serde_json::from_str("[1.0,0.5,0.75,0.25]")?);
    };
    let field = field.as_ref().ok_or(ProjectPatternsError::Context)?;
    let mut values = Vec::new();
    let mut repaired = false;
    for (index, raw) in rows.iter().enumerate() {
        let source = serde_json::from_str::<f32>(raw.get()).ok();
        let native = source
            .and_then(|v| UnitValue::try_from(synth_core::NormalizedValue::new(v).as_f32()).ok());
        let value =
            native.unwrap_or(UnitValue::try_from(0.0).map_err(|_| ProjectPatternsError::Context)?);
        let source_path = field.path().member(&index.to_string());
        let destination = format!("{path}/{index}");
        let numeric =
            source.is_some_and(|v| crate::conversion::parameters::decimal_changed(raw.get(), v));
        let mut row = |reason: Option<Normalization>, policy: &str| {
            state.rows.push(Row::Field(
                metadata::Transfer {
                    origin: if native.is_some() {
                        metadata::TransferOrigin::Source
                    } else {
                        metadata::TransferOrigin::RejectedSource
                    },
                    source: source_path.clone(),
                    destination: destination.clone(),
                    normalization: reason,
                },
                policy.into(),
            ));
        };
        if numeric {
            row(
                Some(Normalization::SourceNumeric),
                "v1_direct_binary32_decode_v1",
            );
        }
        let reason = if native.is_none() {
            repaired = true;
            Some(Normalization::NativeDefault)
        } else if source.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
            Some(Normalization::SourceSetter)
        } else if source.is_some_and(|v| v.to_bits() != value.as_normalized().as_f32().to_bits()) {
            Some(Normalization::SourceType)
        } else {
            None
        };
        if reason.is_some() || !numeric {
            let policy = match reason {
                Some(Normalization::NativeDefault) => "native_invalid_note_step_level_zero_v1",
                Some(Normalization::SourceSetter) => "v1_note_step_level_unit_clamp_v1",
                Some(Normalization::SourceType) => "native_zero_canonicalization_v1",
                _ => "v1_note_step_level_value_v1",
            };
            row(reason, policy);
        }
        values.push(value);
    }
    state.transfer(
        record,
        "steps",
        path,
        Some(if repaired {
            Normalization::SourceRepair
        } else {
            Normalization::SourceType
        }),
    )?;
    Ok(values)
}
fn zero_span(
    state: &mut State,
    record: &ProjectSourceRecord,
    key: &str,
    destination: String,
) -> Result<(), ProjectPatternsError> {
    state
        .rows
        .retain(|row| !matches!(row, Row::Field(field, _) if field.destination == destination));
    state.transfer_policy(
        record,
        key,
        destination,
        Some(Normalization::NativeDefault),
        "native_note_grid_span_overflow_zero_v1".into(),
    )
}
pub(super) fn project(
    state: &mut State,
    record: &ProjectSourceRecord,
    path: &str,
    limits: LegacyNoteConfigEntries,
) -> Result<NoteGridConfig, ProjectPatternsError> {
    if matches!(
        record.kind(),
        ProjectRecordKind::RackScale
            | ProjectRecordKind::RackChord
            | ProjectRecordKind::RackArpeggiator
            | ProjectRecordKind::RackHumanize
    ) {
        return super::super::racks::config::project(state, record, path, limits);
    }
    let tag = match record.kind() {
        ProjectRecordKind::NoteEuclidean => "euclidean",
        ProjectRecordKind::NoteProbability => "probability_gate",
        ProjectRecordKind::NoteLfo => "note_lfo",
        ProjectRecordKind::NoteSteps => "step_lfo",
        ProjectRecordKind::NoteEnvelope => "envelope",
        ProjectRecordKind::NoteScript => "script",
        ProjectRecordKind::NoteDelay => "delay",
        ProjectRecordKind::NoteRatchet => "ratchet",
        _ => return Err(ProjectPatternsError::Context),
    };
    let before = state.repairs;
    let prefix = format!("{path}/{tag}");
    let mut config = match record.kind() {
        ProjectRecordKind::NoteEuclidean => NoteGridConfig::Euclidean {
            steps: state.value(
                record,
                "steps",
                format!("{prefix}/steps"),
                "16",
                true,
                Wire::U8,
            )?,
            pulses: state.value(
                record,
                "pulses",
                format!("{prefix}/pulses"),
                "4",
                true,
                Wire::U8,
            )?,
            rotation: state.value(
                record,
                "rotation",
                format!("{prefix}/rotation"),
                "0",
                true,
                Wire::U8,
            )?,
            step_length: state.value(
                record,
                "step_len",
                format!("{prefix}/step_length"),
                "240",
                true,
                Wire::U32,
            )?,
            pitch: {
                let raw: synth_core::MidiNote = state.value(
                    record,
                    "pitch",
                    format!("{prefix}/pitch"),
                    "60",
                    true,
                    Wire::Plain,
                )?;
                synth_core_v2::MidiNote::new(raw.as_u8())
                    .map_err(|_| ProjectPatternsError::Context)?
            },
            velocity: NoteVelocity::new(unit(
                state,
                record,
                "velocity",
                format!("{prefix}/velocity"),
                &serde_json::to_string(&synth_core::Velocity::MF.as_f32())?,
            )?),
        },
        ProjectRecordKind::NoteProbability => NoteGridConfig::ProbabilityGate {
            probability: unit(
                state,
                record,
                "probability",
                format!("{prefix}/probability"),
                "1.0",
            )?,
            seed: super::super::racks::config::seed(state, record, format!("{prefix}/seed"))?,
        },
        ProjectRecordKind::NoteLfo => NoteGridConfig::NoteLfo {
            shape: state.variant(
                record,
                "shape",
                format!("{prefix}/shape"),
                "sine",
                true,
                &[
                    ("Sine", "sine"),
                    ("Triangle", "triangle"),
                    ("Saw", "saw"),
                    ("Square", "square"),
                ],
            )?,
            period: state.value(
                record,
                "period",
                format!("{prefix}/period"),
                "960",
                true,
                Wire::U32,
            )?,
            phase: unit(state, record, "phase", format!("{prefix}/phase"), "0.0")?,
            depth: unit(state, record, "depth", format!("{prefix}/depth"), "1.0")?,
        },
        ProjectRecordKind::NoteSteps => NoteGridConfig::StepLfo {
            steps: steps(state, record, format!("{prefix}/steps"), limits)?,
            step_length: state.value(
                record,
                "step_len",
                format!("{prefix}/step_length"),
                "240",
                true,
                Wire::U32,
            )?,
        },
        ProjectRecordKind::NoteEnvelope => NoteGridConfig::Envelope {
            attack: state.value(
                record,
                "attack",
                format!("{prefix}/attack"),
                "0",
                true,
                Wire::U32,
            )?,
            decay: state.value(
                record,
                "decay",
                format!("{prefix}/decay"),
                "480",
                true,
                Wire::U32,
            )?,
            peak: unit(state, record, "peak", format!("{prefix}/peak"), "1.0")?,
            trigger: state.variant(
                record,
                "trigger",
                format!("{prefix}/trigger"),
                "source_onset",
                true,
                &[
                    ("SourceOnset", "source_onset"),
                    ("StreamOnset", "stream_onset"),
                ],
            )?,
        },
        ProjectRecordKind::NoteScript => NoteGridConfig::Script {
            source: state.value(
                record,
                "source",
                format!("{prefix}/source"),
                "\"\"",
                false,
                Wire::Plain,
            )?,
        },
        ProjectRecordKind::NoteDelay => {
            state.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::Unproven,
                    source: record.path().clone(),
                    destination: format!("{prefix}/version"),
                    normalization: Some(Normalization::SourceType),
                },
                "native_note_delay_request_version_two_v1".into(),
            ));
            NoteGridConfig::Delay {
                version: NoteDelayVersion,
                delay: state.value(
                    record,
                    "delay_ticks",
                    format!("{prefix}/delay"),
                    "480",
                    true,
                    Wire::Plain,
                )?,
                repeats: state.value(
                    record,
                    "repeats",
                    format!("{prefix}/repeats"),
                    "3",
                    true,
                    Wire::Plain,
                )?,
                feedback: unit(
                    state,
                    record,
                    "feedback",
                    format!("{prefix}/feedback"),
                    "0.6",
                )?,
            }
        }
        ProjectRecordKind::NoteRatchet => NoteGridConfig::Ratchet {
            step_length: state.value(
                record,
                "sub_ticks",
                format!("{prefix}/step_length"),
                "120",
                true,
                Wire::U32,
            )?,
            count: state.value(
                record,
                "count",
                format!("{prefix}/count"),
                "4",
                true,
                Wire::U8,
            )?,
            decay: unit(state, record, "decay", format!("{prefix}/decay"), "1.0")?,
        },
        _ => return Err(ProjectPatternsError::Context),
    };
    match &mut config {
        NoteGridConfig::Envelope { attack, decay, .. }
            if attack.as_u64().checked_add(decay.as_u64()).is_none() =>
        {
            *decay = TickSpan::new(0);
            zero_span(state, record, "decay", format!("{prefix}/decay"))?;
        }
        NoteGridConfig::Euclidean {
            steps, step_length, ..
        } if u64::from(steps.get())
            .checked_mul(step_length.as_u64())
            .is_none() =>
        {
            *step_length = TickSpan::new(0);
            zero_span(state, record, "step_len", format!("{prefix}/step_length"))?;
        }
        NoteGridConfig::Ratchet {
            count, step_length, ..
        } if u64::from(count.get().saturating_sub(1))
            .checked_mul(step_length.as_u64())
            .is_none() =>
        {
            *step_length = TickSpan::new(0);
            zero_span(state, record, "sub_ticks", format!("{prefix}/step_length"))?;
        }
        _ => {}
    }
    let rejected_extra_sequence =
        record.shape() == SourceRecordShape::Sequence && record.unknown_fields().next().is_some();
    state.unknown(record);
    state.rows.push(Row::Field(
        metadata::Transfer {
            origin: metadata::TransferOrigin::Source,
            source: record.path().clone(),
            destination: path.into(),
            normalization: Some(if rejected_extra_sequence || before != state.repairs {
                Normalization::SourceRepair
            } else {
                Normalization::SourceType
            }),
        },
        "v1_pooled_note_configuration_v1".into(),
    ));
    Ok(config)
}
