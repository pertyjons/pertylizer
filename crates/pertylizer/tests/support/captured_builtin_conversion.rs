//! Deliberately empty resource export for the actual resource-free builtin corpus.
use super::*;
use synth_project_v2::{
    authoring::legacy_sample_assets::{
        LegacyMetadataEntryCount, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveLimits,
    },
    conversion::{sample_library::*, sampler::*, source::*},
};

pub(super) fn capture(kind: StandaloneSourceKind, bytes: &[u8]) -> Arc<StandaloneSamplerCapture> {
    let limits = CaptureLimits {
        members: SourceMemberCount::new(2),
        names: SourceNameBytes::new(100),
        payload: SourcePayloadBytes::new(2_000_000),
        values: JsonValueCount::new(100_000),
        pointers: JsonPointerBytes::new(5_000_000),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    };
    // A separately authored export, never a wrapper around the standalone root.
    let project = ProjectFile::new(
        vec![],
        0,
        None,
        Song::new("Empty declared export"),
        GlobalProjectState::default(),
    );
    let mut export = SourceCaptureBuilder::bundle(SourceMemberCount::new(1), limits).unwrap();
    export
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            &serde_json::to_vec(&project).unwrap(),
        )
        .unwrap();
    Arc::new(
        StandaloneSamplerCapture::from_library_export(
            kind,
            bytes,
            Arc::new(export.finish().unwrap()),
            limits,
        )
        .unwrap(),
    )
}

pub(super) fn library_limits() -> LibraryLimits {
    LibraryLimits {
        waves: LibraryWaveLimits {
            wave: LegacyWaveLimits {
                source: LegacyWaveBytes::new(0),
                pcm: LegacyPcmBytes::new(0),
            },
            total_pcm: LegacyPcmBytes::new(0),
            samples: LibrarySampleCount::new(0),
        },
        metadata_rows: LegacyMetadataEntryCount::new(0),
    }
}

pub(super) fn sampler_limits() -> SamplerResourceLimits {
    SamplerResourceLimits {
        maps: SamplerMapCount::new(1),
        zones: SamplerZoneCount::new(0),
    }
}
