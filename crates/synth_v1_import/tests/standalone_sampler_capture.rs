//! Standalone syntax and a declared real V1 export remain separate source scopes.
use std::{io::Cursor, sync::Arc};
use synth_core::SampleId as SourceId;
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::{FormatReadLimits, LegacyProjectVersion},
    identity::{AllocationState, ProjectNamespace},
    json::{CanonicalJsonBytes, CanonicalJsonDepth},
};
use synth_v1_import::{
    authoring::legacy_sample_assets::{
        LegacyMetadataEntryCount, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveLimits,
    },
    conversion::{catalogue::Catalogue, sample_library::*, sampler::*, source::*},
};
const PRIMARY: &[u8]=b" {\"name\":\"Standalone\",\"version\":\"author revision\",\"modules\":[],\"connections\":[],\"unknown\":-0.000e0}\r\n";
const PROJECT: &[u8] = b" {\"file_type\":\"project\",\"version\":\"1.0\"}\r\n";
fn limits() -> CaptureLimits {
    CaptureLimits {
        members: SourceMemberCount::new(100),
        names: SourceNameBytes::new(10000),
        payload: SourcePayloadBytes::new(1_000_000),
        values: JsonValueCount::new(1000),
        pointers: JsonPointerBytes::new(100_000),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    }
}
fn name(value: &str) -> SourceMemberName {
    SourceMemberName::parse(value.into()).unwrap()
}
fn pointer(value: &str) -> JsonPointer {
    JsonPointer::parse(value.into()).unwrap()
}
fn export(entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut builder =
        SourceCaptureBuilder::bundle(SourceMemberCount::new(entries.len()), limits()).unwrap();
    for (key, bytes) in entries {
        builder.admit_member(&name(key), bytes).unwrap();
    }
    Arc::new(builder.finish().unwrap())
}
fn wave() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut bytes,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for sample in [0.25_f32, -0.5] {
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}
fn library_limits() -> LibraryLimits {
    LibraryLimits {
        waves: LibraryWaveLimits {
            wave: LegacyWaveLimits {
                source: LegacyWaveBytes::new(100000),
                pcm: LegacyPcmBytes::new(100000),
            },
            total_pcm: LegacyPcmBytes::new(100000),
            samples: LibrarySampleCount::new(100),
        },
        metadata_rows: LegacyMetadataEntryCount::new(100),
    }
}

#[test]
fn actual_standalone_and_export_bytes_ordinals_versions_and_coordinates_stay_separate() {
    let wav = wave();
    let original = export(&[
        ("samples/7.wav", &wav),
        ("project.json", PROJECT),
        ("source", b"export support"),
        ("metadata.json", b"{\"unknown\":-0.00e0}"),
    ]);
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let capture = StandaloneSamplerCapture::from_library_export(
            kind,
            PRIMARY,
            Arc::clone(&original),
            limits(),
        )
        .unwrap();
        let source = capture.source();
        let library = capture.library_export();
        assert_eq!(
            source.primary().kind(),
            ConversionSourceKind::Standalone(kind)
        );
        assert_eq!(source.primary().text().as_bytes(), PRIMARY);
        assert_eq!(source.primary().version(), LegacyProjectVersion::V1_1);
        assert_eq!(source.primary_member_name().as_str(), "source");
        assert!(!source.is_bundle());
        assert_eq!(source.members().count(), 1);
        assert!(source.member(&SourceMemberName::primary()).is_none());
        let main = source.member(&source.primary_member_name()).unwrap();
        assert_eq!(main.ordinal().get(), 0);
        assert_eq!(main.value(&pointer("/unknown")), Some("-0.000e0"));
        assert_eq!(
            main.value(&pointer("/version")),
            Some("\"author revision\"")
        );
        assert!(library.is_bundle());
        assert_eq!(library.primary_member_name().as_str(), "project");
        assert_eq!(library.primary().kind(), ConversionSourceKind::Project);
        assert_eq!(library.primary().version(), LegacyProjectVersion::V1_0);
        for member in original.members() {
            let copied = library.member(member.name()).unwrap();
            assert_eq!(copied.bytes(), member.bytes());
            assert_eq!(copied.ordinal(), member.ordinal());
            assert_eq!(copied.kind(), member.kind());
            assert_eq!(copied.digest(), member.digest());
        }
        let location = source
            .coordinate(&source.primary_member_name(), pointer("/unknown"))
            .unwrap();
        assert!(location.belongs_to(source));
        assert!(!location.belongs_to(library));
        assert!(!location.belongs_to(&original));
        assert_eq!(
            library.member(&name("source")).unwrap().kind(),
            SourceMemberKind::Blob
        );
        assert!(
            library
                .coordinate(&name("source"), pointer("/unknown"))
                .is_err()
        );
        let asset = library
            .coordinate(&name("samples/7.wav"), JsonPointer::root())
            .unwrap();
        assert!(asset.belongs_to(library));
        assert!(!asset.belongs_to(source));
        assert!(!asset.belongs_to(&original));
    }
}

