//! Document-owned audition. Each accepted gesture has a unique shared allocation.
//! Release and cancellation never need another slot in the command queue.
mod cutoff;
mod device;
mod output;
mod sequence;
mod worker;
use synth_project_v2::{automation::SongTick, identity::PatternId, notes::ClipTick};

#[cfg(test)]
pub(super) static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

use pert_ui::{Capacity, Mailbox, prelude::*};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, VecDeque},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
};
use synth_core_v2::{Decibels, MidiNote};
use synth_engine_v2::quantities::Amplitude;
use synth_engine_v2::{quantities::VoiceCount, time::FrameCount};
use synth_native_render::owned_patch::jobs::{LiveParameterTarget, ParameterValue};
use synth_project_v2::{
    authoring::revision::{ProjectRevision, ProjectSnapshot},
    identity::InstrumentId,
};

pub(super) struct ArrangementUpdates {
    pending: std::sync::Mutex<Option<ProjectSnapshot>>,
    latest_ordinal: std::sync::atomic::AtomicU64,
    wake: std::sync::Condvar,
}

impl ArrangementUpdates {
    fn new(initial: ProjectRevision) -> Self {
        Self {
            pending: std::sync::Mutex::new(None),
            latest_ordinal: std::sync::atomic::AtomicU64::new(initial.ordinal().as_u64()),
            wake: std::sync::Condvar::new(),
        }
    }

