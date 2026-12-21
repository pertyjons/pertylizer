//! Stream a live arrangement on the document's existing preview worker with
//! background compilation, live quantum-rate parameter updates, seamless
//! one-quantum crossfade replacement, and last-valid-plan retention.
use super::super::{
    ActiveUnderrun, ArrangementUpdates, Peaks, RenderBudgetTenths, UnderrunReport, device::BLOCK,
};
use super::{Device, Event, Press, Report, Source, cutoff, send};
use pert_ui::{SendError, UiSender};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::{host::live::UpdateVersion, time::FrameCount};
use synth_native_render::owned_patch::jobs::{
    ArrangementPlayback, LiveParameterTarget, ParameterValue, PreparedArrangementProgram,
    ReplaceCompiledAttempt, ReplacementStatus,
};
use synth_project_v2::{
    authoring::{jobs::JobError, revision::ProjectSnapshot},
    automation::SongTick,
};

const MAX_REFUSED_RETRIES: u8 = 3;
const UNDERRUN_SAMPLE_INTERVAL: Duration = Duration::from_millis(250);

/// Periodic underrun and render-budget tracker on the cold arrangement producer thread.
struct UnderrunMonitor {
    period: Duration,
    next_sample: Instant,
    last_sample: Instant,
    last_missing: FrameCount,
    active_underrun: bool,
    render_elapsed: Duration,
    render_blocks: u32,
}

impl UnderrunMonitor {
    fn new(now: Instant, period: Duration) -> Self {
        Self {
            period,
            next_sample: now + UNDERRUN_SAMPLE_INTERVAL,
            last_sample: now,
            last_missing: FrameCount::ZERO,
            active_underrun: false,
            render_elapsed: Duration::ZERO,
            render_blocks: 0,
        }
    }

    fn record_render(&mut self, elapsed: Duration) {
        self.render_elapsed += elapsed;
        self.render_blocks = self.render_blocks.saturating_add(1);
    }

    fn poll(&mut self, now: Instant, total_missing: FrameCount) -> Option<UnderrunReport> {
        if now < self.next_sample {
            return None;
        }
        let delta_missing = total_missing
            .as_u64()
            .saturating_sub(self.last_missing.as_u64());
        let elapsed_ns = now.saturating_duration_since(self.last_sample).as_nanos();
        let report = if delta_missing > 0 && elapsed_ns > 0 {
            self.active_underrun = true;
            let missing_per_sec = u128::from(delta_missing)
                .saturating_mul(1_000_000_000)
                .saturating_add(elapsed_ns / 2)
                .checked_div(elapsed_ns)
                .map_or(0, |rate| u64::try_from(rate).unwrap_or(u64::MAX));
            let budget_ns = u128::from(self.render_blocks).saturating_mul(self.period.as_nanos());
            let render_budget = self
                .render_elapsed
                .as_nanos()
                .saturating_mul(10)
                .saturating_add(budget_ns / 2)
                .checked_div(budget_ns)
                .map(|ratio| RenderBudgetTenths::new(u32::try_from(ratio).unwrap_or(u32::MAX)));
            Some(UnderrunReport {
                missing: total_missing,
                active: Some(ActiveUnderrun {
                    missing_per_second: FrameCount::new(missing_per_sec),
                    render_budget,
                }),
            })
        } else if self.active_underrun {
            self.active_underrun = false;
            Some(UnderrunReport {
                missing: total_missing,
                active: None,
            })
        } else {
            None
        };
        self.last_missing = total_missing;
        self.last_sample = now;
        self.render_elapsed = Duration::ZERO;
        self.render_blocks = 0;
        self.next_sample = now + UNDERRUN_SAMPLE_INTERVAL;
        report
    }
}

struct CompiledCandidate {
    snapshot: ProjectSnapshot,
    outcome: Result<Box<PreparedArrangementProgram>, String>,
}

/// Ensures the scoped background compiler thread exits even if the producer unwinds.
struct CompilerShutdown<'a> {
    stop: &'a AtomicBool,
    updates: &'a ArrangementUpdates,
}

impl Drop for CompilerShutdown<'_> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.updates.wake();
    }
}

/// Coalesced non-blocking notification slots so display diagnostics never overwrite
/// structural synchronization updates or live-commit rejections when the UI mailbox is full.
#[derive(Default)]
struct PendingNotifications {
    updated: Option<Event>,
    rejected: Option<synth_project_v2::authoring::revision::ProjectRevision>,
    warning: Option<String>,
    applied: bool,
    underrun: Option<UnderrunReport>,
}