#[test]
fn resource_absence_is_justified_only_in_the_declared_export() {
    let capture = StandaloneSamplerCapture::from_library_export(
        StandaloneSourceKind::Patch,
        PRIMARY,
        export(&[("project.json", PROJECT)]),
        limits(),
    )
    .unwrap();
    for member in ["metadata.json", "samples/7.wav"] {
        assert!(
            capture
                .source()
                .coordinate(&name(member), JsonPointer::root())
                .is_err()
        );
        let coordinate = capture
            .library_export()
            .coordinate(&name(member), JsonPointer::root())
            .unwrap();
        assert!(
            capture
                .library_export()
                .member(coordinate.member())
                .is_none()
        );
    }
    let plain = Arc::new(SourceCapture::plain(PROJECT, limits()).unwrap());
    assert!(matches!(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            PRIMARY,
            plain,
            limits()
        ),
        Err(CaptureError::ResourceExportRequired)
    ));
    assert!(matches!(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            PRIMARY,
            Arc::clone(capture.source()),
            limits()
        ),
        Err(CaptureError::ResourceExportRequired)
    ));
    let authority = AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes(
        [171; 16],
    )));
    assert!(matches!(
        capture_library_waves(
            Arc::clone(capture.source()),
            authority.begin(),
            library_limits().waves
        ),
        Err(LibraryConversionError::ProjectLibraryCaptureRequired)
    ));
}

#[test]
fn cumulative_re_admission_charges_both_primaries_and_all_support() {
    let primary = b"{\"modules\":[]}";
    let metadata = b"{\"x\":-0.0}";
    let original = export(&[("project.json", PROJECT), ("metadata.json", metadata)]);
    let mut exact = limits();
    exact.members = SourceMemberCount::new(3);
    exact.names = SourceNameBytes::new(
        "source".len() + "project.json".len() + "project".len() + "metadata.json".len(),
    );
    exact.payload = SourcePayloadBytes::new(primary.len() + PROJECT.len() + metadata.len());
    exact.values = JsonValueCount::new(7);
    exact.pointers = JsonPointerBytes::new(
        "/modules".len() + "/file_type".len() + "/version".len() + "/x".len(),
    );
    let capture = StandaloneSamplerCapture::from_library_export(
        StandaloneSourceKind::Patch,
        primary,
        Arc::clone(&original),
        exact,
    )
    .unwrap();
    assert_eq!(
        capture.source().members().count() + capture.library_export().members().count(),
        3
    );
    for dimension in 0..5 {
        let mut low = exact;
        match dimension {
            0 => low.members = SourceMemberCount::new(exact.members.get() - 1),
            1 => low.names = SourceNameBytes::new(exact.names.get() - 1),
            2 => low.payload = SourcePayloadBytes::new(exact.payload.get() - 1),
            3 => low.values = JsonValueCount::new(exact.values.get() - 1),
            _ => low.pointers = JsonPointerBytes::new(exact.pointers.get() - 1),
        }
        assert!(
            StandaloneSamplerCapture::from_library_export(
                StandaloneSourceKind::Patch,
                primary,
                Arc::clone(&original),
                low
            )
            .is_err(),
            "dimension {dimension}"
        );
    }
    assert_eq!(original.primary().text().as_bytes(), PROJECT);
    assert_eq!(
        original.member(&name("metadata.json")).unwrap().bytes(),
        metadata
    );
}

#[test]
fn primary_byte_depth_and_invalid_source_checks_apply_before_a_pair_is_returned() {
    let original = export(&[("project.json", PROJECT)]);
    for bad in [
        PROJECT,
        b"{\"format\":\"pertylizer-project\",\"version\":2}".as_slice(),
        b"[]",
        b"null",
        b"\xff",
    ] {
        assert!(
            StandaloneSamplerCapture::from_library_export(
                StandaloneSourceKind::Patch,
                bad,
                Arc::clone(&original),
                limits()
            )
            .is_err()
        );
    }
    let mut low = limits();
    low.primary.json.bytes = CanonicalJsonBytes::new(1);
    assert!(matches!(
        SourceDocument::decode_standalone_bytes(
            b"\xff\xff",
            StandaloneSourceKind::Patch,
            SourceLimits {
                envelope: low.primary,
                values: low.values,
                pointer_bytes: low.pointers
            }
        ),
        Err(SourceError::Bytes)
    ));
    assert!(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            PRIMARY,
            Arc::clone(&original),
            low
        )
        .is_err()
    );
    low = limits();
    low.primary.json.bytes = CanonicalJsonBytes::new(b"{}".len());
    assert!(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            b"{}",
            Arc::clone(&original),
            low
        )
        .is_err(),
        "export primary has its own byte limit"
    );
    low = limits();
    low.depth = CanonicalJsonDepth::try_from(1).unwrap();
    assert!(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            b"{\"modules\":[{}]}",
            original,
            low
        )
        .is_err()
    );
    let deep = export(&[("project.json", PROJECT), ("metadata.json", b"{\"x\":{}}")]);
    assert!(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            b"{}",
            deep,
            low
        )
        .is_err(),
        "supporting JSON shares depth admission"
    );
}