    fn push(&self, snapshot: ProjectSnapshot) -> Result<(), &'static str> {
        let mut slot = self
            .pending
            .lock()
            .map_err(|_| "Playback update queue unavailable")?;
        self.latest_ordinal
            .fetch_max(snapshot.revision().ordinal().as_u64(), Ordering::AcqRel);
        *slot = Some(snapshot);
        drop(slot);
        self.wake.notify_one();
        Ok(())
    }

    fn advance_synced_ordinal(&self, revision: ProjectRevision) {
        self.latest_ordinal
            .fetch_max(revision.ordinal().as_u64(), Ordering::AcqRel);
    }

    pub(super) fn latest_ordinal(&self) -> u64 {
        self.latest_ordinal.load(Ordering::Acquire)
    }

    fn has_newer(&self, revision: ProjectRevision) -> bool {
        self.latest_ordinal() > revision.ordinal().as_u64()
    }

    pub(super) fn wake(&self) {
        self.wake.notify_all();
    }

    pub(super) fn push_if_latest(
        &self,
        snapshot: ProjectSnapshot,
    ) -> Result<bool, synth_project_v2::authoring::jobs::JobError> {
        let mut slot = self
            .pending
            .lock()
            .map_err(|_| synth_project_v2::authoring::jobs::JobError::Poisoned)?;
        let ordinal = snapshot.revision().ordinal().as_u64();
        if slot.is_none() && ordinal >= self.latest_ordinal.load(Ordering::Acquire) {
            *slot = Some(snapshot);
            drop(slot);
            self.wake.notify_one();
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn take_or_wait(
        &self,
        stopped: impl Fn() -> bool,
    ) -> Result<Option<ProjectSnapshot>, synth_project_v2::authoring::jobs::JobError> {
        let mut slot = self
            .pending
            .lock()
            .map_err(|_| synth_project_v2::authoring::jobs::JobError::Poisoned)?;
        loop {
            if let Some(snapshot) = slot.take() {
                return Ok(Some(snapshot));
            }
            if stopped() {
                return Ok(None);
            }
            let (guard, _) = self
                .wake
                .wait_timeout(slot, std::time::Duration::from_millis(25))
                .map_err(|_| synth_project_v2::authoring::jobs::JobError::Poisoned)?;
            slot = guard;
        }
    }
}

enum Source {
    Key(InstrumentId, MidiNote),
    Pattern(InstrumentId, MidiNote, sequence::Sequence),
    Arrangement {
        repeat: AtomicBool,
        seek: std::sync::Mutex<Option<SongTick>>,
        updates: Arc<ArrangementUpdates>,
    },
}

impl Source {
    fn patch(&self) -> Option<(InstrumentId, MidiNote)> {
        match self {
            Self::Key(id, note) | Self::Pattern(id, note, _) => Some((*id, *note)),
            Self::Arrangement { .. } => None,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Key(_, note) => super::keyboard::note_name(*note),
            Self::Pattern(_, _, sequence) => format!("Pattern {}", sequence.id().as_u64()),
            Self::Arrangement { .. } => "arrangement".into(),
        }
    }
}

struct Press {
    output: Option<Arc<output::Gate>>,
    missing_at_press: FrameCount,
    source: Source,
    revision: ProjectRevision,
    controls: cutoff::Lane,
    latch: bool,
    release: AtomicBool,
    stop: AtomicBool,
}

impl Press {
    fn same_output(&self, next: &Self) -> bool {
        match (&self.output, &next.output) {
            (None, None) => true,
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            _ => false,
        }
    }

    fn missed(&self) -> FrameCount {
        self.output.as_ref().map_or(FrameCount::ZERO, |gate| {
            FrameCount::new(
                gate.missing()
                    .as_u64()
                    .saturating_sub(self.missing_at_press.as_u64()),
            )
        })
    }

    fn diagnostic(&self, text: String) -> String {
        if self.output.is_some()
            && let Some(reason) = device::shutdown_warning()
        {
            return reason.to_owned();
        }
        let missed = self.missed().as_u64();
        if missed == 0 {
            text
        } else {
            format!("{text} · Audio underrun: {missed} missing frames")
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn released(&self) -> bool {
        self.release.load(Ordering::Acquire)
    }
}

struct Request {
    press: Arc<Press>,
    snapshot: ProjectSnapshot,
}
struct Report {
    press: Arc<Press>,
    event: Event,
}
/// Absolute stereo maxima in the rendered arrangement, before device gain.
#[derive(Clone, Copy, PartialEq)]
#[must_use]
pub(super) struct Peaks([Amplitude; 2]);

impl Default for Peaks {
    fn default() -> Self {
        Self([Amplitude::SILENT; 2])
    }
}

impl Peaks {
    fn measure(frames: &[[f32; 2]]) -> Result<Self, synth_project_v2::authoring::jobs::JobError> {
        use synth_project_v2::authoring::jobs::{JobError, JobStage};
        let mut left = 0_f32;
        let mut right = 0_f32;
        for &[l, r] in frames {
            if !l.is_finite() || !r.is_finite() {
                return Err(JobError::Execution {
                    stage: JobStage::Rendering,
                    message: "Non-finite stereo sample in arrangement output".into(),
                });
            }
            left = left.max(l.abs());
            right = right.max(r.abs());
        }
        let amplitude = |level| {
            Amplitude::new(level).map_err(|error| JobError::Execution {
                stage: JobStage::Rendering,
                message: error.to_string(),
            })
        };
        Ok(Self([amplitude(left)?, amplitude(right)?]))
    }

    fn include(&mut self, other: Self) {
        for channel in 0..2 {
            if other.0[channel] > self.0[channel] {
                self.0[channel] = other.0[channel];
            }
        }
    }

    pub(super) fn dbfs(self) -> [Option<Decibels>; 2] {
        self.0.map(|amplitude| {
            // Silence has no finite decibel value.
            if amplitude == Amplitude::SILENT {
                None
            } else {
                Decibels::new(20. * amplitude.as_f32().log10()).ok()
            }
        })
    }
}

#[test]
fn mixer_peaks_validate_samples_and_hold_stereo_maxima() {
    let mut peaks = Peaks::measure(&[[-1., 0.], [0.5, 0.]]).unwrap();
    assert_eq!(peaks.dbfs(), [Some(Decibels::new(0.).unwrap()), None]);
    peaks.include(Peaks::measure(&[[0., -1.]]).unwrap());
    assert_eq!(peaks.dbfs(), [Some(Decibels::new(0.).unwrap()); 2]);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(Peaks::measure(&[[0., value]]).is_err());
    }
}

/// Measured render time relative to the real-time block budget, in tenths of real-time
/// (for example `138` represents `13.8×` the real-time block budget).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(super) struct RenderBudgetTenths(u32);

impl RenderBudgetTenths {
    pub(super) const fn new(tenths: u32) -> Self {
        Self(tenths)
    }

    pub(super) const fn whole(self) -> u32 {
        self.0 / 10
    }

    pub(super) const fn tenths(self) -> u32 {
        self.0 % 10
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ActiveUnderrun {
    pub missing_per_second: FrameCount,
    pub render_budget: Option<RenderBudgetTenths>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct UnderrunReport {
    pub missing: FrameCount,
    pub active: Option<ActiveUnderrun>,
}

fn format_underrun(report: UnderrunReport) -> String {
    match report.active {
        Some(ActiveUnderrun {
            missing_per_second,
            render_budget: Some(budget),
        }) => format!(
            "Audio underrun · Rendering at {}.{}× budget · {} missing frames/s ({} total)",
            budget.whole(),
            budget.tenths(),
            missing_per_second.as_u64(),
            report.missing.as_u64(),
        ),
        Some(ActiveUnderrun {
            missing_per_second,
            render_budget: None,
        }) => format!(
            "Audio underrun · {} missing frames/s ({} total)",
            missing_per_second.as_u64(),
            report.missing.as_u64(),
        ),
        None => format!(
            "Audio underrun · {} missing frames",
            report.missing.as_u64()
        ),
    }
}

enum Event {
    Position(SongTick, Peaks),
    PatternPosition(PatternId, ClipTick),
    Underrun(UnderrunReport),
    ArrangementPrepared(
        synth_core_v2::DeviceSampleRate,
        BTreeSet<LiveParameterTarget>,
        Option<String>,
    ),
    ArrangementUpdated(
        ProjectSnapshot,
        BTreeSet<LiveParameterTarget>,
        Option<String>,
    ),
    ArrangementLiveRejected(ProjectRevision),
    ArrangementWarning(String),
    Bar(ProjectRevision, Option<String>),
    Applied,
    Prepared(
        synth_core_v2::DeviceSampleRate,
        BTreeSet<LiveParameterTarget>,
        Option<String>,
    ),
    Rendering(VoiceCount, Option<synth_core_v2::DeviceSampleRate>),
    Silent,
    Finished,
    TailLimit,
    Released(bool),
    Failed(String),
}

struct Draft {
    token: pert_ui::parameter::EditToken,
    edit: cutoff::Edit,
    restore_value: Option<ParameterValue>,
}

struct State {
    current: RefCell<Option<Arc<Press>>>,
    cancelled: RefCell<Option<(Arc<Press>, String)>>,
    rejected: RefCell<BTreeMap<LiveParameterTarget, (pert_ui::parameter::EditToken, &'static str)>>,
    rejection: crate::console::Status,
    physical: Cell<Option<(InstrumentId, MidiNote)>>,
    hold: Signal<bool>,
    audio: Signal<bool>,
    repeat: Signal<bool>,
    position: Signal<Option<SongTick>>,
    peaks: Signal<Peaks>,
    loop_at: Signal<Option<(PatternId, ClipTick)>>,
    status: crate::console::Status,
    live: Signal<String>,
    warning: crate::console::Status,
    underrun: Signal<String>,
    underrun_missing: Cell<FrameCount>,
    underrun_detailed: Cell<bool>,
    last_underrun_log: Cell<Option<(std::time::Instant, FrameCount)>>,
    previous: Signal<String>,
    waiting: Cell<Option<(cutoff::PublicationId, cutoff::Phase)>>,
    drafts: RefCell<BTreeMap<LiveParameterTarget, Draft>>,
    rate: Cell<synth_core_v2::DeviceSampleRate>,
    available: RefCell<Option<BTreeSet<LiveParameterTarget>>>,
    snapshot: RefCell<ProjectSnapshot>,
    running_snapshot: RefCell<Option<ProjectSnapshot>>,
    pending_committed: RefCell<VecDeque<(cutoff::PublicationId, ProjectSnapshot)>>,
    arrangement_synced_ordinal: Cell<u64>,
    settled: Cell<bool>,
}

impl State {
    fn show_rejections(&self) -> Result<(), RuntimeError> {
        self.rejection.set(
            self.rejected
                .borrow()
                .iter()
                .map(|(target, (_, reason))| cutoff::format_rejection(target, reason))
                .collect::<Vec<_>>()
                .join(" · "),
        )
    }

    fn apply_prepared_targets(
        &self,
        press: &Arc<Press>,
        rate: synth_core_v2::DeviceSampleRate,
        targets: BTreeSet<LiveParameterTarget>,
    ) -> Result<(), RuntimeError> {
        self.rate.set(rate);
        // A gesture can begin while device negotiation or preparation is still running.
        let running = self.running_snapshot.borrow();
        let mut drafts = self.drafts.borrow_mut();
        drafts.retain(|target, draft| {
            if !targets.contains(target) {
                return false;
            }
            if target.cutoff_node().is_some() {
                let nyquist = rate.as_f32() / 2.0;
                draft.restore_value = draft
                    .restore_value
                    .filter(|val| val.as_f32() < nyquist)
                    .or_else(|| {
                        running
                            .as_ref()
                            .and_then(|snap| cutoff::read_target_value(snap, target))
                            .filter(|val| val.as_f32() < nyquist)
                    });
                if draft.edit.value.as_f32() >= nyquist {
                    self.rejected
                        .borrow_mut()
                        .insert(target.clone(), (draft.token.clone(), "At or above Nyquist"));
                    return false;
                }
            }
            draft.restore_value.is_some()
        });
        drop(running);
        self.rejected
            .borrow_mut()
            .retain(|target, _| targets.contains(target));
        self.show_rejections()?;
        for draft in drafts.values() {
            let publication = press
                .controls
                .publish(draft.edit.clone())
                .map_err(pert_ui::ApplicationError::new)?;
            self.waiting
                .set(Some((publication.id, publication.edit.phase)));
        }
        self.available.replace(Some(targets));
        Ok(())
    }

    fn surface_live_underrun(&self, press: &Press) -> Result<(), RuntimeError> {
        let missing = press.missed();
        if missing == FrameCount::ZERO
            || self.underrun_detailed.get()
            || missing == self.underrun_missing.get()
        {
            return Ok(());
        }
        self.record_live_underrun(
            UnderrunReport {
                missing,
                active: None,
            },
            false,
        )
    }

    fn record_live_underrun(
        &self,
        underrun: UnderrunReport,
        detailed: bool,
    ) -> Result<(), RuntimeError> {
        let message = format_underrun(underrun);
        self.underrun.set(message.clone())?;
        self.underrun_missing.set(underrun.missing);
        if detailed {
            self.underrun_detailed.set(true);
        }
        let should_log = match self.last_underrun_log.get() {
            None => true,
            Some((at, logged_missing)) => {
                underrun.missing > logged_missing
                    && at.elapsed() >= std::time::Duration::from_secs(2)
            }
        };
        if should_log {
            eprintln!("[studio] {message}");
            self.last_underrun_log
                .set(Some((std::time::Instant::now(), underrun.missing)));
        }
        Ok(())
    }

    fn end_controls(&self) -> Result<(), RuntimeError> {
        self.position.set(None)?;
        self.peaks.set(Peaks::default())?;
        self.loop_at.set(None)?;
        self.rejected.borrow_mut().clear();
        self.rejection.set(String::new())?;
        self.drafts.borrow_mut().clear();
        self.running_snapshot.take();
        self.pending_committed.borrow_mut().clear();
        self.previous.set(String::new())?;
        self.warning.set(String::new())?;
        self.underrun.set(String::new())?;
        self.underrun_missing.set(FrameCount::ZERO);
        self.underrun_detailed.set(false);
        self.last_underrun_log.set(None);
        self.live.set(if self.waiting.take().is_some() {
            "Cutoff preview cancelled".into()
        } else {
            String::new()
        })
    }

    // The mailbox is just a wake-up. Consume the cancelled gesture before
    // accepting any newer UI action, even if delivery is delayed.
    fn finish_cancel(&self, preserve_toggle: bool) -> Result<(), RuntimeError> {
        if let Some((press, message)) = self.cancelled.take() {
            self.end_controls()?;
            if !preserve_toggle && press.latch && !press.released() {
                self.hold.set(false)?;
            }
            self.status.set(press.diagnostic(message))?;
        }
        Ok(())
    }

    fn receive(&self, report: Report) -> Result<(), RuntimeError> {
        let press = &report.press;
        if !self
            .current
            .borrow()
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, press))
            || press.stopped()
        {
            return Ok(());
        }
        if let Event::PatternPosition(id, at) = report.event {
            self.surface_live_underrun(press)?;
            return self.loop_at.set(Some((id, at)));
        }
        if let Event::Position(at, peaks) = report.event {
            self.peaks.set(peaks)?;
            self.surface_live_underrun(press)?;
            return self.position.set(Some(at));
        }
        if let Event::Underrun(underrun) = report.event {
            return self.record_live_underrun(underrun, true);
        }
        if matches!(report.event, Event::Applied) {
            // Take the single-slot UI receipt before reading the committed watermark so a
            // concurrent commit confirmed before take_receipt() is always observed here, and any
            // commit confirmed after take_receipt() triggers a fresh Event::Applied wake-up.
            let receipt = press
                .controls
                .take_receipt()
                .map_err(pert_ui::ApplicationError::new)?;
            let committed_id = press.controls.last_committed();
            let mut newest_confirmed = None;
            {
                let mut pending = self.pending_committed.borrow_mut();
                while pending.front().is_some_and(|(id, _)| *id <= committed_id) {
                    if let Some((_, snap)) = pending.pop_front() {
                        newest_confirmed = Some(snap);
                    }
                }
            }
            if let Some(confirmed) = newest_confirmed {
                self.running_snapshot.replace(Some(confirmed));
            }
            if let Some(publication) = receipt
                && self
                    .waiting
                    .get()
                    .is_some_and(|(id, _)| id == publication.id)
            {
                self.waiting.set(None);
                self.live.set(cutoff::format_applied(&publication.edit))?;
            }
            let dismissed_id = press.controls.last_dismissed();
            if self
                .waiting
                .get()
                .is_some_and(|(id, phase)| phase != cutoff::Phase::Committed && id <= dismissed_id)
            {
                self.waiting.set(None);
            }
            return Ok(());
        }
        let route = if press.output.is_some() {
            "Audio output"
        } else {
            "No audio output"
        };
        let Some((instrument, _)) = press.source.patch() else {
            let message = match report.event {
                Event::ArrangementPrepared(rate, targets, warning) => {
                    self.apply_prepared_targets(press, rate, targets)?;
                    self.warning.set(warning.unwrap_or_default())?;
                    return self.status.set(format!(
                        "Playing arrangement · {route} · {} Hz",
                        rate.as_u32()
                    ));
                }
                Event::ArrangementUpdated(installed_snapshot, targets, warning) => {
                    let latest_doc = self.snapshot.borrow().clone();
                    let synced_revision = if sounds_the_same(&installed_snapshot, &latest_doc) {
                        if let Source::Arrangement { updates, .. } = &press.source {
                            updates.advance_synced_ordinal(latest_doc.revision());
                        }
                        latest_doc.revision()
                    } else {
                        installed_snapshot.revision()
                    };
                    self.arrangement_synced_ordinal
                        .set(synced_revision.ordinal().as_u64());
                    let nyquist = self.rate.get().as_f32() / 2.0;
                    self.drafts.borrow_mut().retain(|target, draft| {
                        if !targets.contains(target) {
                            return false;
                        }
                        let baseline = cutoff::read_target_value(&installed_snapshot, target)
                            .filter(|val| target.cutoff_node().is_none() || val.as_f32() < nyquist);
                        match baseline {
                            Some(val) => {
                                draft.restore_value = Some(val);
                                true
                            }
                            None => false,
                        }
                    });
                    self.running_snapshot.replace(Some(installed_snapshot));
                    self.pending_committed.borrow_mut().clear();
                    self.rejected
                        .borrow_mut()
                        .retain(|target, _| targets.contains(target));
                    self.show_rejections()?;
                    self.available.replace(Some(targets));
                    self.warning.set(warning.unwrap_or_default())?;
                    if self
                        .waiting
                        .get()
                        .is_some_and(|(_, phase)| phase == cutoff::Phase::Committed)
                    {
                        self.waiting.set(None);
                    }
                    let has_newer = matches!(
                        &press.source,
                        Source::Arrangement { updates, .. } if updates.has_newer(synced_revision)
                    );
                    if !has_newer {
                        self.live.set(format!(
                            "Arrangement · revision {}",
                            synced_revision.ordinal().as_u64()
                        ))?;
                    }
                    return Ok(());
                }
                Event::ArrangementLiveRejected(_rejected_revision) => {
                    // A committed edit was rejected by the live lane (e.g. out-of-domain value or
                    // target dropped concurrently). Desynchronize and fall back to full compilation
                    // of the latest snapshot so playback never silently diverges from the project.
                    self.arrangement_synced_ordinal.set(0);
                    self.pending_committed.borrow_mut().clear();
                    if self
                        .waiting
                        .get()
                        .is_some_and(|(_, phase)| phase == cutoff::Phase::Committed)
                    {
                        self.waiting.set(None);
                    }
                    let latest = self.snapshot.borrow().clone();
                    if let Source::Arrangement { updates, .. } = &press.source
                        && arrangement_refusal(latest.document().data()).is_none()
                        && super::arrangement::regular_meter(&latest)
                    {
                        if let Err(reason) = updates.push(latest) {
                            return self.warning.set(format!("Edit pending · {reason}"));
                        }
                        return self.live.set("Updating arrangement".into());
                    }
                    return self
                        .warning
                        .set("Edit pending · Live parameter update rejected".into());
                }
                Event::ArrangementWarning(reason) => {
                    eprintln!("[studio] arrangement warning: {reason}");
                    self.live.set(String::new())?;
                    return self.warning.set(reason);
                }
                Event::Finished => "Arrangement finished".to_owned(),
                Event::Failed(reason) => {
                    eprintln!("[studio] arrangement playback failed: {reason}");
                    format!("Cannot play arrangement · {reason}")
                }
                _ => return Ok(()),
            };
            self.current.take();
            self.end_controls()?;
            return self.status.set(press.diagnostic(message));
        };
        let note = press.source.label();
        let id = instrument.as_u64();
        let text = match report.event {
            Event::ArrangementPrepared(..)
            | Event::ArrangementUpdated(..)
            | Event::ArrangementLiveRejected(_)
            | Event::ArrangementWarning(_)
            | Event::Underrun(_)
            | Event::Applied
            | Event::Position(..)
            | Event::PatternPosition(..) => return Ok(()),
            Event::Bar(revision, warning) => {
                let Source::Pattern(_, _, sequence) = &press.source else {
                    return Ok(());
                };
                if sequence
                    .pending(revision)
                    .map_err(pert_ui::ApplicationError::new)?
                {
                    if let Some(message) = warning {
                        self.warning.set(message)?;
                    }
                    return Ok(());
                }
                self.warning.set(warning.unwrap_or_default())?;
                return self.live.set(format!(
                    "Loop · {note} · revision {}",
                    revision.ordinal().as_u64()
                ));
            }
            Event::Prepared(rate, targets, warning) => {
                self.apply_prepared_targets(press, rate, targets)?;
                return self.warning.set(warning.unwrap_or_default());
            }
            Event::Rendering(voices, rate) if !press.released() => {
                let route = rate.map_or_else(
                    || route.to_owned(),
                    |rate| format!("Audio · {} Hz", rate.as_u32()),
                );
                format!(
                    "Rendering {note} · Instrument {id} · {} voices · {route}",
                    voices.get()
                )
            }
            Event::Silent if !press.released() => {
                format!("No signal yet · {note} · Instrument {id}")
            }
            Event::Rendering(..) | Event::Silent => return Ok(()),
            Event::Finished => {
                self.current.take();
                self.end_controls()?;
                return self.status.set(press.diagnostic(self.status.get()?));
            }
            Event::TailLimit => {
                self.current.take();
                self.end_controls()?;
                press.diagnostic(format!(
                    "Released {note} · Preview tail stopped after 30 seconds"
                ))
            }
            Event::Released(signal) => {
                self.settled.set(true);
                if signal {
                    format!("Released {note} · Instrument {id} · {route}")
                } else {
                    format!("Released {note} · No signal before release")
                }
            }
            Event::Failed(reason) => {
                eprintln!("[studio] preview failed ({note} · Instrument {id}): {reason}");
                self.current.take();
                self.waiting.set(None);
                self.end_controls()?;
                if press.latch && !press.released() {
                    self.hold.set(false)?;
                }
                press.diagnostic(format!(
                    "Cannot preview {note} · Instrument {id} · {reason}"
                ))
            }
        };
        self.status.set(text)
    }
}

fn arrangement_refusal(
    data: &synth_project_v2::document::ProjectCandidate,
) -> Option<&'static str> {
    if data
        .transport
        .loop_region
        .is_some_and(|region| region.enabled)
    {
        return Some("Arrangement playback does not support project loop regions");
    }
    if data
        .placements
        .iter()
        .any(|entry| matches!(entry, synth_project_v2::timeline::Placement::Automation(_)))
    {
        return Some("Arrangement playback does not support automation placements");
    }
    data.placements
        .is_empty()
        .then_some("Place a pattern in Arrangement before playing")
}

pub(super) struct Controller {
    stop_token: RefCell<Rc<()>>,
    state: Rc<State>,
    summary: ReadSignal<String>,
    requests: SyncSender<Request>,
    _reports: Mailbox<Report>,
    resets: Mailbox<()>,
}

impl Controller {
    pub(super) fn new(
        ui: &Runtime,
        snapshot: ProjectSnapshot,
        console: &crate::console::Console,
    ) -> Result<Rc<Self>, RuntimeError> {
        let state = Rc::new(State {
            current: RefCell::default(),
            cancelled: RefCell::default(),
            rejection: console.status(ui, crate::console::Source::Audio),
            rejected: RefCell::default(),
            physical: Cell::default(),
            hold: ui.signal(false),
            repeat: ui.signal(false),
            position: ui.signal(None),
            peaks: ui.signal(Peaks::default()),
            loop_at: ui.signal(None),
            audio: ui.signal(cfg!(all(target_os = "linux", not(test)))),
            status: console.status(ui, crate::console::Source::Audio),
            live: ui.signal(String::new()),
            warning: console.status(ui, crate::console::Source::Audio),
            underrun: ui.signal(String::new()),
            underrun_missing: Cell::new(FrameCount::ZERO),
            underrun_detailed: Cell::new(false),
            last_underrun_log: Cell::new(None),
            previous: ui.signal(String::new()),
            waiting: Cell::new(None),
            drafts: RefCell::default(),
            rate: Cell::new(synth_core_v2::DeviceSampleRate::DVD_QUALITY),
            available: RefCell::default(),
            snapshot: RefCell::new(snapshot),
            running_snapshot: RefCell::default(),
            pending_committed: RefCell::default(),
            arrangement_synced_ordinal: Cell::new(0),
            settled: Cell::new(false),
        });
        let diagnostics = ReadSignal::combine(
            (&state.underrun, &state.previous),
            |(underrun, previous)| {
                [underrun.as_str(), previous.as_str()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            },
        )?;
        let summary = ReadSignal::combine(
            (
                &state.status.binding(),
                &state.live,
                &state.warning.binding(),
                &state.rejection.binding(),
                &diagnostics,
            ),
            |(status, live, warning, rejection, diagnostics)| {
                [
                    status.as_str(),
                    live.as_str(),
                    warning.as_str(),
                    rejection.as_str(),
                    diagnostics.as_str(),
                ]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
            },
        )?;
        let receiver = state.clone();
        // Per press: preparation, one cutoff wake, silence, signal, release and end.
        // Wait for the UI's release receipt before retriggering. A previous tail
        // may still have queued its last cutoff wake and terminal report.
        let reports = ui.mailbox(Capacity::new(8)?, move |_, report| receiver.receive(report))?;
        let reset = state.clone();
        let resets = ui.mailbox(Capacity::new(1)?, move |_, ()| {
            reset.finish_cancel(false)?;
            reset.show_rejections()
        })?;
        let sender = reports.sender();
        let (requests, incoming) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("studio-audition".into())
            .spawn(move || worker::run(incoming, sender))
            .map_err(pert_ui::ApplicationError::new)?;
        Ok(Rc::new(Self {
            state,
            summary,
            requests,
            _reports: reports,
            resets,
            stop_token: RefCell::default(),
        }))
    }
    pub(super) fn dial_preview(self: &Rc<Self>) -> crate::song::DialPreview {
        let controller = Rc::downgrade(self);
        Rc::new(move |target, token, value| {
            if let Some(owner) = controller.upgrade() {
                owner.preview_parameter(target, token, value);
            }
        })
    }

    // Parameter delivery can run during teardown. Only touch local state and
    // the cold queue here. Mailbox handlers write UI signals after delivery.
    fn preview_parameter(
        &self,
        target: &LiveParameterTarget,
        token: &pert_ui::parameter::EditToken,
        value: crate::song::LiveGesture,
    ) {
        use crate::song::LiveGesture;
        let state = &self.state;
        let Some(press) = state.current.borrow().clone() else {
            return;
        };
        let available = state.available.borrow();
        if available
            .as_ref()
            .is_some_and(|targets| !targets.contains(target))
        {
            return;
        }
        let is_cutoff = target.cutoff_node().is_some();
        let snapshot = state.snapshot.borrow();
        let mut drafts = state.drafts.borrow_mut();
        let rejection = match value {
            LiveGesture::Invalid => Some(if is_cutoff {
                "Invalid frequency"
            } else {
                "Invalid value"
            }),
            LiveGesture::Preview(param_value)
                if is_cutoff
                    && available.is_some()
                    && param_value.as_f32() >= state.rate.get().as_f32() / 2.0 =>
            {
                Some("At or above Nyquist")
            }
            _ => None,
        };
        if let Some(reason) = rejection {
            state
                .rejected
                .borrow_mut()
                .insert(target.clone(), (token.clone(), reason));
            self.wake_ui();
            return;
        }
        if state
            .rejected
            .borrow()
            .get(target)
            .is_some_and(|(owner, _)| owner == token)
        {
            state.rejected.borrow_mut().remove(target);
            self.wake_ui();
        }
        let nyquist = state.rate.get().as_f32() / 2.0;
        let valid_for_plan =
            |val: ParameterValue| !is_cutoff || available.is_none() || val.as_f32() < nyquist;
        let running_baseline = || {
            state
                .running_snapshot
                .borrow()
                .as_ref()
                .and_then(|snap| cutoff::read_target_value(snap, target))
                .filter(|val| valid_for_plan(*val))
        };
        let arrangement_unsynced = matches!(press.source, Source::Arrangement { .. })
            && state.arrangement_synced_ordinal.get() != snapshot.revision().ordinal().as_u64();
        let (phase, param_value, restore_value) = if let LiveGesture::Preview(param_value) = value {
            let restore_value = drafts
                .get(target)
                .filter(|d| &d.token == token)
                .map_or_else(
                    || {
                        if arrangement_unsynced {
                            running_baseline()
                        } else {
                            cutoff::read_target_value(&snapshot, target)
                                .filter(|val| valid_for_plan(*val))
                                .or_else(running_baseline)
                        }
                    },
                    |d| d.restore_value,
                );
            if available.is_some() && restore_value.is_none() {
                state
                    .rejected
                    .borrow_mut()
                    .insert(target.clone(), (token.clone(), "Cannot restore baseline"));
                self.wake_ui();
                return;
            }
            (cutoff::Phase::Preview, param_value, restore_value)
        } else {
            // A successful write or an external update already superseded the draft.
            if drafts.get(target).map(|d| &d.token) != Some(token) {
                return;
            }
            let draft = drafts.remove(target);
            let restored = if arrangement_unsynced {
                draft
                    .and_then(|d| d.restore_value)
                    .filter(|val| valid_for_plan(*val))
                    .or_else(running_baseline)
            } else {
                cutoff::read_target_value(&snapshot, target)
                    .filter(|val| valid_for_plan(*val))
                    .or_else(|| {
                        draft
                            .and_then(|d| d.restore_value)
                            .filter(|val| valid_for_plan(*val))
                    })
                    .or_else(running_baseline)
            };
            let Some(restored) = restored else {
                // Defensive fallback if no valid baseline remains: clear any cached
                // arrangement override without submitting an out-of-domain value.
                if available.is_some()
                    && let Err(error) = press.controls.clear_override(target.clone())
                {
                    self.cancel_with_reason(format!("Live preview failed: {error}"));
                }
                return;
            };
            (cutoff::Phase::Restored, restored, None)
        };
        let edit_revision = if phase == cutoff::Phase::Restored {
            state
                .running_snapshot
                .borrow()
                .as_ref()
                .map_or(snapshot.revision(), ProjectSnapshot::revision)
        } else {
            snapshot.revision()
        };
        let edit = cutoff::Edit {
            revision: edit_revision,
            target: target.clone(),
            value: param_value,
            phase,
        };
        if phase == cutoff::Phase::Preview {
            drafts.insert(
                target.clone(),
                Draft {
                    token: token.clone(),
                    edit: edit.clone(),
                    restore_value,
                },
            );
        }
        if available.is_none() {
            return;
        }
        match press.controls.publish(edit) {
            Ok(publication) => state
                .waiting
                .set(Some((publication.id, publication.edit.phase))),
            Err(error) => {
                self.cancel_with_reason(format!("Live preview failed: {error}"));
            }
        }
    }

    #[cfg(test)]
    pub(super) fn simulate_preview_rate(&self, rate: synth_core_v2::DeviceSampleRate) {
        self.state.rate.set(rate);
    }

    #[cfg(test)]
    pub(super) fn awaiting_cutoff(&self) -> bool {
        self.state.waiting.get().is_some()
    }

    pub(super) fn audio(&self) -> Signal<bool> {
        self.state.audio.clone()
    }
    pub(super) fn hold(&self) -> Signal<bool> {
        self.state.hold.clone()
    }
    pub(super) fn status(&self) -> ReadSignal<String> {
        self.summary.clone()
    }
    pub(super) fn held(&self) -> Option<(InstrumentId, MidiNote)> {
        self.state.physical.get().or_else(|| {
            self.state
                .current
                .borrow()
                .as_ref()
                .filter(|p| matches!(p.source, Source::Key(..)) && !p.released() && !p.stopped())
                .and_then(|p| p.source.patch())
        })
    }
    pub(super) fn press(
        &self,
        instrument: InstrumentId,
        note: MidiNote,
    ) -> Result<bool, RuntimeError> {
        self.start(Source::Key(instrument, note))
    }

    pub(super) fn play_bar(
        &self,
        instrument: InstrumentId,
        bar: super::phrase::Bar,
    ) -> Result<bool, RuntimeError> {
        let Some((_, first)) = bar.notes.first() else {
            self.state
                .status
                .set("Add a note before starting the loop".into())?;
            return Ok(false);
        };
        let note = first.pitch;
        let revision = self.state.snapshot.borrow().revision();
        self.start(Source::Pattern(
            instrument,
            note,
            sequence::Sequence::new(bar, revision),
        ))
    }

    pub(super) fn loop_position(&self) -> ReadSignal<Option<(PatternId, ClipTick)>> {
        self.state.loop_at.read_only()
    }
    pub(super) fn seek_song(&self, at: SongTick) -> Result<bool, RuntimeError> {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Arrangement { seek, .. } = &press.source
        {
            *seek.lock().map_err(|_| {
                pert_ui::ApplicationError::new(std::io::Error::other("Playback seek unavailable"))
            })? = Some(at);
            return Ok(true);
        }
        Ok(false)
    }
    pub(super) fn seek_loop(&self, id: PatternId, at: ClipTick) -> Result<bool, RuntimeError> {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Pattern(_, _, sequence) = &press.source
            && sequence.id() == id
        {
            sequence.seek(at).map_err(pert_ui::ApplicationError::new)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub(super) fn peaks(&self) -> ReadSignal<Peaks> {
        self.state.peaks.read_only()
    }

    pub(super) fn position(&self) -> ReadSignal<Option<SongTick>> {
        self.state.position.read_only()
    }
    pub(super) fn repeat(&self) -> Signal<bool> {
        self.state.repeat.clone()
    }
    pub(super) fn repeat_changed(&self, on: bool) {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Arrangement { repeat, .. } = &press.source
        {
            repeat.store(on, Ordering::Release);
        }
    }
    pub(super) fn play(&self) -> Result<(), RuntimeError> {
        self.state.finish_cancel(false)?;
        let snapshot = self.state.snapshot.borrow();
        if let Some(message) = arrangement_refusal(snapshot.document().data()) {
            return self.state.status.announce(message.into());
        }
        if !super::arrangement::regular_meter(&snapshot) {
            return self
                .state
                .status
                .announce("Arrangement playback requires constant 4/4".into());
        }
        let initial_revision = snapshot.revision();
        drop(snapshot);
        self.start(Source::Arrangement {
            repeat: AtomicBool::new(self.state.repeat.get()?),
            seek: Default::default(),
            updates: Arc::new(ArrangementUpdates::new(initial_revision)),
        })
        .map(|_| ())
    }

    fn start(&self, source: Source) -> Result<bool, RuntimeError> {
        let looping = !matches!(source, Source::Key(..));
        self.state.finish_cancel(false)?;
        if self.held().is_some() {
            if looping {
                self.state
                    .status
                    .set("Release the keyboard before looping or playing".into())?;
            }
            return Ok(false);
        }
        let state = &self.state;
        match state.current.borrow().as_ref().map(|p| &p.source) {
            Some(Source::Arrangement { .. }) => {
                if !matches!(source, Source::Arrangement { .. }) {
                    state
                        .status
                        .set("Stop the arrangement before starting another preview".into())?;
                }
                return Ok(false);
            }
            Some(Source::Pattern(..)) => {
                state
                    .status
                    .set("Stop the current loop before starting another preview".into())?;
                return Ok(false);
            }
            _ => {}
        }
        if state.current.borrow().is_some() && !state.settled.get() {
            state
                .status
                .set("Waiting for the previous release".into())?;
            return Ok(false);
        }
        // Preserve the terminal report (including the backend reason) if a
        // device failed after release and its report is still in the mailbox.
        if state
            .current
            .borrow()
            .as_ref()
            .and_then(|old| old.output.as_ref())
            .is_some_and(|gate| gate.failed())
        {
            state.status.set(
                device::shutdown_warning()
                    .unwrap_or("Audio output failed · Waiting for device shutdown")
                    .to_owned(),
            )?;
            return Ok(false);
        }
        let snapshot = self.state.snapshot.borrow().clone();
        let output = state.audio.get()?.then(|| {
            state
                .current
                .borrow()
                .as_ref()
                .and_then(|old| old.output.clone())
                .unwrap_or_default()
        });
        let label = source.label();
        let preparing = match source.patch() {
            Some((instrument, _)) => {
                format!("Preparing {} · Instrument {}", label, instrument.as_u64())
            }
            None => "Preparing arrangement".into(),
        };
        let press = Arc::new(Press {
            missing_at_press: output
                .as_ref()
                .map_or(FrameCount::ZERO, |gate| gate.missing()),
            output,
            source,
            revision: snapshot.revision(),
            controls: cutoff::Lane::default(),
            latch: !looping && state.hold.get()?,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let mut accepted = false;
        let running_snapshot = snapshot.clone();
        let message = match self.requests.try_send(Request {
            press: press.clone(),
            snapshot,
        }) {
            Ok(()) => {
                accepted = true;
                if !looping {
                    state.physical.set(press.source.patch());
                }
                if matches!(press.source, Source::Arrangement { .. }) {
                    state
                        .arrangement_synced_ordinal
                        .set(press.revision.ordinal().as_u64());
                }
                state.running_snapshot.replace(Some(running_snapshot));
                state.pending_committed.borrow_mut().clear();
                let previous = state.current.replace(Some(press));
                state.previous.set(
                    previous
                        .filter(|old| old.missed() != FrameCount::ZERO)
                        .map(|old| old.diagnostic("Previous note".into()))
                        .unwrap_or_default(),
                )?;
                state.rejected.borrow_mut().clear();
                state.rejection.set(String::new())?;
                state.drafts.borrow_mut().clear();
                state.available.take();
                state.settled.set(false);
                // The new snapshot already includes any edit to the old tail.
                state.waiting.set(None);
                state.live.set(String::new())?;
                state.warning.set(String::new())?;
                state.underrun.set(String::new())?;
                state.underrun_missing.set(FrameCount::ZERO);
                state.underrun_detailed.set(false);
                state.last_underrun_log.set(None);
                preparing
            }
            Err(mpsc::TrySendError::Full(_)) => "Preview busy. Try again.".to_owned(),
            Err(mpsc::TrySendError::Disconnected(_)) => "Preview worker unavailable".to_owned(),
        };
        state.status.set(message)?;
        Ok(accepted)
    }
    pub(super) fn pointer_up(&self) -> Result<(), RuntimeError> {
        self.state.physical.set(None);
        if !self
            .state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|p| p.latch)
        {
            self.release()?;
        }
        Ok(())
    }
    pub(super) fn hold_changed(&self, on: bool) -> Result<(), RuntimeError> {
        self.state.finish_cancel(true)?;
        if !on
            && self
                .state
                .current
                .borrow()
                .as_ref()
                .is_some_and(|p| p.latch)
        {
            self.release()?;
        }
        Ok(())
    }
    fn release(&self) -> Result<(), RuntimeError> {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Key(instrument, note) = press.source
            && !press.release.swap(true, Ordering::AcqRel)
        {
            self.state.physical.set(None);
            self.state.status.set(format!(
                "Releasing {} · Instrument {}",
                super::keyboard::note_name(note),
                instrument.as_u64()
            ))?;
        }
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn running_revision(&self) -> Option<ProjectRevision> {
        self.state
            .running_snapshot
            .borrow()
            .as_ref()
            .map(ProjectSnapshot::revision)
    }

    pub(super) fn playing_arrangement(&self) -> bool {
        self.state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|p| matches!(p.source, Source::Arrangement { .. }))
    }

    pub(super) fn cancel_keyboard(&self) {
        if !self.playing_arrangement() {
            self.cancel_input();
        }
    }

    pub(super) fn cancel_input(&self) {
        self.cancel_with_reason("Preview stopped".into());
    }
    fn cancel_with_reason(&self, message: String) {
        if let Some(press) = self.invalidate() {
            self.state.cancelled.replace(Some((press, message)));
            self.wake_ui();
        }
    }
    fn wake_ui(&self) {
        // Signal writes are forbidden in some teardown phases. The mailbox
        // outlives the widget. Full coalesces resets, closed means no UI.
        match self.resets.sender().send(()) {
            Ok(()) | Err(pert_ui::SendError::Full(()) | pert_ui::SendError::Closed(())) => {}
        }
    }
    pub(super) fn output_changed(&self) -> Result<(), RuntimeError> {
        self.state.finish_cancel(false)?;
        if let Some(press) = self.invalidate() {
            // Hold may already be armed for the next key during this tail.
            self.state
                .cancelled
                .replace(Some((press, "Preview stopped".into())));
            self.state.finish_cancel(false)?;
        }
        Ok(())
    }

    pub(super) fn stop_token(&self) -> Rc<()> {
        self.stop_token.borrow().clone()
    }
    pub(super) fn monitor(
        &self,
        pitch: MidiNote,
        velocity: Option<synth_project_v2::notes::NoteVelocity>,
    ) {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Pattern(_, _, sequence) = &press.source
        {
            sequence.monitor(pitch, velocity);
        }
    }
    pub(super) fn release_monitor(&self) {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Pattern(_, _, sequence) = &press.source
        {
            sequence.release_keys();
        }
    }
    pub(super) fn looping(&self) -> bool {
        self.state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|p| matches!(p.source, Source::Pattern(..)))
    }
    pub(super) fn stop(&self) -> Result<(), RuntimeError> {
        self.stop_token.replace(Rc::new(()));
        self.output_changed()?;
        self.state.hold.set(false)
    }
    // Safe even in phases where the runtime forbids signal writes.
    fn invalidate(&self) -> Option<Arc<Press>> {
        self.state.physical.set(None);
        let press = self.state.current.take()?;
        press.stop.store(true, Ordering::Release);
        if let Source::Arrangement { updates, .. } = &press.source {
            updates.wake();
        }
        if let Some(output) = &press.output {
            output.cancel();
        }
        Some(press)
    }
    pub(super) fn changed(&self, snapshot: &ProjectSnapshot) -> Result<(), RuntimeError> {
        let before = self.state.snapshot.replace(snapshot.clone());
        self.state.finish_cancel(false)?;
        let current = self.state.current.borrow().clone();
        let Some(press) = current else {
            self.state.end_controls()?;
            return self.state.status.set(String::new());
        };
        // Moving a module or renaming an instrument leaves the sound playing.
        if sounds_the_same(&before, snapshot) {
            if let Source::Pattern(_, _, sequence) = &press.source
                && before.document().data().editor.note_lanes
                    != snapshot.document().data().editor.note_lanes
                && let Err(reason) = sequence.update(&before, snapshot)
            {
                return self.state.live.set(reason.into());
            }
            if let Source::Arrangement { updates, .. } = &press.source
                && self.state.arrangement_synced_ordinal.get()
                    == before.revision().ordinal().as_u64()
            {
                self.state
                    .arrangement_synced_ordinal
                    .set(snapshot.revision().ordinal().as_u64());
                if self.state.pending_committed.borrow().is_empty() {
                    self.state.running_snapshot.replace(Some(snapshot.clone()));
                }
                updates.advance_synced_ordinal(snapshot.revision());
            }
            return Ok(());
        }
        let mut reason = "Project changed".to_owned();
        if let Source::Arrangement { updates, .. } = &press.source {
            let same_instance = before.revision().instance() == snapshot.revision().instance();
            if same_instance
                && arrangement_refusal(snapshot.document().data()).is_none()
                && super::arrangement::regular_meter(snapshot)
            {
                let synced = self.state.arrangement_synced_ordinal.get()
                    == before.revision().ordinal().as_u64();
                if synced
                    && let Some(edits) =
                        cutoff::classify(&before, snapshot, cutoff::Scope::Arrangement)
                {
                    let nyquist = self.state.rate.get().as_f32() / 2.0;
                    let can_live = self
                        .state
                        .available
                        .borrow()
                        .as_ref()
                        .is_some_and(|targets| {
                            edits.iter().all(|edit| {
                                targets.contains(&edit.target)
                                    && (edit.target.cutoff_node().is_none()
                                        || edit.value.as_f32() < nyquist)
                            })
                        });
                    if can_live {
                        let any_cutoff = edits.iter().any(|e| e.target.cutoff_node().is_some());
                        let mut cleared_rejection = false;
                        for edit in &edits {
                            if self
                                .state
                                .rejected
                                .borrow_mut()
                                .remove(&edit.target)
                                .is_some()
                            {
                                cleared_rejection = true;
                            }
                            self.state.drafts.borrow_mut().remove(&edit.target);
                        }
                        if cleared_rejection {
                            self.state.show_rejections()?;
                        }
                        let mut last_pub = None;
                        let mut failed = false;
                        for edit in edits {
                            match press.controls.publish(edit) {
                                Ok(publication) => last_pub = Some(publication.id),
                                Err(_) => {
                                    failed = true;
                                    break;
                                }
                            }
                        }
                        if !failed && let Some(pub_id) = last_pub {
                            self.state
                                .arrangement_synced_ordinal
                                .set(snapshot.revision().ordinal().as_u64());
                            self.state
                                .pending_committed
                                .borrow_mut()
                                .push_back((pub_id, snapshot.clone()));
                            updates.advance_synced_ordinal(snapshot.revision());
                            self.state
                                .waiting
                                .set(Some((pub_id, cutoff::Phase::Committed)));
                            return self.state.live.set(if any_cutoff {
                                "Applying cutoff".into()
                            } else {
                                "Applying live edit".into()
                            });
                        }
                    }
                }
                match updates.push(snapshot.clone()) {
                    Ok(()) => return self.state.live.set("Updating arrangement".into()),
                    Err(message) => reason = message.to_owned(),
                }
            }
        } else if let Source::Pattern(instrument, _, sequence) = &press.source {
            match sequence.update(&before, snapshot) {
                Ok(()) => {
                    return self.state.live.set(format!(
                        "Loop · Pattern {} · updating playback",
                        sequence.id().as_u64()
                    ));
                }
                Err(message) => {
                    if let Some(edits) =
                        cutoff::classify(&before, snapshot, cutoff::Scope::Instrument(*instrument))
                    {
                        match self.apply_live_edits(&press, snapshot, edits)? {
                            Ok(()) => return Ok(()),
                            Err(live_reason) => reason = live_reason,
                        }
                    } else {
                        reason = message.to_owned();
                    }
                }
            }
        } else if let Source::Key(instrument, _) = press.source
            && let Some(edits) =
                cutoff::classify(&before, snapshot, cutoff::Scope::Instrument(instrument))
        {
            match self.apply_live_edits(&press, snapshot, edits)? {
                Ok(()) => return Ok(()),
                Err(live_reason) => reason = live_reason,
            }
        }
        let _retired = self.invalidate();
        self.state.end_controls()?;
        if press.released() {
            return self
                .state
                .status
                .set(press.diagnostic(format!("Preview tail stopped · {reason}")));
        }
        if press.latch {
            self.state.hold.set(false)?;
        }
        self.state
            .status
            .set(press.diagnostic(format!("Preview stopped · {reason}")))
    }

    fn apply_live_edits(
        &self,
        press: &Arc<Press>,
        snapshot: &ProjectSnapshot,
        edits: Vec<cutoff::Edit>,
    ) -> Result<Result<(), String>, RuntimeError> {
        let mut cleared_rejection = false;
        for edit in &edits {
            if self
                .state
                .rejected
                .borrow_mut()
                .remove(&edit.target)
                .is_some()
            {
                cleared_rejection = true;
            }
            self.state.drafts.borrow_mut().remove(&edit.target);
        }
        if cleared_rejection {
            self.state.show_rejections()?;
        }
        let available = self.state.available.borrow();
        let Some(targets) = available.as_ref() else {
            return Ok(Err(
                "Patch changed during preparation · Press again to rebuild".into(),
            ));
        };
        for edit in &edits {
            if !targets.contains(&edit.target) {
                return Ok(Err(if let Some(node) = edit.target.cutoff_node() {
                    format!(
                        "Live cutoff unavailable for filter {} · Press again to rebuild",
                        node.as_u64()
                    )
                } else {
                    "Live parameter unavailable · Press again to rebuild".into()
                }));
            }
        }
        drop(available);
        let any_cutoff = edits.iter().any(|edit| edit.target.cutoff_node().is_some());
        let mut last_pub = None;
        for edit in edits {
            match press.controls.publish(edit) {
                Ok(publication) => last_pub = Some(publication.id),
                Err(error) => return Ok(Err(error.to_string())),
            }
        }
        if let Some(pub_id) = last_pub {
            self.state
                .pending_committed
                .borrow_mut()
                .push_back((pub_id, snapshot.clone()));
            self.state
                .waiting
                .set(Some((pub_id, cutoff::Phase::Committed)));
            self.state.live.set(if any_cutoff {
                "Applying cutoff".into()
            } else {
                "Applying live edit".into()
            })?;
        }
        Ok(Ok(()))
    }
}

/// Whether two revisions differ only in names, notes, colors and editor layout.
/// Comparing the rest whole also covers project fields added later.
fn sounds_the_same(before: &ProjectSnapshot, after: &ProjectSnapshot) -> bool {
    let assets = |snapshot: &ProjectSnapshot| -> Vec<_> {
        let assets = snapshot.assets().iter();
        assets.map(|asset| (asset.id(), asset.encoding())).collect()
    };
    if before.revision().instance() != after.revision().instance()
        || assets(before) != assets(after)
    {
        return false;
    }
    let mut prior = before.document().candidate();
    let data = after.document().data();
    if prior.instruments.len() != data.instruments.len() {
        return false;
    }
    prior.allocation.clone_from(&data.allocation);
    prior.editor.clone_from(&data.editor);
    for (old, new) in prior.instruments.iter_mut().zip(&data.instruments) {
        old.name.clone_from(&new.name);
        old.description.clone_from(&new.description);
        old.category = new.category;
        old.color = new.color;
        old.patch.metadata.clone_from(&new.patch.metadata);
        let nodes = old.patch.graph.nodes.iter_mut();
        for (old, new) in nodes.zip(&new.patch.graph.nodes) {
            old.description.clone_from(&new.description);
        }
        let inserts = old.channel.inserts.nodes.iter_mut();
        for (old, new) in inserts.zip(&new.channel.inserts.nodes) {
            old.description.clone_from(&new.description);
        }
    }
    &prior == data
}
impl Drop for Controller {
    fn drop(&mut self) {
        let _retired = self.invalidate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrangement_refusals_precede_output_setup() -> Result<(), Box<dyn std::error::Error>> {
        use synth_project_v2::{
            identity::{ClipId, PlacementId, TrackId},
            timeline::{AutomationPlacement, LoopMode, Placement},
            transport::TransportLoop,
        };
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let mut data = song.core.snapshot().document().data().clone();
        data.placements = vec![Placement::Automation(AutomationPlacement {
            id: PlacementId::try_from(1)?,
            clip: ClipId::try_from(1)?,
            track: TrackId::try_from(1)?,
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Clip,
            node_bindings: vec![],
        })];
        let region = TransportLoop {
            start: SongTick::new(0),
            end: SongTick::new(960),
            enabled: true,
        };
        data.transport.loop_region = Some(region);
        assert!(arrangement_refusal(&data).is_some_and(|s| s.contains("loop regions")));
        data.transport.loop_region = Some(TransportLoop {
            enabled: false,
            ..region
        });
        assert!(arrangement_refusal(&data).is_some_and(|s| s.contains("automation placements")));
        Ok(())
    }

    #[test]
    fn retriggers_check_output_identity_and_count_only_new_underruns()
    -> Result<(), Box<dyn std::error::Error>> {
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let instrument = InstrumentId::try_from(23)?;
        let note = MidiNote::new(69)?;
        let gate = Arc::new(output::Gate::default());
        let make = |output: Option<Arc<output::Gate>>| Press {
            missing_at_press: output
                .as_ref()
                .map_or(FrameCount::ZERO, |gate| gate.missing()),
            output,
            source: Source::Key(instrument, note),
            revision: song.core.snapshot().revision(),
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        };
        let first = make(Some(gate.clone()));
        gate.start(output::Generation::FIRST);
        gate.fill(&mut [0.; 16], || None);
        let next = make(Some(gate.clone()));
        assert!(first.same_output(&next));
        assert!(!first.same_output(&make(None)));
        assert!(!first.same_output(&make(Some(Arc::default()))));
        assert!(make(None).same_output(&make(None)));
        assert!(first.diagnostic(String::new()).contains("8 missing"));
        assert_eq!(next.diagnostic("Ok".into()), "Ok");
        gate.fill(&mut [0.; 4], || None);
        assert!(next.diagnostic(String::new()).contains("2 missing"));

        let ui = crate::test_runtime();
        let controller = Controller::new(
            &ui,
            song.core.snapshot(),
            &crate::console::Console::new(&ui),
        )?;
        let active = Arc::new(next);
        active.release.store(true, Ordering::Release);
        controller.state.current.replace(Some(active.clone()));
        controller.state.settled.set(true);
        gate.fault();
        assert!(!controller.press(instrument, note)?);
        controller.state.receive(Report {
            press: active,
            event: Event::Failed("device removed".into()),
        })?;
        let status = controller.status().get()?;
        assert!(status.contains("device removed") && status.contains("2 missing"));
        Ok(())
    }

    #[test]
    fn live_underruns_surface_during_arrangement_playback_and_reset_on_retrigger()
    -> Result<(), Box<dyn std::error::Error>> {
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let snapshot = song.core.snapshot();
        let ui = crate::test_runtime();
        let console = crate::console::Console::new(&ui);
        let controller = Controller::new(&ui, snapshot.clone(), &console)?;
        let gate = Arc::new(output::Gate::default());
        let press = Arc::new(Press {
            missing_at_press: gate.missing(),
            output: Some(gate.clone()),
            source: Source::Arrangement {
                repeat: AtomicBool::new(false),
                seek: Default::default(),
                updates: Arc::new(ArrangementUpdates::new(snapshot.revision())),
            },
            revision: snapshot.revision(),
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        controller.state.current.replace(Some(press.clone()));
        controller.state.receive(Report {
            press: press.clone(),
            event: Event::ArrangementPrepared(
                synth_core_v2::DeviceSampleRate::DVD_QUALITY,
                BTreeSet::new(),
                None,
            ),
        })?;
        assert!(!controller.status().get()?.contains("Audio underrun"));

        // Simulate an empty ring for exactly 48,000 stereo frames (1 second at 48 kHz).
        gate.start(output::Generation::FIRST);
        let mut silence = vec![0.0_f32; 48_000 * 2];
        gate.fill(&mut silence, || None);
        assert_eq!(press.missed(), FrameCount::new(48_000));

        // Ordinary position ticks immediately surface missing frames without stopping playback.
        controller.state.receive(Report {
            press: press.clone(),
            event: Event::Position(SongTick::new(960), Peaks::default()),
        })?;
        let pos_status = controller.status().get()?;
        assert!(pos_status.contains("Audio underrun"), "{pos_status}");
        assert!(pos_status.contains("48000 missing frames"), "{pos_status}");
        assert!(controller.playing_arrangement());

        // Detailed throughput report upgrades the live diagnostic with budget ratio and rate.
        controller.state.receive(Report {
            press: press.clone(),
            event: Event::Underrun(UnderrunReport {
                missing: press.missed(),
                active: Some(ActiveUnderrun {
                    missing_per_second: FrameCount::new(44_500),
                    render_budget: Some(RenderBudgetTenths::new(138)),
                }),
            }),
        })?;
        let detailed = controller.status().get()?;
        assert!(detailed.contains("13.8× budget"), "{detailed}");
        assert!(detailed.contains("44500 missing frames/s"), "{detailed}");
        assert!(controller.playing_arrangement());

        // Scheduling-stall underruns with a 0.0x measured render budget preserve the rate.
        controller.state.receive(Report {
            press: press.clone(),
            event: Event::Underrun(UnderrunReport {
                missing: press.missed(),
                active: Some(ActiveUnderrun {
                    missing_per_second: FrameCount::new(4_800),
                    render_budget: Some(RenderBudgetTenths::new(0)),
                }),
            }),
        })?;
        let stall = controller.status().get()?;
        assert!(stall.contains("0.0× budget"), "{stall}");
        assert!(stall.contains("4800 missing frames/s"), "{stall}");

        // Stopping and starting a fresh press starts from a clean baseline without old underruns.
        controller.stop()?;
        assert!(!controller.state.underrun.get()?.contains("Audio underrun"));
        let next = Press {
            missing_at_press: gate.missing(),
            output: Some(gate),
            source: Source::Arrangement {
                repeat: AtomicBool::new(false),
                seek: Default::default(),
                updates: Arc::new(ArrangementUpdates::new(snapshot.revision())),
            },
            revision: snapshot.revision(),
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        };
        assert_eq!(next.missed(), FrameCount::ZERO);
        Ok(())
    }

    #[test]
    fn repeated_cutoff_values_require_a_fresh_receipt() -> Result<(), Box<dyn std::error::Error>> {
        let ui = crate::test_runtime();
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let controller = Controller::new(
            &ui,
            song.core.snapshot(),
            &crate::console::Console::new(&ui),
        )?;
        let state = &controller.state;
        let revision = song.core.snapshot().revision();
        let press = Arc::new(Press {
            missing_at_press: FrameCount::ZERO,
            output: None,
            source: Source::Key(InstrumentId::try_from(23)?, MidiNote::new(69)?),
            revision,
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        state.current.replace(Some(press.clone()));
        for phase in [cutoff::Phase::Preview, cutoff::Phase::Restored] {
            let filter_target = LiveParameterTarget::filter_cutoff(
                synth_project_v2::identity::NodeId::try_from(43)?,
            );
            let edit = cutoff::Edit {
                phase,
                revision,
                target: filter_target.clone(),
                value: synth_native_render::owned_patch::jobs::ParameterValue::new(700.)?,
            };
            let first = press.controls.publish(edit.clone())?;
            assert!(press.controls.acknowledge(first)?);
            press.controls.publish(cutoff::Edit {
                phase: cutoff::Phase::Preview,
                value: synth_native_render::owned_patch::jobs::ParameterValue::new(900.)?,
                ..edit.clone()
            })?;
            let last = press.controls.publish(edit)?;
            state.waiting.set(Some((last.id, last.edit.phase)));
            let applied = || {
                state.receive(Report {
                    press: press.clone(),
                    event: Event::Applied,
                })
            };
            applied()?;
            assert_eq!(state.waiting.get(), Some((last.id, last.edit.phase)));
            assert!(press.controls.acknowledge(last)?);
            applied()?;
            assert_eq!(state.waiting.get(), None);
        }
        Ok(())
    }

    #[test]
    fn stale_failure_cannot_clear_a_new_latch() -> Result<(), Box<dyn std::error::Error>> {
        let mut ui = crate::test_runtime();
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let controller = Controller::new(
            &ui,
            song.core.snapshot(),
            &crate::console::Console::new(&ui),
        )?;
        let state = &controller.state;
        let instrument = InstrumentId::try_from(23)?;
        let note = MidiNote::new(69)?;
        assert!(controller.press(instrument, note)?);
        let old = state.current.borrow().clone().ok_or("missing request")?;
        assert!(!controller.press(InstrumentId::try_from(24)?, note)?);
        state.hold.set(true)?;
        controller.hold_changed(true)?;
        state.hold.set(false)?;
        controller.hold_changed(false)?;
        assert!(!old.released());
        state.hold.set(true)?;
        controller.pointer_up()?;
        assert!(old.released());
        assert!(!controller.press(instrument, note)?);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while state.current.borrow().is_some() {
            assert!(std::time::Instant::now() < deadline);
            pert_ui::testing::Driver::new(&mut ui).settle()?;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!old.stopped());
        state.hold.set(true)?;
        controller.changed(&song.core.snapshot())?;
        assert!(state.hold.get()?);
        assert!(controller.press(instrument, note)?);
        controller.pointer_up()?;
        let preparing = state.status.get()?;
        let revision = song.core.snapshot().revision();
        let edit = cutoff::Edit {
            phase: cutoff::Phase::Committed,
            revision,
            target: LiveParameterTarget::filter_cutoff(
                synth_project_v2::identity::NodeId::try_from(43)?,
            ),
            value: synth_native_render::owned_patch::jobs::ParameterValue::new(700.)?,
        };
        let publication = old.controls.publish(edit)?;
        let pub_id = publication.id;
        state.waiting.set(Some((pub_id, cutoff::Phase::Committed)));
        assert!(old.controls.acknowledge(publication)?);
        for event in [
            Event::Applied,
            Event::Released(true),
            Event::Finished,
            Event::TailLimit,
            Event::Failed("late error".into()),
        ] {
            state.receive(Report {
                press: old.clone(),
                event,
            })?;
        }
        assert!(state.hold.get()?);
        assert_eq!(state.status.get()?, preparing);
        assert_eq!(
            state.waiting.get(),
            Some((pub_id, cutoff::Phase::Committed))
        );
        assert_eq!(controller.held(), Some((instrument, note)));
        let active = state.current.borrow().clone().ok_or("new request")?;
        controller.stop()?;
        assert!(active.stopped());
        Ok(())
    }
}
