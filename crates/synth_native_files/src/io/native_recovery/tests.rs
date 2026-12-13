use super::*;
use crate::native_test_support::sample_fixture as fixture;
use std::io::Write;

fn store(dir: &tempfile::TempDir) -> RecoveryStore {
    RecoveryStore::open(dir.path().into(), ArchiveLimits::DEFAULT).unwrap()
}
fn publish(store: &RecoveryStore, claim: &LineClaim, observed: &ObservedHead) -> ObservedHead {
    let (candidate, assets) = fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    store
        .publish(
            claim,
            observed,
            &document,
            &assets,
            Association::Untitled {},
        )
        .unwrap()
}
#[test]
fn independent_live_lines_and_cache_operations_never_wait() {
    let dir = tempfile::tempdir().unwrap();
    let first = store(&dir);
    let second = store(&dir);
    let a = first
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let b = second
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    assert_ne!(a.line, b.line);
    assert!(matches!(second.claim(a.line), Err(RecoveryError::Busy)));
    let operation = first.operation().unwrap();
    assert!(matches!(
        second.new_line(RecoveryLineSeed::generate().unwrap()),
        Err(RecoveryError::Busy)
    ));
    drop(operation);
    let id = a.line;
    drop(a);
    let (_claim, head) = second.claim(id).unwrap();
    assert!(matches!(head.0.body, HeadState::Retired {}));
}

#[test]
fn pre_minted_line_identity_is_never_reallocated_or_adopted_after_partial_failure() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(&dir);
    let seed = RecoveryLineSeed::generate().unwrap();
    store.sync_directory = |_, _| Err(io::Error::other("injected initial head sync"));
    assert!(matches!(
        store.new_line(seed),
        Err(RecoveryError::UncertainHead { .. })
    ));
    let line_path = dir.path().join(seed.to_string());
    let head = fs::read(line_path.join("head.json")).unwrap();
    let entries = fs::read_dir(dir.path()).unwrap().count();
    store.sync_directory = |_, file| file.sync_all();
    assert!(
        matches!(store.new_line(seed), Err(RecoveryError::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists)
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), entries);
    assert_eq!(fs::read(line_path.join("head.json")).unwrap(), head);
    let new_seed = RecoveryLineSeed::generate().unwrap();
    let claim = store.new_line(new_seed).unwrap();
    assert_ne!(claim.id().to_string(), seed.to_string());
}

#[test]
fn discovery_releases_coordination_between_entries_and_reports_invalid_names() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let line = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap()
        .id();
    fs::write(dir.path().join("unexpected"), b"retained").unwrap();
    let mut lines = store.lines().unwrap();
    let mut found = false;
    let mut diagnosed = false;
    for entry in &mut lines {
        match entry {
            Ok(id) => {
                assert_eq!(id, line);
                let (_claim, head) = store.claim(id).unwrap();
                assert!(!head.is_live());
                found = true;
            }
            Err(RecoveryError::NonRegular(path)) => {
                assert_eq!(path, dir.path().join("unexpected"));
                diagnosed = true;
            }
            Err(error) => panic!("unexpected discovery error: {error}"),
        }
    }
    assert!(found && diagnosed);
    assert!(lines.next().is_none());
    assert_eq!(
        fs::read(dir.path().join("unexpected")).unwrap(),
        b"retained"
    );
}