impl PendingNotifications {
    fn set_updated(&mut self, event: Event) {
        self.updated = Some(event);
        self.rejected = None;
        self.warning = None;
    }

    fn set_rejected(&mut self, revision: synth_project_v2::authoring::revision::ProjectRevision) {
        self.rejected = Some(revision);
    }

    fn set_warning(&mut self, reason: String) {
        self.warning = Some(reason);
    }

    fn set_underrun(&mut self, report: UnderrunReport) {
        self.underrun = Some(report);
    }

    fn try_flush(&mut self, ui: &UiSender<Report>, press: &Arc<Press>) -> bool {
        if let Some(event) = self.updated.take() {
            match ui.send(Report {
                press: press.clone(),
                event,
            }) {
                Ok(()) => {}
                Err(SendError::Full(unsent)) => {
                    self.updated = Some(unsent.event);
                    return true;
                }
                Err(SendError::Closed(_)) => return false,
            }
        }
        if let Some(revision) = self.rejected.take() {
            match ui.send(Report {
                press: press.clone(),
                event: Event::ArrangementLiveRejected(revision),
            }) {
                Ok(()) => {}
                Err(SendError::Full(_)) => {
                    self.rejected = Some(revision);
                    return true;
                }
                Err(SendError::Closed(_)) => return false,
            }
        }
        if let Some(reason) = self.warning.take() {
            match ui.send(Report {
                press: press.clone(),
                event: Event::ArrangementWarning(reason),
            }) {
                Ok(()) => {}
                Err(SendError::Full(unsent)) => {
                    if let Event::ArrangementWarning(msg) = unsent.event {
                        self.warning = Some(msg);
                    }
                    return true;
                }
                Err(SendError::Closed(_)) => return false,
            }
        }
        if self.applied {
            match ui.send(Report {
                press: press.clone(),
                event: Event::Applied,
            }) {
                Ok(()) => self.applied = false,
                Err(SendError::Full(_)) => return true,
                Err(SendError::Closed(_)) => return false,
            }
        }
        if let Some(underrun) = self.underrun.take() {
            match ui.send(Report {
                press: press.clone(),
                event: Event::Underrun(underrun),
            }) {
                Ok(()) => {}
                Err(SendError::Full(_)) => {
                    self.underrun = Some(underrun);
                    return true;
                }
                Err(SendError::Closed(_)) => return false,
            }
        }
        true
    }
}