#[test]
fn real_wave_metadata_and_map_staging_use_only_the_export_capture() {
    let wav = wave();
    let metadata = br#"{"samples":[{"id":7,"name":"Declared library asset","sample_rate":48000,"channels":1,"frame_count":2,"root_note":64,"loop_region":null,"crop":null}]}"#;
    let original = export(&[
        ("project.json", PROJECT),
        ("metadata.json", metadata),
        ("samples/7.wav", &wav),
    ]);
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let capture = StandaloneSamplerCapture::from_library_export(
            kind,
            PRIMARY,
            Arc::clone(&original),
            limits(),
        )
        .unwrap();
        let authority = AllocationAuthority::open(AllocationState::new(
            ProjectNamespace::from_bytes([172; 16]),
        ));
        let converted = convert_sample_library(
            Arc::clone(capture.library_export()),
            authority.begin(),
            authority.snapshot().namespace(),
            &Catalogue::builtin().unwrap(),
            library_limits(),
        )
        .unwrap();
        assert_eq!(converted.sampling.samples().len(), 1);
        assert_eq!(
            converted.sampling.samples()[0].name(),
            "Declared library asset"
        );
        assert_eq!(
            converted.source_metadata.status(),
            SourceMetadataStatus::Accepted
        );
        let prepared = prepare_sampler_resources(
            converted,
            SamplerResourceLimits {
                maps: SamplerMapCount::new(2),
                zones: SamplerZoneCount::new(1),
            },
        )
        .unwrap();
        let SamplerResourceResolution::Retained(resource) = prepared
            .bindings
            .resolve(capture.library_export(), SourceId::new(7))
            .unwrap()
        else {
            panic!("retained real wave")
        };
        assert_eq!(resource.native_root().unwrap().as_u8(), 64);
        assert_eq!(prepared.sampling.maps().len(), 2);
        prepared
            .bindings
            .verify_sampling(&prepared.sampling)
            .unwrap();
        assert!(
            prepared
                .bindings
                .resolve(capture.source(), SourceId::new(7))
                .is_err()
        );
        assert!(
            prepared
                .bindings
                .resolve(&original, SourceId::new(7))
                .is_err()
        );
        assert!(matches!(
            prepared
                .bindings
                .resolve(capture.library_export(), SourceId::new(8))
                .unwrap(),
            SamplerResourceResolution::Undeclared
        ));
    }
}

#[test]
fn export_aliases_stay_ambiguous_and_never_select_a_payload() {
    let a = wave();
    let b = wave();
    let original = export(&[
        ("samples/7.wav", &a),
        ("project.json", PROJECT),
        ("samples/+7.wav", &b),
    ]);
    let capture = StandaloneSamplerCapture::from_library_export(
        StandaloneSourceKind::Patch,
        PRIMARY,
        original,
        limits(),
    )
    .unwrap();
    assert!(
        capture
            .library_export()
            .wave_member(SourceId::new(7))
            .is_err()
    );
    let authority = AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes(
        [173; 16],
    )));
    let stage = capture_library_waves(
        Arc::clone(capture.library_export()),
        authority.begin(),
        library_limits().waves,
    )
    .unwrap();
    assert!(stage.seeds.is_empty());
    assert_eq!(stage.attempted_pcm.get(), 0);
    assert_eq!(stage.omissions.len(), 2);
    assert!(matches!(
        stage
            .bindings
            .resolve(capture.library_export(), SourceId::new(7))
            .unwrap(),
        LibrarySampleResolution::Omitted
    ));
    assert_eq!(
        capture
            .library_export()
            .member(&name("samples/7.wav"))
            .unwrap()
            .bytes(),
        a
    );
    assert_eq!(
        capture
            .library_export()
            .member(&name("samples/+7.wav"))
            .unwrap()
            .bytes(),
        b
    );
}
