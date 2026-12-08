use super::*;
use crate::conversion::source::{SourceArrayError, bounded_array};
use std::collections::BTreeMap;
use synth_project_v2::{
    automation::SongTick,
    transport::{MeterChange, TempoChange, TempoShape},
};
struct Change {
    record: ProjectSourceRecord,
    at: SongTick,
    index: usize,
}
fn pool(
    state: &mut State,
    song: &ProjectSourceRecord,
    key: &str,
    kind: ProjectRecordKind,
    limit: ProjectTransportChangeCount,
    destination: &str,
) -> Result<(Vec<Change>, usize), ProjectTransportError> {
    let path = field_path(song, key)?;
    let field = song.field(key)?;
    let raw = field.as_ref().map(|field| field.raw());
    let Some(raw) = raw.filter(|raw| raw.starts_with('[')) else {
        if field.is_some() {
            state.events.push(Event::RejectedValue(path.clone()));
        }
        state.transfer(
            Origin::field(song, key)?,
            path,
            destination,
            Some(Normalization::NativeDefault),
            "v1_song_required_change_pool_v1",
        );
        return Ok((Vec::new(), 0));
    };
    let rows = bounded_array(raw, limit.get()).map_err(|error| match error {
        SourceArrayError::Limit => ProjectTransportError::Limit,
        SourceArrayError::Json(error) => ProjectTransportError::Json(error),
    })?;
    let mut entries = Vec::new();
    let mut counts = BTreeMap::new();
    let mut repaired = false;
    // Capture every raw record before omissions or temporal-address filtering.
    for index in 0..rows.len() {
        let row = path.member(&index.to_string());
        let Some(record) = state.record(&row, kind)? else {
            state
                .events
                .push(Event::OmittedValue(row, Omission::InvalidTopology));
            repaired = true;
            continue;
        };
        if kind == ProjectRecordKind::MeterChange
            && let Some(signature) = record.field("signature")?
        {
            let _bounded_signature =
                state.record(signature.path(), ProjectRecordKind::TimeSignature)?;
        }
        let at = record
            .field("tick")?
            .and_then(|field| serde_json::from_str::<SongTick>(field.raw()).ok());
        let Some(at) = at else {
            state
                .events
                .push(Event::OmittedValue(row, Omission::InvalidTopology));
            repaired = true;
            continue;
        };
        *counts.entry(at).or_insert(0_usize) += 1;
        entries.push(Change { record, at, index });
    }
    entries.retain(|entry| {
        if counts.get(&entry.at) == Some(&1) {
            return true;
        }
        state.events.push(Event::OmittedValue(
            entry.record.path().clone(),
            Omission::InvalidTopology,
        ));
        repaired = true;
        false
    });
    repaired |= entries.windows(2).any(|pair| pair[0].at > pair[1].at);
    entries.sort_by_key(|entry| entry.at);
    let reason = if repaired {
        Some(Normalization::SourceRepair)
    } else if rows.is_empty() {
        None
    } else {
        Some(Normalization::SourceType)
    };
    state.transfer(
        Origin::Source,
        path,
        destination,
        reason,
        "v1_song_change_pool_canonicalization_v1",
    );
    Ok((entries, rows.len()))
}
pub(super) fn tempos(
    state: &mut State,
    song: &ProjectSourceRecord,
    limit: ProjectTransportChangeCount,
) -> Result<Vec<TempoChange>, ProjectTransportError> {
    let (entries, raw_count) = pool(
        state,
        song,
        "tempo_changes",
        ProjectRecordKind::TempoChange,
        limit,
        "/transport/tempo_changes",
    )?;
    let count = entries.len();
    let mut result = Vec::with_capacity(count);
    for (index, entry) in entries.into_iter().enumerate() {
        let destination = format!("/transport/tempo_changes/{index}");
        state.unknown(&entry.record);
        state.field(&entry.record, "tick", &format!("{destination}/at"), None)?;
        let bpm = scalars::tempo(state, &entry.record, "bpm", &format!("{destination}/bpm"))?;
        let field = entry.record.field("ramp")?;
        let ramp = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<bool>(field.raw()).ok());
        if ramp.is_none()
            && let Some(field) = &field
        {
            state
                .events
                .push(Event::RejectedValue(field.path().clone()));
        }
        let reason = if ramp.is_some() {
            Normalization::SourceType
        } else if field.is_none() {
            Normalization::SourceDefault
        } else {
            Normalization::NativeDefault
        };
        state.field(
            &entry.record,
            "ramp",
            &format!("{destination}/shape"),
            Some(reason),
        )?;
        let ramp = ramp.unwrap_or(false);
        if ramp && (entry.index + 1 < raw_count || index + 1 < count) {
            state.events.push(Event::Unqualified(
                field_path(&entry.record, "ramp")?,
                "v1_tempo_linear_bpm_to_native_period_law_unqualified",
            ));
        }
        result.push(TempoChange {
            at: entry.at,
            bpm,
            shape: if ramp {
                TempoShape::LinearPeriod
            } else {
                TempoShape::Step
            },
        });
    }
    Ok(result)
}
pub(super) fn meters(
    state: &mut State,
    song: &ProjectSourceRecord,
    limit: ProjectTransportChangeCount,
) -> Result<Vec<MeterChange>, ProjectTransportError> {
    let (entries, _) = pool(
        state,
        song,
        "time_signature_changes",
        ProjectRecordKind::MeterChange,
        limit,
        "/transport/meter_changes",
    )?;
    let mut result = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let destination = format!("/transport/meter_changes/{index}");
        state.unknown(&entry.record);
        state.field(&entry.record, "tick", &format!("{destination}/at"), None)?;
        let meter = scalars::meter(
            state,
            &entry.record,
            "signature",
            &format!("{destination}/meter"),
        )?;
        result.push(MeterChange {
            at: entry.at,
            meter,
        });
    }
    Ok(result)
}
