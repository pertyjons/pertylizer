//! Root authority and request provenance controls; no frontend retirement witness.
use super::*;
use crate::{
    authoring::NamespaceGenerationError, conversion::source::*, format::FormatReadLimits,
    identity::ProjectNamespace, json::CanonicalJsonDepth,
};
fn root(pending: usize, instances: usize) -> ProjectFileRoot<MemoryBackend> {
    let mut backend = MemoryBackend::default();
    let data = application();
    backend.seed(&path("native-a"), &data);
    backend.seed(&path("native-b"), &data);
    backend.seed(&path("native-c"), &data);
    ProjectFileRoot::new(
        backend,
        limits(),
        FileOpenLimits {
            instances: OpenInstanceCount::new(instances),
            pending: PendingProjectOpenCount::new(pending),
            captured_namespaces: CapturedNamespaceCount::new(2),
        },
    )
    .unwrap()
}
fn source() -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            br#"{"file_type":"project","version":"1.1","instruments":[],"song":{}}"#,
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(10_000),
                values: JsonValueCount::new(1000),
                pointers: JsonPointerBytes::new(100_000),
                depth: CanonicalJsonDepth::try_from(64).unwrap(),
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn intent(application: &ApplicationService<()>) -> ManagedReplacementIntent {
    ManagedReplacementIntent {
        expected: application.read().snapshot().revision().expected(),
        history: application.history_state().unwrap(),
        close: CloseDisposition::Discard,
    }
}
#[test]
fn root_keeps_one_mint_across_initial_native_and_recovered_lifetimes() {
    let mut backend = MemoryBackend::default();
    let data = application();
    backend.seed(&path("native"), &data);
    let recovery = backend.historical_line(None).unwrap();
    backend.files.insert(
        recovery.as_path().to_path_buf(),
        serde_json::to_vec(data.read().snapshot().document()).unwrap(),
    );
    backend.offered = Some(recovery.as_path().to_path_buf());
    let mut root = ProjectFileRoot::new(
        backend,
        limits(),
        FileOpenLimits {
            instances: OpenInstanceCount::new(3),
            pending: PendingProjectOpenCount::new(2),
            captured_namespaces: CapturedNamespaceCount::new(2),
        },
    )
    .unwrap();
    let offer = ordinary_offer(root.offer_recovery().unwrap());
    let (initial_id, initial) = root.create_initial::<()>(application_limits()).unwrap();
    let initial_revision = initial.read().snapshot().revision();
    assert_eq!(
        root.files().observe(&initial_id, &initial).unwrap().dirty,
        DirtyState::Unsaved
    );
    let _closed = root
        .close(&initial_id, &initial, CloseDisposition::Discard)
        .unwrap();
    let (native_id, native) = root
        .open_native::<()>(path("native"), application_limits())
        .unwrap();
    assert_ne!(initial_revision, native.read().snapshot().revision());
    assert_eq!(
        root.files().observe(&native_id, &native).unwrap().dirty,
        DirtyState::Clean
    );
    let _closed = root
        .close(&native_id, &native, CloseDisposition::Clean)
        .unwrap();
    let recovered = root
        .open_recovered::<()>(&offer, application_limits())
        .unwrap();
    assert_ne!(
        native.read().snapshot().revision(),
        recovered.application.read().snapshot().revision()
    );
    assert_eq!(root.registered_instance_count().get(), 3);
    let _closed = root
        .close(
            &recovered.session,
            &recovered.application,
            CloseDisposition::Discard,
        )
        .unwrap();
    assert!(matches!(
        root.open_native::<()>(path("native"), application_limits()),
        Err(FileOpenError::File(SaveError::Open(
            crate::authoring::revision::RevisionError::Mint(
                crate::authoring::revision::InstanceMintError::Capacity
            )
        )))
    ));
    assert_eq!(root.registered_instance_count().get(), 3);
}
#[test]
fn import_namespace_excludes_admitted_sources_and_pending_reservations_in_eight_attempts() {
    let mut root = root(2, 4);
    let (session, incumbent) = root
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let admitted = incumbent
        .read()
        .snapshot()
        .document()
        .data()
        .allocation
        .namespace();
    let captured = ProjectNamespace::from_bytes([211; 16]);
    let first = ProjectNamespace::from_bytes([212; 16]);
    let second = ProjectNamespace::from_bytes([213; 16]);
    let mut candidates = [admitted, captured, first].into_iter();
    let job = root
        .begin_import_with(
            &session,
            &incumbent,
            intent(&incumbent),
            source(),
            &[captured],
            |bytes| {
                bytes.copy_from_slice(candidates.next().unwrap().as_bytes());
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(job.namespace(), first);
    let mut candidates = [first, second].into_iter();
    let sibling = root
        .begin_import_with(
            &session,
            &incumbent,
            intent(&incumbent),
            source(),
            &[],
            |bytes| {
                bytes.copy_from_slice(candidates.next().unwrap().as_bytes());
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(sibling.namespace(), second);
    root.cancel_import(&job).unwrap();
    let mut attempts = 0;
    assert!(matches!(
        root.begin_import_with(
            &session,
            &incumbent,
            intent(&incumbent),
            source(),
            &[],
            |bytes| {
                attempts += 1;
                bytes.copy_from_slice(admitted.as_bytes());
                Ok(())
            }
        ),
        Err(FileOpenError::Namespace(
            NamespaceGenerationError::CollisionLimit
        ))
    ));
    assert_eq!(attempts, 8);
    root.check_import(&sibling, &incumbent).unwrap();
    assert_eq!(root.registered_instance_count().get(), 1);
}
#[test]
fn native_copies_may_share_a_namespace_and_both_exclude_fresh_generation() {
    let mut root = root(1, 4);
    let (first, a) = root
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let namespace = a.read().snapshot().document().data().allocation.namespace();
    assert!(matches!(
        root.begin_import_with(&first, &a, intent(&a), source(), &[], |bytes| {
            bytes.copy_from_slice(namespace.as_bytes());
            Ok(())
        }),
        Err(FileOpenError::Namespace(
            NamespaceGenerationError::CollisionLimit
        ))
    ));
    let (second, b) = root
        .open_native::<()>(path("native-b"), application_limits())
        .unwrap();
    let namespace = a.read().snapshot().document().data().allocation.namespace();
    assert_eq!(
        namespace,
        b.read().snapshot().document().data().allocation.namespace()
    );
    assert_ne!(
        a.read().snapshot().revision(),
        b.read().snapshot().revision()
    );
    let _closed = root.close(&first, &a, CloseDisposition::Clean).unwrap();
    assert!(matches!(
        root.begin_import_with(&second, &b, intent(&b), source(), &[], |bytes| {
            bytes.copy_from_slice(namespace.as_bytes());
            Ok(())
        }),
        Err(FileOpenError::Namespace(
            NamespaceGenerationError::CollisionLimit
        ))
    ));
}
#[test]
fn foreign_cancelled_and_expired_session_jobs_never_gain_open_authority() {
    let mut a = root(1, 4);
    let mut b = root(1, 4);
    let (session, incumbent) = a
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let job = a
        .begin_import(&session, &incumbent, intent(&incumbent), source(), &[])
        .unwrap();
    assert!(matches!(
        b.check_import(&job, &incumbent),
        Err(FileOpenError::ExpiredRequest)
    ));
    assert!(matches!(
        b.cancel_import(&job),
        Err(FileOpenError::ExpiredRequest)
    ));
    a.check_import(&job, &incumbent).unwrap();
    a.cancel_import(&job).unwrap();
    assert!(matches!(
        a.check_import(&job, &incumbent),
        Err(FileOpenError::ExpiredRequest)
    ));
    assert!(matches!(
        a.cancel_import(&job),
        Err(FileOpenError::ExpiredRequest)
    ));
    let job = a
        .begin_import(&session, &incumbent, intent(&incumbent), source(), &[])
        .unwrap();
    let _closed = a
        .close(&session, &incumbent, CloseDisposition::Clean)
        .unwrap();
    assert!(matches!(
        a.check_import(&job, &incumbent),
        Err(FileOpenError::ExpiredRequest)
    ));
    assert!(matches!(
        a.cancel_import(&job),
        Err(FileOpenError::ExpiredRequest)
    ));
    assert_eq!(a.registered_instance_count().get(), 1);
}
#[test]
fn bounded_pending_and_source_metadata_refuse_before_entropy_or_instance_minting() {
    let mut root = root(1, 4);
    let (session, incumbent) = root
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let job = root
        .begin_import(&session, &incumbent, intent(&incumbent), source(), &[])
        .unwrap();
    let mut entropy = false;
    assert!(matches!(
        root.begin_import_with(
            &session,
            &incumbent,
            intent(&incumbent),
            source(),
            &[],
            |_| {
                entropy = true;
                Ok(())
            }
        ),
        Err(FileOpenError::Capacity)
    ));
    assert!(!entropy);
    root.cancel_import(&job).unwrap();
    assert!(matches!(
        root.begin_import_with(
            &session,
            &incumbent,
            intent(&incumbent),
            source(),
            &[ProjectNamespace::from_bytes([1; 16]); 3],
            |_| {
                entropy = true;
                Ok(())
            }
        ),
        Err(FileOpenError::Capacity)
    ));
    assert!(!entropy);
    assert_eq!(root.registered_instance_count().get(), 1);
}

#[test]
fn changed_incumbent_refuses_stale_jobs_and_start_intents_without_minting() {
    let mut root = root(2, 4);
    let (session, mut incumbent) = root
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let original = intent(&incumbent);
    let job = root
        .begin_import(&session, &incumbent, original, source(), &[])
        .unwrap();
    pitch(&mut incumbent, 69);
    assert_eq!(
        original.expected.instance(),
        incumbent.read().snapshot().revision().instance()
    );
    assert!(matches!(
        root.check_import(&job, &incumbent),
        Err(FileOpenError::ChangedIncumbent)
    ));
    assert!(matches!(
        root.begin_import(&session, &incumbent, original, source(), &[]),
        Err(FileOpenError::ChangedIncumbent)
    ));
    let stale_history = ManagedReplacementIntent {
        expected: incumbent.read().snapshot().revision().expected(),
        ..original
    };
    assert!(matches!(
        root.begin_import(&session, &incumbent, stale_history, source(), &[]),
        Err(FileOpenError::ChangedIncumbent)
    ));
    assert_eq!(root.registered_instance_count().get(), 1);
    root.cancel_import(&job).unwrap();
}

#[test]
fn dropped_worker_requests_can_be_cancelled_by_session_without_reusing_instance_tokens() {
    let mut root = root(1, 4);
    let (session, incumbent) = root
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let job = root
        .begin_import(&session, &incumbent, intent(&incumbent), source(), &[])
        .unwrap();
    drop(job);
    assert!(matches!(
        root.begin_import(&session, &incumbent, intent(&incumbent), source(), &[]),
        Err(FileOpenError::Capacity)
    ));
    assert_eq!(root.cancel_imports(&session).unwrap().get(), 1);
    assert_eq!(root.cancel_imports(&session).unwrap().get(), 0);
    let replacement = root
        .begin_import(&session, &incumbent, intent(&incumbent), source(), &[])
        .unwrap();
    root.check_import(&replacement, &incumbent).unwrap();
    root.cancel_import(&replacement).unwrap();
    assert_eq!(root.registered_instance_count().get(), 1);
}

#[test]
fn ordinary_initial_registration_refusals_preserve_instance_capacity_and_live_session_errors() {
    let mut root = root(1, 8);
    let (session, incumbent) = root.create_initial::<()>(application_limits()).unwrap();
    for _ in 0..3 {
        let _additional = root.create_initial::<()>(application_limits()).unwrap();
    }
    for _ in 0..8 {
        assert!(matches!(
            root.create_initial::<()>(application_limits()),
            Err(FileOpenError::File(SaveError::Capacity))
        ));
    }
    assert_eq!(root.registered_instance_count().get(), 4);
    assert_eq!(
        root.files().observe(&session, &incumbent).unwrap().dirty,
        DirtyState::Unsaved
    );
    let mut foreign = self::root(1, 4);
    assert!(matches!(
        foreign.close(&session, &incumbent, CloseDisposition::Discard),
        Err(FileOpenError::File(SaveError::ForeignHost))
    ));
    let _closed = root
        .close(&session, &incumbent, CloseDisposition::Discard)
        .unwrap();
    assert!(matches!(
        root.close(&session, &incumbent, CloseDisposition::Discard),
        Err(FileOpenError::File(SaveError::ExpiredSession))
    ));
    let _new = root.create_initial::<()>(application_limits()).unwrap();
    assert_eq!(root.registered_instance_count().get(), 5);
}

#[test]
fn root_reports_session_capacity_and_keeps_destination_ownership_visible_when_full() {
    let mut root = root(1, 8);
    let _first = root
        .open_native::<()>(path("native-a"), application_limits())
        .unwrap();
    let _second = root
        .open_native::<()>(path("native-b"), application_limits())
        .unwrap();
    let _third = root.create_initial::<()>(application_limits()).unwrap();
    let _fourth = root
        .open_native::<()>(path("native-c"), application_limits())
        .unwrap();
    assert!(matches!(
        root.open_native::<()>(path("missing"), application_limits()),
        Err(FileOpenError::File(SaveError::Capacity))
    ));
    assert!(matches!(
        root.open_native::<()>(path("native-a"), application_limits()),
        Err(FileOpenError::File(SaveError::DestinationOwned))
    ));
    assert_eq!(root.registered_instance_count().get(), 4);
}

#[test]
fn root_initial_storage_refusal_happens_before_instance_minting() {
    let minimum = host().retained_storage_bytes().unwrap();
    let mut small = limits();
    small.storage = minimum;
    let mut root = ProjectFileRoot::new(
        MemoryBackend::default(),
        small,
        FileOpenLimits {
            instances: OpenInstanceCount::new(1),
            pending: PendingProjectOpenCount::new(1),
            captured_namespaces: CapturedNamespaceCount::new(1),
        },
    )
    .unwrap();
    assert!(matches!(
        root.create_initial::<()>(application_limits()),
        Err(FileOpenError::File(SaveError::Capacity))
    ));
    assert_eq!(root.registered_instance_count().get(), 0);
}

#[test]
fn recovered_and_new_untitled_documents_have_independent_lifetimes() {
    let mut backend = MemoryBackend::default();
    let data = application();
    let slot = backend.historical_line(None).unwrap();
    backend.files.insert(
        slot.as_path().to_path_buf(),
        serde_json::to_vec(data.read().snapshot().document()).unwrap(),
    );
    backend.offered = Some(slot.as_path().to_path_buf());
    let mut root = ProjectFileRoot::new(
        backend,
        limits(),
        FileOpenLimits {
            instances: OpenInstanceCount::new(2),
            pending: PendingProjectOpenCount::new(1),
            captured_namespaces: CapturedNamespaceCount::new(1),
        },
    )
    .unwrap();
    let offer = ordinary_offer(root.offer_recovery().unwrap());
    let (session, incumbent) = root.create_initial::<()>(application_limits()).unwrap();
    let recovered = root
        .open_recovered::<()>(&offer, application_limits())
        .unwrap();
    assert_eq!(root.registered_instance_count().get(), 2);
    assert_eq!(
        root.files()
            .observe(&recovered.session, &recovered.application)
            .unwrap()
            .dirty,
        DirtyState::Unsaved
    );
    assert!(root.files().observe(&session, &incumbent).is_ok());
    assert!(
        !root
            .files()
            .observe(&session, &incumbent)
            .unwrap()
            .recovery_blocked_by_offer
    );
}

#[test]
fn explicit_unsaved_recovery_through_root_never_claims_the_associated_manual_path() {
    let mut backend = MemoryBackend::default();
    let data = application();
    let manual = path("manual-for-inspection");
    let slot = path("recovery/explicit-unsaved");
    backend.seed(&manual, &data);
    backend.seed(&slot, &data);
    backend.publications.insert(
        manual.as_path().into(),
        crate::format::PublicationId::from([9; 32]),
    );
    backend
        .recovery_originals
        .insert(slot.as_path().into(), Some(manual.as_path().into()));
    backend.offered = Some(slot.as_path().into());
    let mut root = ProjectFileRoot::new(
        backend,
        limits(),
        FileOpenLimits {
            instances: OpenInstanceCount::new(2),
            pending: PendingProjectOpenCount::new(0),
            captured_namespaces: CapturedNamespaceCount::new(2),
        },
    )
    .unwrap();
    let (manual_id, manual_app) = root
        .open_native::<()>(manual, application_limits())
        .unwrap();
    let offer = ordinary_offer(root.offer_recovery().unwrap());
    let recovered = root
        .open_recovery_unsaved::<()>(&offer, application_limits())
        .unwrap();
    assert!(
        root.files()
            .active_path(&recovered.session)
            .unwrap()
            .is_none()
    );
    let state = root
        .files()
        .observe(&recovered.session, &recovered.application)
        .unwrap();
    assert_eq!(state.dirty, DirtyState::Unsaved);
    assert!(state.recovery_base_publication.is_none());
    assert!(state.saved_publication.is_none());
    assert!(root.files().active_path(&manual_id).unwrap().is_some());
    assert_eq!(
        root.files().observe(&manual_id, &manual_app).unwrap().dirty,
        DirtyState::Clean
    );
    let claim = root
        .files()
        .session_recovery(&recovered.session)
        .unwrap()
        .unwrap();
    let abandoned = root.abandon_recovery(&claim).unwrap();
    assert_eq!(abandoned.session.as_ref(), Some(&recovered.session));
    root.retry_recovery_allocation(&recovered.session).unwrap();
    assert!(
        !root
            .files()
            .observe(&recovered.session, &recovered.application)
            .unwrap()
            .recovery_allocation_failed
    );
}
