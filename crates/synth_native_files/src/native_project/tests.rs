use super::*;
use crate::native_test_support::sample_fixture;
use std::{fs, io::Cursor, path::Path};
use synth_project_v2::{
    archive,
    authoring::{
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
        revision::OpenInstanceCount,
    },
    format::{ByteLength, FormatReadLimits},
    snapshot_storage::SnapshotStorageBytes,
};

fn limits() -> NativeFileLimits {
    NativeFileLimits {
        archive: ArchiveLimits::DEFAULT,
        application: ApplicationLimits {
            operations: OperationCount::new(8),
            document_bytes: DocumentByteCount::new(1_000_000),
            history_units: HistoryUnitCount::new(8),
            history_bytes: HistoryByteCount::new(128 * 1024 * 1024),
            restoration_bytes: HistoryByteCount::new(128 * 1024 * 1024),
            retained_asset_bytes: RetainedAssetByteCount::new(32 * 1024 * 1024),
            preparation_bytes: PreparationByteCount::new(128 * 1024 * 1024),
            copy_entities: CopyEntityCount::new(4096),
            copy_choices: CopyChoiceCount::new(4096),
        },
        saves: SaveLimits {
            sessions: SaveSessionCount::new(4),
            queued_per_session: SaveQueueCount::new(1),
            recovery_slots: RecoverySlotCount::new(0),
            recovery_inspections: RecoverySlotCount::new(0),
            storage: SnapshotStorageBytes::new(128 * 1024 * 1024),
            capture_storage: SnapshotStorageBytes::new(128 * 1024 * 1024),
            receipt_storage: SnapshotStorageBytes::new(1_000_000),
        },
        opens: FileOpenLimits {
            instances: OpenInstanceCount::new(32),
            pending: PendingProjectOpenCount::new(0),
            captured_namespaces: CapturedNamespaceCount::new(4),
        },
    }
}
fn recovery_root(dir: &tempfile::TempDir) -> NativeRecoveryRoot {
    NativeRecoveryRoot::new(dir.path().join("native-recovery")).unwrap()
}
fn path(path: &Path) -> SavePath {
    SavePath::try_from(path.to_path_buf()).unwrap()
}
fn seed(path: &Path) {
    let (candidate, assets) = sample_fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    let mut output = Cursor::new(Vec::new());
    archive::encode(
        &mut output,
        &document,
        &assets,
        synth_project_v2::format::PublicationId::from([7; 32]),
        ArchiveLimits::DEFAULT,
    )
    .unwrap();
    fs::write(path, output.into_inner()).unwrap();
}
#[cfg(any(unix, windows))]
fn edit_pitch(service: &mut NativeProjectFiles, id: &NativeDocumentId) -> ExpectedRevision {
    let snapshot = service.snapshot(id).unwrap();
    let pattern = &snapshot.document().data().patterns[0];
    let expected = snapshot.revision().expected();
    let result = service
        .edit(
            id,
            expected,
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern: pattern.id,
                note: pattern.note_order[0],
                pitch: synth_core_v2::MidiNote::new(61).unwrap(),
            }),
        )
        .unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    expected
}

#[test]
#[cfg(unix)]
fn native_save_round_trips_real_pcm_and_retains_the_exact_opened_path() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("unusual.native");
    seed(&source);
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let id = service.open(path(&source)).unwrap();
    let old = edit_pitch(&mut service, &id);
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Dirty);
    assert!(service.save(&id, old, SaveIntent::Save).is_err());
    let snapshot = service.snapshot(&id).unwrap();
    let receipt = service
        .save(&id, snapshot.revision().expected(), SaveIntent::Save)
        .unwrap();
    assert!(receipt.cleanup.is_empty());
    assert_eq!(receipt.destination.unwrap().as_path(), source);
    assert_eq!(service.active_path(&id).unwrap().unwrap().as_path(), source);
    assert!(!dir.path().join("unusual.native.ptz.zip").exists());
    let archive::DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(
        &mut fs::File::open(&source).unwrap(),
        ArchiveLimits::DEFAULT,
    )
    .unwrap()
    else {
        panic!("native archive expected")
    };
    assert_eq!(*document, *snapshot.document());
    for asset in snapshot.assets().iter() {
        assert_eq!(
            assets.get(asset.id(), asset.encoding()).unwrap().bytes(),
            asset.bytes()
        );
    }
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Clean);
    let closed = service.close(&id, CloseDisposition::Clean).unwrap();
    assert!(closed.cleanup.is_empty() && closed.warning.is_none());
    assert!(service.snapshot(&id).is_err());
}

#[test]
#[cfg(any(unix, windows))]
fn failed_open_foreign_handle_and_refused_close_preserve_the_dirty_incumbent() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    seed(&source);
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let id = service.open(path(&source)).unwrap();
    let previous = edit_pitch(&mut service, &id);
    let before = service.snapshot(&id).unwrap();
    assert_ne!(before.revision().expected(), previous);
    let bad = dir.path().join("corrupt.ptz.zip");
    fs::write(&bad, b"PKbroken").unwrap();
    assert!(matches!(
        service.open(path(&bad)),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::Archive(archive::ArchiveError::Structure(
                _
            )))
        )))
    ));
    assert!(matches!(
        service.open(path(dir.path())),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::NonRegular(_))
        )))
    ));

    assert!(service.close(&id, CloseDisposition::Clean).is_err());
    let mut foreign = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    assert!(foreign.close(&id, CloseDisposition::Discard).is_err());
    assert_eq!(service.snapshot(&id).unwrap().revision(), before.revision());
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Dirty);
    assert_eq!(service.active_path(&id).unwrap().unwrap().as_path(), source);
    let closed = service.close(&id, CloseDisposition::Discard).unwrap();
    assert!(closed.warning.is_none() && closed.cleanup.is_empty());
}

#[test]
fn legacy_input_is_never_admitted_as_a_saved_native_document() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("legacy.ptz.zip");
    let original = br#"{"file_type":"project","version":"1.0","song":{}}"#;
    fs::write(&input, original).unwrap();
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    assert!(matches!(
        service.open(path(&input)),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::ImportRequired)
        )))
    ));
    assert_eq!(fs::read(input).unwrap(), original);
    let first = service.create().unwrap();
    let second = service.create().unwrap();
    assert_ne!(first, second);
    assert_eq!(service.observe(&first).unwrap().dirty, DirtyState::Unsaved);
    let expected = service.snapshot(&first).unwrap().revision().expected();
    assert!(matches!(
        service.save(&first, expected, SaveIntent::Autosave),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::RecoveryUnavailable
        )))
    ));
}

#[test]
#[cfg(unix)]
fn failed_encoding_preserves_existing_bytes_and_unsaved_marker() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("target.ptz.zip");
    fs::write(&output, b"last good contents").unwrap();
    let mut grants = limits();
    grants.archive = ArchiveLimits::new(
        FormatReadLimits::DEFAULT,
        ByteLength::new(1_000_000),
        ByteLength::new(1),
    );
    let mut service = NativeProjectFiles::new(grants, recovery_root(&dir)).unwrap();
    let id = service.create().unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    assert!(
        service
            .save(&id, expected, SaveIntent::SaveAs(path(&output)))
            .is_err()
    );
    assert_eq!(fs::read(&output).unwrap(), b"last good contents");
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Unsaved);
    assert!(service.active_path(&id).unwrap().is_none());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
