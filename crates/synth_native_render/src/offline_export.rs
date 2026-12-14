//! Build a bounded stereo WAV request at the requested device rate.
use super::*;
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::{
    host::session::{SessionCommandCapacity, SessionLimits},
    schedule::exact::notes::ExactNoteEventCount,
    tempo::projection::{ProjectionInputCount, ProjectionWork},
};
use synth_project_v2::{
    assets::{SourceChannelCount, SourceFrameCount, SourceSampleRate},
    note_grid::NoteGridAnalysisLimits,
};

/// Render from project tick zero through the requested exclusive end. The
/// destination is acquired by the registry and published only if still vacant.
pub fn admit_wav<P>(
    jobs: &mut NativeJobs,
    service: &ApplicationService<P>,
    expected: ExpectedRevision,
    destination: &synth_project_v2::authoring::save::SavePath,
    rate: DeviceSampleRate,
    end: SongTick,
) -> std::result::Result<JobId, JobError> {
    let read = service.read();
    let snapshot = read.snapshot();
    if snapshot.revision().expected() != expected {
        return Err(JobError::Revision);
    }
    let (_, mut request) = request(snapshot, rate, end)?;
    request.destination = Some(destination.as_path().into());
    admit(jobs, service, expected, request)
}

/// Compile the accepted native capture without opening an audio device.
pub fn inspect_arrangement(
    snapshot: &ProjectSnapshot,
    rate: DeviceSampleRate,
) -> std::result::Result<(), JobError> {
    let end = arrangement_end(snapshot)?;
    let (host, request) = request(snapshot, rate, end)?;
    let placements = selected_sources(snapshot, &request)?;
    let _program =
        compile(snapshot, &placements, host, request.limits, request.mix).map_err(preparation)?;
    Ok(())
}

pub fn arrangement_end(snapshot: &ProjectSnapshot) -> std::result::Result<SongTick, JobError> {
    let data = snapshot.document().data();
    let mut end = 0;
    for placement in &data.placements {
        let Placement::Pattern(p) = placement else {
            return Err(preparation("offline automation placements are unsupported"));
        };
        let pattern = data
            .patterns
            .iter()
            .find(|row| row.id == p.pattern)
            .ok_or_else(|| preparation("unknown placed pattern"))?;
        let span = p
            .length_override
            .map_or(pattern.length.as_u64(), |length| length.as_u64());
        end = end.max(
            p.start
                .as_u64()
                .checked_add(span)
                .ok_or(JobError::Limit("placement end tick"))?,
        );
    }
    if end == 0 {
        return Err(preparation("the arrangement has no placed patterns"));
    }
    Ok(SongTick::new(end))
}

fn request(
    snapshot: &ProjectSnapshot,
    rate: DeviceSampleRate,
    end: SongTick,
) -> std::result::Result<(HostProfile, NativeJobRequest), JobError> {
    let (host, profile, limits) = settings(rate)?;
    let source_rate = SourceSampleRate::try_from(rate).map_err(preparation)?;
    let channels = SourceChannelCount::try_from(2).map_err(preparation)?;
    let clock = limits.clock;
    let frames = sources::tempo(snapshot, profile, clock)
        .map_err(preparation)?
        .position_of(synth_engine_v2::tempo::MusicalTick::new(end.as_u64()))
        .map_err(preparation)?;
    let request = NativeJobRequest {
        kind: AudioJobKind::ExportNewWav,
        shape: PcmShape::new(
            source_rate,
            channels,
            SourceFrameCount::try_from(frames.as_u64()).map_err(preparation)?,
        ),
        source_stop: end,
        host,
        limits,
        mix: MixPolicy::FloatHeadroom,
        transfers: SessionTransferLimits {
            session: SessionLimits {
                commands: SessionCommandCapacity::new(4).map_err(preparation)?,
                command_bytes: PreparedBytes::limit(1 << 20).map_err(preparation)?,
            },
            control_bytes: PreparedBytes::limit(128 << 20).map_err(preparation)?,
        },
        qualifications: ResultQualificationCount::new(4096),
        destination: None,
        #[cfg(test)]
        probe: NativeJobProbe::None,
    };
    Ok((profile, request))
}

pub(super) fn settings(
    rate: DeviceSampleRate,
) -> std::result::Result<(NativeHostSettings, HostProfile, NativeLimits), JobError> {
    let source_rate = SourceSampleRate::try_from(rate).map_err(preparation)?;
    let channels = SourceChannelCount::try_from(2).map_err(preparation)?;
    let host = NativeHostSettings {
        maximum_block_size: FrameCount::new(256),
        selection: SelectionLimits::new(
            SamplerZoneCount::measured(256),
            SamplerSelectionWork::measured(100_000_000),
            PreparedBytes::measured(16 << 20),
            PreparedBytes::measured(128 << 20),
        )
        .map_err(preparation)?,
    };
    let profile = host.prepare(PcmShape::new(
        source_rate,
        channels,
        SourceFrameCount::try_from(1).map_err(preparation)?,
    ))?;
    let clock = NoteClockSegmentCount::new(4096);
    let limits = NativeLimits {
        passes: SourcePassCount::new(4096),
        graph_nodes: NodeCount::measured(4096),
        graph_edges: EdgeCount::measured(8192),
        source: NoteTransformLimits {
            graph: NoteGridAnalysisLimits {
                nodes: 4096.try_into().map_err(preparation)?,
                edges: 8192.try_into().map_err(preparation)?,
            },
            sources: NoteSourceCount::new(65_536),
            material: NoteMaterialCount::new(65_536),
            work: NoteTransformWork::new(16_000_000),
        },
        clock,
        projection: ProjectionLimits {
            inputs: ProjectionInputCount::new(65_536),
            work: ProjectionWork::new(16_000_000),
        },
        notes: ExactNoteBuildLimits {
            events: ExactNoteEventCount::new(131_072),
            work: ProjectionWork::new(16_000_000),
        },
        pcm: PreparedBytes::measured(128 << 20),
        pcm_profile: sampler_core_bridge::preparation_profile(profile).map_err(preparation)?,
    };
    Ok((host, profile, limits))
}
