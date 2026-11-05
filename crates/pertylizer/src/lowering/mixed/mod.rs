//! Software input, raw note capture and labelled taps over the experimental mixed owner (ADR-0088).
//! The profile is provisional: no production capacity or physical timing is qualified.
use super::{ResolvedIdentities, graph::LiveNoteRange, render::lower_project_mixed};
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Observer, Producer, Split},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use synth_core::{InstrumentId, ModuleType};
use synth_engine_v2::{
    host::{
        ConnectionGeneration, mixed_targets::MixedTargetAdmission,
        software_input::SoftwareInputPair,
    },
    profile::HostProfile,
    quantities::{EventCount, HeldNoteCount},
    recording::notes::Midi1Input,
    render::AudioBlockMut,
    schedule::{AdmittedCompiledStream, PlanEvent},
    stream::{
        MixedBridgeArmed, MixedBridgeControl, MixedBridgeResetAudio, MixedBridgeResetOwner,
        MixedJoinedStream, MixedPumpStep, MixedSourceHandoff, MixedSourcePacketId,
        MixedTransferCommand, MixedTransferConsumer, MixedTransferControlPort, MixedTransferFence,
        MixedTransferPlaces, MixedTransferProducer, MixedTransferQueue, MixedTransferResult,
    },
    time::{FrameCount, PlanPosition, SampleTime, StreamAnchor},
};

mod admission;
#[cfg(test)]
pub(crate) use admission::with_test_continuation_allowance;
use admission::{
    CONTINUATION_RECORDS, CaptureMonitorAdmission, SOFTWARE_KEYS, continuation_allowance,
    transfer_depth,
};
mod monitoring;
mod pcm;
#[cfg(target_os = "linux")]
pub(crate) use pcm::MixedPcmLease;
pub use pcm::{
    MixedPcmCapture, MixedPcmConfig, MixedPcmError, MixedPcmInput, MixedPcmInputReport,
    MixedPcmInterruption, MixedPcmStatus, MixedPcmStop, MixedPcmTake, StoppedMixedPcmInput,
};
mod queue;
mod recording;
pub use monitoring::MixedMonitorRead;
pub use recording::MixedRecording;
mod reset;
pub mod resources;
#[cfg(test)]
pub(crate) use resources::with_test_budget;
use resources::{LiveOwner, MixedSoundCharge, Successor};
pub(crate) use resources::{MixedHeldOwners, MixedResourceAssessment};
mod teardown;
mod transport;
use queue::{Reader, Writer};
pub use teardown::{MixedRetirement, MixedSessionResult};
use transport::{Operation, Request, RequestId};

type ControlPort =
    MixedTransferControlPort<Writer<MixedTransferCommand>, Reader<MixedTransferResult>>;
type Audio = MixedBridgeResetAudio<Reader<MixedTransferCommand>, Writer<MixedTransferResult>>;
type Owner = MixedBridgeResetOwner<Reader<MixedTransferCommand>, Writer<MixedTransferResult>>;
type RetiredOwner = synth_engine_v2::stream::MixedBridgeResetRetired<
    Reader<MixedTransferCommand>,
    Writer<MixedTransferResult>,
>;

/// Which state-inheritance law this project snapshot can authorize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) enum ContinuationPermission {
    Reset,
    Fixed,
    Structural,
}