pub(super) fn play(
    press: &Arc<Press>,
    snapshot: &ProjectSnapshot,
    mut device: Option<Device>,
    rate: DeviceSampleRate,
    ui: &UiSender<Report>,
) -> Result<(), JobError> {
    let Source::Arrangement {
        repeat,
        seek,
        updates,
    } = &press.source
    else {
        return Err(JobError::State);
    };
    let stopped = || press.stopped() || ui.is_closed();
    if stopped() {
        return Ok(());
    }
    let mut playback = ArrangementPlayback::prepare(snapshot, rate)?;
    let report = |event| Report {
        press: press.clone(),
        event,
    };

    let period = Duration::from_secs_f64(
        f64::from(u32::try_from(BLOCK).map_err(|_| JobError::State)?) / rate.as_f64(),
    );

    let stop_compiler = AtomicBool::new(false);
    let ready: Mutex<Option<CompiledCandidate>> = Mutex::new(None);

    let result = std::thread::scope(|scope| -> Result<(), JobError> {
        let updates_ref = updates;
        let ready_ref = &ready;
        let stop_compiler_ref = &stop_compiler;
        let _compiler = scope.spawn(move || {
            while !stop_compiler_ref.load(Ordering::Acquire) && !stopped() {
                let next_snapshot = match updates_ref
                    .take_or_wait(|| stop_compiler_ref.load(Ordering::Acquire) || stopped())
                {
                    Ok(Some(snapshot)) => snapshot,
                    Ok(None) | Err(_) => break,
                };
                let ordinal = next_snapshot.revision().ordinal().as_u64();
                let outcome = PreparedArrangementProgram::compile(&next_snapshot, rate)
                    .map_err(|error| error.to_string());
                // Skip publishing a superseded compile result if a newer edit already arrived.
                if ordinal < updates_ref.latest_ordinal() {
                    drop(outcome);
                    continue;
                }
                // Swap under the lock and drop any displaced candidate outside the critical section.
                let displaced = match ready_ref.lock() {
                    Ok(mut slot) => slot.replace(CompiledCandidate {
                        snapshot: next_snapshot,
                        outcome,
                    }),
                    Err(_) => break,
                };
                drop(displaced);
            }
        });
        let _shutdown = CompilerShutdown {
            stop: &stop_compiler,
            updates,
        };

        if stopped()
            || !send(
                ui,
                report(Event::ArrangementPrepared(
                    rate,
                    playback.live_targets().cloned().collect(),
                    playback.parameter_warning().map(str::to_owned),
                )),
            )
        {
            return Ok(());
        }
        let mut notifications = PendingNotifications::default();
        let mut installed_snapshot = snapshot.clone();
        let mut preview_overrides: BTreeMap<LiveParameterTarget, ParameterValue> = BTreeMap::new();
        let mut in_flight: Vec<(cutoff::Publication, UpdateVersion)> = Vec::new();

        let mut deadline = Instant::now();
        let mut update = deadline;
        let mut underrun_monitor = UnderrunMonitor::new(deadline, period);
        let mut submitted = 0_usize;
        let mut finished_at: Option<usize> = None;
        let mut submitted_positions = VecDeque::new();
        let mut peaks = None::<Peaks>;
        let mut deferred_compiled: Option<(ProjectSnapshot, Box<PreparedArrangementProgram>, u8)> =
            None;
        let mut queued_replacement: Option<(ProjectSnapshot, u8)> = None;
        let mut refused_retry: Option<(u64, u8)> = None;
        let mut highest_handled_ordinal = snapshot.revision().ordinal().as_u64();

        while !stopped() {
            if finished_at.is_none()
                && device.is_some()
                && let Some(report) = underrun_monitor.poll(Instant::now(), press.missed())
            {
                notifications.set_underrun(report);
            }

            if !notifications.try_flush(ui, press) {
                break;
            }

            if finished_at.is_none() {
                // Drain live quantum-rate parameter previews/commits before rendering.
                let submit = press.controls.submit_arrangement(
                    &mut playback,
                    &installed_snapshot,
                    &mut preview_overrides,
                    &mut in_flight,
                )?;
                if let Some(rejected_revision) = submit.rejected_commit {
                    notifications.set_rejected(rejected_revision);
                }
                if submit.dismissed_preview {
                    notifications.applied = true;
                }

                // Nonblocking pickup of the latest off-thread compiled candidate.
                let arrived = match ready.try_lock() {
                    Ok(mut slot) => slot.take(),
                    Err(TryLockError::WouldBlock) => None,
                    Err(TryLockError::Poisoned(_)) => return Err(JobError::Poisoned),
                };
                if let Some(candidate) = arrived {
                    let ordinal = candidate.snapshot.revision().ordinal().as_u64();
                    if ordinal >= highest_handled_ordinal && ordinal >= updates.latest_ordinal() {
                        highest_handled_ordinal = ordinal;
                        let retries = match refused_retry {
                            Some((rev_ord, count)) if rev_ord == ordinal => count,
                            _ => 0,
                        };
                        refused_retry = None;
                        match candidate.outcome {
                            Ok(compiled) => {
                                deferred_compiled = Some((candidate.snapshot, compiled, retries));
                            }
                            Err(reason) => {
                                deferred_compiled = None;
                                notifications.set_warning(format!("Edit pending · {reason}"));
                            }
                        }
                    }
                }

                if queued_replacement.is_none()
                    && let Some((cand_snapshot, compiled, retries)) = deferred_compiled.take()
                    && cand_snapshot.revision().ordinal().as_u64() >= updates.latest_ordinal()
                {
                    match playback.replace_running_compiled(compiled, &preview_overrides) {
                        Ok(ReplaceCompiledAttempt::Queued) => {
                            queued_replacement = Some((cand_snapshot, retries));
                        }
                        Ok(ReplaceCompiledAttempt::Busy(compiled)) => {
                            deferred_compiled = Some((cand_snapshot, compiled, retries));
                        }
                        Err(error) => {
                            notifications.set_warning(format!("Edit pending · {error}"));
                        }
                    }
                }

                let seek_target = match seek.try_lock() {
                    Ok(mut slot) => slot.take(),
                    Err(TryLockError::WouldBlock) => None,
                    Err(TryLockError::Poisoned(_)) => return Err(JobError::Poisoned),
                };
                if let Some(target) = seek_target
                    && target < playback.end_tick()
                {
                    playback.seek(target)?;
                    update = Instant::now();
                }
            }

            let mut block = [0.0_f32; BLOCK * 2];
            let mut block_position: Option<SongTick> = None;
            let mut render_elapsed: Option<Duration> = None;
            if finished_at.is_none() {
                let render_start = Instant::now();
                let progress = playback.render(&mut block, repeat.load(Ordering::Acquire))?;
                let elapsed = render_start.elapsed();
                underrun_monitor.record_render(elapsed);
                render_elapsed = Some(elapsed);
                block_position = Some(progress.position);

                if let Some(status) = progress.replacement
                    && let Some((replaced_snapshot, retries)) = queued_replacement.take()
                {
                    let ordinal = replaced_snapshot.revision().ordinal().as_u64();
                    match status {
                        ReplacementStatus::Installed => {
                            if refused_retry.is_some_and(|(rev_ord, _)| rev_ord == ordinal) {
                                refused_retry = None;
                            }
                            preview_overrides.retain(|target, _| playback.has_live_target(target));
                            // Reconcile in-flight publications against the newly installed plan:
                            // seeded previews may have received a fresh internal version during
                            // swap, so republish any unconfirmed preview/restore on the installed
                            // plan and drop committed edits already incorporated into this revision.
                            let mut reconciled = Vec::with_capacity(in_flight.len());
                            for (mut publication, version) in in_flight.drain(..) {
                                if !playback.has_live_target(&publication.edit.target) {
                                    if publication.edit.phase != cutoff::Phase::Committed {
                                        press.controls.record_dismissed(publication.id);
                                        notifications.applied = true;
                                    }
                                    continue;
                                }
                                if publication.edit.phase == cutoff::Phase::Restored
                                    && publication.edit.revision.ordinal().as_u64() < ordinal
                                {
                                    let Some(fresh_value) = cutoff::read_target_value(
                                        &replaced_snapshot,
                                        &publication.edit.target,
                                    ) else {
                                        preview_overrides.remove(&publication.edit.target);
                                        press.controls.record_dismissed(publication.id);
                                        notifications.applied = true;
                                        continue;
                                    };
                                    publication.edit.value = fresh_value;
                                    publication.edit.revision = replaced_snapshot.revision();
                                    match playback.set_parameter(
                                        &publication.edit.target,
                                        publication.edit.value,
                                    ) {
                                        Ok(next_version) => {
                                            reconciled.push((publication, next_version));
                                        }
                                        Err(JobError::Execution { .. }) => {
                                            preview_overrides.remove(&publication.edit.target);
                                            press.controls.record_dismissed(publication.id);
                                            notifications.applied = true;
                                        }
                                        Err(error) => return Err(error),
                                    }
                                    continue;
                                }
                                if playback.applied_parameter(&publication.edit.target)
                                    == Some(version)
                                {
                                    reconciled.push((publication, version));
                                    continue;
                                }
                                if publication.edit.phase == cutoff::Phase::Committed
                                    && publication.edit.revision.ordinal().as_u64() <= ordinal
                                {
                                    continue;
                                }
                                match playback
                                    .set_parameter(&publication.edit.target, publication.edit.value)
                                {
                                    Ok(next_version) => {
                                        reconciled.push((publication, next_version));
                                    }
                                    Err(JobError::Execution { .. }) => {
                                        preview_overrides.remove(&publication.edit.target);
                                        if publication.edit.phase != cutoff::Phase::Committed {
                                            press.controls.record_dismissed(publication.id);
                                            notifications.applied = true;
                                        }
                                    }
                                    Err(error) => return Err(error),
                                }
                            }
                            in_flight = reconciled;
                            installed_snapshot = replaced_snapshot.clone();
                            update = Instant::now();
                            notifications.set_updated(Event::ArrangementUpdated(
                                replaced_snapshot,
                                playback.live_targets().cloned().collect(),
                                playback.parameter_warning().map(str::to_owned),
                            ));
                        }
                        ReplacementStatus::Refused => {
                            if retries < MAX_REFUSED_RETRIES {
                                let next_retries = retries.saturating_add(1);
                                if updates.push_if_latest(replaced_snapshot)? {
                                    refused_retry = Some((ordinal, next_retries));
                                }
                            } else {
                                notifications.set_warning(
                                    "Edit could not be applied to running arrangement".into(),
                                );
                            }
                        }
                    }
                }

                let confirmed = cutoff::confirm_arrangement(&playback, &mut in_flight);
                if let Some(committed) = confirmed.latest_committed {
                    press.controls.record_committed(committed);
                }
                if let Some(latest) = confirmed.latest
                    && press.controls.acknowledge(latest)?
                {
                    notifications.applied = true;
                }

                if progress.finished {
                    finished_at = Some(
                        submitted
                            .checked_add(BLOCK)
                            .ok_or(JobError::Limit("playback frames"))?,
                    );
                }
            }

            submitted = submitted
                .checked_add(BLOCK)
                .ok_or(JobError::Limit("playback frames"))?;
            if let Some(pos) = block_position {
                let block_peaks = Peaks::measure(block.as_chunks::<2>().0)?;
                submitted_positions.push_back((submitted, pos, block_peaks));
            }

            let consumed = if let Some(sink) = &mut device {
                if let Some(elapsed) = render_elapsed {
                    sink.observe_block(elapsed, period, press.missed())?;
                }
                sink.publish(&block)?;
                submitted.saturating_sub(sink.queued()?.as_usize().ok_or(JobError::State)?)
            } else {
                deadline += period;
                std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
                submitted
            };

            while submitted_positions.len() > 1
                && submitted_positions
                    .front()
                    .is_some_and(|(end_frame, ..)| *end_frame <= consumed)
            {
                if let Some((_, _, block_peaks)) = submitted_positions.pop_front() {
                    peaks.get_or_insert_default().include(block_peaks);
                }
            }

            if finished_at.is_none()
                && device.is_some()
                && let Some(report) = underrun_monitor.poll(Instant::now(), press.missed())
            {
                notifications.set_underrun(report);
            }

            if !notifications.try_flush(ui, press) {
                break;
            }

            if let Some(last) = finished_at
                && consumed >= last
            {
                let margin = device
                    .as_ref()
                    .map_or(FrameCount::ZERO, Device::drain_margin)
                    .as_usize()
                    .ok_or(JobError::State)?;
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

            if finished_at.is_none()
                && Instant::now() >= update
                && let Some(&(_, consumed_position, current)) = submitted_positions.front()
            {
                // A newer position replaces a missed tick. Never stall the audio producer for paint.
                // Between device advances the front block is still playing.
                let levels = peaks.unwrap_or(current);
                match ui.send(report(Event::Position(consumed_position, levels))) {
                    Ok(()) => peaks = None,
                    Err(SendError::Full(_)) => {}
                    Err(SendError::Closed(_)) => break,
                }
                update = Instant::now() + Duration::from_millis(32);
            }
        }
        Ok(())
    });

    drop(device);
    if result.is_ok() && !stopped() {
        playback.stop()?;
    } else if let Err(error) = playback.stop() {
        eprintln!("Arrangement playback retirement failed: {error}");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn underrun_monitor_reports_budget_ratio_and_recovery() {
        let start = Instant::now();
        let period = Duration::from_millis(5);
        let mut monitor = UnderrunMonitor::new(start, period);

        // Before the sampling interval elapses, no report is emitted.
        monitor.record_render(Duration::from_millis(35));
        assert_eq!(
            monitor.poll(start + Duration::from_millis(100), FrameCount::new(4_800)),
            None
        );

        // At 250 ms with 2 blocks taking 70 ms total (7.0x budget) and 12_000 missing frames.
        monitor.record_render(Duration::from_millis(35));
        let report = monitor.poll(start + Duration::from_millis(250), FrameCount::new(12_000));
        assert_eq!(
            report,
            Some(UnderrunReport {
                missing: FrameCount::new(12_000),
                active: Some(ActiveUnderrun {
                    missing_per_second: FrameCount::new(48_000),
                    render_budget: Some(RenderBudgetTenths::new(70)),
                }),
            })
        );

        // Next window with a fast render (< 5% of budget) and new missing frames keeps 0.0x + rate.
        monitor.record_render(Duration::from_micros(100));
        let stall = monitor.poll(start + Duration::from_millis(500), FrameCount::new(13_200));
        assert_eq!(
            stall,
            Some(UnderrunReport {
                missing: FrameCount::new(13_200),
                active: Some(ActiveUnderrun {
                    missing_per_second: FrameCount::new(4_800),
                    render_budget: Some(RenderBudgetTenths::new(0)),
                }),
            })
        );

        // Next window with zero new missing frames emits a single recovery summary.
        let recovery = monitor.poll(start + Duration::from_millis(750), FrameCount::new(13_200));
        assert_eq!(
            recovery,
            Some(UnderrunReport {
                missing: FrameCount::new(13_200),
                active: None,
            })
        );

        // Subsequent clean windows emit nothing.
        assert_eq!(
            monitor.poll(start + Duration::from_millis(1000), FrameCount::new(13_200)),
            None
        );
    }
}
