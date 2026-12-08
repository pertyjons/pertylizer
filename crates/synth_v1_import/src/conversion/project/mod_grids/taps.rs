//! Source-channel intent only; no follower or native execution equivalence claim.
use super::*;
use crate::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey;
use serde::Deserialize;
use synth_project_v2::document::{AudioTap, AudioTapOwner, TapPosition};

pub(super) fn convert(
    context: &ProjectModGridContext<'_>,
    allocation: &AllocationBatch,
    state: &mut State,
    body: &ProjectSourceRecord,
    node: NodeId,
    destination: &str,
) -> Result<Option<ModGridAudioTap>, ProjectModGridError> {
    #[derive(Deserialize)]
    enum Source {
        Track(LegacyTrackKey),
        Master,
    }
    let Some(field) = body.field("source")? else {
        state.omitted(body.path().clone(), Omission::InvalidValue);
        return Ok(None);
    };
    if field.raw().starts_with('{')
        && let Some(record) = source::record(state, field.path(), ProjectRecordKind::ModTapSource)?
    {
        state.unknown(&record);
    }
    let source = match serde_json::from_str::<Source>(field.raw()) {
        Ok(Source::Master) => ModGridAudioTap::Point(AudioTap {
            owner: AudioTapOwner::Bus(context.candidate.master.id),
            position: TapPosition::PreFader,
        }),
        Ok(Source::Track(key)) => {
            let track = match targets::track(context, allocation, key)? {
                Ok(track) => track,
                Err(reason) => {
                    state.omitted(body.path().clone(), reason);
                    return Ok(None);
                }
            };
            let instrument = context.candidate.tracks.iter().find_map(|candidate| {
                if let Track::Instrument(value) = candidate
                    && value.id == track
                {
                    value.instrument
                } else {
                    None
                }
            });
            if !instrument.is_some_and(|id| {
                context
                    .candidate
                    .instruments
                    .iter()
                    .any(|candidate| candidate.id == id)
            }) {
                state.capability(
                    field.path().clone(),
                    node,
                    "native_mod_grid_tap_unbound_source_channel",
                );
            }
            ModGridAudioTap::TrackSourceChannel {
                track,
                position: TapPosition::PreFader,
            }
        }
        Err(_) => {
            state.omitted(body.path().clone(), Omission::InvalidValue);
            return Ok(None);
        }
    };
    if matches!(source, ModGridAudioTap::TrackSourceChannel { .. }) {
        let record = source::record(state, field.path(), ProjectRecordKind::ModTapSource)?
            .ok_or(ProjectModGridError::Context)?;
        state.projection(
            &record,
            "Track",
            format!("{destination}/config/audio_tap/source/track_source_channel/track"),
            "v1_mod_grid_prefader_tap_intent_v1",
        )?;
    }
    state.unit_at::<Source>(
        &field,
        format!("{destination}/config/audio_tap/source"),
        "v1_mod_grid_prefader_tap_intent_v1",
    );
    state.field(
        body,
        "source",
        format!("{destination}/config/audio_tap/source"),
        Some(Normalization::SourceType),
        "v1_mod_grid_prefader_tap_intent_v1",
    )?;
    state.capability(
        field.path().clone(),
        node,
        "v1_mod_grid_tap_delay_follower_mute_click_not_qualified",
    );
    Ok(Some(source))
}