#[cfg(unix)]
fn export_and_save_as_normalize_explicit_names_and_refuse_live_hardlink_aliases() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    seed(&source);
    let alias = dir.path().join("alias.ptz.zip");
    fs::hard_link(&source, &alias).unwrap();
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let id = service.open(path(&source)).unwrap();
    assert!(service.open(path(&alias)).is_err());
    let expected = service.snapshot(&id).unwrap().revision().expected();
    assert!(
        service
            .save(&id, expected, SaveIntent::ExportCopy(path(&alias)))
            .is_err()
    );
    let copy = dir.path().join("copy");
    let exported = service
        .save(
            &id,
            expected,
            SaveIntent::ExportCopy(native_destination(path(&copy)).unwrap()),
        )
        .unwrap();
    assert_eq!(
        exported.destination.unwrap().as_path(),
        dir.path().join("copy.ptz.zip")
    );
    assert_eq!(service.active_path(&id).unwrap().unwrap().as_path(), source);
    let saved = service
        .save(
            &id,
            expected,
            SaveIntent::SaveAs(native_destination(path(&dir.path().join("renamed"))).unwrap()),
        )
        .unwrap();
    assert_eq!(
        saved.destination.unwrap().as_path(),
        dir.path().join("renamed.ptz.zip")
    );
    assert_eq!(
        service.active_path(&id).unwrap().unwrap().as_path(),
        dir.path().join("renamed.ptz.zip")
    );
}

#[test]
fn explicit_naming_preserves_case_and_save_never_retargets_unconfirmed_paths() {
    let dir = tempfile::tempdir().unwrap();
    let uppercase = dir.path().join("Song.PTZ.ZIP");
    assert_eq!(
        native_destination(path(&uppercase)).unwrap().as_path(),
        uppercase
    );
    let raw = dir.path().join("song");
    let appended = dir.path().join("song.ptz.zip");
    fs::write(&appended, b"unconfirmed existing file").unwrap();
    assert_eq!(native_destination(path(&raw)).unwrap().as_path(), appended);
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let id = service.create().unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    for intent in [
        SaveIntent::SaveAs(path(&raw)),
        SaveIntent::ExportCopy(path(&raw)),
    ] {
        assert!(matches!(
            service.save(&id, expected, intent),
            Err(NativeServiceError::NativeExtensionRequired)
        ));
    }
    assert_eq!(fs::read(appended).unwrap(), b"unconfirmed existing file");
    assert!(!raw.exists());
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Unsaved);
    #[cfg(unix)]
    {
        let receipt = service
            .save(&id, expected, SaveIntent::SaveAs(path(&uppercase)))
            .unwrap();
        assert_eq!(receipt.destination.unwrap().as_path(), uppercase);
        assert!(uppercase.is_file());
        assert!(!dir.path().join("Song.PTZ.ZIP.ptz.zip").exists());
    }
}

#[test]
fn resource_limited_open_retains_existing_document_and_source_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    seed(&source);
    let original = fs::read(&source).unwrap();
    let mut grants = limits();
    grants.archive = ArchiveLimits::new(
        FormatReadLimits::DEFAULT,
        ByteLength::new(1_000_000),
        ByteLength::new(1),
    );
    let mut service = NativeProjectFiles::new(grants, recovery_root(&dir)).unwrap();
    let incumbent = service.create().unwrap();
    let before = service.snapshot(&incumbent).unwrap();
    assert!(matches!(
        service.open(path(&source)),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::Archive(archive::ArchiveError::InputLimit))
        )))
    ));
    assert_eq!(
        service.snapshot(&incumbent).unwrap().revision(),
        before.revision()
    );
    assert_eq!(
        service.observe(&incumbent).unwrap().dirty,
        DirtyState::Unsaved
    );
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
#[cfg(unix)]
fn symlink_input_is_refused_before_a_saved_marker_can_be_created() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    let alias = dir.path().join("link.ptz.zip");
    seed(&source);
    std::os::unix::fs::symlink(&source, &alias).unwrap();
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    assert!(matches!(
        service.open(path(&alias)),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::NonRegular(_))
        )))
    ));
    assert!(service.open(path(&source)).is_ok());
}

#[test]
#[cfg(unix)]
fn replaced_but_unsynced_file_invalidates_saved_marker_and_retains_dirty_document() {
    for edited in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.ptz.zip");
        seed(&source);
        let original = fs::read(&source).unwrap();
        let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
        backend.sync_directory = |_| Err(std::io::Error::other("injected directory sync failure"));
        let mut service = NativeProjectFiles::from_backend(limits(), backend).unwrap();
        let id = service.open(path(&source)).unwrap();
        let before = service.observe(&id).unwrap();
        if edited {
            let previous = edit_pitch(&mut service, &id);
            assert_ne!(
                previous,
                service.snapshot(&id).unwrap().revision().expected()
            );
        }
        let snapshot = service.snapshot(&id).unwrap();
        let Err(NativeServiceError::Publication(failure)) =
            service.save(&id, snapshot.revision().expected(), SaveIntent::Save)
        else {
            panic!("post-replacement publication failure expected");
        };
        assert!(matches!(
            failure.cause,
            SaveError::ReplacedWithoutDurability { .. }
        ));
        if edited {
            assert_ne!(fs::read(&source).unwrap(), original);
        } else {
            assert_eq!(before.dirty, DirtyState::Clean);
        }
        let archive::DecodedArchive::Native { document, .. } = archive::decode(
            &mut fs::File::open(&source).unwrap(),
            ArchiveLimits::DEFAULT,
        )
        .unwrap() else {
            panic!("replacement must contain a complete native archive");
        };
        assert_eq!(*document, *snapshot.document());
        let after = service.observe(&id).unwrap();
        assert!(before.saved_publication.is_some());
        assert_eq!(after.saved_publication, None);
        assert_eq!(after.recovery_base_publication, before.saved_publication);
        assert_eq!(after.saved_revision, before.saved_revision);
        assert_eq!(after.saved_state, before.saved_state);
        assert_eq!(
            after.saved_marker_validity,
            SavedMarkerValidity::Invalidated
        );
        assert_eq!(after.dirty, DirtyState::Dirty);
        assert!(service.close(&id, CloseDisposition::Clean).is_err());
        assert_eq!(
            service.snapshot(&id).unwrap().revision(),
            snapshot.revision()
        );
        assert_eq!(service.active_path(&id).unwrap().unwrap().as_path(), source);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

#[test]
#[cfg(any(unix, windows))]
fn distinct_existing_documents_open_but_hardlink_aliases_are_owned() {
    let dir = tempfile::tempdir().unwrap();
    let first_path = dir.path().join("first.ptz.zip");
    let second_path = dir.path().join("second.ptz.zip");
    let alias = dir.path().join("alias.ptz.zip");
    seed(&first_path);
    seed(&second_path);
    fs::hard_link(&first_path, &alias).unwrap();
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let first = service.open(path(&first_path)).unwrap();
    let second = service.open(path(&second_path)).unwrap();
    assert_ne!(first, second);
    assert!(matches!(
        service.open(path(&alias)),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::DestinationOwned
        )))
    ));
    let expected = service.snapshot(&second).unwrap().revision().expected();
    assert!(matches!(
        service.save(&second, expected, SaveIntent::SaveAs(path(&alias))),
        Err(NativeServiceError::Publication(failure)) if matches!(failure.cause, SaveError::DestinationOwned)
    ));
    assert!(matches!(
        service.save(&second, expected, SaveIntent::ExportCopy(path(&alias))),
        Err(NativeServiceError::Publication(failure)) if matches!(failure.cause, SaveError::ActiveExportDestination)
    ));
    assert_eq!(service.observe(&first).unwrap().dirty, DirtyState::Clean);
    assert_eq!(service.observe(&second).unwrap().dirty, DirtyState::Clean);
}

