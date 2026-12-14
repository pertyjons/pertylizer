//! One cold render owner per document. No device callbacks or PCM publication yet.
use super::{Event, Press, Report, Request};
use pert_ui::{SendError, UiSender};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use synth_core_v2::DeviceSampleRate;
use synth_native_render::owned_patch::jobs::audition::Audition;
use synth_project_v2::authoring::jobs::JobError;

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

pub(super) fn run(incoming: Receiver<Request>, ui: UiSender<Report>) {
    let mut next = None;
    let mut tail: Option<(Arc<Press>, Audition)> = None;
    while let Some(request) = next.take().or_else(|| incoming.recv().ok()) {
        let press = request.press;
        if press.stopped() {
            if let Some((_, plan)) = tail.take() {
                retire(plan);
            }
            continue;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let previous = tail.take();
            let prepared = match previous {
                Some((old, mut plan))
                    if !old.stopped()
                        && old.instrument == press.instrument
                        && old.revision == press.revision =>
                {
                    plan.press_key(press.note)?;
                    plan
                }
                incompatible => {
                    if let Some((_, plan)) = incompatible {
                        plan.interrupt()?;
                    }
                    let mut plan = Audition::prepare(
                        &request.snapshot,
                        press.instrument,
                        press.note,
                        DeviceSampleRate::DVD_QUALITY,
                        None,
                    )?;
                    if press.stopped() {
                        return Ok(None);
                    }
                    plan.press()?;
                    plan
                }
            };
            render(&press, prepared, &incoming, &ui)
        }));
        match result {
            Ok(Ok(Some((command, plan)))) => {
                next = Some(command);
                tail = Some((press, plan));
            }
            Ok(Ok(None)) => {}
            failure => {
                let reason = match failure {
                    Ok(Err(err)) => err.to_string(),
                    _ => "Preview worker failed. The voice was discarded.".to_owned(),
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

// One 5 ms stereo block at 48 kHz. A late worker never renders an unbounded catch-up burst.
fn render(
    press: &Arc<Press>,
    mut plan: Audition,
    incoming: &Receiver<Request>,
    ui: &UiSender<Report>,
) -> Result<Option<(Request, Audition)>, JobError> {
    let report = |event| {
        send(
            ui,
            Report {
                press: press.clone(),
                event,
            },
        )
    };
    let mut buffer = [0.; 480];
    let mut started = false;
    let mut released = false;
    let mut quiet = Duration::ZERO;
    let mut tail_duration = Duration::ZERO;
    let mut initial_silence = Duration::ZERO;
    let period = Duration::from_millis(5);
    let mut deadline = Instant::now();
    loop {
        if press.stopped() || ui.is_closed() {
            retire(plan);
            return Ok(None);
        }
        if !released && press.released() {
            plan.release()?;
            released = true;
        }
        plan.render(&mut buffer)?;
        if press.stopped() {
            retire(plan);
            return Ok(None);
        }
        let signal = buffer.iter().any(|sample| *sample != 0.);
        if !started && signal {
            started = true;
            if !report(Event::Rendering(plan.voices())) {
                retire(plan);
                return Ok(None);
            }
        }
        if !started && !released {
            initial_silence += period;
            if initial_silence == Duration::from_secs(1) && !report(Event::Silent) {
                retire(plan);
                return Ok(None);
            }
        }
        let settled = released && plan.released();
        if settled
            && !press
                .settled
                .swap(true, std::sync::atomic::Ordering::AcqRel)
            && !report(Event::Released(started))
        {
            return Ok(None);
        }
        if settled {
            tail_duration += period;
            if tail_duration >= Duration::from_secs(30) {
                // A disconnected UI no longer needs the terminal diagnostic.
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
                let _delivered = report(Event::Finished);
                return Ok(None);
            }
        }
        deadline = (deadline + period).max(Instant::now());
        let wait = deadline.saturating_duration_since(Instant::now());
        if settled {
            match incoming.recv_timeout(wait) {
                Ok(command) => return Ok(Some((command, plan))),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        } else {
            std::thread::sleep(wait);
        }
    }
}
