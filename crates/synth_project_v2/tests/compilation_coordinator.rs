//! Tracker/service conformance only. Actual renderer/host acknowledgement and
//! audio preservation require the separate native integration witness.
#[path = "support/note_rack_fixture.rs"]
mod canonical_fixture;
use synth_project_v2::{
    authoring::{
        application::ApplicationService,
        compilation::*,
        operations::*,
        revision::{OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot},
    },
    document::TrackMetadata,
    values::ProjectColor,
};
fn core() -> ApplicationCore {
    let (candidate, assets) = canonical_fixture::fixture();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    ApplicationCore::new(
        owner,
        ApplicationLimits {
            operations: OperationCount::new(16),
            document_bytes: DocumentByteCount::new(1_000_000),
            history_units: HistoryUnitCount::new(32),
            retained_asset_bytes: RetainedAssetByteCount::new(1_000_000),
            preparation_bytes: PreparationByteCount::new(4_000_000),
            copy_entities: synth_project_v2::authoring::copy::CopyEntityCount::new(4096),
            copy_choices: synth_project_v2::authoring::copy::CopyChoiceCount::new(4096),
        },
    )
    .unwrap()
}
fn edit() -> AtomicEdit {
    AtomicEdit::single(ProjectOperation::CreateTrack(CreateTrack::Automation {
        metadata: TrackMetadata {
            name: "Runtime edit".into(),
            description: String::new(),
            color: ProjectColor::new([0; 4]),
        },
        enabled: true,
        target: None,
    }))
}
fn advance(core: &mut ApplicationCore) -> ProjectSnapshot {
    let expected = core.snapshot().revision().expected();
    let result = core.execute(expected, edit()).unwrap();
    assert_eq!(result.effect(), OperationEffect::Complete);
    core.snapshot()
}
fn diagnostic(code: RuntimeDiagnosticCode) -> RuntimeDiagnostics {
    RuntimeDiagnostics::new(vec![RuntimeDiagnostic {
        code,
        message: "Actual bounded host/compiler refusal".into(),
    }])
    .unwrap()
}
fn install_initial(coordinator: &mut CompilationCoordinator<&'static str>) {
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        coordinator
            .finish_compilation(ticket, Ok("initial"))
            .unwrap(),
        CompilationCompletion::Prepared
    ));
    assert_eq!(coordinator.observation().audible(), None);
    let (plan, token) = coordinator.take_activation().unwrap().unwrap().into_parts();
    assert_eq!(plan, "initial");
    assert_eq!(coordinator.observation().audible(), None);
    coordinator.confirm_activation(token).unwrap();
}
#[test]
fn preparation_and_host_queue_never_claim_audible_activation() {
    let core = core();
    let initial = core.snapshot();
    let mut coordinator = CompilationCoordinator::new(initial.clone());
    assert_eq!(coordinator.observation().queued(), Some(initial.revision()));
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    assert_eq!(ticket.snapshot().document(), initial.document());
    assert_eq!(ticket.compile_impact(), CompileImpact::Plan);
    assert_eq!(
        coordinator.observation().compiling(),
        Some(initial.revision())
    );
    assert!(matches!(
        coordinator
            .finish_compilation(ticket, Ok("prepared"))
            .unwrap(),
        CompilationCompletion::Prepared
    ));
    let ready = coordinator.observation();
    assert_eq!(ready.prepared(), Some(initial.revision()));
    assert_eq!(ready.audible(), None);
    let (_, token) = coordinator.take_activation().unwrap().unwrap().into_parts();
    assert_eq!(
        coordinator.observation().installing(),
        Some(initial.revision())
    );
    assert_eq!(coordinator.observation().audible(), None);
    coordinator.confirm_activation(token).unwrap();
    assert_eq!(
        coordinator.observation().audible(),
        Some(initial.revision())
    );
}
#[test]
fn superseded_compilation_is_not_installed_and_failure_preserves_prior_audible_revision() {
    let mut core = core();
    let initial = core.snapshot();
    let mut coordinator = CompilationCoordinator::new(initial.clone());
    install_initial(&mut coordinator);
    let first = advance(&mut core);
    coordinator
        .request(first.clone(), CompileImpact::Plan)
        .unwrap();
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    let second = advance(&mut core);
    coordinator
        .request(second.clone(), CompileImpact::Controls)
        .unwrap();
    let third = advance(&mut core);
    coordinator
        .request(third.clone(), CompileImpact::Controls)
        .unwrap();
    let observation = coordinator.observation();
    assert_eq!(observation.compiling(), Some(first.revision()));
    assert_eq!(observation.queued(), Some(third.revision()));
    assert!(matches!(
        coordinator
            .finish_compilation(ticket, Ok("obsolete"))
            .unwrap(),
        CompilationCompletion::Superseded(Ok("obsolete"))
    ));
    assert!(coordinator.take_activation().unwrap().is_none());
    let latest = coordinator.begin_compilation().unwrap().unwrap();
    assert_eq!(latest.snapshot().revision(), third.revision());
    assert_eq!(latest.compile_impact(), CompileImpact::Plan);
    assert!(matches!(
        coordinator
            .finish_compilation(
                latest,
                Err(diagnostic(RuntimeDiagnosticCode::CompilationFailed))
            )
            .unwrap(),
        CompilationCompletion::Failed
    ));
    let rejected = coordinator.observation();
    assert_eq!(rejected.editing(), third.revision());
    assert_eq!(rejected.audible(), Some(initial.revision()));
    assert_eq!(
        rejected.last_failure().unwrap().revision(),
        third.revision()
    );
    assert_eq!(core.snapshot().document(), third.document());
    assert_eq!(initial.document().data().tracks.len(), 1);
}
#[test]
fn queued_and_prepared_work_coalesce_without_hiding_a_real_pending_host_transfer() {
    let mut core = core();
    let initial = core.snapshot();
    let mut coordinator = CompilationCoordinator::new(initial.clone());
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        coordinator
            .finish_compilation(ticket, Ok("initial"))
            .unwrap(),
        CompilationCompletion::Prepared
    ));
    let (_, old_token) = coordinator.take_activation().unwrap().unwrap().into_parts();
    let first = advance(&mut core);
    coordinator
        .request(first.clone(), CompileImpact::Controls)
        .unwrap();
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        coordinator.finish_compilation(ticket, Ok("new")).unwrap(),
        CompilationCompletion::Prepared
    ));
    assert_eq!(
        coordinator.take_activation().unwrap_err(),
        CoordinatorError::ActivationInFlight
    );
    let before = coordinator.observation();
    assert_eq!(before.installing(), Some(initial.revision()));
    assert_eq!(before.prepared(), Some(first.revision()));
    assert_eq!(before.audible(), None);
    coordinator.confirm_activation(old_token).unwrap();
    assert_eq!(
        coordinator.observation().audible(),
        Some(initial.revision())
    );
    let (_, token) = coordinator.take_activation().unwrap().unwrap().into_parts();
    coordinator
        .refuse_activation(token, diagnostic(RuntimeDiagnosticCode::AdmissionRefused))
        .unwrap();
    let refused = coordinator.observation();
    assert_eq!(refused.audible(), Some(initial.revision()));
    assert_eq!(refused.last_failure().unwrap().revision(), first.revision());
    coordinator
        .request(first.clone(), CompileImpact::Controls)
        .unwrap();
    let retry = coordinator.begin_compilation().unwrap().unwrap();
    assert_eq!(retry.snapshot().revision(), first.revision());
}
#[test]
fn a_new_edit_discards_prepared_stale_work_and_editor_only_edits_do_not_compile() {
    let mut core = core();
    let initial = core.snapshot();
    let mut coordinator = CompilationCoordinator::new(initial.clone());
    install_initial(&mut coordinator);
    let first = advance(&mut core);
    coordinator
        .request(first.clone(), CompileImpact::None)
        .unwrap();
    assert_eq!(coordinator.observation().editing(), first.revision());
    assert_eq!(
        coordinator.observation().audible(),
        Some(initial.revision())
    );
    assert!(coordinator.begin_compilation().unwrap().is_none());
    coordinator
        .request(first.clone(), CompileImpact::Controls)
        .unwrap();
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        coordinator
            .finish_compilation(ticket, Ok("stale ready"))
            .unwrap(),
        CompilationCompletion::Prepared
    ));
    let second = advance(&mut core);
    coordinator
        .request(second.clone(), CompileImpact::Controls)
        .unwrap();
    assert_eq!(coordinator.observation().prepared(), None);
    assert!(coordinator.take_activation().unwrap().is_none());
    assert_eq!(
        coordinator
            .begin_compilation()
            .unwrap()
            .unwrap()
            .snapshot()
            .revision(),
        second.revision()
    );
}
#[test]
fn foreign_lifetimes_stale_snapshots_and_ended_session_tickets_never_cross_authority() {
    let mut core = core();
    let initial = core.snapshot();
    let mut coordinator = CompilationCoordinator::<&str>::new(initial.clone());
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    let other = self::core();
    assert_eq!(
        coordinator.request(other.snapshot(), CompileImpact::Plan),
        Err(CoordinatorError::ForeignLifetime)
    );
    let next = advance(&mut core);
    coordinator
        .request(next.clone(), CompileImpact::Plan)
        .unwrap();
    assert_eq!(
        coordinator.request(initial, CompileImpact::Plan),
        Err(CoordinatorError::StaleSnapshot)
    );
    let session = coordinator.observation().session();
    coordinator.observe_session_ended().unwrap();
    assert_eq!(coordinator.observation().audible(), None);
    assert!(coordinator.observation().is_ended());
    let restarted = coordinator.begin_session().unwrap();
    assert_ne!(session, restarted);
    assert!(matches!(
        coordinator.finish_compilation(ticket, Ok("old session")),
        Err(CoordinatorError::ForeignTicket)
    ));
    assert_eq!(coordinator.observation().queued(), Some(next.revision()));
    assert_eq!(coordinator.observation().audible(), None);
}
#[test]
fn application_commit_and_runtime_failure_are_separate_truthful_read_results() {
    let core = core();
    let initial = core.snapshot();
    let mut service = ApplicationService::new(core);
    let ticket = service.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        service.finish_compilation(ticket, Ok("first")).unwrap(),
        CompilationCompletion::Prepared
    ));
    let (_, token) = service.take_activation().unwrap().unwrap().into_parts();
    service.confirm_activation(token).unwrap();
    let committed = service
        .execute(initial.revision().expected(), edit())
        .unwrap();
    assert_eq!(committed.operation().effect(), OperationEffect::Complete);
    assert!(committed.scheduling_failure().is_none());
    let revision = committed.operation().result_revision();
    assert_eq!(committed.runtime().editing(), revision);
    assert_eq!(committed.runtime().audible(), Some(initial.revision()));
    let ticket = service.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        service
            .finish_compilation(
                ticket,
                Err(diagnostic(RuntimeDiagnosticCode::CompilationFailed))
            )
            .unwrap(),
        CompilationCompletion::Failed
    ));
    let read = service.read();
    assert_eq!(read.snapshot().revision(), revision);
    assert_eq!(read.runtime().editing(), revision);
    assert_eq!(read.runtime().audible(), Some(initial.revision()));
    assert_eq!(read.runtime().last_failure().unwrap().revision(), revision);
    assert_eq!(service.history().len(), 1);
    let conflict = service
        .execute(initial.revision().expected(), edit())
        .unwrap();
    assert_eq!(conflict.operation().effect(), OperationEffect::None);
    assert_eq!(conflict.runtime().editing(), revision);
    assert_eq!(service.history().len(), 1);
}
#[test]
fn refusal_payload_is_checked_before_a_work_capability_is_consumed() {
    assert!(matches!(
        RuntimeDiagnostics::new(vec![]),
        Err(CoordinatorError::EmptyDiagnostic)
    ));
    assert!(matches!(
        RuntimeDiagnostics::new(vec![RuntimeDiagnostic {
            code: RuntimeDiagnosticCode::CompilationFailed,
            message: "  ".into()
        }]),
        Err(CoordinatorError::EmptyDiagnostic)
    ));
    let core = core();
    let mut coordinator = CompilationCoordinator::<&str>::new(core.snapshot());
    let ticket = coordinator.begin_compilation().unwrap().unwrap();
    assert!(matches!(
        coordinator
            .finish_compilation(
                ticket,
                Err(diagnostic(RuntimeDiagnosticCode::CompilationFailed))
            )
            .unwrap(),
        CompilationCompletion::Failed
    ));
}

#[test]
fn editing_while_runtime_is_ended_is_retained_for_the_next_session() {
    let mut service = ApplicationService::<&str>::new(core());
    service.observe_session_ended().unwrap();
    let before = service.read();
    let changed = service
        .execute(before.snapshot().revision().expected(), edit())
        .unwrap();
    assert_eq!(changed.operation().effect(), OperationEffect::Complete);
    assert!(changed.scheduling_failure().is_none());
    assert!(changed.runtime().is_ended());
    assert_eq!(
        changed.runtime().editing(),
        changed.operation().result_revision()
    );
    assert_eq!(changed.runtime().audible(), None);
    let restarted = service.begin_session().unwrap();
    assert_eq!(restarted, service.read().runtime().session());
    let next = service.begin_compilation().unwrap().unwrap();
    assert_eq!(
        next.snapshot().revision(),
        changed.operation().result_revision()
    );
}