#[test]
fn discovery_revalidates_cache_and_never_waits_between_entries() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let mut lines = store.lines().unwrap();
    let operation = store.operation().unwrap();
    assert!(matches!(lines.next(), Some(Err(RecoveryError::Busy))));
    drop(operation);
    assert!(lines.next().is_none());

    let mut lines = store.lines().unwrap();
    fs::rename(
        dir.path().join("coordination.lock"),
        dir.path().join("old.lock"),
    )
    .unwrap();
    let replacement = RecoveryStore::open(dir.path().into(), ArchiveLimits::DEFAULT).unwrap();
    assert!(matches!(
        lines.next(),
        Some(Err(RecoveryError::StaleCapability))
    ));
    assert!(lines.next().is_none());
    drop(replacement);
}
#[test]
fn exact_head_fences_stale_cleanup_and_restart_retains_pcm() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let initial = store.observe(&claim).unwrap();
    let a = publish(&store, &claim, &initial);
    let b = publish(&store, &claim, &a);
    assert_ne!(a, b);
    assert!(matches!(
        store.retire(&claim, &a),
        Err(RecoveryError::StaleCapability)
    ));
    let line = claim.line;
    drop(claim);
    drop(store);
    let reopened = RecoveryStore::open(dir.path().into(), ArchiveLimits::DEFAULT).unwrap();
    let (claim, observed) = reopened.claim(line).unwrap();
    assert_eq!(observed, b);
    let DecodedArchive::Native {
        document, assets, ..
    } = reopened.load(&claim, &observed).unwrap()
    else {
        panic!("native capture");
    };
    let (candidate, expected_assets) = fixture::fixture();
    assert_eq!(*document, candidate.validate(&expected_assets).unwrap());
    for asset in expected_assets.iter() {
        assert_eq!(
            assets.get(asset.id(), asset.encoding()).unwrap().bytes(),
            asset.bytes()
        );
    }
    let confirmed = reopened.collect(&claim, &observed).unwrap();
    assert_ne!(confirmed, observed);
    assert!(reopened.load(&claim, &confirmed).is_ok());
    assert!(matches!(
        reopened.retire(&claim, &observed),
        Err(RecoveryError::StaleCapability)
    ));
    let retired = reopened.retire(&claim, &confirmed).unwrap();
    let _confirmed = reopened.collect(&claim, &retired).unwrap();
    assert_eq!(fs::read_dir(reopened.line_path(line)).unwrap().count(), 2);
}
#[test]
fn missing_or_corrupt_heads_never_authorize_collection() {
    for corrupt in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let store = store(&dir);
        let claim = store
            .new_line(RecoveryLineSeed::generate().unwrap())
            .unwrap();
        let initial = store.observe(&claim).unwrap();
        let live = publish(&store, &claim, &initial);
        let path = store.line_path(claim.line);
        if corrupt {
            fs::write(path.join("head.json"), b"{}").unwrap();
        } else {
            fs::remove_file(path.join("head.json")).unwrap();
        }
        assert!(store.collect(&claim, &live).is_err());
        assert_eq!(
            fs::read_dir(&path)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "zip"))
                .count(),
            1
        );
    }
}
#[test]
fn replaced_coordination_file_refuses_old_capabilities() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let observed = store.observe(&claim).unwrap();
    fs::rename(
        dir.path().join("coordination.lock"),
        dir.path().join("old.lock"),
    )
    .unwrap();
    let _replacement = RecoveryStore::open(dir.path().into(), ArchiveLimits::DEFAULT).unwrap();
    assert!(matches!(
        store.retire(&claim, &observed),
        Err(RecoveryError::StaleCapability)
    ));
}
#[test]
fn closed_head_schema_rejects_unknown_missing_and_invalid_fields() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let initial = store.observe(&claim).unwrap();
    let value = serde_json::to_value(&initial.0).unwrap();
    for field in ["format", "version", "cache", "line", "order", "body"] {
        let mut missing = value.clone();
        missing.as_object_mut().unwrap().remove(field);
        assert!(serde_json::from_value::<Head>(missing).is_err(), "{field}");
    }
    let mut unknown = value.clone();
    unknown["typo"] = true.into();
    assert!(serde_json::from_value::<Head>(unknown).is_err());
    let mut wrong_version = initial.0.clone();
    wrong_version.version = 2;
    assert!(matches!(
        wrong_version.validate(store.generation, claim.line),
        Err(RecoveryError::UnsupportedHead)
    ));
    let mut invalid = value;
    invalid["order"] = (-1).into();
    assert!(serde_json::from_value::<Head>(invalid).is_err());
}

