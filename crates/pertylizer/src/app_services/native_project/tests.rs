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