#[test]
#[cfg(any(unix, windows))]
fn destination_resolution_errors_refuse_publication() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    seed(&source);
    let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
    let missing_parent = dir.path().join("absent").join("target.ptz.zip");
    assert!(matches!(
        backend.same_destination(&path(&source), &path(&missing_parent)),
        Err(NativeFileError::Io(_))
    ));
}

#[test]
#[cfg(any(unix, windows))]
fn externally_deleted_active_file_keeps_ambiguous_new_destinations_reserved() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Source.ptz.zip");
    let alias = dir.path().join("SOURCE.ptz.zip");
    seed(&source);
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let first = service.open(path(&source)).unwrap();
    let second = service.create().unwrap();
    let before = service.snapshot(&first).unwrap();
    fs::remove_file(&source).unwrap();
    let expected = service.snapshot(&second).unwrap().revision().expected();
    assert!(
        matches!(service.save(&second, expected, SaveIntent::SaveAs(path(&alias))), Err(NativeServiceError::Publication(failure)) if matches!(failure.cause, SaveError::Backend(NativeFileError::AliasIdentityUnavailable)))
    );
    assert!(!alias.exists());
    assert_eq!(
        service.snapshot(&first).unwrap().revision(),
        before.revision()
    );
    assert_eq!(
        service.active_path(&first).unwrap().unwrap().as_path(),
        source
    );
    assert_eq!(service.observe(&second).unwrap().dirty, DirtyState::Unsaved);
    let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
    // An exact-path retry remains identifiable, even when absent.
    assert!(
        backend
            .same_destination(&path(&source), &path(&source))
            .unwrap()
    );
}

#[cfg(unix)]
fn file_publication(path: &Path) -> synth_project_v2::format::PublicationId {
    let archive::DecodedArchive::Native { publication, .. } =
        archive::decode(&mut fs::File::open(path).unwrap(), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("native publication expected")
    };
    publication
}

#[test]
#[cfg(unix)]
fn portable_copy_writes_selected_provenance_and_leaves_the_original_session_untouched() {
    use synth_project_v2::sampling::{
        ProvenanceRedaction, SampleAsset, SampleOrigin, SampleSource, SamplingData,
        SourceProvenancePolicy,
    };
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("original.ptz.zip");
    let (mut candidate, assets) = sample_fixture::fixture();
    let original = &candidate.sampling.samples()[0];
    let id = original.id();
    let sample = SampleAsset::new(
        id,
        original.name().into(),
        original.description().into(),
        original.pcm(),
        original.defaults(),
        SampleSource::new(
            SampleOrigin::Imported {
                path_hint: Some("/private/recording.wav".into()),
            },
            None,
        ),
    );
    candidate.sampling =
        SamplingData::new(vec![sample], candidate.sampling.maps().to_vec()).unwrap();
    let document = candidate.validate(&assets).unwrap();
    let mut output = Cursor::new(Vec::new());
    archive::encode(
        &mut output,
        &document,
        &assets,
        synth_project_v2::format::PublicationId::from([9; 32]),
        ArchiveLimits::DEFAULT,
    )
    .unwrap();
    fs::write(&source, output.get_ref()).unwrap();
    let mut files = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let session = files.open(path(&source)).unwrap();
    let expected = files.snapshot(&session).unwrap().revision().expected();
    for policy in [
        SourceProvenancePolicy::Preserve,
        SourceProvenancePolicy::Redact,
    ] {
        let copy = dir.path().join("export.ptz.zip");
        let receipt = files
            .save(
                &session,
                expected,
                SaveIntent::ExportPortable(path(&copy), policy),
            )
            .unwrap();
        assert_eq!(receipt.kind, SavePublicationKind::Portable(policy));
        let copy = files.open(path(&copy)).unwrap();
        let exported = files.snapshot(&copy).unwrap();
        match policy {
            SourceProvenancePolicy::Preserve => {
                assert!(receipt.redactions.is_empty());
                assert_eq!(exported.document(), &document);
            }
            SourceProvenancePolicy::Redact => {
                assert_eq!(
                    receipt.redactions,
                    [ProvenanceRedaction::ImportedPathHint { sample: id }]
                );
                assert_eq!(
                    exported.document().data().sampling.samples()[0]
                        .source()
                        .origin(),
                    &SampleOrigin::Imported { path_hint: None }
                );
            }
        }
        let _closure = files.close(&copy, CloseDisposition::Clean).unwrap();
    }
    assert_eq!(fs::read(source).unwrap(), output.into_inner());
    assert_eq!(files.snapshot(&session).unwrap().document(), &document);
    assert_eq!(files.observe(&session).unwrap().dirty, DirtyState::Clean);
}

#[test]
#[cfg(unix)]
fn repeated_manual_writes_mint_witnesses_without_changing_authored_content() {
    use synth_project_v2::format::SemanticProjectDigest;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    seed(&source);
    let original = file_publication(&source);
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let id = service.open(path(&source)).unwrap();
    assert_eq!(
        service.observe(&id).unwrap().saved_publication,
        Some(original)
    );
    assert_eq!(
        service.observe(&id).unwrap().recovery_base_publication,
        Some(original)
    );
    let snapshot = service.snapshot(&id).unwrap();
    let expected = snapshot.revision().expected();
    let digest = SemanticProjectDigest::of(snapshot.document()).unwrap();
    let first = service
        .save(&id, expected, SaveIntent::Save)
        .unwrap()
        .publication
        .unwrap();
    let first_bytes = fs::read(&source).unwrap();
    let second = service
        .save(&id, expected, SaveIntent::Save)
        .unwrap()
        .publication
        .unwrap();
    assert_ne!(first, original);
    assert_ne!(first, second);
    assert_ne!(first_bytes, fs::read(&source).unwrap());
    assert_eq!(file_publication(&source), second);
    assert_eq!(
        service.observe(&id).unwrap().saved_publication,
        Some(second)
    );
    assert_eq!(
        service.observe(&id).unwrap().recovery_base_publication,
        Some(second)
    );
    assert_eq!(
        SemanticProjectDigest::of(service.snapshot(&id).unwrap().document()).unwrap(),
        digest
    );
    let copy = dir.path().join("copy.ptz.zip");
    let exported = service
        .save(&id, expected, SaveIntent::ExportCopy(path(&copy)))
        .unwrap()
        .publication
        .unwrap();
    assert_ne!(exported, second);
    assert_eq!(file_publication(&copy), exported);
    assert_eq!(
        service.observe(&id).unwrap().saved_publication,
        Some(second)
    );
    assert_eq!(
        service.observe(&id).unwrap().recovery_base_publication,
        Some(second)
    );
    let renamed = dir.path().join("renamed.ptz.zip");
    let saved_as = service
        .save(&id, expected, SaveIntent::SaveAs(path(&renamed)))
        .unwrap()
        .publication
        .unwrap();
    assert_ne!(saved_as, exported);
    assert_eq!(file_publication(&source), second);
    assert_eq!(file_publication(&renamed), saved_as);
    assert_eq!(
        service.observe(&id).unwrap().saved_publication,
        Some(saved_as)
    );
    assert_eq!(
        service.observe(&id).unwrap().recovery_base_publication,
        Some(saved_as)
    );
    let mut reopened = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let reopened_id = reopened.open(path(&renamed)).unwrap();
    assert_eq!(
        reopened.observe(&reopened_id).unwrap().saved_publication,
        Some(saved_as)
    );
}

