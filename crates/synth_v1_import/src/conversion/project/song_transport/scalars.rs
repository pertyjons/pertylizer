use super::*;
use crate::conversion::parameters::decimal_changed;
use serde::de::DeserializeOwned;
use synth_project_v2::{
    automation::SongTick,
    editor::{EditorRowCount, EditorTicksPerRow},
    transport::{BeatDenominator, BeatsPerBar, Meter, TempoBpm, TransportLoop},
};
fn read<T: DeserializeOwned>(
    record: &ProjectSourceRecord,
    key: &str,
) -> Result<Option<T>, ProjectTransportError> {
    Ok(record
        .field(key)?
        .and_then(|field| serde_json::from_str(field.raw()).ok()))
}
pub(super) fn tempo(
    state: &mut State,
    record: &ProjectSourceRecord,
    key: &str,
    destination: &str,
) -> Result<TempoBpm, ProjectTransportError> {
    let field = record.field(key)?;
    let raw = field.as_ref().map(|field| field.raw());
    let scalar = raw.and_then(|raw| serde_json::from_str::<f32>(raw).ok());
    let decoded = raw.and_then(|raw| serde_json::from_str::<synth_core::Bpm>(raw).ok());
    let selected = decoded.unwrap_or(synth_core::Bpm::DEFAULT);
    let numeric = raw
        .zip(scalar)
        .is_some_and(|(raw, value)| decimal_changed(raw, value));
    let setter = scalar
        .zip(decoded)
        .is_some_and(|(raw, decoded)| raw.to_bits() != decoded.as_f32().to_bits());
    if numeric {
        state.field(record, key, destination, Some(Normalization::SourceNumeric))?;
    }
    if decoded.is_none() {
        if field.is_some() {
            state
                .events
                .push(Event::RejectedValue(field_path(record, key)?));
        }
        state.field(record, key, destination, Some(Normalization::NativeDefault))?;
    } else if setter {
        state.field(record, key, destination, Some(Normalization::SourceSetter))?;
    } else if !numeric {
        state.field(record, key, destination, None)?;
    }
    Ok(TempoBpm::try_from(f64::from(selected.as_f32()))?)
}
pub(super) fn meter(
    state: &mut State,
    parent: &ProjectSourceRecord,
    key: &str,
    destination: &str,
) -> Result<Meter, ProjectTransportError> {
    let path = field_path(parent, key)?;
    let record = match parent.field(key)? {
        Some(field) => state.record(field.path(), ProjectRecordKind::TimeSignature)?,
        None => None,
    };
    let Some(record) = record else {
        if parent.field(key)?.is_some() {
            state.events.push(Event::RejectedValue(path.clone()));
        }
        state.transfer(
            Origin::field(parent, key)?,
            path.clone(),
            destination,
            Some(Normalization::NativeDefault),
            "v1_song_meter_native_default_v1",
        );
        return Ok(Meter {
            numerator: BeatsPerBar::try_from(4)?,
            denominator: BeatDenominator::try_from(4)?,
        });
    };
    state.unknown(&record);
    if record.is_empty() {
        state.transfer(
            Origin::ProjectProjection,
            record.path().clone(),
            destination,
            Some(Normalization::NativeDefault),
            "v1_song_meter_native_default_v1",
        );
    }
    let numerator = meter_unit(
        state,
        &record,
        "numerator",
        &format!("{destination}/numerator"),
    )?;
    let denominator = meter_unit(
        state,
        &record,
        "denominator",
        &format!("{destination}/denominator"),
    )?;
    Ok(Meter {
        numerator: BeatsPerBar::try_from(numerator)?,
        denominator: BeatDenominator::try_from(denominator)?,
    })
}
fn meter_unit(
    state: &mut State,
    record: &ProjectSourceRecord,
    key: &str,
    destination: &str,
) -> Result<u16, ProjectTransportError> {
    let value = read::<u8>(record, key)?.filter(|value| *value > 0);
    if value.is_none() && record.field(key)?.is_some() {
        state
            .events
            .push(Event::RejectedValue(field_path(record, key)?));
    }
    state.field(
        record,
        key,
        destination,
        value.is_none().then_some(Normalization::NativeDefault),
    )?;
    Ok(u16::from(value.unwrap_or(4)))
}
pub(super) fn loop_region(
    state: &mut State,
    song: &ProjectSourceRecord,
) -> Result<Option<TransportLoop>, ProjectTransportError> {
    let path = field_path(song, "transport_loop")?;
    let field = song.field("transport_loop")?;
    let absent = match field.as_ref().map(|field| field.raw()) {
        None => Some(Some(Normalization::SourceDefault)),
        Some("null") => Some(None),
        _ => None,
    };
    if let Some(reason) = absent {
        state.transfer(
            Origin::field(song, "transport_loop")?,
            path.clone(),
            "/transport/loop_region",
            reason,
            "v1_song_optional_loop_v1",
        );
        return Ok(None);
    }
    let Some(record) = state.record(&path, ProjectRecordKind::TransportLoop)? else {
        state.events.push(Event::RejectedValue(path.clone()));
        state.transfer(
            Origin::field(song, "transport_loop")?,
            path.clone(),
            "/transport/loop_region",
            Some(Normalization::NativeAbsence),
            "v1_song_invalid_loop_native_absence_v1",
        );
        return Ok(None);
    };
    state.unknown(&record);
    let start = read::<SongTick>(&record, "start")?;
    let end = read::<SongTick>(&record, "end")?;
    let enabled = read::<bool>(&record, "enabled")?;
    if let (Some(start), Some(end), Some(enabled)) = (start, end, enabled)
        && end > start
    {
        for key in ["start", "end", "enabled"] {
            state.field(&record, key, &format!("/transport/loop_region/{key}"), None)?;
        }
        return Ok(Some(TransportLoop {
            start,
            end,
            enabled,
        }));
    }
    state.events.push(Event::RejectedValue(path.clone()));
    state.transfer(
        Origin::field(song, "transport_loop")?,
        path.clone(),
        "/transport/loop_region",
        Some(Normalization::NativeAbsence),
        "v1_song_invalid_loop_native_absence_v1",
    );
    Ok(None)
}
pub(super) fn row_grid(
    state: &mut State,
    song: &ProjectSourceRecord,
) -> Result<EditorRowGrid, ProjectTransportError> {
    let path = field_path(song, "row_resolution")?;
    let missing = song.field("row_resolution")?.is_none();
    let record = if missing {
        None
    } else {
        state.record(&path, ProjectRecordKind::RowResolution)?
    };
    let Some(record) = record else {
        if !missing {
            state.events.push(Event::RejectedValue(path.clone()));
        }
        state.transfer(
            Origin::field(song, "row_resolution")?,
            path.clone(),
            "/editor/row_grid",
            Some(if missing {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            }),
            "v1_song_editor_grid_v1",
        );
        return Ok(EditorRowGrid {
            rows: EditorRowCount::try_from(64)?,
            ticks_per_row: EditorTicksPerRow::try_from(240)?,
        });
    };
    state.unknown(&record);
    if record.is_empty() {
        state.transfer(
            Origin::ProjectProjection,
            record.path().clone(),
            "/editor/row_grid",
            Some(Normalization::NativeDefault),
            "v1_song_editor_grid_v1",
        );
    }
    let rows = read::<u16>(&record, "rows")?.filter(|value| *value > 0);
    let ticks = read::<u16>(&record, "ticks_per_row")?.filter(|value| *value > 0);
    for (key, valid) in [("rows", rows.is_some()), ("ticks_per_row", ticks.is_some())] {
        if !valid && record.field(key)?.is_some() {
            state
                .events
                .push(Event::RejectedValue(field_path(&record, key)?));
        }
    }
    state.field(
        &record,
        "rows",
        "/editor/row_grid/rows",
        rows.is_none().then_some(Normalization::NativeDefault),
    )?;
    state.field(
        &record,
        "ticks_per_row",
        "/editor/row_grid/ticks_per_row",
        ticks.is_none().then_some(Normalization::NativeDefault),
    )?;
    Ok(EditorRowGrid {
        rows: EditorRowCount::try_from(u32::from(rows.unwrap_or(64)))?,
        ticks_per_row: EditorTicksPerRow::try_from(u64::from(ticks.unwrap_or(240)))?,
    })
}