fn archive_count(store: &RecoveryStore, claim: &LineClaim) -> usize {
    fs::read_dir(store.line_path(claim.line))
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "zip"))
        .count()
}
#[test]
fn failed_archive_sync_cannot_advance_the_selected_head() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let a = publish(&store, &claim, &store.observe(&claim).unwrap());
    store.sync_directory = |stage, file| {
        if stage == RecoveryWrite::Archive {
            Err(io::Error::other("injected archive sync"))
        } else {
            file.sync_all()
        }
    };
    let (candidate, assets) = fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    assert!(matches!(
        store.publish(&claim, &a, &document, &assets, Association::Untitled {}),
        Err(RecoveryError::Durability(_))
    ));
    assert_eq!(store.observe(&claim).unwrap(), a);
    assert!(store.load(&claim, &a).is_ok());
    assert_eq!(archive_count(&store, &claim), 2);
    // Collection itself must freshly synchronize the selected archive. A read
    // after the failed capture does not permit deleting either closure.
    assert!(store.collect(&claim, &a).is_err());
    assert_eq!(archive_count(&store, &claim), 3);
}
#[test]
fn uncertain_head_reports_both_cuts_and_restart_collection_republishes() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let a = publish(&store, &claim, &store.observe(&claim).unwrap());
    store.sync_directory = |stage, file| {
        if stage == RecoveryWrite::Head {
            Err(io::Error::other("injected head sync"))
        } else {
            file.sync_all()
        }
    };
    let (candidate, assets) = fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    let Err(RecoveryError::UncertainHead { uncertainty, .. }) =
        store.publish(&claim, &a, &document, &assets, Association::Untitled {})
    else {
        panic!("uncertain replacement expected");
    };
    assert_eq!(uncertainty.previous.as_ref(), Some(&a));
    assert_eq!(store.observe(&claim).unwrap(), uncertainty.attempted);
    assert_eq!(archive_count(&store, &claim), 2);
    assert!(matches!(
        store.retire(&claim, &a),
        Err(RecoveryError::StaleCapability)
    ));
    let line = claim.line;
    drop(claim);
    drop(store);
    let mut reopened = RecoveryStore::open(dir.path().into(), ArchiveLimits::DEFAULT).unwrap();
    assert_eq!(
        reopened
            .lines()
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>(),
        vec![line]
    );
    let (claim, selected) = reopened.claim(line).unwrap();
    assert_eq!(selected, uncertainty.attempted);
    reopened.sync_directory = |stage, file| {
        if stage == RecoveryWrite::Head {
            Err(io::Error::other("injected restarted collection sync"))
        } else {
            file.sync_all()
        }
    };
    assert!(matches!(
        reopened.collect(&claim, &selected),
        Err(CollectionFailure::Unconfirmed(
            RecoveryError::UncertainHead { .. }
        ))
    ));
    assert_eq!(archive_count(&reopened, &claim), 3);
    reopened.sync_directory = |_, file| file.sync_all();
    let current = reopened.observe(&claim).unwrap();
    let confirmed = reopened.collect(&claim, &current).unwrap();
    assert_eq!(archive_count(&reopened, &claim), 1);
    assert!(reopened.load(&claim, &confirmed).is_ok());
}
#[test]
fn cache_and_line_locks_exclude_another_process_and_release_on_exit() {
    const CHILD_PATH: &str = "PERTYLIZER_RECOVERY_LOCK_TEST_PATH";
    if let Some(path) = std::env::var_os(CHILD_PATH) {
        let root = PathBuf::from(path);
        let error = RecoveryStore::open(root.clone(), ArchiveLimits::DEFAULT);
        if std::env::var_os("PERTYLIZER_RECOVERY_OPERATION_LOCK").is_some() {
            assert!(matches!(error, Err(RecoveryError::Busy)));
        } else {
            let store = error.unwrap();
            let line = store.lines().unwrap().next().unwrap().unwrap();
            assert!(matches!(store.claim(line), Err(RecoveryError::Busy)));
        }
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let run_child = |operation: bool| {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "io::native_recovery::tests::cache_and_line_locks_exclude_another_process_and_release_on_exit", "--nocapture"])
            .env(CHILD_PATH, dir.path());
        if operation {
            command.env("PERTYLIZER_RECOVERY_OPERATION_LOCK", "1");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    };
    run_child(false);
    let operation = store.operation().unwrap();
    run_child(true);
    drop(operation);
    let line = claim.line;
    drop(claim);
    assert!(store.claim(line).is_ok());
}

#[test]
fn uncertain_discard_is_not_success_until_a_fresh_retirement_syncs() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let live = publish(&store, &claim, &store.observe(&claim).unwrap());
    store.sync_directory = |stage, file| {
        if stage == RecoveryWrite::Head {
            Err(io::Error::other("injected retirement sync"))
        } else {
            file.sync_all()
        }
    };
    let Err(RecoveryError::UncertainHead { uncertainty, .. }) = store.retire(&claim, &live) else {
        panic!("uncertain retirement");
    };
    assert!(matches!(
        store.observe(&claim).unwrap().0.body,
        HeadState::Retired {}
    ));
    // Seeing that attempted retired record cannot count as a successful discard.
    let Err(RecoveryError::UncertainHead {
        uncertainty: retried,
        ..
    }) = store.retire_uncertain(&claim, &uncertainty)
    else {
        panic!("retry must synchronize freshly");
    };
    assert_eq!(archive_count(&store, &claim), 1);
    assert!(retried.attempted.0.order > uncertainty.attempted.0.order);
    store.sync_directory = |_, file| file.sync_all();
    let retired = store.retire_uncertain(&claim, &retried).unwrap();
    assert_eq!(archive_count(&store, &claim), 1);
    let _confirmed = store.collect(&claim, &retired).unwrap();
    assert_eq!(archive_count(&store, &claim), 0);
}

