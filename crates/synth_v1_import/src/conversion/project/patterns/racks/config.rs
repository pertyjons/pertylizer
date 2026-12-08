use super::super::values::Wire;
use super::*;
use synth_project_v2::note_grid::*;

fn intervals(
    state: &mut State,
    record: &ProjectSourceRecord,
    key: &str,
    destination: String,
    default: &str,
    limit: usize,
    fixed: Option<usize>,
) -> Result<Vec<ChromaticInterval>, ProjectPatternsError> {
    let field = record.field(key)?;
    let parsed = field
        .as_ref()
        .map(|field| array(field.raw(), limit))
        .transpose()?
        .flatten();
    let Some(rows) = parsed else {
        state.reject_field(record, key)?;
        state.transfer(
            record,
            key,
            destination,
            Some(if field.is_none() {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            }),
        )?;
        return Ok(serde_json::from_str(default)?);
    };
    let mut values = Vec::new();
    let mut repaired = false;
    for (index, row) in rows.iter().enumerate() {
        let parsed = serde_json::from_str::<ChromaticInterval>(row.get()).ok();
        repaired |= parsed.is_none();
        state.rows.push(Row::Field(
            metadata::Transfer {
                origin: if parsed.is_some() {
                    metadata::TransferOrigin::Source
                } else {
                    metadata::TransferOrigin::RejectedSource
                },
                source: field
                    .as_ref()
                    .ok_or(ProjectPatternsError::Context)?
                    .path()
                    .member(&index.to_string()),
                destination: format!("{destination}/{index}"),
                normalization: parsed.is_none().then_some(Normalization::NativeDefault),
            },
            "native_rack_invalid_interval_zero_v1".into(),
        ));
        values.push(parsed.unwrap_or(ChromaticInterval::new(0)));
    }
    let wire = if let Some(size) = fixed {
        rows.len() == size
    } else {
        rows.len() <= 16
    };
    state.transfer(
        record,
        key,
        destination,
        if repaired || !wire {
            Some(Normalization::SourceRepair)
        } else {
            None
        },
    )?;
    Ok(values)
}
fn rate(
    state: &mut State,
    record: &ProjectSourceRecord,
    destination: String,
) -> Result<ArpRate, ProjectPatternsError> {
    let field = record.field("rate")?;
    #[derive(serde::Deserialize)]
    enum SourceRate {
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
        Ticks(u64),
        MilliHz(u32),
    }
    let parsed = field
        .as_ref()
        .and_then(|field| serde_json::from_str::<SourceRate>(field.raw()).ok());
    if parsed.is_none() {
        state.reject_field(record, "rate")?;
    }
    let projection = match (&parsed, &field) {
        (Some(SourceRate::Ticks(_)), Some(field)) => {
            Some((field.path().member("Ticks"), format!("{destination}/ticks")))
        }
        (Some(SourceRate::MilliHz(_)), Some(field)) => Some((
            field.path().member("MilliHz"),
            format!("{destination}/milli_hertz"),
        )),
        (Some(_), Some(field)) if field.raw().starts_with('{') => {
            serde_json::from_str::<super::super::values::SourceVariant>(field.raw())
                .ok()
                .map(|tag| (field.path().member(&tag.0), destination.clone()))
        }
        _ => None,
    };
    let reason = if parsed.is_some() {
        Normalization::SourceType
    } else if field.is_none() {
        Normalization::SourceDefault
    } else {
        Normalization::NativeDefault
    };
    let mut reason = reason;
    let selected = match parsed {
        Some(SourceRate::Quarter) => ArpRate::Quarter,
        Some(SourceRate::QuarterDotted) => ArpRate::QuarterDotted,
        Some(SourceRate::QuarterTriplet) => ArpRate::QuarterTriplet,
        Some(SourceRate::Eighth) => ArpRate::Eighth,
        Some(SourceRate::EighthDotted) => ArpRate::EighthDotted,
        Some(SourceRate::EighthTriplet) => ArpRate::EighthTriplet,
        Some(SourceRate::Sixteenth) | None => ArpRate::Sixteenth,
        Some(SourceRate::SixteenthDotted) => ArpRate::SixteenthDotted,
        Some(SourceRate::SixteenthTriplet) => ArpRate::SixteenthTriplet,
        Some(SourceRate::ThirtySecond) => ArpRate::ThirtySecond,
        Some(SourceRate::ThirtySecondDotted) => ArpRate::ThirtySecondDotted,
        Some(SourceRate::ThirtySecondTriplet) => ArpRate::ThirtySecondTriplet,
        Some(SourceRate::Ticks(value)) => {
            if u32::try_from(value).is_err() {
                reason = Normalization::SourceRepair;
            }
            ArpRate::Ticks(synth_project_v2::notes::TickSpan::new(value))
        }
        Some(SourceRate::MilliHz(value)) => ArpRate::MilliHertz(ArpMilliHertz::new(value)),
    };
    if let Some((source, destination)) = projection {
        state.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::ProjectProjection,
                source,
                destination,
                normalization: Some(reason),
            },
            "v1_retired_arpeggiator_rate_payload_v1".into(),
        ));
    }
    state.transfer(record, "rate", destination, Some(reason))?;
    Ok(selected)
}
fn arp(
    state: &mut State,
    record: &ProjectSourceRecord,
    destination: &str,
    limits: LegacyNoteConfigEntries,
) -> Result<NoteGridConfig, ProjectPatternsError> {
    Ok(NoteGridConfig::Arpeggiator(Arpeggiator {
        mode: state.variant(
            record,
            "mode",
            format!("{destination}/mode"),
            "up",
            true,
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
        )?,
        rate: rate(state, record, format!("{destination}/rate"))?,
        octaves: state.value(
            record,
            "octaves",
            format!("{destination}/octaves"),
            "1",
            true,
            Wire::Plain,
        )?,
        gate: state
            .unit(
                record,
                "gate",
                format!("{destination}/gate"),
                "0.75",
                true,
                false,
            )?
            .ok_or(ProjectPatternsError::Context)?,
        swing: state
            .unit(
                record,
                "swing",
                format!("{destination}/swing"),
                "0.0",
                true,
                false,
            )?
            .ok_or(ProjectPatternsError::Context)?,
        velocity: state.variant(
            record,
            "velocity",
            format!("{destination}/velocity"),
            "as_played",
            true,
            &[
                ("AsPlayed", "as_played"),
                ("RampUp", "ramp_up"),
                ("RampDown", "ramp_down"),
            ],
        )?,
        latch: state.value(
            record,
            "latch",
            format!("{destination}/latch"),
            "false",
            true,
            Wire::Plain,
        )?,
        legato: state.value(
            record,
            "legato",
            format!("{destination}/legato"),
            "false",
            true,
            Wire::Plain,
        )?,
        continuous_phase: state.value(
            record,
            "continuous_phase",
            format!("{destination}/continuous_phase"),
            "false",
            true,
            Wire::Plain,
        )?,
        custom: intervals(
            state,
            record,
            "custom",
            format!("{destination}/custom"),
            "[]",
            limits.get(),
            None,
        )?,
    }))
}
pub(in crate::conversion::project::patterns) fn seed(
    state: &mut State,
    record: &ProjectSourceRecord,
    destination: String,
) -> Result<NoteRandomSeed, ProjectPatternsError> {
    let field = record.field("seed")?;
    let number = field
        .as_ref()
        .and_then(|field| serde_json::from_str::<u64>(field.raw()).ok());
    let native = field
        .as_ref()
        .and_then(|field| serde_json::from_str::<NoteRandomSeed>(field.raw()).ok());
    let (seed, reason) = match (number, native) {
        (Some(value), _) => (NoteRandomSeed::new(value), Normalization::SourceType),
        (_, Some(value)) => (value, Normalization::SourceRepair),
        _ => (
            NoteRandomSeed::new(0),
            if field.is_none() {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            },
        ),
    };
    state.transfer(record, "seed", destination, Some(reason))?;
    Ok(seed)
}
pub(in crate::conversion::project::patterns) fn project(
    state: &mut State,
    record: &ProjectSourceRecord,
    destination: &str,
    limits: LegacyNoteConfigEntries,
) -> Result<NoteGridConfig, ProjectPatternsError> {
    let native = match record.kind() {
        ProjectRecordKind::RackScale => "scale_quantize",
        ProjectRecordKind::RackChord => "chord",
        ProjectRecordKind::RackArpeggiator => "arpeggiator",
        ProjectRecordKind::RackHumanize => "humanize",
        _ => return Err(ProjectPatternsError::Context),
    };
    let before = state.repairs;
    let prefix = format!("{destination}/{native}");
    let mut config = match record.kind() {
        ProjectRecordKind::RackScale => NoteGridConfig::ScaleQuantize {
            root: state.value(
                record,
                "root",
                format!("{prefix}/root"),
                "0",
                true,
                Wire::Plain,
            )?,
            mask: state.value(
                record,
                "mask",
                format!("{prefix}/mask"),
                "2741",
                true,
                Wire::Plain,
            )?,
        },
        ProjectRecordKind::RackChord => NoteGridConfig::Chord {
            intervals: intervals(
                state,
                record,
                "intervals",
                format!("{prefix}/intervals"),
                "[0,4,7,0,0,0,0,0]",
                limits.get(),
                Some(8),
            )?,
            selection: ChordSelection::Prefix(state.value(
                record,
                "count",
                format!("{prefix}/selection/prefix"),
                "3",
                true,
                Wire::U8,
            )?),
            strum: state.value(
                record,
                "strum",
                format!("{prefix}/strum"),
                "0",
                true,
                Wire::U32,
            )?,
            direction: state.variant(
                record,
                "direction",
                format!("{prefix}/direction"),
                "up",
                true,
                &[("Up", "up"), ("Down", "down")],
            )?,
        },
        ProjectRecordKind::RackArpeggiator => arp(state, record, &prefix, limits)?,
        ProjectRecordKind::RackHumanize => NoteGridConfig::Humanize {
            velocity: state
                .unit(
                    record,
                    "velocity",
                    format!("{prefix}/velocity"),
                    "0.15",
                    true,
                    false,
                )?
                .ok_or(ProjectPatternsError::Context)?,
            gate: state
                .unit(record, "gate", format!("{prefix}/gate"), "0.0", true, false)?
                .ok_or(ProjectPatternsError::Context)?,
            seed: seed(state, record, format!("{prefix}/seed"))?,
        },
        _ => return Err(ProjectPatternsError::Context),
    };
    if let NoteGridConfig::Chord {
        intervals,
        selection,
        strum,
        ..
    } = &mut config
    {
        let span = u64::try_from(
            selection
                .active_intervals(intervals)
                .len()
                .saturating_sub(1),
        )
        .ok()
        .and_then(|gaps| gaps.checked_mul(strum.as_u64()));
        if span.is_none() {
            let destination = format!("{prefix}/strum");
            // Replace the selection row: the overflowing request was not retained.
            state.rows.retain(
                |row| !matches!(row, Row::Field(field, _) if field.destination == destination),
            );
            *strum = synth_project_v2::notes::TickSpan::new(0);
            state.transfer_policy(
                record,
                "strum",
                destination,
                Some(Normalization::NativeDefault),
                "native_retired_chord_strum_overflow_zero_v1".into(),
            )?;
        }
    }
    let unknown = record.unknown_fields().next().is_some();
    state.unknown(record);
    state.rows.push(Row::Field(
        metadata::Transfer {
            origin: metadata::TransferOrigin::Source,
            source: record.path().clone(),
            destination: destination.into(),
            normalization: Some(if unknown || state.repairs != before {
                Normalization::SourceRepair
            } else {
                Normalization::SourceType
            }),
        },
        "v1_retired_processor_native_config_v1".into(),
    ));
    Ok(config)
}
