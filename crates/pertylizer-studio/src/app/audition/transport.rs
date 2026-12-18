//! Pace a captured arrangement on the document's existing preview worker.
use super::super::device::BLOCK;
use super::{Device, Event, Press, Report, Source, send};
use pert_ui::{SendError, UiSender};
use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::time::FrameCount;
use synth_native_render::owned_patch::jobs::ArrangementPreview;
use synth_project_v2::authoring::{jobs::JobError, revision::ProjectSnapshot};

pub(super) fn play(
    press: &Arc<Press>,
    snapshot: &ProjectSnapshot,
    mut device: Option<Device>,
    rate: DeviceSampleRate,
    ui: &UiSender<Report>,
) -> Result<(), JobError> {
    let Source::Arrangement { repeat, seek } = &press.source else {
        return Err(JobError::State);
    };
    let stopped = || press.stopped() || ui.is_closed();
    let Some(song) = ArrangementPreview::prepare(snapshot, rate, stopped)? else {
        return Ok(());
    };
    let report = |event| Report {
        press: press.clone(),
        event,
    };
    if stopped() || !send(ui, report(Event::Playing(rate))) {
        return Ok(());
    }
    let pcm = song.stereo();
    let length = pcm.len();
    let period = Duration::from_secs_f64(
        f64::from(u32::try_from(BLOCK).map_err(|_| JobError::State)?) / rate.as_f64(),
    );
    let mut deadline = Instant::now();
    let mut update = deadline;
    let mut submitted = 0_usize;
    let margin = device
        .as_ref()
        .map_or(FrameCount::ZERO, Device::drain_margin)
        .as_usize()
        .ok_or(JobError::State)?;
    let mut end = None;
    while !stopped() {
        if let Some(target) = seek.lock().map_err(|_| JobError::Poisoned)?.take() {
            let (mut lo, mut hi) = (0, length);
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                if song.position(FrameCount::new(
                    u64::try_from(mid).map_err(|_| JobError::State)?,
                ))? < target
                {
                    lo = mid + 1
                } else {
                    hi = mid
                }
            }
            if lo < length {
                submitted = lo;
                end = None;
                update = Instant::now();
            }
        }
        let mut block = [0.; BLOCK * 2];
        for frame in block.as_chunks_mut::<2>().0 {
            if end.is_none() {
                let offset = submitted % length;
                if offset == 0 && submitted != 0 && !repeat.load(Ordering::Acquire) {
                    end = Some(submitted);
                } else {
                    *frame = pcm[offset];
                }
            }
            submitted = submitted
                .checked_add(1)
                .ok_or(JobError::Limit("playback frames"))?;
        }
        let consumed = if let Some(sink) = &mut device {
            sink.publish(&block)?;
            submitted.saturating_sub(sink.queued()?.as_usize().ok_or(JobError::State)?)
        } else {
            deadline += period;
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
            submitted
        };
        if let Some(last) = end
            && consumed >= last
        {
            if consumed - last < margin {
                continue;
            }
            if let Some(sink) = device.take() {
                sink.finish()?;
            }
            if !stopped() && !send(ui, report(Event::Finished)) {
                return Ok(());
            }
            break;
        }
        if Instant::now() >= update {
            let frame =
                FrameCount::new(u64::try_from(consumed % length).map_err(|_| JobError::State)?);
            // A newer position replaces a missed tick. Never stall the audio producer for paint.
            match ui.send(report(Event::Position(song.position(frame)?))) {
                Ok(()) | Err(SendError::Full(_)) => {}
                Err(SendError::Closed(_)) => break,
            }
            update = Instant::now() + Duration::from_millis(32);
        }
    }
    Ok(())
}