#[test]
fn uncertain_inspection_never_resurrects_an_unselected_capture() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let live = publish(&store, &claim, &store.observe(&claim).unwrap());
    store.sync_directory = |_, _| Err(io::Error::other("injected retirement sync"));
    let Err(RecoveryError::UncertainHead { uncertainty, .. }) = store.retire(&claim, &live) else {
        panic!("uncertain retirement");
    };
    let head_path = store.line_path(claim.line).join("head.json");
    let retired_bytes = fs::read(&head_path).unwrap();
    assert!(matches!(
        store.load_uncertain(&claim, &uncertainty),
        Err(RecoveryError::NoCapture)
    ));
    assert_eq!(fs::read(&head_path).unwrap(), retired_bytes);
    assert_eq!(archive_count(&store, &claim), 1);

    // Model the other allowed crash cut. Reading it preserves the full union;
    // no saved-file witness or durable retirement follows from this observation.
    fs::write(&head_path, serde_json::to_vec(&live.0).unwrap()).unwrap();
    assert!(matches!(
        store.load_uncertain(&claim, &uncertainty).unwrap(),
        DecodedArchive::Native { publication, .. }
            if matches!(live.0.body, HeadState::Live { capture, .. } if publication == capture)
    ));
    assert_eq!(store.observe(&claim).unwrap(), live);

    let mut foreign = live.0.clone();
    foreign.order = uncertainty.attempted.0.order.next().unwrap();
    fs::write(&head_path, serde_json::to_vec(&foreign).unwrap()).unwrap();
    assert!(matches!(
        store.load_uncertain(&claim, &uncertainty),
        Err(RecoveryError::StaleCapability)
    ));
    assert_eq!(archive_count(&store, &claim), 1);
}

#[test]
#[cfg(target_os = "linux")]
fn opened_handle_rejects_fifo_and_symlink_even_without_the_precheck() {
    assert_eq!(
        NONBLOCK_NOFOLLOW,
        i32::try_from((rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::NOFOLLOW).bits())
            .unwrap()
    );
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("fifo");
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
    )
    .unwrap();
    // Bypass the preliminary metadata check to exercise a FIFO installed in
    // that race window. O_NONBLOCK must permit immediate handle validation.
    assert!(matches!(
        open_regular_handle(&fifo, false),
        Err(RecoveryError::NonRegular(_))
    ));
    let file = dir.path().join("file");
    fs::write(&file, b"regular").unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert!(open_regular_handle(&link, false).is_err());
    assert!(open_regular_handle(&file, false).is_ok());
}