#[test]
#[cfg(unix)]
fn entropy_refusal_preserves_every_destination_and_existing_witness() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.ptz.zip");
    let target = dir.path().join("target.ptz.zip");
    seed(&source);
    fs::write(&target, b"previous target").unwrap();
    let original = fs::read(&source).unwrap();
    let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
    backend.generate_publication = || {
        Err(synth_project_v2::format::PublicationError::Entropy(
            getrandom::Error::UNSUPPORTED,
        ))
    };
    let mut service = NativeProjectFiles::from_backend(limits(), backend).unwrap();
    let id = service.open(path(&source)).unwrap();
    let before = service.observe(&id).unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    for intent in [
        SaveIntent::Save,
        SaveIntent::SaveAs(path(&target)),
        SaveIntent::ExportCopy(path(&target)),
    ] {
        let Err(NativeServiceError::Publication(failure)) = service.save(&id, expected, intent)
        else {
            panic!("entropy must refuse before replacement")
        };
        assert!(matches!(
            failure.cause,
            SaveError::Backend(NativeFileError::Publication(
                synth_project_v2::format::PublicationError::Entropy(_)
            ))
        ));
        assert_eq!(
            service.observe(&id).unwrap().saved_publication,
            before.saved_publication
        );
        assert_eq!(
            service.observe(&id).unwrap().saved_marker_validity,
            SavedMarkerValidity::Current
        );
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&target).unwrap(), b"previous target");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}

#[test]
#[cfg(unix)]
fn uncertain_distinct_destination_never_invalidates_the_incumbent_source_witness() {
    for export in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.ptz.zip");
        let target = dir.path().join("target.ptz.zip");
        seed(&source);
        fs::write(&target, b"previous target").unwrap();
        let original = fs::read(&source).unwrap();
        let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
        backend.sync_directory = |_| Err(std::io::Error::other("directory sync failed"));
        let mut service = NativeProjectFiles::from_backend(limits(), backend).unwrap();
        let id = service.open(path(&source)).unwrap();
        let before = service.observe(&id).unwrap();
        let expected = service.snapshot(&id).unwrap().revision().expected();
        let intent = if export {
            SaveIntent::ExportCopy(path(&target))
        } else {
            SaveIntent::SaveAs(path(&target))
        };
        let Err(NativeServiceError::Publication(failure)) = service.save(&id, expected, intent)
        else {
            panic!("post-replacement failure expected")
        };
        assert!(matches!(
            failure.cause,
            SaveError::ReplacedWithoutDurability { .. }
        ));
        assert_ne!(Some(file_publication(&target)), before.saved_publication);
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(service.active_path(&id).unwrap().unwrap().as_path(), source);
        let after = service.observe(&id).unwrap();
        assert_eq!(after.saved_publication, before.saved_publication);
        assert_eq!(after.recovery_base_publication, before.saved_publication);
        assert_eq!(after.saved_marker_validity, SavedMarkerValidity::Current);
        assert_eq!(after.dirty, DirtyState::Clean);
    }
}

#[test]
fn native_v2_archive_is_explicitly_refused_without_changing_an_open_document() {
    use std::io::Write;
    use synth_project_v2::format::{PublicationId, encode_envelope};
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("old.ptz.zip");
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let id = service.create().unwrap();
    let snapshot = service.snapshot(&id).unwrap();
    let encoded = encode_envelope(
        snapshot.document(),
        snapshot.assets(),
        PublicationId::from([7; 32]),
        FormatReadLimits::DEFAULT,
    )
    .unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    old["version"] = serde_json::json!(2);
    old.as_object_mut().unwrap().remove("publication");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "project.json",
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated),
    )
    .unwrap();
    zip.write_all(old.to_string().as_bytes()).unwrap();
    fs::write(&input, zip.finish().unwrap().into_inner()).unwrap();
    assert!(
        matches!(service.open(path(&input)), Err(NativeServiceError::Authority(FileOpenError::File(SaveError::Backend(NativeFileError::Archive(archive::ArchiveError::Format(synth_project_v2::format::FormatError::Unsupported { version, .. })))))) if version == "2")
    );
    assert_eq!(
        service.snapshot(&id).unwrap().revision(),
        snapshot.revision()
    );
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Unsaved);
    assert_eq!(service.observe(&id).unwrap().saved_publication, None);
}

#[test]
fn reserved_recovery_root_refuses_native_open_save_and_export_even_when_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("native-recovery");
    fs::create_dir(&cache).unwrap();
    let capture = cache.join("capture.ptz.zip");
    seed(&capture);
    let before = fs::read(&capture).unwrap();
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    assert!(matches!(
        service.open(path(&capture)),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::RecoveryRoot(RecoveryRootError::Reserved(
                _
            )))
        )))
    ));
    let id = service.create().unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    for intent in [
        SaveIntent::SaveAs(path(&capture)),
        SaveIntent::ExportCopy(path(&capture)),
        SaveIntent::SaveAs(path(&cache.join("new.ptz.zip"))),
    ] {
        assert!(
            matches!(service.save(&id, expected, intent), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::Backend(NativeFileError::RecoveryRoot(RecoveryRootError::Reserved(_)))))
        );
    }
    assert_eq!(fs::read(&capture).unwrap(), before);
    assert!(!cache.join("new.ptz.zip").exists());
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Unsaved);
}

#[test]
#[cfg(unix)]
fn reserved_root_policy_resolves_parent_aliases_and_does_not_create_a_cache() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("native-recovery");
    let mut service = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    assert!(!cache.exists());
    let id = service.create().unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    let normal = dir.path().join("normal.ptz.zip");
    let _saved = service
        .save(&id, expected, SaveIntent::SaveAs(path(&normal)))
        .unwrap();
    assert!(!cache.exists());
    fs::create_dir(&cache).unwrap();
    let alias = dir.path().join("cache-alias");
    std::os::unix::fs::symlink(&cache, &alias).unwrap();
    let capture = cache.join("capture.ptz.zip");
    seed(&capture);
    assert!(matches!(
        service.open(path(&alias.join("capture.ptz.zip"))),
        Err(NativeServiceError::Authority(FileOpenError::File(
            SaveError::Backend(NativeFileError::RecoveryRoot(RecoveryRootError::Reserved(
                _
            )))
        )))
    ));
    assert!(
        matches!(service.save(&id, expected, SaveIntent::ExportCopy(path(&alias.join("export.ptz.zip")))), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::Backend(NativeFileError::RecoveryRoot(RecoveryRootError::Reserved(_)))))
    );
    assert!(!cache.join("export.ptz.zip").exists());
    assert_eq!(service.active_path(&id).unwrap().unwrap().as_path(), normal);
}

#[test]
#[cfg(unix)]
fn save_cannot_obstruct_an_uncreated_recovery_root_with_a_file_at_its_ancestor() {
    let dir = tempfile::tempdir().unwrap();
    let ancestor = dir.path().join("ancestor.ptz.zip");
    let cache = ancestor.join("native-recovery");
    let root = NativeRecoveryRoot::new(cache).unwrap();
    let mut service = NativeProjectFiles::new(limits(), root).unwrap();
    let id = service.create().unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    assert!(
        matches!(service.save(&id, expected, SaveIntent::SaveAs(path(&ancestor))), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::Backend(NativeFileError::RecoveryRoot(RecoveryRootError::Reserved(_)))))
    );
    assert!(!ancestor.exists());
    let variant = dir.path().join("ANCESTOR.ptz.zip");
    assert!(
        matches!(service.save(&id, expected, SaveIntent::SaveAs(path(&variant))), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::Backend(NativeFileError::RecoveryRoot(RecoveryRootError::Reserved(_)))))
    );
    assert!(!variant.exists());
    let ordinary = dir.path().join("ordinary.ptz.zip");
    let _saved = service
        .save(&id, expected, SaveIntent::SaveAs(path(&ordinary)))
        .unwrap();
    assert!(ordinary.exists());
    assert!(!ancestor.exists());
}

