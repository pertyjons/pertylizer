//! Real compiler/exact-renderer witness for application revision telemetry.
//!
//! The development host owns one exact StreamControl/PreparedRenderer pair and
//! confirms activation only after that renderer successfully produces a block
//! containing the fixture's audible signal. This is a synchronous, exclusively
//! owned harness acknowledgement, not an OS device/presentation acknowledgement.
//! It proves no concurrent callback transfer, fade, device stop or live-plan
//! retirement protocol. SessionControl currently accepts keyed streams; these
//! original exact note references are never converted to keyed input. A shipping
//! host still needs an exact-compatible owning transfer/retirement adapter and
//! must pair its actual activation acknowledgement with the application token.

use super::*;
use owned_patch::NativeProgram;
use synth_engine_v2::render::PreparedRenderer;
use synth_project_v2::authoring::{
    application::ApplicationService,
    compilation::{
        ActivationToken, CompilationCompletion, RuntimeDiagnostic, RuntimeDiagnosticCode,
        RuntimeDiagnostics,
    },
    operations::{
        ApplicationCore, ApplicationLimits, AtomicEdit, DocumentByteCount, HistoryUnitCount,
        OperationCount, OperationEffect, ParameterBaseValue, PreparationByteCount,
        ProjectOperation, RetainedAssetByteCount,
    },
};

struct ExactDevelopmentHost {
    program: NativeProgram,
    // Retain the original cold owner alongside its prepared exact scheduler.
    control: StreamControl,
    renderer: PreparedRenderer,
    scheduler: CompiledEventScheduler,
    arbiter: PublicationArbiter,
}
impl ExactDevelopmentHost {
    fn prepare(program: NativeProgram) -> Self {
        let (mut control, renderer) = StreamControl::open(
            program.plan().clone(),
            StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
        )
        .unwrap();
        let scheduler =
            CompiledEventScheduler::prepare_exact(&mut control, program.notes().stream()).unwrap();
        Self {
            program,
            control,
            renderer,
            scheduler,
            arbiter: PublicationArbiter::prepare(&profile()).unwrap(),
        }
    }
    fn render(&mut self) -> Vec<f32> {
        let mut samples = vec![0.0; 512];
        let block = AudioBlockMut::new(&mut samples, 256, ChannelLayout::Stereo).unwrap();
        let measured = allocation_counter::measure(|| {
            self.scheduler
                .render(&mut self.renderer, &mut self.arbiter, block)
                .unwrap()
        });
        assert_eq!(measured.count_total, 0, "actual exact callback allocated");
        // With zero allocations, a zero net count also excludes deallocations
        // of heap objects allocated before the measured callback.
        assert_eq!(
            measured.count_current, 0,
            "actual exact callback reclaimed heap storage"
        );
        assert_eq!(measured.bytes_current, 0);
        assert!(
            samples.iter().any(|s| s.abs() > 0.1),
            "fixture must remain audible"
        );
        samples
    }
}