#[test]
fn repeated_semantic_state_with_a_new_manual_publication_detaches_old_recovery() {
    let cache = tempfile::tempdir().unwrap();
    let originals = tempfile::tempdir().unwrap();
    let source = originals.path().join("manual.ptz.zip");
    let store = store(&cache);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let initial = store.observe(&claim).unwrap();
    let (candidate, assets) = fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    let base = PublicationId::generate().unwrap();
    let write_manual = |publication| {
        durable(
            atomic::write_durable_with(&source, |file| {
                archive::encode(
                    file,
                    &document,
                    &assets,
                    publication,
                    ArchiveLimits::DEFAULT,
                )
                .map_err(RecoveryError::from)
            })
            .unwrap(),
        )
        .unwrap();
    };
    write_manual(base);
    let head = store
        .publish(
            &claim,
            &initial,
            &document,
            &assets,
            Association::Saved {
                original: source.clone(),
                base,
            },
        )
        .unwrap();
    assert!(
        matches!(store.inspect_original(&claim, &head).unwrap(), Eligibility::MatchingManual { original, publication } if original == source && publication == base)
    );
    // An answered-later offer must recheck: identical authored A with a new
    // manual witness cannot leave this old head eligible as edits after new A.
    write_manual(PublicationId::generate().unwrap());
    assert!(matches!(
        store.inspect_original(&claim, &head).unwrap(),
        Eligibility::Detached(Detachment::DifferentPublication)
    ));
    assert!(store.load(&claim, &head).is_ok());
    fs::remove_file(&source).unwrap();
    assert!(matches!(
        store.inspect_original(&claim, &head).unwrap(),
        Eligibility::Detached(Detachment::Unreadable(_))
    ));
}
#[test]
fn cache_archive_paths_cannot_become_manual_associations() {
    let cache = tempfile::tempdir().unwrap();
    let store = store(&cache);
    let first = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let first_head = publish(&store, &first, &store.observe(&first).unwrap());
    assert!(matches!(
        store.inspect_original(&first, &first_head).unwrap(),
        Eligibility::Untitled
    ));
    let HeadState::Live {
        capture, location, ..
    } = first_head.0.body
    else {
        panic!("capture");
    };
    let second = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let initial = store.observe(&second).unwrap();
    let (candidate, assets) = fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    let foreign = store
        .publish(
            &second,
            &initial,
            &document,
            &assets,
            Association::Saved {
                original: RecoveryStore::archive_path(&store.line_path(first.line), location),
                base: capture,
            },
        )
        .unwrap();
    assert!(matches!(
        store.inspect_original(&second, &foreign).unwrap(),
        Eligibility::Detached(Detachment::ReservedPath)
    ));
    let outside = tempfile::tempdir().unwrap();
    let alias = outside.path().join("manual-alias.ptz.zip");
    fs::hard_link(
        RecoveryStore::archive_path(&store.line_path(first.line), location),
        &alias,
    )
    .unwrap();
    let aliased = store
        .publish(
            &second,
            &foreign,
            &document,
            &assets,
            Association::Saved {
                original: alias,
                base: capture,
            },
        )
        .unwrap();
    assert!(matches!(
        store.inspect_original(&second, &aliased).unwrap(),
        Eligibility::Detached(Detachment::AliasedOriginal)
    ));
}

#[test]
fn uncertain_autosave_requires_its_exact_union_and_advances_both_orders() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    assert_eq!(claim.id(), claim.line);
    let first = publish(&store, &claim, &store.observe(&claim).unwrap());
    assert!(first.is_live());
    store.sync_directory = |stage, file| {
        if stage == RecoveryWrite::Head {
            Err(io::Error::other("injected head sync"))
        } else {
            file.sync_all()
        }
    };
    let (candidate, assets) = fixture::fixture();
    let document = candidate.validate(&assets).unwrap();
    let Err(RecoveryError::UncertainHead { uncertainty, .. }) =
        store.publish(&claim, &first, &document, &assets, Association::Untitled {})
    else {
        panic!("uncertain publication");
    };
    let head_path = store.line_path(claim.line).join("head.json");
    let selected = fs::read(&head_path).unwrap();
    let mut foreign = uncertainty.attempted.0.clone();
    foreign.order = foreign.order.next().unwrap();
    fs::write(&head_path, serde_json::to_vec(&foreign).unwrap()).unwrap();
    let before = archive_count(&store, &claim);
    assert!(matches!(
        store.publish_uncertain(
            &claim,
            &uncertainty,
            &document,
            &assets,
            Association::Untitled {}
        ),
        Err(RecoveryError::StaleCapability)
    ));
    assert_eq!(archive_count(&store, &claim), before);
    fs::write(&head_path, selected).unwrap();
    store.sync_directory = |_, file| file.sync_all();
    let published = store
        .publish_uncertain(
            &claim,
            &uncertainty,
            &document,
            &assets,
            Association::Untitled {},
        )
        .unwrap();
    assert!(published.0.order > uncertainty.attempted.0.order);
    assert!(store.load(&claim, &published).is_ok());
}

#[test]
fn original_handle_namespace_is_checked_after_a_parent_alias_changes() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("cache");
    let outside = dir.path().join("outside");
    fs::create_dir(&cache).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(cache.join("original"), b"cache payload must not be decoded").unwrap();
    fs::write(outside.join("original"), b"manual").unwrap();
    let alias = dir.path().join("parent");
    std::os::unix::fs::symlink(&outside, &alias).unwrap();
    let root = NativeRecoveryRoot::new(cache.clone()).unwrap();
    let requested = alias.join("original");
    root.admit(&requested).unwrap();
    fs::remove_file(&alias).unwrap();
    std::os::unix::fs::symlink(&cache, &alias).unwrap();
    let opened = open_regular(&requested, false).unwrap();
    assert!(matches!(
        inspect_original_handle(&opened, &root).unwrap(),
        Some(Detachment::ReservedPath)
    ));
}