#[test]
#[cfg(unix)]
fn new_unicode_filenames_do_not_alias_existing_cache_or_music_directories() {
    let dir = tempfile::tempdir().unwrap();
    let cache_parent = dir.path().join(".cache");
    let music = dir.path().join("Låtar");
    fs::create_dir(&cache_parent).unwrap();
    fs::create_dir(&music).unwrap();
    let root = NativeRecoveryRoot::new(cache_parent.join("native-recovery")).unwrap();
    let mut service = NativeProjectFiles::new(limits(), root).unwrap();
    let id = service.create().unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    for file in [dir.path().join("Låt.ptz.zip"), music.join("Ny låt.ptz.zip")] {
        let _saved = service
            .save(&id, expected, SaveIntent::SaveAs(path(&file)))
            .unwrap();
        assert!(file.is_file());
    }
    assert!(!cache_parent.join("native-recovery").exists());
}

#[test]
fn explicit_v1_import_preserves_incumbent_and_binds_report_to_fresh_unsaved_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let incumbent = files.create().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/v2-reference/projects/subtractive-voice.ptz");
    let source = path(&source);
    let catalogue = Arc::new(Catalogue::builtin().unwrap());
    let mut denied = project_import_limits();
    denied.report.entries = synth_v1_import::conversion::report::ReportEntries::new(0);
    let instances_before = files.root.registered_instance_count();
    let sessions_before = files.documents.iter().flatten().count();
    assert!(matches!(
        files.import_v1(
            &source,
            ImportFileLimits::default(),
            catalogue.clone(),
            denied
        ),
        Err(NativeServiceError::Conversion(_))
    ));
    assert_eq!(files.root.registered_instance_count(), instances_before);
    assert_eq!(files.documents.iter().flatten().count(), sessions_before);
    assert!(files.import_report(&incumbent).unwrap().is_none());
    let imported = files
        .import_v1(
            &source,
            ImportFileLimits::default(),
            catalogue,
            project_import_limits(),
        )
        .unwrap();
    assert_ne!(incumbent, imported);
    assert_eq!(files.observe(&imported).unwrap().dirty, DirtyState::Unsaved);
    assert!(files.active_path(&imported).unwrap().is_none());
    let report = files.import_report(&imported).unwrap().unwrap();
    assert!(report.capture().is_some());
    report
        .verify_candidate(files.snapshot(&imported).unwrap().document())
        .unwrap();
    #[cfg(unix)]
    {
        let expected = report.export_json().as_bytes().to_vec();
        let exported = dir.path().join("conversion-report.json");
        files
            .export_import_report(&imported, &path(&exported))
            .unwrap();
        assert_eq!(fs::read(exported).unwrap(), expected);
        assert!(matches!(
            files.export_import_report(&incumbent, &source),
            Err(NativeServiceError::ProtectedImportSource(_))
        ));
        assert_eq!(files.observe(&imported).unwrap().dirty, DirtyState::Unsaved);
    }
    assert!(files.import_report(&incumbent).unwrap().is_none());
}

#[test]
#[cfg(unix)]
fn every_live_session_respects_import_source_path_and_retained_inode() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("import.ptz.zip");
    let alias = dir.path().join("alias.ptz.zip");
    let bytes = include_bytes!("../../../../corpus/v2-reference/projects/subtractive-voice.ptz");
    fs::write(&source, bytes).unwrap();
    fs::hard_link(&source, &alias).unwrap();
    let mut files = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let imported = files
        .import_v1(
            &path(&source),
            ImportFileLimits::default(),
            Arc::new(Catalogue::builtin().unwrap()),
            project_import_limits(),
        )
        .unwrap();
    let other = files.create().unwrap();
    fs::remove_file(&source).unwrap();
    for target in [&alias, &source] {
        let expected = files.snapshot(&other).unwrap().revision().expected();
        assert!(matches!(
            files.save(&other, expected, SaveIntent::SaveAs(path(target))),
            Err(NativeServiceError::ProtectedImportSource(_))
        ));
    }
    assert_eq!(fs::read(&alias).unwrap(), bytes);
    let _closure = files.close(&imported, CloseDisposition::Discard).unwrap();
    let expected = files.snapshot(&other).unwrap().revision().expected();
    let _saved = files
        .save(&other, expected, SaveIntent::SaveAs(path(&source)))
        .unwrap();
    assert_eq!(fs::read(&alias).unwrap(), bytes);
}

#[test]
fn untitled_builder_rejects_foreign_namespace_before_admitting_an_instance() {
    let dir = tempfile::tempdir().unwrap();
    let mut grants = limits();
    grants.saves.sessions = SaveSessionCount::new(1);
    grants.opens.instances = OpenInstanceCount::new(1);
    let mut files = NativeProjectFiles::new(grants, recovery_root(&dir)).unwrap();
    let count = files.root.registered_instance_count();
    let result = files
        .root
        .create_unsaved_with::<Infallible, (), NativeServiceError>(
            grants.application,
            |namespace| {
                let (candidate, assets) = sample_fixture::fixture();
                assert_ne!(candidate.allocation.namespace(), namespace);
                Ok((LoadedProject::new(candidate, assets)?, ()))
            },
        );
    assert!(matches!(
        result,
        Err(NativeServiceError::Authority(
            FileOpenError::NamespaceMismatch
        ))
    ));
    assert_eq!(files.root.registered_instance_count(), count);
    assert!(files.create().is_ok());
}

