//! V1 import sessions and their protected sources.
use super::*;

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
    let bytes = include_bytes!("../../../../../corpus/v2-reference/projects/subtractive-voice.ptz");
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