/// A live control change the mixed owner did not stage for sound.
#[derive(Debug)]
pub(crate) struct MixedControlRefusal {
    /// The nominal stamp the bridge consumed it at before refusing it for sound; `None`
    /// when it never entered the bridge's merge: a faulted owner, an exhausted clock or
    /// source identity, or a bridge that refused the handoff itself.
    pub(crate) at: Option<SampleTime>,
    pub(crate) error: MixedPlaybackError,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum MixedPlaybackError {
    #[error(transparent)]
    QueueStorage(#[from] synth_engine_v2::stream::MixedTransferQueueStorageError),
    #[error("mixed playback preparation refused: {0}")]
    Preparation(String),
    #[error("software input refused: {0}")]
    Input(String),
    #[error("mixed software owner identities are exhausted")]
    IdentityExhausted,
    #[error("{0}")]
    Resources(Box<MixedResourceAssessment>),
}

/// Bound for the lifetime of an armed owner; changing GUI selection cannot retarget it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) struct LiveBinding {
    instrument: InstrumentId,
    notes: HeldNoteCount,
    holds: EventCount,
}
impl LiveBinding {
    pub(crate) const fn software(instrument: InstrumentId) -> Self {
        Self {
            instrument,
            notes: HeldNoteCount::measured(4),
            holds: EventCount::measured(4),
        }
    }
    pub(crate) const fn instrument(self) -> InstrumentId {
        self.instrument
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum LoopIntent {
    #[default]
    Keep,
    EnterWholeSong,
    Leave,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use]
struct IntentRevision(u64);
impl IntentRevision {
    fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

/// Latest intent per independent transport dimension; Play cannot erase a rewind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TransportIntent {
    revision: IntentRevision,
    destination: Option<PlanPosition>,
    loop_mode: LoopIntent,
}

impl TransportIntent {
    fn is_empty(self) -> bool {
        self.destination.is_none() && self.loop_mode == LoopIntent::Keep
    }
    fn clear(&mut self) {
        self.destination = None;
        self.loop_mode = LoopIntent::Keep;
    }
}

#[derive(Clone, Copy)]
struct HeldKey {
    channel: synth_core::MidiChannel,
    key: synth_engine_v2::quantities::KeyIdentity,
    onset: MixedSourcePacketId,
}

struct Source {
    connection: ConnectionGeneration,
    serial: u64,
    frontier: SampleTime,
    pedals: [bool; 16],
    held: [Option<HeldKey>; SOFTWARE_KEYS],
}
impl Source {
    fn packet(&mut self) -> Result<MixedSourcePacketId, MixedPlaybackError> {
        let next = self
            .serial
            .checked_add(1)
            .ok_or(MixedPlaybackError::IdentityExhausted)?;
        let packet = MixedSourcePacketId::new(self.connection, next)
            .map_err(|_| MixedPlaybackError::IdentityExhausted)?;
        self.serial = next;
        Ok(packet)
    }
}

#[must_use]
pub(crate) struct MixedPlayback {
    bridge: MixedBridgeControl,
    port: ControlPort,
    // Keep the logical connections alive until explicit owner teardown.
    _connections: SoftwareInputPair,
    sources: [Source; 2],
    binding: LiveBinding,
    owner_install: super::app::InstallSequence,
    profile: HostProfile,
    omissions: Vec<String>,
    end: PlanPosition,
    clock: Arc<AtomicU64>,
    faulted: Arc<AtomicBool>,
    edit_completion: Option<(super::app::InstallSequence, bool)>,
    edit_metadata: Option<(Vec<String>, PlanPosition, MixedSoundCharge)>,
    reset_request: Option<Box<Request>>,
    reset_port: Option<ControlPort>,
    anchor: StreamAnchor,
    looping: Option<synth_engine_v2::transport::LoopInterval>,
    requests: HeapProd<Box<Request>>,
    completed: HeapCons<Box<Request>>,
    pending: Option<RequestId>,
    previous: Option<RequestId>,
    playing: bool,
    requested_playing: bool,
    intent: TransportIntent,
    resume: PlanPosition,
    notices: Vec<String>,
    capture_monitor_admission: CaptureMonitorAdmission,
    /// The active plan's compiler charge; replaced only when an edit installs.
    sound: MixedSoundCharge,
    resources: MixedResourceAssessment,
    admitted_live: synth_engine_v2::quantities::PreparedBytes,
    recording: MixedRecording,
    monitoring: monitoring::MixedMonitoring,
    pcm: Option<MixedPcmCapture>,
}

#[must_use]
pub(crate) struct MixedSongAudio {
    audio: Audio,
    clock: Arc<AtomicU64>,
    faulted: Arc<AtomicBool>,
    install: super::app::InstallSequence,
    owner_install: super::app::InstallSequence,
    requests: HeapCons<Box<Request>>,
    completed: HeapProd<Box<Request>>,
    pending: Option<Box<Request>>,
    observers: super::observation::ObservationAudio,
    pcm: Option<pcm::PcmAudio>,
}
impl MixedSongAudio {
    pub(crate) fn render(&mut self, mut output: AudioBlockMut<'_>) -> bool {
        if self.faulted.load(Ordering::Acquire) {
            output.silence();
            return false;
        }
        if let Some(pcm) = &mut self.pcm
            && pcm
                .prepare_callback(output.frames(), output.layout())
                .is_err()
        {
            self.refuse_output_shape();
            output.silence();
            return false;
        }
        if self.pending.is_none() {
            self.pending = self.requests.try_pop();
            if let Some(request) = &mut self.pending {
                request.before_render(&mut self.audio);
            }
        }
        let _observation_service = self.observers.service(self.audio.plan_id());
        let (frames, layout) = (output.frames(), output.layout());
        let rendered =
            AudioBlockMut::new(output.samples_mut(), frames, layout).is_ok_and(|block| {
                self.audio
                    .render_observed(block, self.observers.store_mut())
                    .is_ok()
            });
        if rendered && let Some(pcm) = &self.pcm {
            pcm.mix(&mut output);
        }
        if !rendered {
            self.refuse_output_shape();
        }
        if rendered {
            self.clock
                .store(self.audio.clock().as_u64(), Ordering::Release);
        } else if let Some(store) = self.observers.store_mut() {
            store.end();
        }
        if let Some(request) = &mut self.pending {
            request.after_render(&mut self.audio, rendered);
        }
        if let Some(request) = &self.pending
            && let Operation::Continuation {
                install,
                packet: Some(packet),
                ..
            } = &request.operation
            && matches!(
                packet.outcome(),
                Some(
                    synth_engine_v2::stream::MixedContinuationOutcome::InstalledRendered { .. }
                        | synth_engine_v2::stream::MixedContinuationOutcome::InstalledFaulted { .. }
                )
            )
        {
            self.install = *install;
        }
        if let Some(request) = &self.pending
            && let Operation::Reset {
                install, retired, ..
            } = &request.operation
            && retired.is_some()
        {
            self.install = *install;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|request| request.complete)
            && let Some(request) = self.pending.take()
            && let Err(request) = self.completed.try_push(request)
        {
            self.pending = Some(request);
        }
        rendered
    }
    #[cfg(test)]
    pub(crate) fn pcm_fault_for_test(&mut self) -> bool {
        if let Some(pcm) = &mut self.pcm {
            pcm.fail_preflight_for_test();
            true
        } else {
            false
        }
    }
    #[cfg(test)]
    pub(crate) fn pending_operation_for_test(&self) -> (bool, usize) {
        use ringbuf::traits::Observer;
        (self.pending.is_some(), self.requests.occupied_len())
    }
    #[cfg(test)]
    pub(crate) fn stopped_position_for_test(&self) -> Option<PlanPosition> {
        self.audio.stopped_position()
    }
    #[cfg(test)]
    pub(crate) fn reset_fading_for_test(&self) -> bool {
        matches!(
            self.audio.state(),
            synth_engine_v2::stream::MixedBridgeResetState::Fading { .. }
        )
    }
    pub(crate) fn refuse_output_shape(&self) {
        if let Some(pcm) = &self.pcm {
            pcm.request_close();
        }
        self.faulted.store(true, Ordering::Release);
    }
    pub(crate) const fn owner_install(&self) -> super::app::InstallSequence {
        self.owner_install
    }
    pub(crate) fn plan_id(&self) -> synth_engine_v2::plan::PlanId {
        self.audio.plan_id()
    }
    pub(crate) const fn install_sequence(&self) -> super::app::InstallSequence {
        self.install
    }
    pub(crate) fn set_install_sequence(&mut self, sequence: super::app::InstallSequence) {
        self.install = sequence;
        self.owner_install = sequence;
    }
}

fn reconcile_recording(
    recording: &mut MixedRecording,
    bridge: &mut MixedBridgeControl,
    faulted: &AtomicBool,
    packet: MixedSourcePacketId,
    outcome: synth_engine_v2::recording::notes::SoftwareSoundOutcome,
) -> Result<(), MixedPlaybackError> {
    let result = recording.resolve(packet, outcome);
    if result.is_err() {
        let _terminal = bridge.report_raw_self_halt();
        faulted.store(true, Ordering::Release);
    }
    result
}

fn preparation(error: impl std::fmt::Display) -> MixedPlaybackError {
    MixedPlaybackError::Preparation(error.to_string())
}

fn lower_targets(
    project: &crate::project::ProjectFile,
    profile: HostProfile,
    binding: LiveBinding,
    controllers: &super::midi_cc::MidiCcRouter,
) -> Result<
    (
        MixedTargetAdmission,
        Vec<String>,
        PlanPosition,
        MixedSoundCharge,
    ),
    MixedPlaybackError,
> {
    let live = LiveNoteRange::new(binding.notes, binding.holds)
        .ok_or_else(|| preparation("invalid live range"))?;
    let lowered = lower_project_mixed(project, profile, live);
    let omissions: Vec<String> = lowered
        .diagnostics
        .iter()
        .map(|diagnostic| format!("{:?}: {:?}", diagnostic.subject(), diagnostic.reason()))
        .collect();
    let plan = lowered.plan.ok_or_else(|| {
        preparation(format!(
            "project lowering refused: {}",
            omissions.join("; ")
        ))
    })?;
    let sound = lowered
        .report
        .as_ref()
        .ok_or_else(|| preparation("the admitted plan has no compiler resource report"))
        .and_then(MixedSoundCharge::from_report)?;
    let selected = project
        .instruments
        .iter()
        .find(|saved| saved.id == binding.instrument)
        .ok_or_else(|| preparation("the selected live instrument does not exist"))?;
    let identities =
        ResolvedIdentities::resolve(selected.id, &selected.patch.modules).map_err(preparation)?;
    let mut gates = identities
        .pairs()
        .filter(|(id, _)| id.module_type == ModuleType::Envelope)
        .map(|(_, node)| node);
    let node = gates
        .next()
        .ok_or_else(|| preparation("the live instrument has no envelope"))?;
    if gates.next().is_some() {
        return Err(preparation("the live instrument has ambiguous envelopes"));
    }
    let note = plan
        .resolve_note(node)
        .ok_or_else(|| preparation("the live envelope has no note target"))?;
    let events: Vec<_> = lowered
        .events
        .iter()
        .map(|event| PlanEvent::new(PlanPosition::new(event.time().as_u64()), event.payload()))
        .collect();
    let stream = AdmittedCompiledStream::admit(&plan, &events).map_err(preparation)?;
    // Every Mod Grid MIDI CC cell the plan lowered, seeded with V1's retained value: a
    // fresh owner — this one, or a reset's successor — starts each source where the
    // physical controllers already stand.
    let routes = controllers.mixed_routes(&plan).map_err(preparation)?;
    let targets = MixedTargetAdmission::admit_with_controllers(plan, stream, note, routes)
        .map_err(|failure| preparation(failure.reason()))?;
    Ok((
        targets,
        omissions,
        PlanPosition::new(lowered.lowered_frames.as_u64()),
        sound,
    ))
}

/// `pcm` charges the PCM grant now; `MixedPlayback::attach_pcm` refuses without it.
pub(crate) fn prepare(
    project: &crate::project::ProjectFile,
    profile: HostProfile,
    binding: LiveBinding,
    held: &MixedHeldOwners,
    pcm: bool,
    controllers: &super::midi_cc::MidiCcRouter,
) -> Result<(MixedPlayback, MixedSongAudio), MixedPlaybackError> {
    let capture_monitor_admission = CaptureMonitorAdmission::prepare()?;
    let (binding_admission, omissions, end, sound) =
        lower_targets(project, profile, binding, controllers)?;
    // Only the compiled candidate exists yet; every other owner follows admission.
    let resources = resources::assess(
        resources::MixedAssessmentOccasion::Preparation,
        &LiveOwner {
            profile: &profile,
            active: sound,
            successor: None,
            capture_monitor: capture_monitor_admission.reserved(),
            pcm,
        },
        held,
    )?
    .into_admitted()?;
    let admitted_live = resources
        .live_charge()
        .ok_or_else(|| preparation("combined resource arithmetic overflow"))?;
    let anchor = StreamAnchor::new(SampleTime::new(0), PlanPosition::new(0));
    let joined = MixedJoinedStream::open(binding_admission, anchor)
        .map_err(|failure| preparation(failure.0))?;
    let prepared = joined
        .prepare_initial()
        .map_err(|failure| preparation(failure.0))?;
    // Initial installation is cold: adopt at sample zero without replaying a prefix.
    let start = SampleTime::new(0);
    let history = prepared
        .prepare_history(start, PlanPosition::new(0))
        .map_err(preparation)?;
    let suffix = prepared.prepare_suffix(history).map_err(preparation)?;
    let candidate = prepared.stamp_suffix(suffix).map_err(preparation)?;
    let connections = SoftwareInputPair::open().map_err(preparation)?;
    let pair = connections.sources();
    let depth = transfer_depth(&profile).ok_or_else(|| preparation("command capacity overflow"))?;
    let MixedBridgeArmed {
        control,
        audio,
        control_port,
        audio_port,
    } = prepared
        .arm_software_bridge(
            candidate,
            &profile,
            &connections,
            MixedTransferFence {
                stage_cells: MixedTransferPlaces::new(32),
                held_onsets: MixedTransferPlaces::new(16),
                peer_wait: FrameCount::new(64),
            },
            queue::prepare::<MixedTransferCommand>(MixedTransferPlaces::new(depth))?,
            queue::prepare::<MixedTransferResult>(MixedTransferPlaces::new(depth))?,
        )
        .map_err(|failure| preparation(failure.reason()))?;
    let recording = MixedRecording::prepare(
        control.epoch(),
        &connections,
        binding.instrument,
        profile.capabilities().sample_rate(),
    )?;
    let (monitoring, observers) = monitoring::MixedMonitoring::prepare(&profile)?;
    let clock = Arc::new(AtomicU64::new(0));
    let faulted = Arc::new(AtomicBool::new(false));
    let (requests, request_reader) = HeapRb::new(1).split();
    let (result_writer, completed) = HeapRb::new(1).split();
    Ok((
        MixedPlayback {
            bridge: control,
            port: control_port,
            _connections: connections,
            sources: [pair.first(), pair.second()].map(|connection| Source {
                connection,
                serial: 0,
                frontier: SampleTime::new(0),
                held: [None; SOFTWARE_KEYS],
                pedals: [false; 16],
            }),
            binding,
            owner_install: super::app::InstallSequence::NONE,
            profile,
            omissions,
            end,
            clock: Arc::clone(&clock),
            faulted: Arc::clone(&faulted),
            edit_completion: None,
            edit_metadata: None,
            reset_request: None,
            reset_port: None,
            anchor: StreamAnchor::new(start, PlanPosition::new(0)),
            looping: None,
            requests,
            completed,
            pending: None,
            previous: None,
            playing: true,
            requested_playing: true,
            intent: TransportIntent::default(),
            resume: PlanPosition::new(0),
            notices: Vec::new(),
            capture_monitor_admission,
            sound,
            resources,
            admitted_live,
            recording,
            monitoring,
            pcm: None,
        },
        MixedSongAudio {
            audio: MixedBridgeResetAudio::new(
                MixedBridgeResetOwner::new(audio, audio_port)
                    .map_err(|_| preparation("foreign audio port"))?,
            ),
            install: super::app::InstallSequence::NONE,
            owner_install: super::app::InstallSequence::NONE,
            requests: request_reader,
            completed: result_writer,
            pending: None,
            clock,
            faulted,
            observers,
            pcm: None,
        },
    ))
}

impl MixedPlayback {
    pub(crate) fn attach_pcm(
        &mut self,
        audio: &mut MixedSongAudio,
        config: MixedPcmConfig,
    ) -> Result<MixedPcmInput, MixedPcmError> {
        if self.pcm.is_some()
            || self
                .resources
                .line(resources::MixedResourceOwner::PcmCapture)
                .is_none()
        {
            return Err(MixedPcmError::Configuration);
        }
        let (input, monitor, capture) =
            pcm::prepare(config, &self.profile, Arc::clone(&self.faulted))?;
        self.pcm = Some(capture);
        audio.pcm = Some(monitor);
        Ok(input)
    }
    pub(crate) fn request_pcm_close(&self) {
        if let Some(pcm) = &self.pcm {
            pcm.request_close();
        }
    }
    pub(crate) fn poll_pcm(&mut self) {
        if let Some(pcm) = &mut self.pcm {
            pcm.poll();
        }
    }
    pub(crate) fn pcm(&self) -> Option<&MixedPcmCapture> {
        self.pcm.as_ref()
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn pcm_mut(&mut self) -> Option<&mut MixedPcmCapture> {
        self.pcm.as_mut()
    }
    pub(crate) fn complete_pcm(
        &mut self,
        token: StoppedMixedPcmInput,
    ) -> Result<(), StoppedMixedPcmInput> {
        let Some(pcm) = &mut self.pcm else {
            return Err(token);
        };
        pcm.complete(token)
    }
    pub(crate) const fn owner_install(&self) -> super::app::InstallSequence {
        self.owner_install
    }
    pub(crate) fn set_owner_install(&mut self, install: super::app::InstallSequence) {
        self.owner_install = install;
    }
    pub(crate) const fn binding(&self) -> LiveBinding {
        self.binding
    }
    pub(crate) fn omissions(&self) -> &[String] {
        &self.omissions
    }
    pub(crate) fn candidate_omissions(&self) -> &[String] {
        self.edit_metadata
            .as_ref()
            .map_or(&self.omissions, |(omissions, _, _)| omissions)
    }
    /// Arrival is an unmeasured dispatch estimate. The bridge reports its actual clamp.
    fn nominal(&self) -> Result<SampleTime, MixedPlaybackError> {
        self.bridge
            .audio_boundary()
            .checked_add(FrameCount::new(128))
            .map_err(preparation)
    }
    pub(crate) fn stage(
        &mut self,
        source: usize,
        input: Midi1Input,
    ) -> Result<(), MixedPlaybackError> {
        self.stage_with_origin(
            source,
            input,
            synth_engine_v2::recording::notes::CaptureInputOrigin::Performed,
        )
    }
    fn stage_with_origin(
        &mut self,
        source: usize,
        input: Midi1Input,
        origin: synth_engine_v2::recording::notes::CaptureInputOrigin,
    ) -> Result<(), MixedPlaybackError> {
        if self.faulted.load(Ordering::Acquire) {
            return Err(preparation(
                "mixed callback faulted; input admission is closed",
            ));
        }
        let dispatch = SampleTime::new(self.clock.load(Ordering::Acquire));
        let nominal = self.nominal()?;
        let own = self
            .sources
            .get_mut(source)
            .ok_or_else(|| MixedPlaybackError::Input("unknown software source".to_owned()))?;
        use synth_engine_v2::recording::notes::Midi1Event;
        let key = match input.event() {
            Midi1Event::NoteOn { key, .. } | Midi1Event::KeyRelease { key, .. } => {
                Some((input.channel(), key))
            }
            Midi1Event::Sustain { .. } | Midi1Event::PitchBend { .. } => None,
        };
        let mut release = None;
        let mut onset = None;
        if let Some(key) = key {
            let existing = own
                .held
                .iter()
                .position(|entry| entry.is_some_and(|held| (held.channel, held.key) == key));
            match input.event() {
                Midi1Event::NoteOn { .. } => {
                    if existing.is_some() {
                        return Ok(());
                    }
                    onset = Some(own.held.iter().position(Option::is_none).ok_or_else(|| {
                        MixedPlaybackError::Input("software held-key capacity reached".to_owned())
                    })?);
                }
                Midi1Event::KeyRelease { .. } => {
                    let Some(index) = existing else {
                        return Ok(());
                    };
                    release = Some(index);
                }
                _ => {}
            }
        }
        let at = nominal.max(own.frontier);
        let packet = own.packet()?;
        if let Err(error) = self.recording.publish(packet, dispatch, input, origin) {
            let _terminal = self.bridge.report_raw_self_halt();
            self.faulted.store(true, Ordering::Release);
            return Err(error);
        }
        let outcome = match self.bridge.stage(MixedSourceHandoff { packet, at, input }) {
            Ok(outcome) => outcome,
            Err(error) => {
                reconcile_recording(
                    &mut self.recording,
                    &mut self.bridge,
                    &self.faulted,
                    packet,
                    synth_engine_v2::recording::notes::SoftwareSoundOutcome::stage_refused(),
                )?;
                return Err(MixedPlaybackError::Input(error.to_string()));
            }
        };
        if let synth_engine_v2::stream::MixedStaged::Split(split) = outcome {
            reconcile_recording(
                &mut self.recording,
                &mut self.bridge,
                &self.faulted,
                packet,
                synth_engine_v2::recording::notes::SoftwareSoundOutcome::split(split),
            )?;
        }
        own.frontier = at;
        if let Midi1Event::Sustain { down } = input.event() {
            own.pedals[usize::from(input.channel().as_u8() - 1)] = down;
        }
        // A split onset still owns its pairing tombstone until this key-up arrives.
        if let Some(index) = onset {
            own.held[index] = key.map(|(channel, key)| HeldKey {
                channel,
                key,
                onset: packet,
            });
        }
        if let Some(index) = release {
            own.held[index] = None;
        }
        match outcome {
            synth_engine_v2::stream::MixedStaged::Staged => Ok(()),
            // Reset already ended the sound. This paired physical release settles
            // its reset tombstone successfully and requires no further audio edge.
            synth_engine_v2::stream::MixedStaged::Split(
                synth_engine_v2::stream::MixedSplit::AfterRefusedOnset {
                    reason: synth_engine_v2::stream::MixedOnsetRefusal::Reset,
                    ..
                }
                | synth_engine_v2::stream::MixedSplit::AfterRefusedPedal {
                    reason: synth_engine_v2::stream::MixedOnsetRefusal::Reset,
                    ..
                },
            ) => Ok(()),
            other => Err(MixedPlaybackError::Input(format!("{other:?}"))),
        }
    }
    /// Stage one live control change from `source` beside that source's notes, returning
    /// the nominal stamp it was staged at.
    ///
    /// It is never published to raw capture: a take keeps notes, sustain and bend only. A
    /// still-staged change of the same controller and channel is superseded in place; any
    /// other refusal is reported with the stamp the bridge consumed it at, if it consumed it,
    /// so the caller retains it where the bridge's merge places it.
    pub(crate) fn control_change(
        &mut self,
        source: usize,
        input: super::midi_cc::MidiCcInput,
    ) -> Result<SampleTime, MixedControlRefusal> {
        let unstamped = |error| MixedControlRefusal { at: None, error };
        if self.faulted.load(Ordering::Acquire) {
            return Err(unstamped(preparation(
                "mixed callback faulted; input admission is closed",
            )));
        }
        let nominal = self.nominal().map_err(unstamped)?;
        let own = self.sources.get_mut(source).ok_or_else(|| {
            unstamped(MixedPlaybackError::Input(
                "unknown software source".to_owned(),
            ))
        })?;
        let at = nominal.max(own.frontier);
        let packet = own.packet().map_err(unstamped)?;
        let write = synth_engine_v2::stream::MixedControllerWrite::received(
            input.controller(),
            input.channel(),
            input.value(),
        );
        // Only a change the bridge consumed holds a place in its merge.
        let staged = self
            .bridge
            .stage_controller(synth_engine_v2::stream::MixedSourceController { packet, at, write })
            .map_err(|error| unstamped(MixedPlaybackError::Input(error.to_string())))?;
        own.frontier = at;
        match staged {
            synth_engine_v2::stream::MixedStaged::Staged
            | synth_engine_v2::stream::MixedStaged::Coalesced { .. } => Ok(at),
            synth_engine_v2::stream::MixedStaged::Split(split) => Err(MixedControlRefusal {
                at: Some(at),
                error: MixedPlaybackError::Input(format!(
                    "Mixed control change {packet:?}: {split:?}"
                )),
            }),
        }
    }
    /// V1 executes CC 123 as All Notes Off: here the bridge's one host Panic, which ends
    /// every live note of both sources and every open compiled note at its sample.
    /// It retains host Panic's pedal state rather than V1's pedal-clearing policy.
    pub(crate) fn all_notes_off(&mut self) -> Result<(), MixedPlaybackError> {
        if self.faulted.load(Ordering::Acquire) {
            return Err(preparation(
                "mixed callback faulted; input admission is closed",
            ));
        }
        let at = self.nominal()?;
        self.bridge.panic(at).map_err(|refusal| {
            MixedPlaybackError::Input(format!("Mixed All Notes Off: {refusal:?}"))
        })
    }
    pub(crate) fn poll(&mut self) -> Result<(), MixedPlaybackError> {
        if let Some(pcm) = &mut self.pcm {
            pcm.poll();
        }
        let result = self.poll_inner();
        if result.is_err() {
            if let Some(pcm) = &self.pcm {
                pcm.request_close();
            }
            self.faulted.store(true, Ordering::Release);
        }
        result
    }
    // Only results already produced by the real audio owner; never pumps or renders.
    fn collect_input_reports(&mut self) -> Result<(), MixedPlaybackError> {
        while let Some(report) = self.bridge.collect(&mut self.port).map_err(preparation)? {
            use synth_engine_v2::stream::MixedBridgeOutcome as Outcome;
            let success = matches!(
                report.outcome(),
                Outcome::NoteOn(Ok(_))
                    | Outcome::KeyUp { result: Ok(_), .. }
                    | Outcome::Bend { result: Ok(_), .. }
                    | Outcome::PedalDown { result: Ok(_), .. }
                    | Outcome::Lift { result: Ok(_), .. }
                    | Outcome::Panic(Ok(_))
                    | Outcome::Controller { result: Ok(_), .. }
            );
            // Raw capture holds no control change, so only a note-path report settles a
            // capture outcome.
            let captured = !matches!(report.outcome(), Outcome::Controller { .. });
            if captured && let Some(packet) = report.packet() {
                reconcile_recording(
                    &mut self.recording,
                    &mut self.bridge,
                    &self.faulted,
                    packet,
                    synth_engine_v2::recording::notes::SoftwareSoundOutcome::reported(report),
                )?;
            }
            if !success {
                self.notice(format!("Mixed input result: {:?}", report.outcome()));
            }
        }
        Ok(())
    }
    fn poll_inner(&mut self) -> Result<(), MixedPlaybackError> {
        self.monitoring.control.poll();
        self.collect_operation()?;
        if self.faulted.load(Ordering::Acquire) {
            return Err(preparation("mixed callback faulted; prepare a new owner"));
        }
        self.publish_ready_reset()?;
        self.collect_input_reports()?;
        let nominal = self.nominal()?;
        for source in &mut self.sources {
            let at = nominal.max(source.frontier);
            let packet = source.packet()?;
            self.bridge
                .advance_frontier(packet, at)
                .map_err(preparation)?;
            source.frontier = at;
        }
        loop {
            match self.bridge.pump(&mut self.port).map_err(preparation)? {
                MixedPumpStep::Forwarded { .. } | MixedPumpStep::Panic { .. } => {}
                MixedPumpStep::Split { packet, split } => {
                    reconcile_recording(
                        &mut self.recording,
                        &mut self.bridge,
                        &self.faulted,
                        packet,
                        synth_engine_v2::recording::notes::SoftwareSoundOutcome::split(split),
                    )?;
                    self.notice(format!("Mixed packet {packet:?}: {split:?}"))
                }
                // A control change is never published to raw capture; its split is
                // reported here, and V1's retained state already holds its value.
                MixedPumpStep::ControllerSplit { packet, split } => {
                    self.notice(format!("Mixed control change {packet:?}: {split:?}"));
                }
                MixedPumpStep::Idle(_) => break,
            }
        }
        if let Err(error) = self
            .recording
            .service(SampleTime::new(self.clock.load(Ordering::Acquire)))
        {
            let _terminal = self.bridge.report_raw_self_halt();
            return Err(error);
        }
        if let Err(error) = self.service_intent() {
            self.notice(error.to_string());
        }
        if let Err(error) =
            self.monitoring
                .poll(&self.profile, self.bridge.plan(), self.pending.is_some())
        {
            self.notice(format!("Mixed monitoring: {error}"));
        }
        Ok(())
    }
}

impl MixedPlayback {
    fn notice(&mut self, message: String) {
        if self.notices.len() < 16 {
            self.notices.push(message);
        } else if let Some(last) = self.notices.last_mut() {
            *last = "Additional mixed input refusals omitted".to_owned();
        }
    }
    pub(crate) fn release_source(&mut self, source: usize) -> Result<(), MixedPlaybackError> {
        let own = self
            .sources
            .get(source)
            .ok_or_else(|| preparation("unknown software source"))?;
        let held = own.held;
        let pedals = own.pedals;
        let mut first_error = None;
        for HeldKey { channel, key, .. } in held.into_iter().flatten() {
            let input = Midi1Input::from_bytes([0x80 | (channel.as_u8() - 1), key.as_u8(), 0])
                .map_err(preparation)?;
            if let Err(error) = self.stage_with_origin(
                source,
                input,
                synth_engine_v2::recording::notes::CaptureInputOrigin::SoftwareClosure,
            ) {
                first_error.get_or_insert(error);
            }
        }
        for (channel, down) in pedals.into_iter().enumerate() {
            if down {
                let status = u8::try_from(channel).map_err(preparation)?;
                let input = Midi1Input::from_bytes([0xb0 | status, 64, 0]).map_err(preparation)?;
                if let Err(error) = self.stage_with_origin(
                    source,
                    input,
                    synth_engine_v2::recording::notes::CaptureInputOrigin::SoftwareClosure,
                ) {
                    first_error.get_or_insert(error);
                }
            }
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
    /// Exhaust `source`'s packet identities: its next message is refused before the bridge.
    #[cfg(test)]
    pub(crate) fn exhaust_source_for_test(&mut self, source: usize) {
        if let Some(own) = self.sources.get_mut(source) {
            own.serial = u64::MAX;
        }
    }
    /// Halt the bridge as a raw-capture self-halt does: it refuses every later handoff.
    #[cfg(test)]
    pub(crate) fn halt_bridge_for_test(&mut self) {
        let _terminal = self.bridge.report_raw_self_halt();
    }
    #[cfg(test)]
    pub(crate) fn reset_pending_for_test(&self) -> bool {
        self.reset_port.is_some()
    }
    #[cfg(test)]
    pub(crate) fn stopped_position_for_test(&self) -> Option<PlanPosition> {
        (!self.playing && self.pending.is_none()).then_some(self.resume)
    }
    #[cfg(test)]
    pub(crate) const fn anchor_time_for_test(&self) -> SampleTime {
        self.anchor.time()
    }
    #[cfg(test)]
    pub(crate) const fn anchor_position_for_test(&self) -> PlanPosition {
        self.anchor.position()
    }
    pub(crate) const fn is_playing(&self) -> bool {
        self.requested_playing
    }
    pub(crate) fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }
    fn boundary(&self) -> Result<SampleTime, MixedPlaybackError> {
        let margin = self
            .profile
            .capabilities()
            .maximum_block_size()
            .as_u64()
            .checked_mul(2)
            .and_then(|value| value.checked_add(64))
            .ok_or_else(|| preparation("transport margin overflow"))?;
        let after = self
            .bridge
            .audio_boundary()
            .checked_add(FrameCount::new(margin))
            .map_err(preparation)?;
        let rounded = after
            .as_u64()
            .checked_add(63)
            .map(|value| value / 64 * 64)
            .ok_or_else(|| preparation("transport clock exhausted"))?;
        Ok(SampleTime::new(rounded))
    }
    fn submit(&mut self, operation: Operation) -> Result<(), MixedPlaybackError> {
        if self.pending.is_some() {
            return Err(preparation("an owning operation is still pending"));
        }
        let id = self.next_request_id()?;
        let packet = Box::new(Request {
            id,
            operation,
            complete: false,
            rendered: None,
        });
        if let Err(packet) = self.requests.try_push(packet) {
            self.settle_close_request(*packet)?;
            return Err(preparation("operation ring is full"));
        }
        self.previous = Some(id);
        self.pending = Some(id);
        Ok(())
    }
    fn next_request_id(&self) -> Result<RequestId, MixedPlaybackError> {
        RequestId::next(self.previous).ok_or_else(|| {
            self.faulted.store(true, Ordering::Release);
            MixedPlaybackError::IdentityExhausted
        })
    }
    fn update_location(
        &mut self,
        destination: PlanPosition,
        loop_mode: LoopIntent,
    ) -> Result<(), MixedPlaybackError> {
        let revision = self.intent.revision.next().ok_or_else(|| {
            self.faulted.store(true, Ordering::Release);
            MixedPlaybackError::IdentityExhausted
        })?;
        self.intent = TransportIntent {
            revision,
            destination: Some(destination),
            loop_mode,
        };
        Ok(())
    }
    pub(crate) fn pause(&mut self, rewind: bool) -> Result<(), MixedPlaybackError> {
        if rewind {
            self.update_location(PlanPosition::ZERO, LoopIntent::Leave)?;
        }
        self.requested_playing = false;
        self.service_intent()
    }
    pub(crate) fn play(&mut self) -> Result<(), MixedPlaybackError> {
        self.requested_playing = true;
        self.service_intent()
    }
    pub(crate) const fn looping(&self) -> bool {
        self.looping.is_some()
    }
    pub(crate) fn loop_song(&mut self, enabled: bool) -> Result<(), MixedPlaybackError> {
        self.update_location(
            PlanPosition::ZERO,
            if enabled {
                LoopIntent::EnterWholeSong
            } else {
                LoopIntent::Leave
            },
        )?;
        if enabled {
            self.requested_playing = true;
        }
        self.service_intent()
    }
    pub(crate) fn seek(&mut self, position: PlanPosition) -> Result<(), MixedPlaybackError> {
        self.update_location(position, LoopIntent::Leave)?;
        self.service_intent()
    }
    fn service_intent(&mut self) -> Result<(), MixedPlaybackError> {
        if self.pending.is_some() {
            return Ok(());
        }
        if !self.requested_playing && self.playing {
            let at = self.boundary()?;
            return self.submit(Operation::Stop {
                at,
                accepted: false,
                refused: None,
                position: None,
            });
        }
        if self.intent.is_empty() && self.requested_playing == self.playing {
            return Ok(());
        }
        let result = self.prepare_transport_activation();
        match result {
            Ok(offer) => self.submit(Operation::Activation {
                offer: Some(offer),
                retired: None,
                refused: None,
                intent: self.intent,
            }),
            Err(error) => {
                // A cold unsupported destination is reported once, without stopping sound.
                self.intent.clear();
                self.requested_playing = self.playing;
                Err(error)
            }
        }
    }
    fn prepare_transport_activation(
        &self,
    ) -> Result<synth_engine_v2::stream::MixedActivationOffer, MixedPlaybackError> {
        let at = self.boundary()?;
        let position = self.intent.destination.unwrap_or(self.resume);
        let interval = match self.intent.loop_mode {
            LoopIntent::Keep => self.looping,
            LoopIntent::Leave => None,
            LoopIntent::EnterWholeSong => Some(
                synth_engine_v2::transport::LoopInterval::new(PlanPosition::ZERO, self.end)
                    .ok_or_else(|| preparation("the song has no loopable interval"))?,
            ),
        };
        let kind = if self.requested_playing && !self.playing {
            synth_engine_v2::stream::MixedActivationKind::Start
        } else {
            synth_engine_v2::stream::MixedActivationKind::Seek
        };
        match interval {
            Some(interval) => self
                .bridge
                .prepare_loop_activation(at, position, interval, at, kind),
            None => self.bridge.prepare_activation(at, position, at, kind),
        }
        .map_err(preparation)
    }
    pub(crate) fn editing(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn take_edit_completion(&mut self) -> Option<(super::app::InstallSequence, bool)> {
        self.edit_completion.take()
    }
    pub(crate) fn replace(
        &mut self,
        project: &crate::project::ProjectFile,
        install: super::app::InstallSequence,
        continuation_permission: impl Fn() -> ContinuationPermission,
        held: &MixedHeldOwners,
        controllers: &super::midi_cc::MidiCcRouter,
    ) -> Result<synth_engine_v2::plan::PlanId, MixedPlaybackError> {
        if self.pending.is_some() {
            return Err(preparation("owning operation pending"));
        }
        let (targets, omissions, end, sound) =
            lower_targets(project, self.profile, self.binding, controllers)?;
        let plan = targets.plan().id();
        // Resource failure declines an edit; it cannot authorize cutting sounding notes.
        let permission = continuation_permission();
        let successor = if permission == ContinuationPermission::Reset {
            Successor::Reset(sound)
        } else {
            Successor::Continuation(sound)
        };
        if !self.assess_transition(successor, held)? {
            return Err(self.refused_transition());
        }
        let observation = if self.monitoring.control.changing() {
            self.monitoring.control.refuse_edit()
        } else {
            self.monitoring
                .control
                .prepare_edit(self.bridge.plan(), targets.plan())
        };
        if permission == ContinuationPermission::Reset {
            self.prepare_reset(targets, install)?;
            self.edit_metadata = Some((omissions, end, sound));
            return Ok(plan);
        }
        let clock = Arc::clone(&self.clock);
        let margin = self
            .profile
            .capabilities()
            .maximum_block_size()
            .as_u64()
            .checked_mul(2)
            .and_then(|value| value.checked_add(64))
            .ok_or_else(|| preparation("edit margin overflow"))?;
        let current_permission = &continuation_permission;
        let boundary = move || {
            if current_permission() != permission {
                return None;
            }
            clock
                .load(Ordering::Acquire)
                .checked_add(margin)
                .and_then(|at| at.checked_add(63))
                .map(|at| SampleTime::new(at / 64 * 64))
        };
        let prepared = match permission {
            ContinuationPermission::Structural => self.bridge.prepare_structural_continuation(
                targets,
                boundary,
                continuation_allowance(),
                CONTINUATION_RECORDS,
            ),
            // Reset already returned above; the legacy path grants only the fixed law.
            ContinuationPermission::Fixed | ContinuationPermission::Reset => {
                self.bridge.prepare_continuation(
                    targets,
                    boundary,
                    continuation_allowance(),
                    CONTINUATION_RECORDS,
                )
            }
        };
        let mut packet = match prepared {
            Ok(packet) => packet,
            Err(failure) => {
                let (reason, targets) = *failure;
                // A lineage change discovered after preparation began invalidates
                // this snapshot; it must not become an alignment error or a reset.
                if current_permission() != permission {
                    return Err(preparation(
                        "project identity lineage changed during edit preparation; retry from a fresh snapshot",
                    ));
                }
                if !reason.selects_reset() {
                    return Err(preparation(format!(
                        "{reason}; the previous owner is unchanged. Retry after resolving the refusal; \
                         deterministic metadata limits require a smaller edit or disabling and re-enabling the mixed route"
                    )));
                }
                if !self.assess_transition(Successor::Reset(sound), held)? {
                    return Err(self.refused_transition());
                }
                self.prepare_reset(targets, install)?;
                self.edit_metadata = Some((omissions, end, sound));
                return Ok(plan);
            }
        };
        let mut mirror = None;
        if let Some((admission, successor)) = observation {
            match packet.attach_observation(admission) {
                Ok(()) => mirror = successor,
                Err((_, error)) => self.notice(format!("Mixed observation handoff: {error}")),
            }
        }
        self.submit(Operation::Continuation {
            packet: Some(packet),
            offered: false,
            refusal: None,
            install,
        })?;
        self.monitoring.control.published(mirror);
        self.edit_metadata = Some((omissions, end, sound));
        Ok(plan)
    }
    fn collect_operation(&mut self) -> Result<(), MixedPlaybackError> {
        let Some(mut request) = self.completed.try_pop() else {
            return Ok(());
        };
        if self.pending != Some(request.id) {
            return Err(preparation("foreign owning operation returned"));
        }
        self.pending = None;
        match &mut request.operation {
            Operation::Activation {
                retired,
                refused,
                intent,
                ..
            } => {
                if let Some(retired) = retired.take() {
                    let receipt = self
                        .bridge
                        .collect_activation(retired)
                        .map_err(|_| preparation("activation collection refused"))?;
                    if let synth_engine_v2::stream::MixedActivationOutcome::Adopted(adopted) =
                        receipt.outcome()
                    {
                        self.anchor = adopted.anchor();
                        self.looping = adopted.loop_interval();
                        if adopted.stopped() {
                            self.resume = adopted.anchor().position();
                        }
                        if self.intent.revision == intent.revision {
                            self.intent.clear();
                        }
                        self.playing = !adopted.stopped();
                    } else {
                        self.notice(format!("Mixed activation: {:?}", receipt.outcome()));
                    }
                }
                if let Some(reason) = refused {
                    self.notice(format!("Mixed activation: {reason}"));
                }
            }
            Operation::Reset {
                owner,
                retired,
                refused,
                install,
                anchor,
                observed_stopped,
                ..
            } => {
                let applied = self.collect_reset(owner.take(), retired.take(), *refused, true)?;
                if applied {
                    if !self.playing {
                        let actual = observed_stopped.ok_or_else(|| {
                            preparation("stopped reset returned no actual audio cursor")
                        })?;
                        if actual != anchor.position() {
                            return Err(preparation(
                                "stopped reset audio cursor differs from its admitted anchor",
                            ));
                        }
                        self.resume = actual;
                    }
                    self.anchor = *anchor;
                    self.looping = None;
                }
                self.edit_completion = Some((*install, applied));
            }
            Operation::Continuation {
                packet,
                refusal,
                install,
                ..
            } => {
                let packet = packet
                    .take()
                    .ok_or_else(|| preparation("continuation owner did not return"))?;
                let returned = if refusal.is_some() {
                    self.bridge.cancel_continuation(packet)
                } else {
                    self.bridge.collect_continuation(packet)
                }
                .map_err(|(_, reason)| preparation(reason))?;
                self.monitoring
                    .control
                    .edited(returned.observation_outcome());
                let installed = matches!(
                    returned.outcome(),
                    Some(
                        synth_engine_v2::stream::MixedContinuationOutcome::InstalledRendered { .. }
                            | synth_engine_v2::stream::MixedContinuationOutcome::InstalledFaulted { .. }
                    )
                );
                self.edit_completion = Some((*install, installed));
                if !installed {
                    self.notice(format!("Mixed edit refused: {:?}", returned.outcome()));
                }
            }
            Operation::Stop {
                refused, position, ..
            } => {
                if let Some(reason) = refused {
                    self.notice(format!("Mixed Stop: {reason}"));
                } else {
                    self.playing = false;
                    self.resume =
                        position.ok_or_else(|| preparation("Stop returned no actual cursor"))?;
                }
            }
        }
        if let Some((_, applied)) = self.edit_completion
            && let Some((omissions, end, sound)) = self.edit_metadata.take()
            && applied
        {
            self.omissions = omissions;
            self.end = end;
            self.sound = sound;
        }
        if request.rendered != Some(true) {
            return Err(preparation(
                "operation callback faulted; no rendered confirmation",
            ));
        }
        Ok(())
    }
    pub(crate) fn start_recording(&mut self) -> Result<(), MixedPlaybackError> {
        self.poll()?;
        let duration = self
            .profile
            .capabilities()
            .sample_rate()
            .frames_per_second()
            .as_u64()
            .checked_mul(60)
            .map(FrameCount::new)
            .ok_or_else(|| preparation("recording duration overflow"))?;
        self.recording.begin(
            SampleTime::new(self.clock.load(Ordering::Acquire)),
            duration,
        )
    }
    pub(crate) fn stop_recording(&mut self) -> Result<(), MixedPlaybackError> {
        self.poll()?;
        let result = self
            .recording
            .stop(SampleTime::new(self.clock.load(Ordering::Acquire)));
        if result.is_err() {
            let _terminal = self.bridge.report_raw_self_halt();
            self.faulted.store(true, Ordering::Release);
        }
        result
    }
    pub(crate) const fn capture_monitor_bytes(&self) -> synth_engine_v2::quantities::PreparedBytes {
        self.capture_monitor_admission.reserved()
    }
    pub(crate) const fn recording(&self) -> &MixedRecording {
        &self.recording
    }
    pub(crate) fn monitoring_enabled(&self) -> bool {
        self.monitoring.enabled()
    }
    pub(crate) fn set_monitoring(&mut self, enabled: bool) {
        self.monitoring.set_enabled(enabled);
    }
    pub(crate) fn monitor(&self) -> Option<MixedMonitorRead> {
        self.monitoring.last()
    }
    pub(crate) fn close_after_audio_destruction(mut self) -> MixedSessionResult {
        if let Some(pcm) = &mut self.pcm {
            pcm.request_close();
            pcm.poll();
        }
        let reports = self.collect_input_reports();
        let raw = self
            .recording
            .close(synth_engine_v2::recording::notes::CaptureStopReason::DeviceLost)
            .and(reports);
        let diagnostic = match raw {
            Ok(()) => {
                "backend destroyed the mixed audio owner; no joined return or native fence exists"
                    .to_owned()
            }
            Err(error) => {
                format!("backend destroyed the mixed audio owner; raw closure failed: {error}")
            }
        };
        MixedSessionResult {
            pcm: self.pcm,
            recording: self.recording,
            observers: Err(
                "backend destroyed observation owners; no owning returns were received".to_owned(),
            ),
            retirement: Err(diagnostic),
        }
    }
    pub(crate) fn close(mut self, mut audio: MixedSongAudio) -> MixedSessionResult {
        if let Some(pcm) = &mut self.pcm {
            pcm.request_close();
            pcm.poll();
        }
        // Recover actual callback receipts BEFORE sealing raw metadata and before
        // discarded cold fade recovery. Cold rendering is never capture evidence.
        let operation = self.collect_operation();
        // Preserve available input reports even if operation settlement failed.
        let reports = self.collect_input_reports();
        let collection = operation.and(reports);
        let recording_error = self
            .recording
            .close(synth_engine_v2::recording::notes::CaptureStopReason::DeviceReprepare)
            .and(collection)
            .err();
        let settlement = self.settle_quiescent(&mut audio);
        let observers = self.monitoring.control.close(audio.observers);
        let summary = (|| {
            settlement.map_err(|error| {
                preparation(format!(
                    "terminal destruction after quiescence; joined settlement failed: {error}"
                ))
            })?;
            let (active, secondary) = audio.audio.into_owners();
            if secondary.is_some() {
                return Err(preparation("secondary reset owner requires settlement"));
            }
            let physical: Vec<_> = self
                .sources
                .iter()
                .flat_map(|source| source.held.iter().flatten().map(|key| key.onset))
                .collect();
            let (audio, port) = active.into_parts();
            let teardown = self
                .bridge
                .join(audio, Some(self.port), Some(port))
                .map_err(|failure| preparation(failure.reason()))?;
            let summary = MixedRetirement::account(&teardown, &physical)?;
            if let Some(error) = recording_error {
                return Err(error);
            }
            Ok(summary)
        })();
        MixedSessionResult {
            pcm: self.pcm,
            recording: self.recording,
            observers: observers.map_err(|error| error.to_string()),
            retirement: summary.map_err(|error| error.to_string()),
        }
    }
}

/// Cold source-lane samples for the application load harness; not ring high-water marks.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct MixedLoadPressure {
    pub(crate) sound_epoch: synth_engine_v2::time::StreamEpoch,
    pub(crate) dispatch: SampleTime,
    pub(crate) monitor_read: Option<crate::lowering::observation::ObservationRequestId>,
    pub(crate) staged: [MixedTransferPlaces; 2],
    pub(crate) protected: [MixedTransferPlaces; 2],
    pub(crate) tombstones: [MixedTransferPlaces; 2],
}
#[cfg(test)]
impl MixedPlayback {
    pub(crate) fn pause_monitor_reads_for_test(&mut self, paused: bool) {
        self.monitoring.reads_paused = paused;
    }
    pub(crate) fn load_pressure(&self) -> MixedLoadPressure {
        let sources = self.bridge.sources();
        let lanes = [sources.first(), sources.second()];
        let charges = lanes.map(|source| {
            self.bridge
                .lane_charge(source)
                .expect("bound software source")
        });
        MixedLoadPressure {
            sound_epoch: self.bridge.epoch(),
            dispatch: SampleTime::new(self.clock.load(Ordering::Acquire)),
            monitor_read: self.monitoring.last_read,
            staged: charges.map(|value| value.0),
            protected: charges.map(|value| value.1),
            tombstones: lanes.map(|source| {
                self.bridge
                    .tombstone_count(source)
                    .expect("bound software source")
            }),
        }
    }
}