#[test]
fn import_source_refuses_reserved_nonregular_and_oversized_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let reserved = recovery_root(&dir);
    let grants = ImportFileLimits::default();
    let cache_file = path(&dir.path().join("native-recovery/project.ptz"));
    assert!(matches!(
        capture_v1_project(&cache_file, &reserved, grants),
        Err(ImportFileError::RecoveryRoot(RecoveryRootError::Reserved(
            _
        )))
    ));
    assert!(matches!(
        capture_v1_project(&path(dir.path()), &reserved, grants),
        Err(ImportFileError::NonRegular(_))
    ));
    let file = dir.path().join("source");
    fs::write(&file, b"{}").unwrap();
    let small = ImportFileLimits {
        input_bytes: ByteLength::new(1),
        ..grants
    };
    assert!(matches!(
        capture_v1_project(&path(&file), &reserved, small),
        Err(ImportFileError::Source(
            synth_v1_import::conversion::file::SourceReadError::Archive(
                archive::ArchiveError::InputLimit
            )
        ))
    ));
    #[cfg(unix)]
    {
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(matches!(
            capture_v1_project(&path(&link), &reserved, grants),
            Err(ImportFileError::NonRegular(_))
        ));
    }
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn native_recovery_reopens_after_session_loss_and_preserves_manual_publication_authority() {
    let dir = tempfile::tempdir().unwrap();
    let mut grants = limits();
    grants.saves.recovery_slots = RecoverySlotCount::new(4);
    grants.saves.recovery_inspections = RecoverySlotCount::new(4);
    let source = dir.path().join("song.ptz.zip");
    seed(&source);
    let mut service = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let id = service.open(path(&source)).unwrap();
    let publication = service.observe(&id).unwrap().saved_publication.unwrap();
    let _before = edit_pitch(&mut service, &id);
    let snapshot = service.snapshot(&id).unwrap();
    let autosave = service
        .save(&id, snapshot.revision().expected(), SaveIntent::Autosave)
        .unwrap();
    assert_eq!(autosave.kind, SavePublicationKind::Autosave);
    drop(service);
    let mut reopened = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let RecoveryDiscovery::Offer(offer) = reopened.discover_recovery().unwrap() else {
        panic!("matching base must be offered")
    };
    let (recovered, cleanup) = reopened
        .open_recovery(&offer, RecoveryOpenMode::Reconnect)
        .unwrap();
    assert!(cleanup.is_none());
    assert_eq!(
        reopened.snapshot(&recovered).unwrap().document(),
        snapshot.document()
    );
    assert_eq!(
        reopened.active_path(&recovered).unwrap().unwrap().as_path(),
        source
    );
    let observation = reopened.observe(&recovered).unwrap();
    assert_eq!(observation.recovery_base_publication, Some(publication));
    assert_ne!(observation.dirty, DirtyState::Clean);
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn broken_cache_preserves_manual_save_and_failed_allocation_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("native-recovery");
    fs::create_dir(&cache).unwrap();
    fs::write(cache.join("coordination.lock"), b"broken cache").unwrap();
    let mut grants = limits();
    grants.saves.recovery_slots = RecoverySlotCount::new(1);
    grants.saves.recovery_inspections = RecoverySlotCount::new(1);
    let mut service = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let id = service.create().unwrap();
    let revision = service.snapshot(&id).unwrap().revision().expected();
    assert!(service.save(&id, revision, SaveIntent::Autosave).is_err());
    assert!(service.observe(&id).unwrap().recovery_allocation_failed);
    let output = dir.path().join("manual.ptz.zip");
    let manual = service
        .save(&id, revision, SaveIntent::SaveAs(path(&output)))
        .unwrap();
    assert_eq!(manual.kind, SavePublicationKind::Manual);
    assert_eq!(service.observe(&id).unwrap().dirty, DirtyState::Clean);
    let closed = service.close(&id, CloseDisposition::Clean).unwrap();
    assert!(closed.abandoned_allocation.is_some());
    assert!(output.is_file());
    assert_eq!(
        fs::read(cache.join("coordination.lock")).unwrap(),
        b"broken cache"
    );
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn discovery_quarantines_an_invalid_head_until_explicit_abandonment() {
    let dir = tempfile::tempdir().unwrap();
    let mut grants = limits();
    grants.saves.recovery_slots = RecoverySlotCount::new(1);
    grants.saves.recovery_inspections = RecoverySlotCount::new(2);
    let mut writer = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let id = writer.create().unwrap();
    let revision = writer.snapshot(&id).unwrap().revision().expected();
    let _written = writer.save(&id, revision, SaveIntent::Autosave).unwrap();
    drop(writer);
    let cache = dir.path().join("native-recovery");
    let line = fs::read_dir(cache)
        .unwrap()
        .map(Result::unwrap)
        .find(|entry| entry.file_type().unwrap().is_dir())
        .unwrap()
        .path();
    let head = line.join("head.json");
    fs::write(&head, b"invalid head").unwrap();
    let mut first = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let mut second = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let RecoveryDiscovery::Inspection(inspection) = first.discover_recovery().unwrap() else {
        panic!("invalid head must be quarantined")
    };
    assert!(matches!(
        second.discover_recovery().unwrap(),
        RecoveryDiscovery::Exhausted
    ));
    assert!(
        first
            .open_recovery(&inspection, RecoveryOpenMode::Unsaved)
            .is_err()
    );
    assert!(matches!(
        first.discard_recovery(&inspection).unwrap(),
        RecoveryCleanup::Failed { .. }
    ));
    let receipt = first.abandon_recovery(&inspection).unwrap();
    assert_eq!(receipt.recovery, inspection);
    assert_eq!(fs::read(head).unwrap(), b"invalid head");
    assert!(matches!(
        second.discover_recovery().unwrap(),
        RecoveryDiscovery::Inspection(_)
    ));
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn matching_authored_bytes_with_a_later_manual_witness_require_detached_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("manual.ptz.zip");
    seed(&source);
    let mut grants = limits();
    grants.saves.recovery_slots = RecoverySlotCount::new(1);
    grants.saves.recovery_inspections = RecoverySlotCount::new(1);
    let mut files = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let id = files.open(path(&source)).unwrap();
    let base = files.snapshot(&id).unwrap();
    let _before = edit_pitch(&mut files, &id);
    let edited = files.snapshot(&id).unwrap();
    let _saved = files
        .save(&id, edited.revision().expected(), SaveIntent::Autosave)
        .unwrap();
    drop(files);

    // Independent manual publication restores exactly the original authored
    // content. Its distinct witness must still invalidate the old association.
    let mut manual = NativeProjectFiles::new(grants, recovery_root(&dir)).unwrap();
    let other = manual.open(path(&source)).unwrap();
    assert_eq!(manual.snapshot(&other).unwrap().document(), base.document());
    let revision = manual.snapshot(&other).unwrap().revision().expected();
    let _new_manual = manual.save(&other, revision, SaveIntent::Save).unwrap();
    drop(manual);

    let mut files = NativeProjectFiles::with_recovery(grants, recovery_root(&dir)).unwrap();
    let RecoveryDiscovery::Inspection(inspection) = files.discover_recovery().unwrap() else {
        panic!("different manual witness must be detached")
    };
    let (recovered, _cleanup) = files
        .open_recovery(&inspection, RecoveryOpenMode::Unsaved)
        .unwrap();
    assert!(files.active_path(&recovered).unwrap().is_none());
    assert_eq!(
        files.observe(&recovered).unwrap().dirty,
        DirtyState::Unsaved
    );
    assert_eq!(
        files.snapshot(&recovered).unwrap().document(),
        edited.document()
    );
}

#[test]
fn detached_native_example_retains_authored_ids_without_manual_file_authority() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = NativeProjectFiles::new(limits(), recovery_root(&dir)).unwrap();
    let (candidate, assets) = sample_fixture::fixture();
    let namespace = candidate.allocation.namespace();
    let document = LoadedProject::new(candidate, assets)
        .unwrap()
        .with_publication(synth_project_v2::format::PublicationId::generate().unwrap());
    let id = files.open_detached(document).unwrap();
    let snapshot = files.snapshot(&id).unwrap();
    assert_eq!(snapshot.document().data().allocation.namespace(), namespace);
    assert!(files.active_path(&id).unwrap().is_none());
    let observation = files.observe(&id).unwrap();
    assert!(observation.saved_publication.is_none());
    assert!(observation.saved_state.is_none());
    assert!(
        files
            .save(&id, snapshot.revision().expected(), SaveIntent::Save)
            .is_err()
    );
}

#[cfg(unix)]
fn fail_first_directory_sync(directory: &fs::File) -> std::io::Result<()> {
    thread_local! { static FAILED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if FAILED.with(|failed| failed.replace(true)) {
        directory.sync_all()
    } else {
        Err(std::io::Error::other(
            "injected post-replacement sync failure",
        ))
    }
}
#[cfg(unix)]
#[test]
fn guarded_retry_after_unconfirmed_replacement_requires_the_written_witness() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("manual.ptz.zip");
    seed(&source);
    let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
    backend.require_witness = true;
    backend.sync_directory = fail_first_directory_sync;
    let mut service = NativeProjectFiles::from_backend(limits(), backend).unwrap();
    let id = service.open(path(&source)).unwrap();
    let expected = service.snapshot(&id).unwrap().revision().expected();
    assert!(
        matches!(service.save(&id, expected, SaveIntent::Save), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::ReplacedWithoutDurability { .. }))
    );
    assert_eq!(
        service.observe(&id).unwrap().saved_marker_validity,
        SavedMarkerValidity::Invalidated
    );
    let alias = dir.path().join("alias.ptz.zip");
    fs::hard_link(&source, &alias).unwrap();
    for target in [&source, &alias] {
        assert!(matches!(
            service.stage_cold_open(&id, ColdOpenIntent::Native(path(target))),
            Err(NativeServiceError::Authority(FileOpenError::File(
                SaveError::UnconfirmedDestination
            )))
        ));
    }
    assert!(
        service
            .save(&id, expected, SaveIntent::Save)
            .unwrap()
            .publication
            .is_some()
    );
    seed(&source);
    let changed = fs::read(&source).unwrap();
    assert!(
        matches!(service.save(&id, expected, SaveIntent::Save), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::Backend(NativeFileError::ChangedPublication)))
    );
    assert_eq!(fs::read(&source).unwrap(), changed);
}