pub(super) fn parent_defaults(
    state: &mut State,
    anchor: JsonPointer,
) -> Result<ProjectTransportValues, ProjectTransportError> {
    let origin = if state.source.value(&anchor).is_some() {
        Origin::Source
    } else {
        Origin::DefaultAnchor
    };
    for destination in [
        "/transport/default_tempo",
        "/transport/default_meter",
        "/transport/tempo_changes",
        "/transport/meter_changes",
        "/transport/loop_region",
        "/editor/row_grid",
    ] {
        state.transfer(
            origin,
            anchor.clone(),
            destination,
            Some(Normalization::NativeDefault),
            "v1_invalid_song_native_transport_defaults_v1",
        );
    }
    Ok(ProjectTransportValues {
        transport: Transport {
            default_tempo: TempoBpm::try_from(120.0)?,
            default_meter: Meter {
                numerator: BeatsPerBar::try_from(4)?,
                denominator: BeatDenominator::try_from(4)?,
            },
            tempo_changes: Vec::new(),
            meter_changes: Vec::new(),
            loop_region: None,
            sections: Vec::new(),
        },
        row_grid: EditorRowGrid {
            rows: EditorRowCount::try_from(64)?,
            ticks_per_row: EditorTicksPerRow::try_from(240)?,
        },
    })
}