#[test]
fn cleanup_failure_returns_the_new_confirmed_head_without_observational_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let live = publish(&store, &claim, &store.observe(&claim).unwrap());
    let obstacle = RecoveryStore::archive_path(
        &store.line_path(claim.line),
        ArchiveLocation::generate().unwrap(),
    );
    fs::create_dir(&obstacle).unwrap();
    let Err(CollectionFailure::Cleanup {
        confirmed,
        source: RecoveryError::NonRegular(path),
    }) = store.collect(&claim, &live)
    else {
        panic!("cleanup must retain its newly confirmed capability");
    };
    assert_eq!(path, obstacle);
    assert!(obstacle.is_dir());
    assert_ne!(*confirmed, live);
    assert!(store.load(&claim, &confirmed).is_ok());
    assert!(matches!(
        store.load(&claim, &live),
        Err(RecoveryError::StaleCapability)
    ));
    fs::remove_dir(&obstacle).unwrap();
    let final_head = store.collect(&claim, &confirmed).unwrap();
    assert!(store.load(&claim, &final_head).is_ok());
    assert_eq!(archive_count(&store, &claim), 1);
}

fn read_metadata_bytes<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
    format: &str,
) -> Result<T, RecoveryError> {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(bytes).unwrap();
    read_json(&mut file, format)
}

fn assert_closed_metadata<T: serde::de::DeserializeOwned>(
    value: &serde_json::Value,
    format: &str,
    object_path: &[&str],
) {
    let bytes = serde_json::to_vec(value).unwrap();
    assert!(read_metadata_bytes::<T>(&bytes, format).is_ok());
    let mut extra = value.clone();
    let mut object = &mut extra;
    for key in object_path {
        object = &mut object[*key];
    }
    object["unexpected"] = true.into();
    assert!(read_metadata_bytes::<T>(&serde_json::to_vec(&extra).unwrap(), format).is_err());
    let mut object = value;
    for key in object_path {
        object = &object[*key];
    }
    for key in object.as_object().unwrap().keys() {
        let mut missing = value.clone();
        let mut target = &mut missing;
        for component in object_path {
            target = &mut target[*component];
        }
        target.as_object_mut().unwrap().remove(key);
        assert!(
            read_metadata_bytes::<T>(&serde_json::to_vec(&missing).unwrap(), format).is_err(),
            "missing {object_path:?}/{key}"
        );
    }
    // Preserve duplicate keys in raw JSON rather than normalizing through Value.
    let original = serde_json::to_string(object).unwrap();
    for (key, field) in object.as_object().unwrap() {
        let duplicate = format!("{{\"{key}\":{field},{}", &original[1..]);
        let raw = serde_json::to_string(value)
            .unwrap()
            .replacen(&original, &duplicate, 1);
        assert!(
            read_metadata_bytes::<T>(raw.as_bytes(), format).is_err(),
            "duplicate {key}"
        );
    }
}

#[test]
fn actual_metadata_reader_rejects_unknown_missing_and_duplicate_variant_fields() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let initial = store.observe(&claim).unwrap();
    let retired = serde_json::to_value(&initial.0).unwrap();
    assert_eq!(retired["body"], serde_json::json!({"state": "retired"}));
    for path in [&[][..], &["body"][..]] {
        assert_closed_metadata::<Head>(&retired, "pertylizer-recovery-head", path);
    }
    let live = publish(&store, &claim, &initial);
    let mut value = serde_json::to_value(&live.0).unwrap();
    assert_eq!(
        value["body"]["association"],
        serde_json::json!({"kind": "untitled"})
    );
    for path in [&[][..], &["body"][..], &["body", "association"][..]] {
        assert_closed_metadata::<Head>(&value, "pertylizer-recovery-head", path);
    }
    value["body"]["association"] = serde_json::to_value(Association::Saved {
        original: dir.path().join("original.ptz.zip"),
        base: PublicationId::generate().unwrap(),
    })
    .unwrap();
    assert_closed_metadata::<Head>(&value, "pertylizer-recovery-head", &["body", "association"]);
    let cache = serde_json::to_value(CacheMetadata::new(store.generation)).unwrap();
    assert_closed_metadata::<CacheMetadata>(&cache, "pertylizer-recovery-cache", &[]);
}