#[cfg(unix)]
#[test]
fn guarded_save_as_retries_only_the_visible_uncertain_publication() {
    let dir = tempfile::tempdir().unwrap();
    let destination = dir.path().join("first.ptz.zip");
    let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
    backend.require_witness = true;
    backend.sync_directory = fail_first_directory_sync;
    let mut files = NativeProjectFiles::from_backend(limits(), backend).unwrap();
    let id = files.create().unwrap();
    let expected = files.snapshot(&id).unwrap().revision().expected();
    assert!(
        matches!(files.save(&id, expected, SaveIntent::SaveAs(path(&destination))), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::ReplacedWithoutDurability { .. }))
    );
    assert!(files.active_path(&id).unwrap().is_none());
    assert_eq!(files.observe(&id).unwrap().dirty, DirtyState::Unsaved);
    assert!(
        files
            .stage_cold_open(&id, ColdOpenIntent::Native(path(&destination)))
            .is_err()
    );
    let other = dir.path().join("second.ptz.zip");
    let _durable = files
        .save(&id, expected, SaveIntent::SaveAs(path(&other)))
        .unwrap();
    let _updated = files.save(&id, expected, SaveIntent::Save).unwrap();
    let publication = files
        .save(&id, expected, SaveIntent::SaveAs(path(&destination)))
        .unwrap();
    assert_eq!(publication.destination.unwrap().as_path(), destination);
    assert_eq!(files.observe(&id).unwrap().dirty, DirtyState::Clean);
    fs::remove_file(&destination).unwrap();
    let recreated = files.save(&id, expected, SaveIntent::Save).unwrap();
    assert_ne!(recreated.publication, publication.publication);
    assert!(destination.is_file());
}

#[cfg(unix)]
#[test]
fn leased_missing_wav_allows_a_distinct_save_but_refuses_the_reserved_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = NativeProjectFiles::guarded(limits(), recovery_root(&dir)).unwrap();
    let id = files.create().unwrap();
    let revision = files.snapshot(&id).unwrap().revision().expected();
    let reserved = path(&dir.path().join("output.ptz.zip"));
    let lease = files
        .reserve_job_export(&id, path(reserved.as_path()))
        .unwrap();
    assert!(matches!(
        files.save(&id, revision, SaveIntent::SaveAs(path(reserved.as_path()))),
        Err(NativeServiceError::JobOutputOwned)
    ));
    let separate = path(&dir.path().join("session.ptz.zip"));
    let _saved = files
        .save(&id, revision, SaveIntent::SaveAs(separate))
        .unwrap();
    drop(lease);
    let _released = files
        .save(&id, revision, SaveIntent::SaveAs(reserved))
        .unwrap();
}