fn service() -> ApplicationService<NativeProgram> {
    let (mut data, assets) = fixture();
    // Keep the actual 4096-frame sample voice alive throughout all witness
    // blocks, including compilation/refusal observations between callbacks.
    data.patterns[0].notes[0].duration = Some(TickSpan::new(960));
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(data, assets)
        .unwrap();
    ApplicationService::new(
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
        .unwrap(),
    )
}
fn compile_captured(snapshot: &ProjectSnapshot) -> Result<NativeProgram, RuntimeDiagnostics> {
    owned_patch::compile(
        snapshot,
        &requests(snapshot),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .map_err(|error| {
        RuntimeDiagnostics::new(vec![RuntimeDiagnostic {
            code: RuntimeDiagnosticCode::CompilationFailed,
            message: error.to_string(),
        }])
        .unwrap()
    })
}
fn edit(service: &mut ApplicationService<NativeProgram>, value: ParameterBaseValue) {
    let before = service.read();
    let graph = &before.snapshot().document().data().instruments[0]
        .patch
        .graph;
    let node = graph
        .nodes
        .iter()
        .find(|node| matches!(node.definition, NodeDefinition::Amplifier(_)))
        .unwrap()
        .id;
    let operation = ProjectOperation::SetParameterBase {
        graph: graph.id,
        node,
        value,
    };
    let result = service
        .execute(
            before.snapshot().revision().expected(),
            AtomicEdit::single(operation),
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
    assert!(result.scheduling_failure().is_none());
}
fn pan(value: f32) -> ParameterBaseValue {
    ParameterBaseValue::AmplifierPan(synth_project_v2::values::Pan::try_from(value).unwrap())
}
fn initial(
    service: &mut ApplicationService<NativeProgram>,
) -> (ExactDevelopmentHost, ExactDevelopmentHost) {
    let initial = service.read().snapshot().clone();
    assert_eq!(service.read().runtime().audible(), None);
    let ticket = service.begin_compilation().unwrap().unwrap();
    let program = compile_captured(ticket.snapshot()).unwrap();
    assert_eq!(program.snapshot().revision(), initial.revision());
    assert!(matches!(
        service.finish_compilation(ticket, Ok(program)).unwrap(),
        CompilationCompletion::Prepared
    ));
    assert_eq!(service.read().runtime().audible(), None);
    let (program, token) = service.take_activation().unwrap().unwrap().into_parts();
    let control = ExactDevelopmentHost::prepare(compile_captured(&initial).unwrap());
    let host = ExactDevelopmentHost::prepare(program);
    assert_eq!(
        service.read().runtime().installing(),
        Some(initial.revision())
    );
    assert_eq!(service.read().runtime().audible(), None);
    acknowledge_after_render(service, host, control, token)
}
fn acknowledge_after_render(
    service: &mut ApplicationService<NativeProgram>,
    mut host: ExactDevelopmentHost,
    mut control: ExactDevelopmentHost,
    token: ActivationToken,
) -> (ExactDevelopmentHost, ExactDevelopmentHost) {
    assert_eq!(host.render(), control.render());
    // This cold acknowledgement follows successful rendering of the actual
    // exact program, not compilation, scheduler construction or queue admission.
    service.confirm_activation(token).unwrap();
    assert_eq!(
        service.read().runtime().audible(),
        Some(host.program.snapshot().revision())
    );
    (host, control)
}

#[test]
fn real_compiler_refusal_keeps_exact_audible_program_while_editing_advances() {
    let mut service = service();
    let original = service.read().snapshot().clone();
    let (mut host, mut control) = initial(&mut service);
    let plan = host.program.plan().id();
    let epoch = host.control.epoch();
    edit(
        &mut service,
        ParameterBaseValue::AmplifierLevel(
            synth_project_v2::values::LinearGain::try_from(synth_core::Gain::new(0.5)).unwrap(),
        ),
    );
    let committed = service.read().snapshot().clone();
    assert_ne!(committed.revision(), original.revision());
    assert_eq!(service.read().runtime().editing(), committed.revision());
    assert_eq!(
        service.read().runtime().audible(),
        Some(original.revision())
    );
    let ticket = service.begin_compilation().unwrap().unwrap();
    assert_eq!(ticket.snapshot().revision(), committed.revision());
    let failure = compile_captured(ticket.snapshot()).unwrap_err();
    assert!(
        failure
            .as_slice()
            .iter()
            .any(|d| d.message.contains("level smoothing"))
    );
    assert!(matches!(
        service.finish_compilation(ticket, Err(failure)).unwrap(),
        CompilationCompletion::Failed
    ));
    let read = service.read();
    assert_eq!(read.runtime().editing(), committed.revision());
    assert_eq!(read.runtime().audible(), Some(original.revision()));
    assert_eq!(
        read.runtime().last_failure().unwrap().revision(),
        committed.revision()
    );
    assert!(
        read.runtime()
            .last_failure()
            .unwrap()
            .diagnostics()
            .iter()
            .all(|d| d.code == RuntimeDiagnosticCode::CompilationFailed)
    );
    assert!(service.take_activation().unwrap().is_none());
    assert_eq!(host.program.plan().id(), plan);
    assert_eq!(host.control.epoch(), epoch);
    assert_eq!(host.program.snapshot().revision(), original.revision());
    for context in host.program.contexts() {
        assert_eq!(context.revision(), original.revision());
        assert_eq!(context.capture().revision(), original.revision());
    }
    assert_eq!(host.render(), control.render());
    assert_eq!(
        service.read().snapshot().document().data(),
        committed.document().data()
    );
    assert_eq!(service.history().len(), 1);
}

#[test]
fn queued_and_superseded_real_compiles_cannot_replace_current_exact_sound() {
    let mut service = service();
    let original = service.read().snapshot().clone();
    let (mut host, mut control) = initial(&mut service);
    let plan = host.program.plan().id();
    edit(&mut service, pan(0.25));
    let stale = service.begin_compilation().unwrap().unwrap();
    let stale_revision = stale.snapshot().revision();
    let stale_program = compile_captured(stale.snapshot()).unwrap();
    edit(&mut service, pan(-0.25));
    let newest = service.read().snapshot().revision();
    assert_ne!(newest, stale_revision);
    assert_eq!(service.read().runtime().queued(), Some(newest));
    let returned = service
        .finish_compilation(stale, Ok(stale_program))
        .unwrap();
    let CompilationCompletion::Superseded(Ok(returned)) = returned else {
        panic!("real successful stale compile must return uninstalled")
    };
    assert_eq!(returned.snapshot().revision(), stale_revision);
    drop(returned); // never offered to the live exact renderer; cold disposal
    assert!(service.take_activation().unwrap().is_none());
    assert_eq!(host.render(), control.render());
    let ticket = service.begin_compilation().unwrap().unwrap();
    assert_eq!(ticket.snapshot().revision(), newest);
    let program = compile_captured(ticket.snapshot()).unwrap();
    assert!(matches!(
        service.finish_compilation(ticket, Ok(program)).unwrap(),
        CompilationCompletion::Prepared
    ));
    assert_eq!(service.read().runtime().prepared(), Some(newest));
    edit(&mut service, pan(0.5));
    let queued = service.read().snapshot().revision();
    assert_eq!(service.read().runtime().prepared(), None);
    assert_eq!(service.read().runtime().queued(), Some(queued));
    assert!(service.take_activation().unwrap().is_none());
    assert_eq!(
        service.read().runtime().audible(),
        Some(original.revision())
    );
    assert_eq!(host.program.plan().id(), plan);
    assert_eq!(host.program.snapshot().revision(), original.revision());
    assert_eq!(host.render(), control.render());
}