#[test]
fn metadata_reader_dispatches_version_before_body_and_enforces_limit_and_identities() {
    for format in ["pertylizer-recovery-head", "pertylizer-recovery-cache"] {
        let bytes = format!(r#"{{"format":"{format}","version":2,"body":false}}"#);
        assert!(matches!(
            read_metadata_bytes::<Head>(bytes.as_bytes(), format),
            Err(RecoveryError::UnsupportedHead)
        ));
    }
    assert!(matches!(
        read_metadata_bytes::<Head>(&vec![b' '; 65_537], "pertylizer-recovery-head"),
        Err(RecoveryError::MetadataLimit)
    ));
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let claim = store
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let live = publish(&store, &claim, &store.observe(&claim).unwrap());
    let value = serde_json::to_value(&live.0).unwrap();
    for path in [
        &["cache"][..],
        &["line"][..],
        &["body", "capture"][..],
        &["body", "location"][..],
        &["body", "digest"][..],
    ] {
        let mut invalid = value.clone();
        let mut field = &mut invalid;
        for key in path {
            field = &mut field[*key];
        }
        *field = "invalid-identity".into();
        assert!(
            read_metadata_bytes::<Head>(
                &serde_json::to_vec(&invalid).unwrap(),
                "pertylizer-recovery-head"
            )
            .is_err()
        );
    }
}

#[test]
fn concurrent_cache_creation_never_exposes_uninitialized_coordination_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
    std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..8 {
            let barrier = std::sync::Arc::clone(&barrier);
            let root = dir.path();
            workers.push(scope.spawn(move || {
                barrier.wait();
                match RecoveryStore::open(root.into(), ArchiveLimits::DEFAULT) {
                    Ok(store) => Some(store.generation),
                    Err(RecoveryError::Busy) => None,
                    Err(error) => {
                        panic!("initialization must not publish incomplete JSON: {error}")
                    }
                }
            }));
        }
        let generations: Vec<_> = workers
            .into_iter()
            .filter_map(|worker| worker.join().unwrap())
            .collect();
        assert!(!generations.is_empty());
        let reopened = store(&dir);
        assert!(
            generations
                .iter()
                .all(|generation| *generation == reopened.generation)
        );
    });
    let entries: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, vec![std::ffi::OsString::from("coordination.lock")]);
}

#[test]
fn discovery_owns_its_anchor_after_the_original_store_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let original = store(&dir);
    let claim = original
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let id = claim.id();
    let mut lines = original.lines().unwrap();
    drop(original);
    drop(claim);
    let reopened = store(&dir);
    assert_eq!(lines.next().unwrap().unwrap(), id);
    let (_claim, head) = reopened.claim(id).unwrap();
    assert!(!head.is_live());
    assert!(lines.next().is_none());
}

#[test]
fn owned_discovery_rejects_a_replaced_cache_after_its_creator_is_dropped() {
    let parent = tempfile::tempdir().unwrap();
    let path = parent.path().join("cache");
    fs::create_dir(&path).unwrap();
    let original = RecoveryStore::open(path.clone(), ArchiveLimits::DEFAULT).unwrap();
    let mut lines = original.lines().unwrap();
    drop(original);
    fs::rename(&path, parent.path().join("old-cache")).unwrap();
    fs::create_dir(&path).unwrap();
    fs::copy(
        parent.path().join("old-cache/coordination.lock"),
        path.join("coordination.lock"),
    )
    .unwrap();
    let _replacement = RecoveryStore::open(path, ArchiveLimits::DEFAULT).unwrap();
    assert!(matches!(
        lines.next(),
        Some(Err(RecoveryError::StaleCapability))
    ));
    assert!(lines.next().is_none());
}

#[test]
fn dropping_owned_discovery_does_not_release_another_operation_lock() {
    let dir = tempfile::tempdir().unwrap();
    let first = store(&dir);
    let second = store(&dir);
    let cursor = first.lines().unwrap();
    let operation = first.operation().unwrap();
    drop(cursor);
    assert!(matches!(second.operation(), Err(RecoveryError::Busy)));
    drop(operation);
    assert!(second.operation().is_ok());
}