#[cfg(unix)]
#[test]
fn successive_uncertain_files_remain_fenced_until_each_retry_confirms_its_name() {
    fn fail_twice(dir: &fs::File) -> std::io::Result<()> {
        thread_local! { static REMAINING: std::cell::Cell<u8> = const {std::cell::Cell::new(2)}; }
        if REMAINING.with(|count| {
            let n = count.get();
            count.set(n.saturating_sub(1));
            n > 0
        }) {
            Err(std::io::Error::other("injected directory sync failure"))
        } else {
            dir.sync_all()
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first.ptz.zip");
    let second = dir.path().join("second.ptz.zip");
    let third = dir.path().join("third.ptz.zip");
    seed(&first);
    let mut backend = NativeFileBackend::new(ArchiveLimits::DEFAULT, recovery_root(&dir));
    backend.require_witness = true;
    backend.sync_directory = fail_twice;
    let mut files = NativeProjectFiles::from_backend(limits(), backend).unwrap();
    let id = files.open(path(&first)).unwrap();
    let revision = files.snapshot(&id).unwrap().revision().expected();
    for intent in [SaveIntent::Save, SaveIntent::SaveAs(path(&second))] {
        assert!(
            matches!(files.save(&id, revision, intent), Err(NativeServiceError::Publication(error)) if matches!(error.cause, SaveError::ReplacedWithoutDurability {..}))
        );
    }
    let _saved = files
        .save(&id, revision, SaveIntent::SaveAs(path(&third)))
        .unwrap();
    for name in [&first, &second] {
        assert!(matches!(
            files.open(path(name)),
            Err(NativeServiceError::Authority(FileOpenError::File(
                SaveError::UnconfirmedDestination
            )))
        ));
        let _confirmed = files
            .save(&id, revision, SaveIntent::SaveAs(path(name)))
            .unwrap();
    }
}

#[test]
fn guarded_packages_round_trip_through_disk_and_refuse_owned_paths() {
    use synth_project_v2::{
        authoring::AllocationAuthority,
        editor::ModuleGroup,
        format::package::PackageKind,
        sampling::SourceProvenancePolicy,
        standalone::{
            PackageExportOptions, PresetExportSelection, ProvenanceRedactionCount,
            SelectionReportCount, TemplateGroupSelection, TemplateMetadata,
        },
    };
    let dir = tempfile::tempdir().unwrap();
    let mut files = NativeProjectFiles::guarded(limits(), recovery_root(&dir)).unwrap();
    let project = dir.path().join("Source.ptz.zip");
    fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip"
        ),
        &project,
    )
    .unwrap();
    let instrument_doc = files.open(path(&project)).unwrap();
    let snapshot = files.snapshot(&instrument_doc).unwrap();
    let instrument = snapshot.document().data().instruments[0].id;
    let (mut candidate, assets) = sample_fixture::fixture();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let group = batch.allocate().unwrap();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let layout = candidate.editor.layouts.last_mut().unwrap();
    let layout_id = layout.id;
    layout.groups.push(ModuleGroup {
        id: group,
        name: "Sampler".into(),
        color: None,
        position: layout.nodes[0].position,
        collapsed: false,
        members: vec![layout.nodes[0].node],
        inputs: vec![],
        outputs: vec![],
    });
    let sampler_doc = files
        .open_detached(LoadedProject::new(candidate, assets).unwrap())
        .unwrap();
    let options = PackageExportOptions {
        provenance: SourceProvenancePolicy::Redact,
        members: FormatReadLimits::DEFAULT,
        redactions: ProvenanceRedactionCount::new(1024),
        selection_report: SelectionReportCount::new(1024),
    };
    let preset = || PackageSelection::Preset(PresetExportSelection::Instrument(instrument));
    let template = || {
        PackageSelection::Template(
            TemplateGroupSelection {
                layout: layout_id,
                group,
                graph: None,
            },
            TemplateMetadata {
                name: "Sampler".into(),
                author_text: None,
                description: None,
                category: None,
                tags: vec![],
                color: None,
            },
        )
    };
    let protected = dir.path().join("native-recovery/illegal.zip");
    for (doc, selection, kind, name) in [
        (&instrument_doc, preset(), PackageKind::Preset, "Preset.zip"),
        (
            &sampler_doc,
            template(),
            PackageKind::Template,
            "Template.zip",
        ),
    ] {
        let expected = files.snapshot(doc).unwrap().revision().expected();
        let target = path(&dir.path().join(name));
        let prepared = files
            .export_package(doc, expected, selection, options, &target)
            .unwrap();
        let restored = files.read_package(&target).unwrap();
        assert_eq!(restored.kind(), kind);
        assert_eq!(
            restored.semantic_digest().unwrap(),
            prepared.image().package().semantic_digest().unwrap()
        );
        if kind == PackageKind::Template {
            assert!(restored.assets().iter().next().is_some());
        }
        assert_eq!(files.snapshot(doc).unwrap().revision().expected(), expected);
    }
    let expected = snapshot.revision().expected();
    for target in [&project, &protected] {
        assert!(
            files
                .export_package(&instrument_doc, expected, preset(), options, &path(target))
                .is_err()
        );
    }
    let previous = dir.path().join("Existing.zip");
    fs::write(&previous, b"External output").unwrap();
    assert!(
        files
            .export_package(
                &instrument_doc,
                expected,
                preset(),
                options,
                &path(&previous)
            )
            .is_err()
    );
    assert_eq!(fs::read(previous).unwrap(), b"External output");
    assert!(files.read_package(&path(&protected)).is_err());
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn obstructed_recovery_cache_preserves_manual_save_authority() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("recovery");
    fs::write(&cache, b"existing file").unwrap();
    let mut grants = limits();
    grants.saves.recovery_slots = RecoverySlotCount::new(4);
    grants.saves.recovery_inspections = RecoverySlotCount::new(4);
    let mut files = NativeProjectFiles::guarded_with_recovery(
        grants,
        NativeRecoveryRoot::new(cache.clone()).unwrap(),
    )
    .unwrap();
    let source = dir.path().join("manual.ptz.zip");
    seed(&source);
    let id = files.open(path(&source)).unwrap();
    let _prior = edit_pitch(&mut files, &id);
    let revision = files.snapshot(&id).unwrap().revision().expected();
    assert!(files.save(&id, revision, SaveIntent::Autosave).is_err());
    let saved = files.save(&id, revision, SaveIntent::Save).unwrap();
    assert!(saved.publication.is_some());
    assert_eq!(files.observe(&id).unwrap().dirty, DirtyState::Clean);
    assert_eq!(fs::read(cache).unwrap(), b"existing file");
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn guarded_manual_publication_survives_process_exit_before_and_after_replace() {
    const SOURCE: &str = "PERTYLIZER_TEST_MANUAL_SOURCE";
    const TARGET: &str = "PERTYLIZER_TEST_MANUAL_TARGET";
    const STEP: &str = "PERTYLIZER_TEST_MANUAL_STEP";
    let mut grants = limits();
    grants.saves.recovery_slots = RecoverySlotCount::new(4);
    grants.saves.recovery_inspections = RecoverySlotCount::new(4);
    if let Some(source) = std::env::var_os(SOURCE) {
        let source = std::path::PathBuf::from(source);
        let target = std::path::PathBuf::from(std::env::var_os(TARGET).unwrap());
        let root = NativeRecoveryRoot::new(source.with_file_name("recovery")).unwrap();
        let mut files = NativeProjectFiles::guarded_with_recovery(grants, root).unwrap();
        let doc = files.open(path(&source)).unwrap();
        let _prior_revision = edit_pitch(&mut files, &doc);
        let expected = files.snapshot(&doc).unwrap().revision().expected();
        let _autosave = files.save(&doc, expected, SaveIntent::Autosave).unwrap();
        let intent = if source == target {
            SaveIntent::Save
        } else {
            SaveIntent::SaveAs(path(&target))
        };
        crate::io::atomic::crash_probe::arm(format!("archive/{}", std::env::var(STEP).unwrap()));
        let _unexpected = files.save(&doc, expected, intent).unwrap();
        panic!("child missed requested publication cut");
    }
    for save_as in [false, true] {
        for step in [
            "before-temp",
            "before-payload",
            "after-payload",
            "before-file-sync",
            "after-file-sync",
            "before-replace",
            "after-replace",
            "after-directory-sync",
        ] {
            let replaced = matches!(step, "after-replace" | "after-directory-sync");
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("Source.ptz.zip");
            seed(&source);
            let old = fs::read(&source).unwrap();
            let target = if save_as {
                dir.path().join("Other.ptz.zip")
            } else {
                source.clone()
            };
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact","native_project::tests::guarded_manual_publication_survives_process_exit_before_and_after_replace"])
                .env(SOURCE,&source).env(TARGET,&target).env(STEP,step).output().unwrap();
            assert_eq!(
                output.status.code(),
                Some(75),
                "{step}: {}",
                String::from_utf8_lossy(&output.stdout)
            );
            let mut restarted = NativeProjectFiles::guarded_with_recovery(
                grants,
                NativeRecoveryRoot::new(source.with_file_name("recovery")).unwrap(),
            )
            .unwrap();
            let offer = match restarted.discover_recovery().unwrap() {
                RecoveryDiscovery::Offer(id) | RecoveryDiscovery::Inspection(id) => id,
                RecoveryDiscovery::Exhausted => panic!("missing pending recovery at {step}"),
            };
            let restored = restarted.preview_recovery(&offer).unwrap();
            assert_eq!(
                restored.document().data().patterns[0].notes[0].pitch,
                synth_core_v2::MidiNote::new(61).unwrap()
            );
            if save_as || !replaced {
                assert_eq!(fs::read(&source).unwrap(), old);
            }
            if !replaced {
                assert_eq!(target.exists(), !save_as);
            } else {
                let mut file = fs::File::open(&target).unwrap();
                let archive::DecodedArchive::Native {
                    document,
                    assets,
                    publication,
                } = archive::decode(&mut file, ArchiveLimits::DEFAULT).unwrap()
                else {
                    panic!("expected native project")
                };
                assert_ne!(
                    publication,
                    synth_project_v2::format::PublicationId::from([7; 32])
                );
                assert_eq!(
                    document.data().patterns[0].notes[0].pitch,
                    synth_core_v2::MidiNote::new(61).unwrap()
                );
                assert!(assets.iter().next().is_some());
            }
        }
    }
}

#[test]
fn same_path_successor_can_be_aborted_or_adopted_after_the_incumbent_closes() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Source.ptz.zip");
    seed(&source);
    let mut files = NativeProjectFiles::guarded(limits(), recovery_root(&dir)).unwrap();
    let incumbent = files.open(path(&source)).unwrap();
    let _previous = edit_pitch(&mut files, &incumbent);
    let (aborted, _) = files
        .stage_cold_open(&incumbent, ColdOpenIntent::Native(path(&source)))
        .unwrap();
    let expected = files.snapshot(&aborted).unwrap().revision().expected();
    assert!(files.save(&aborted, expected, SaveIntent::Save).is_err());
    let _closed = files.close(&aborted, CloseDisposition::Clean).unwrap();
    assert_eq!(files.observe(&incumbent).unwrap().dirty, DirtyState::Dirty);
    let (adopted, _) = files
        .stage_cold_open(&incumbent, ColdOpenIntent::Native(path(&source)))
        .unwrap();
    let _closed = files.close(&incumbent, CloseDisposition::Discard).unwrap();
    let _previous = edit_pitch(&mut files, &adopted);
    let expected = files.snapshot(&adopted).unwrap().revision().expected();
    let saved = files.save(&adopted, expected, SaveIntent::Save).unwrap();
    assert!(saved.publication.is_some());
}

#[cfg(any(unix, windows))]
mod loop_recording;
