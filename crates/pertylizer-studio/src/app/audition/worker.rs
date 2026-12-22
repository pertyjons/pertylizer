//! One cold render owner per document. Device callbacks consume only queued stereo frames.
use super::{Event, Press, Report, Request, Source, cutoff, device::Device, output::Generation};
use pert_ui::{SendError, UiSender};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use synth_core_v2::DeviceSampleRate;
use synth_native_render::owned_patch::jobs::{
    PatternLoopPlayback,
    audition::{Audition, CutoffControls},
};
use synth_project_v2::authoring::{jobs::JobError, revision::ProjectRevision};

#[path = "transport.rs"]
mod transport;

fn send(ui: &UiSender<Report>, mut report: Report) -> bool {
    loop {
        match ui.send(report) {
            Ok(()) => return true,
            Err(SendError::Closed(_)) => return false,
            Err(SendError::Full(pending)) => {
                if pending.press.stopped() {
                    return false;
                }
                report = pending;
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

struct Tail {
    owner: Arc<Press>,
    has_preview: bool,
    revision: ProjectRevision,
    device: Option<Device>,
    plan: Audition,
}

impl Tail {
    fn can_reuse(&self, press: &Press) -> bool {
        matches!(press.source, Source::Key(..))
            && !self.has_preview
            && !self.owner.stopped()
            && self.owner.same_output(press)
            && self.owner.source.patch().map(|p| p.0) == press.source.patch().map(|p| p.0)
            && self.revision == press.revision
    }
}

pub(super) fn run(incoming: Receiver<Request>, ui: UiSender<Report>) {
    let mut generation = Some(Generation::FIRST);
    let mut next = None;
    let mut tail: Option<Tail> = None;
    while let Some(request) = next.take().or_else(|| incoming.recv().ok()) {
        let press = request.press;
        if press.stopped() {
            if let Some(Tail { plan, device, .. }) = tail.take() {
                drop(device);
                retire(plan);
            }
            continue;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let previous = tail.take();
            let (prepared, device) = match previous {
                Some(old) if old.can_reuse(&press) => {
                    let Tail {
                        mut plan, device, ..
                    } = old;
                    plan.press_key(press.source.patch().ok_or(JobError::State)?.1)?;
                    (plan, device)
                }
                incompatible => {
                    if let Some(Tail { plan, device, .. }) = incompatible {
                        drop(device);
                        plan.interrupt()?;
                    }
                    let device = if let Some(gate) = &press.output {
                        let id = generation.ok_or(JobError::Limit("output generations"))?;
                        generation = id.next();
                        Some(Device::open(gate.clone(), id)?)
                    } else {
                        None
                    };
                    let rate = device
                        .as_ref()
                        .map_or(DeviceSampleRate::DVD_QUALITY, |sink| sink.rate);
                    let Some((instrument, note)) = press.source.patch() else {
                        transport::play(&press, &request.snapshot, device, rate, &ui)?;
                        return Ok(None);
                    };
                    if let Source::Pattern(_, _, sequence) = &press.source {
                        let plan = PatternLoopPlayback::prepare_pattern(
                            &request.snapshot,
                            sequence.id(),
                            instrument,
                            rate,
                        )?;
                        pattern(&press, sequence, &request.snapshot, plan, device, &ui)?;
                        return Ok(None);
                    }
                    let mut plan = Audition::prepare(
                        &request.snapshot,
                        instrument,
                        note,
                        rate,
                        CutoffControls::Available,
                    )?;
                    if press.stopped() {
                        return Ok(None);
                    }
                    if matches!(press.source, Source::Key(..)) {
                        plan.press()?;
                    }
                    (plan, device)
                }
            };
            render(&press, prepared, device, &incoming, &ui)
        }));
        match result {
            Ok(Ok(Some((command, tail_plan)))) => {
                next = Some(command);
                tail = Some(tail_plan);
            }
            Ok(Ok(None)) => {}
            failure => {
                let reason = match failure {
                    Ok(Err(err)) => err.to_string(),
                    _ => super::device::WORKER_FAILED.to_owned(),
                };
                if !send(
                    &ui,
                    Report {
                        press,
                        event: Event::Failed(reason),
                    },
                ) && ui.is_closed()
                {
                    return;
                }
            }
        }
    }
}

fn retire(plan: Audition) {
    if let Err(error) = plan.interrupt() {
        // The gesture has been invalidated. Its UI may already be gone.
        eprintln!("Preview retirement failed: {error}");
    }
}

fn pattern(
    press: &Arc<Press>,
    sequence: &super::sequence::Sequence,
    snapshot: &synth_project_v2::authoring::revision::ProjectSnapshot,
    mut plan: PatternLoopPlayback,
    mut device: Option<Device>,
    ui: &UiSender<Report>,
) -> Result<(), JobError> {
    use super::sequence::Cursor;
    use synth_engine_v2::time::FrameCount;
    let rate = device
        .as_ref()
        .map_or(DeviceSampleRate::DVD_QUALITY, |sink| sink.rate);
    let report = |event| Report {
        press: press.clone(),
        event,
    };
    let mut cursor = Cursor::new(snapshot);
    cursor.warnings.schedule(plan.diagnostics());
    let prepared = Event::Prepared(
        rate,
        plan.live_targets().cloned().collect(),
        plan.parameter_warning().map(str::to_owned),
    );
    if !send(ui, report(prepared)) {
        return plan.interrupt();
    }
    let mut buffer = [0.; super::device::BLOCK * 2];
    let period = Duration::from_secs_f64(
        f64::from(u32::try_from(super::device::BLOCK).map_err(|_| JobError::State)?)
            / rate.as_f64(),
    );
    let mut deadline = Instant::now();
    let mut paint = deadline;
    let mut announced = None;
    let mut started = false;
    let mut batch = Vec::new();
    while !press.stopped() && !ui.is_closed() {
        press
            .controls
            .submit(|t, v| plan.set_parameter(t, v), &mut batch)?;
        cursor.render(sequence, &mut plan, &mut buffer)?;
        if press.stopped() {
            break;
        }
        let queued = if let Some(sink) = &mut device {
            sink.publish(&buffer)?;
            sink.queued()?
        } else {
            FrameCount::ZERO
        };
        let at = Cursor::consumed(&mut plan, queued)?;
        let confirmed = cutoff::applied(|t| plan.applied_parameter(t), &batch)?;
        if let Some(committed) = confirmed.latest_committed {
            press.controls.record_committed(committed);
        }
        if let Some(latest) = confirmed.latest
            && press.controls.acknowledge(latest)?
            && !send(ui, report(Event::Applied))
        {
            break;
        }
        if !started && device.as_ref().is_none_or(Device::playing) {
            started = true;
            if !send(
                ui,
                report(Event::Rendering(
                    plan.voices(),
                    device.as_ref().map(|d| d.rate),
                )),
            ) {
                break;
            }
        }
        let revision = plan.snapshot_revision();
        if announced != Some(revision) || !cursor.warnings.is_empty() {
            // Every status replaces the previous text. Include persistent limits
            // when a transient monitor warning arrives on the same revision.
            cursor.warnings.schedule(plan.diagnostics());
            let warnings = match (plan.parameter_warning(), cursor.warnings.summary()) {
                (Some(parameter), Some(message)) => Some(format!("{parameter} · {message}")),
                (Some(parameter), None) => Some(parameter.to_owned()),
                (None, message) => message,
            };
            match ui.send(report(Event::Bar(revision, warnings))) {
                Ok(()) => {
                    announced = Some(revision);
                    cursor.warnings = Default::default();
                }
                Err(SendError::Full(_)) => {} // Retry with accumulated warnings on the next block.
                Err(SendError::Closed(_)) => break,
            }
        }
        if Instant::now() >= paint
            && let Some(tick) = at
        {
            match ui.send(report(Event::PatternPosition(sequence.id(), tick))) {
                Ok(()) | Err(SendError::Full(_)) => {}
                Err(SendError::Closed(_)) => break,
            }
            paint = Instant::now() + Duration::from_millis(32);
        }
        if device.is_none() {
            deadline = (deadline + period).max(Instant::now());
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        }
    }
    drop(device);
    plan.interrupt()
}

// Hardware consumption paces output. The device-free path uses a timed wait.
fn render(
    press: &Arc<Press>,
    mut plan: Audition,
    mut device: Option<Device>,
    incoming: &Receiver<Request>,
    ui: &UiSender<Report>,
) -> Result<Option<(Request, Tail)>, JobError> {
    let report = |event| {
        send(
            ui,
            Report {
                press: press.clone(),
                event,
            },
        )
    };
    let rate = device
        .as_ref()
        .map_or(DeviceSampleRate::DVD_QUALITY, |sink| sink.rate);
    if !report(Event::Prepared(
        rate,
        plan.live_targets().cloned().collect(),
        plan.cutoff_warning().map(str::to_owned),
    )) {
        drop(device);
        retire(plan);
        return Ok(None);
    }
    let mut batch = Vec::new();
    let mut revision = press.revision;
    const FRAMES: usize = super::device::BLOCK;
    const _: () = assert!(FRAMES > synth_engine_v2::time::QUANTUM_FRAMES as usize);
    let mut buffer = [0.; FRAMES * 2];
    let mut reported_release = false;
    let mut signal_seen = false;
    let mut started = false;
    let mut released = false;
    let mut quiet = Duration::ZERO;
    let mut tail_duration = Duration::ZERO;
    let mut initial_silence = Duration::ZERO;
    let mut temporary = std::collections::BTreeSet::new();
    let period = Duration::from_secs_f64(
        f64::from(u32::try_from(FRAMES).map_err(|_| JobError::State)?) / rate.as_f64(),
    );
    let mut reported_silence = false;
    let mut deadline = Instant::now();

    loop {
        if press.stopped() || ui.is_closed() {
            drop(device);
            retire(plan);
            return Ok(None);
        }
        if !released && press.released() {
            plan.release()?;
            released = true;
        }
        press
            .controls
            .submit(|t, v| plan.set_parameter(t, v), &mut batch)?;
        plan.render(&mut buffer)?;
        if press.stopped() {
            drop(device);
            retire(plan);
            return Ok(None);
        }
        if let Some(sink) = &mut device {
            sink.publish(&buffer)?;
        }
        let confirmed = cutoff::applied(|t| plan.applied_parameter(t), &batch)?;
        if let Some(committed) = confirmed.latest_committed {
            press.controls.record_committed(committed);
        }
        if let Some(latest) = confirmed.latest {
            for (publication, _) in &batch {
                if publication.edit.phase == cutoff::Phase::Preview {
                    temporary.insert(publication.edit.target.clone());
                } else {
                    temporary.remove(&publication.edit.target);
                }
            }
            revision = latest.edit.revision;
            if press.controls.acknowledge(latest)? && !report(Event::Applied) {
                drop(device);
                retire(plan);
                return Ok(None);
            }
        }
        let signal = buffer.iter().any(|sample| *sample != 0.);
        signal_seen |= signal;
        if !started && signal_seen && device.as_ref().is_none_or(Device::playing) {
            started = true;
            if !report(Event::Rendering(
                plan.voices(),
                device.as_ref().map(|sink| sink.rate),
            )) {
                drop(device);
                retire(plan);
                return Ok(None);
            }
        }
        if !started && !released {
            initial_silence += period;
            if !reported_silence && initial_silence >= Duration::from_secs(1) {
                if !report(Event::Silent) {
                    drop(device);
                    retire(plan);
                    return Ok(None);
                }
                reported_silence = true;
            }
        }
        let settled = released && plan.released();
        if settled && !reported_release {
            if !report(Event::Released(signal_seen)) {
                return Ok(None);
            }
            reported_release = true;
        }
        if settled {
            tail_duration += period;
            if tail_duration >= Duration::from_secs(30) {
                // A disconnected UI no longer needs the terminal diagnostic.
                if let Some(sink) = device {
                    sink.finish()?;
                }
                let _delivered = report(Event::TailLimit);
                return Ok(None);
            }
            quiet = if signal {
                Duration::ZERO
            } else {
                quiet + period
            };
            if quiet >= Duration::from_secs(1) {
                // A disconnected UI has no remaining gesture to clear.
                if let Some(sink) = device {
                    sink.finish()?;
                }
                let _delivered = report(Event::Finished);
                return Ok(None);
            }
        }
        deadline = (deadline + period).max(Instant::now());
        let wait = if device.is_some() {
            Duration::ZERO
        } else {
            deadline.saturating_duration_since(Instant::now())
        };
        if settled {
            match incoming.recv_timeout(wait) {
                Ok(command) => {
                    return Ok(Some((
                        command,
                        Tail {
                            owner: press.clone(),
                            // Never let an uncommitted value leak into a new press.
                            has_preview: !temporary.is_empty(),
                            revision,
                            device,
                            plan,
                        },
                    )));
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        } else if device.is_none() {
            std::thread::sleep(wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::audition::{DEVICE_TEST, output::Gate};
    use pert_ui::{Capacity, testing::Driver};
    use std::{
        cell::Cell,
        rc::Rc,
        sync::{atomic::AtomicBool, mpsc},
    };

    #[test]
    fn released_tail_with_a_temporary_cutoff_is_not_reused()
    -> Result<(), Box<dyn std::error::Error>> {
        let ui = crate::test_runtime();
        let mut song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let cable = song.case.take().ok_or("cable")?.cable;
        song.connect(cable).map_err(crate::document::app_error)?;
        let snapshot = song.core.snapshot();
        let instrument = synth_project_v2::identity::InstrumentId::try_from(23)?;
        let key = |note, revision| {
            Arc::new(Press {
                missing_at_press: synth_engine_v2::time::FrameCount::ZERO,
                output: None,
                source: Source::Key(instrument, note),
                revision,
                controls: cutoff::Lane::default(),
                latch: false,
                release: AtomicBool::new(true),
                stop: AtomicBool::new(false),
            })
        };
        let node = synth_project_v2::identity::NodeId::try_from(43)?;
        song.write_field_json(snapshot.revision().expected(), node, "/cutoff", "900")
            .map_err(crate::document::app_error)?;
        for end in [
            None,
            Some(cutoff::Phase::Restored),
            Some(cutoff::Phase::Committed),
        ] {
            let reports = ui.mailbox(Capacity::new(8)?, |_, _: Report| Ok(()))?;
            let press = key(synth_core_v2::MidiNote::A4, snapshot.revision());
            let mut plan = Audition::prepare(
                &snapshot,
                instrument,
                press.source.patch().ok_or("key")?.1,
                DeviceSampleRate::DVD_QUALITY,
                CutoffControls::Available,
            )?;
            plan.press()?;
            plan.render(&mut [0.; 480])?;
            let committed = end == Some(cutoff::Phase::Committed);
            let next_snapshot = if committed {
                song.core.snapshot()
            } else {
                snapshot.clone()
            };
            let next = Request {
                press: key(synth_core_v2::MidiNote::new(72)?, next_snapshot.revision()),
                snapshot: next_snapshot,
            };
            let (sender, incoming) = mpsc::channel();
            let controls = &press.controls;
            let original = snapshot.revision();
            let (next, tail) = std::thread::scope(|scope| {
                scope.spawn(move || {
                    // Wait for each rendered block so coalescing cannot hide the preview.
                    for phase in std::iter::once(cutoff::Phase::Preview).chain(end) {
                        let hz = match phase {
                            cutoff::Phase::Preview => 700.,
                            cutoff::Phase::Restored => 1200.,
                            cutoff::Phase::Committed => 900.,
                        };
                        let publication = controls
                            .publish(cutoff::Edit {
                                target: synth_native_render::owned_patch::jobs::LiveParameterTarget::filter_cutoff(node),
                                phase,
                                value: synth_native_render::owned_patch::jobs::ParameterValue::new(
                                    hz,
                                )
                                .unwrap(),
                                revision: if phase == cutoff::Phase::Committed {
                                    next.press.revision
                                } else {
                                    original
                                },
                            })
                            .unwrap();
                        let deadline = Instant::now() + Duration::from_secs(3);
                        while controls
                            .take_receipt()
                            .unwrap()
                            .is_none_or(|r| r.id != publication.id)
                        {
                            assert!(Instant::now() < deadline);
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                    assert!(sender.send(next).is_ok());
                });
                render(&press, plan, None, &incoming, &reports.sender())
            })?
            .ok_or("missing tail")?;
            assert_eq!(tail.can_reuse(&next.press), end.is_some());
            tail.plan.interrupt()?;
        }
        Ok(())
    }

    #[test]
    fn released_during_preload_reports_rendered_signal() -> Result<(), Box<dyn std::error::Error>> {
        let _guard = DEVICE_TEST.lock().unwrap();
        let mut ui = crate::test_runtime();
        let signal = Rc::new(Cell::new(None));
        let received = signal.clone();
        let reports = ui.mailbox(Capacity::new(8)?, move |_, report: Report| {
            if let Event::Released(seen) = report.event {
                received.set(Some(seen));
            }
            Ok(())
        })?;
        let mut song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let cable = song.case.take().ok_or("cable")?.cable;
        song.connect(cable).map_err(crate::document::app_error)?;
        let snapshot = song.core.snapshot();
        let gate = Arc::new(Gate::default());
        let press = Arc::new(Press {
            missing_at_press: gate.missing(),
            output: Some(gate.clone()),
            source: Source::Key(
                synth_project_v2::identity::InstrumentId::try_from(23)?,
                synth_core_v2::MidiNote::new(69)?,
            ),
            revision: snapshot.revision(),
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(true),
            stop: AtomicBool::new(false),
        });
        let mut plan = Audition::prepare(
            &snapshot,
            press.source.patch().ok_or("key")?.0,
            press.source.patch().ok_or("key")?.1,
            DeviceSampleRate::DVD_QUALITY,
            CutoffControls::Available,
        )?;
        plan.press()?;
        // A disconnected request channel ends the loop on the first settled block.
        let mut device = Device::preloading(gate)?;
        let mut pcm = [0.; super::super::device::BLOCK * 2];
        // Leave 16 held-note frames in the renderer carry so the release block inside
        // `render()` observes audible signal before the zero-release envelope settles.
        let pre_samples = (super::super::device::BLOCK - 16) * 2;
        plan.render(&mut pcm[..pre_samples])?;
        device.publish(&pcm)?;
        assert!(!device.playing());
        let (sender, incoming) = mpsc::channel();
        drop(sender);
        render(&press, plan, Some(device), &incoming, &reports.sender())?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(signal.get(), Some(true));
        Ok(())
    }
}
