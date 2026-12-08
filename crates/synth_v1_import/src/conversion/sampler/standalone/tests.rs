//! Direct controls for boundaries unreachable through the public trace wrapper.
use super::*;
use crate::{
    authoring::legacy_sample_assets::{
        LegacyMetadataEntryCount, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveLimits,
    },
    conversion::{
        catalogue::Catalogue,
        report::{
            ReportBuilder, ReportBytes, ReportEntries, ReportError, ReportLimits,
            SamplerResourceEvidence,
        },
        sample_library::{
            LibraryLimits, LibrarySampleCount, LibraryWaveLimits, convert_sample_library,
        },
        sampler::{
            SamplerLibrary, SamplerMapCount, SamplerResourceLimits, SamplerZoneCount,
            prepare_sampler_resources,
        },
        source::{
            CaptureLimits, JsonPointerBytes, JsonValueCount, SourceCaptureBuilder,
            SourceMemberCount, SourceMemberName, SourceNameBytes, SourcePayloadBytes,
            StandaloneSourceKind,
        },
    },
};
use synth_project_v2::{
    format::{FormatReadLimits, LegacyProjectVersion},
    identity::{AllocationState, ProjectNamespace},
    json::CanonicalJsonDepth,
};

fn fixture() -> (
    Arc<StandaloneSamplerCapture>,
    SamplerLibrary,
    AllocationAuthority,
) {
    let limits = CaptureLimits {
        members: SourceMemberCount::new(2),
        names: SourceNameBytes::new(100),
        payload: SourcePayloadBytes::new(1000),
        values: JsonValueCount::new(100),
        pointers: JsonPointerBytes::new(1000),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    };
    let mut export = SourceCaptureBuilder::bundle(SourceMemberCount::new(1), limits).unwrap();
    export
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            br#"{"file_type":"project","version":"1.0"}"#,
        )
        .unwrap();
    let capture = Arc::new(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            br#"{"modules":[{"type":"sampler","parameters":{}}],"connections":[]}"#,
            Arc::new(export.finish().unwrap()),
            limits,
        )
        .unwrap(),
    );
    let authority = AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes(
        [183; 16],
    )));
    let library = convert_sample_library(
        Arc::clone(capture.library_export()),
        authority.begin(),
        authority.snapshot().namespace(),
        &Catalogue::builtin().unwrap(),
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
        },
    )
    .unwrap();
    let library = prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(1),
            zones: SamplerZoneCount::new(0),
        },
    )
    .unwrap();
    (capture, library, authority)
}

#[test]
fn standalone_trace_cannot_issue_project_evidence_or_emit_a_project_report() {
    let (capture, mut library, authority) = fixture();
    let catalogue = Catalogue::builtin().unwrap();
    let scope = StandaloneSamplerGraph::prepare(
        Arc::clone(&capture),
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    let converted = scope
        .convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            catalogue
                .module(LegacyProjectVersion::V1_1, synth_core::ModuleType::Sampler)
                .unwrap(),
            &mut library.allocation,
            &authority,
        )
        .unwrap();
    assert!(converted.trace.replay.hydration().is_none());
    assert!(matches!(
        SamplerResourceEvidence::capture(&converted.trace.replay, 0),
        Err(ReportError::StandaloneCaptureRequired)
    ));
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let mut report = ReportBuilder::new_v5(
        Arc::clone(capture.library_export()),
        &native,
        &catalogue,
        ReportLimits {
            entries: ReportEntries::new(100),
            encoded_bytes: ReportBytes::new(100_000),
            native_capture_bytes: ReportBytes::new(100_000),
            native_index_values: JsonValueCount::new(10000),
            native_index_pointer_bytes: JsonPointerBytes::new(100_000),
        },
    )
    .unwrap();
    assert!(matches!(
        converted.trace.replay.emit_report(&mut report),
        Err(ReportError::StandaloneCaptureRequired)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}

#[test]
fn foreign_catalogue_revision_cannot_enter_standalone_replay() {
    let (capture, mut library, authority) = fixture();
    Arc::get_mut(&mut library.bindings).unwrap().catalogue = "0".repeat(64);
    let scope = StandaloneSamplerGraph::prepare(
        capture,
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    assert!(matches!(
        scope.convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            catalogue
                .module(LegacyProjectVersion::V1_1, synth_core::ModuleType::Sampler)
                .unwrap(),
            &mut library.allocation,
            &authority
        ),
        Err(SamplerError::LibraryContext)
    ));
}

#[test]
fn foreign_catalogue_revision_cannot_enter_standalone_graph_staging() {
    let (capture, mut library, authority) = fixture();
    Arc::get_mut(&mut library.bindings).unwrap().catalogue = "0".repeat(64);
    let catalogue = Catalogue::builtin().unwrap();
    assert!(matches!(
        crate::conversion::graph_parts::convert_standalone_patch_graphs(
            capture,
            Arc::clone(&library.bindings),
            &catalogue,
            library.allocation,
            &authority,
            crate::conversion::graph_parts::GraphSourceLimits {
                modules: crate::authoring::saved_modules::SavedModuleCount::new(10),
                connections:
                    crate::authoring::copy::legacy_modules::connections::LegacyConnectionCount::new(
                        10
                    ),
            }
        ),
        Err(
            crate::conversion::graph_parts::GraphConversionError::Sampler(
                SamplerError::LibraryContext
            )
        )
    ));
}

#[test]
fn mismatched_declared_namespace_refuses_in_the_same_batch_before_minting() {
    let (capture, mut library, authority) = fixture();
    Arc::get_mut(&mut library.bindings).unwrap().namespace =
        ProjectNamespace::from_bytes([184; 16]);
    let before = library.allocation.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        StandaloneSamplerGraph::prepare(
            capture,
            Arc::clone(&library.bindings),
            &mut library.allocation,
            &authority
        ),
        Err(SamplerError::LibraryContext)
    ));
    assert_eq!(
        library.allocation.candidate_snapshot(&authority).unwrap(),
        before
    );
}