#[test]
fn failed_inspection_retains_the_line_claim_without_repairing_corrupt_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let first = store(&dir);
    let second = store(&dir);
    let claim = first
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let id = claim.id();
    let path = first.line_path(id).join("head.json");
    drop(claim);
    let corrupt = br#"{"format":"pertylizer-recovery-head","version":99}"#;
    fs::write(&path, corrupt).unwrap();
    let (inspection, head) = first.claim_for_inspection(id).unwrap();
    assert!(matches!(head, Err(RecoveryError::UnsupportedHead)));
    assert!(matches!(
        second.claim_for_inspection(id),
        Err(RecoveryError::Busy)
    ));
    assert_eq!(fs::read(&path).unwrap(), corrupt);
    drop(inspection);
    let (inspection, head) = second.claim_for_inspection(id).unwrap();
    assert!(matches!(head, Err(RecoveryError::UnsupportedHead)));
    drop(inspection);
    assert_eq!(fs::read(&path).unwrap(), corrupt);
}

#[test]
fn failed_archive_inspection_retains_claim_and_never_manufactures_a_valid_head() {
    let dir = tempfile::tempdir().unwrap();
    let first = store(&dir);
    let second = store(&dir);
    let claim = first
        .new_line(RecoveryLineSeed::generate().unwrap())
        .unwrap();
    let observed = first.observe(&claim).unwrap();
    let live = publish(&first, &claim, &observed);
    let HeadState::Live { location, .. } = live.0.body else {
        panic!("expected live head")
    };
    let id = claim.id();
    let archive = RecoveryStore::archive_path(&first.line_path(id), location);
    drop(claim);
    fs::write(&archive, b"corrupt archive").unwrap();
    let (inspection, head) = first.claim_for_inspection(id).unwrap();
    assert!(head.is_err());
    assert!(matches!(second.claim(id), Err(RecoveryError::Busy)));
    assert_eq!(fs::read(&archive).unwrap(), b"corrupt archive");
    drop(inspection);
    assert!(second.claim(id).is_err());
}

#[test]
fn process_exit_at_archive_and_head_publication_boundaries_recovers_complete_old_or_new_capture() {
    const ROOT: &str = "PERTYLIZER_TEST_RECOVERY_PROCESS_ROOT";
    const POINT: &str = "PERTYLIZER_TEST_RECOVERY_PROCESS_CUT";
    if let Some(root) = std::env::var_os(ROOT) {
        let store = RecoveryStore::open(root.into(), ArchiveLimits::DEFAULT).unwrap();
        let line = store.lines().unwrap().next().unwrap().unwrap();
        let (claim, head) = store.claim(line).unwrap();
        let (mut candidate, assets) = fixture::fixture();
        candidate.metadata.name = "Next capture".into();
        let document = candidate.validate(&assets).unwrap();
        crate::io::atomic::crash_probe::arm(std::env::var(POINT).unwrap());
        let _unexpected_publication = store
            .publish(&claim, &head, &document, &assets, Association::Untitled {})
            .unwrap();
        panic!("child missed the requested publication boundary")
    }
    for kind in ["archive", "head"] {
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
            let dir = tempfile::tempdir().unwrap();
            let line = {
                let store = store(&dir);
                let claim = store
                    .new_line(RecoveryLineSeed::generate().unwrap())
                    .unwrap();
                let _first = publish(&store, &claim, &store.observe(&claim).unwrap());
                claim.id()
            };
            let cut = format!("{kind}/{step}");
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "io::native_recovery::tests::process_exit_at_archive_and_head_publication_boundaries_recovers_complete_old_or_new_capture", "--nocapture"])
                .env(ROOT, dir.path()).env(POINT, &cut).output().unwrap();
            assert_eq!(
                output.status.code(),
                Some(75),
                "{cut}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let restarted = store(&dir);
            let (claim, head) = restarted.claim(line).unwrap();
            let DecodedArchive::Native {
                document, assets, ..
            } = restarted.load(&claim, &head).unwrap()
            else {
                panic!("expected native archive at {cut}");
            };
            let (mut candidate, expected_assets) = fixture::fixture();
            if kind == "head" && matches!(step, "after-replace" | "after-directory-sync") {
                candidate.metadata.name = "Next capture".into();
            }
            assert_eq!(
                *document,
                candidate.validate(&expected_assets).unwrap(),
                "{cut}"
            );
            for asset in expected_assets.iter() {
                assert_eq!(
                    assets.get(asset.id(), asset.encoding()).unwrap().bytes(),
                    asset.bytes(),
                    "{cut}"
                );
            }
        }
    }
}
