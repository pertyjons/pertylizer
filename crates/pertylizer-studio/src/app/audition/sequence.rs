//! Cold preview worker only. The device callback continues to consume stereo frames.
use super::super::phrase::Bar;
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};
use synth_core_v2::MidiNote;
use synth_engine_v2::time::FrameCount;
use synth_native_render::owned_patch::jobs::{
    MonitorDispatchOutcome, PatternLoopPlayback, PatternUpdateOutcome, RenderDeadlineCheck,
};
use synth_project_v2::notes::{ClipTick, NoteVelocity};
use synth_project_v2::{
    authoring::{
        jobs::JobError,
        revision::{ProjectRevision, ProjectSnapshot},
    },
    identity::PatternId,
};

pub(super) struct Sequence {
    id: PatternId,
    monitor: Mutex<Monitor>,
    seek: Mutex<Option<synth_project_v2::notes::ClipTick>>,
    next: Mutex<(Arc<Bar>, ProjectRevision)>,
}
impl Sequence {
    pub fn new(bar: Bar, revision: ProjectRevision) -> Self {
        Self {
            id: bar.id,
            monitor: Default::default(),
            seek: Default::default(),
            next: Mutex::new((Arc::new(bar), revision)),
        }
    }

    pub fn seek(&self, at: synth_project_v2::notes::ClipTick) -> Result<(), JobError> {
        *self.seek.lock().map_err(|_| JobError::Poisoned)? = Some(at);
        Ok(())
    }
    pub fn id(&self) -> PatternId {
        self.id
    }
    pub fn pending(&self, revision: ProjectRevision) -> Result<bool, JobError> {
        Ok(self.next.lock().map_err(|_| JobError::Poisoned)?.1 != revision)
    }

    // Accept note edits, lane hints and new note identities. Keep graph and transport changes out.
    pub fn update(
        &self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
    ) -> Result<(), &'static str> {
        if before.revision().instance() != after.revision().instance()
            || !before
                .assets()
                .iter()
                .map(|a| (a.id(), a.encoding()))
                .eq(after.assets().iter().map(|a| (a.id(), a.encoding())))
        {
            return Err("Document or assets changed");
        }
        let bar = Bar::read(after, self.id)?;
        let mut prior = before.document().candidate();
        let data = after.document().data();
        let Some(old) = prior.patterns.iter_mut().find(|p| p.id == self.id) else {
            return Err("Playing pattern missing");
        };
        let Some(new) = data.patterns.iter().find(|p| p.id == self.id) else {
            return Err("Playing pattern removed");
        };
        if old.length != new.length {
            return Err("Playing pattern length changed");
        }
        prior.editor.clone_from(&data.editor);
        old.notes.clone_from(&new.notes);
        old.note_order.clone_from(&new.note_order);
        prior.allocation.clone_from(&data.allocation);
        if &prior != data {
            return Err("Project changed outside the playing notes");
        }
        let Ok(mut next) = self.next.lock() else {
            return Err("Loop update lock poisoned");
        };
        *next = (Arc::new(bar), after.revision());
        Ok(())
    }
}

const MONITOR_CAPACITY: usize = 128;

#[derive(Default)]
struct Monitor {
    events: Vec<(MidiNote, Option<NoteVelocity>)>,
    reset: bool,
    overflow: bool,
}

impl Sequence {
    pub fn monitor(&self, pitch: MidiNote, velocity: Option<NoteVelocity>) {
        let mut input = self
            .monitor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if input.events.len() >= MONITOR_CAPACITY {
            input.events.clear();
            input.reset = true;
            input.overflow = true;
        } else if !input.overflow {
            input.events.push((pitch, velocity));
        }
    }

    pub fn release_keys(&self) {
        let mut input = self
            .monitor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        input.events.clear();
        input.reset = true;
    }
}

// Finite labels bound memory even when the UI mailbox stays full. Coalesce
// repeated warnings without letting a new snapshot erase an undelivered one.
#[derive(Default)]
pub(super) struct Warnings(BTreeSet<&'static str>);
impl Warnings {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn schedule(
        &mut self,
        diagnostics: &[synth_native_render::owned_patch::jobs::PatternPlaybackDiagnostic],
    ) {
        use synth_native_render::owned_patch::jobs::PatternPlaybackDiagnostic::*;
        for problem in diagnostics {
            self.0.insert(match problem {
                SilentVelocity { .. } => "Zero velocity is silent",
                ZeroDuration { .. } | CollapsedToZeroFrames { .. } => "Note shorter than one frame",
                ImplicitDurationUntilLoopEnd { .. } => "Automatic length ends at loop boundary",
                OutsideLoopWindow { .. } => "Note outside loop",
                KeyOutsideInstrumentRange { .. } | TransposedKeyOutOfRange { .. } => {
                    "Note outside instrument range"
                }
                PitchReachesNyquist { .. } => "Pitch too high for playback rate",
                OverhangClippedAtLoopEnd { .. } => "Playback ends at loop boundary",
                RetriggerWithinQuantum { .. } => "Repeated key within one engine quantum",
                NoteStreamRejected { .. } => "Note lies outside stream boundary",
                ScriptDiagnostic(_) | ScriptRejections { .. } => "Note Grid script diagnostic",
                PassPreparationFailed { .. } => "Loop pass preparation failed",
                InvalidArticulation { .. } => "Invalid note articulation",
            });
        }
    }
    pub fn summary(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| self.0.iter().copied().collect::<Vec<_>>().join(" · "))
    }
}

pub(super) struct Cursor {
    installed: ProjectSnapshot,
    pub warnings: Warnings,
}

impl Cursor {
    pub fn new(snapshot: &ProjectSnapshot) -> Self {
        Self {
            installed: snapshot.clone(),
            warnings: Warnings::default(),
        }
    }

    pub fn consumed(
        plan: &mut PatternLoopPlayback,
        queued: FrameCount,
    ) -> Result<Option<ClipTick>, JobError> {
        let consumed = plan
            .clock()
            .rendered_frames()
            .as_u64()
            .checked_sub(queued.as_u64())
            .ok_or(JobError::State)?;
        plan.clock_mut()
            .record_consumed_frames(FrameCount::new(consumed))?;
        Ok(plan.clock().audible_position()?.map(|p| p.tick()))
    }

    pub fn render(
        &mut self,
        source: &Sequence,
        plan: &mut PatternLoopPlayback,
        samples: &mut [f32],
    ) -> Result<(), JobError> {
        let (bar, revision) = source.next.lock().map_err(|_| JobError::Poisoned)?.clone();
        if self.installed.revision() != revision {
            // Controller::changed stops playback on structural edits. Live instrument
            // edits travel independently through controls.submit on this same worker.
            let update = plan.apply_sequencer_update(&self.installed, &bar.source)?;
            if let PatternUpdateOutcome::RequiresRecompile { reason } = update.outcome {
                return Err(JobError::Limit(reason));
            }
            self.installed = bar.source.clone();
            self.warnings.schedule(&update.diagnostics);
            if update
                .deadlines
                .iter()
                .any(|d| matches!(d, RenderDeadlineCheck::MissedCurrentPass { .. }))
            {
                self.warnings
                    .0
                    .insert("Attack already rendered · scheduled for next pass");
            }
        }
        if let Some(tick) = source.seek.lock().map_err(|_| JobError::Poisoned)?.take() {
            plan.seek(tick)?;
        }
        let input = std::mem::take(&mut *source.monitor.lock().map_err(|_| JobError::Poisoned)?);
        if input.reset {
            plan.monitor_panic()?;
        }
        if input.overflow {
            self.warnings
                .0
                .insert("Monitor input full · released all keys");
        }
        for (pitch, velocity) in input.events {
            let result = match velocity {
                Some(v) => plan.monitor_note_on(pitch, v),
                None => plan.monitor_note_off(pitch),
            };
            if let MonitorDispatchOutcome::Refused(reason) = result {
                use synth_native_render::owned_patch::jobs::MonitorRefusalReason::*;
                self.warnings.0.insert(match reason {
                    KeyOutsideInstrumentRange(_) | TransposedKeyOutOfRange(_) => {
                        "Monitor key outside instrument range"
                    }
                    PitchReachesNyquist(_) => "Monitor pitch too high for playback rate",
                    SilentVelocity => "Monitor velocity is silent",
                    StreamCapacity => "Monitor event queue full",
                    // An overflow reset or refused onset already reported why the key is silent.
                    UnmatchedRelease => continue,
                    EngineError(_) => "Monitor event refused by engine",
                });
            }
        }
        let progress = plan.render(samples)?;
        for problem in progress.event_diagnostics {
            use synth_native_render::owned_patch::jobs::LoopEventReason::*;
            self.warnings.0.insert(match problem.reason {
                EngineRefused(_) => "Loop event refused by engine",
                UnsupportedMidi => "Unsupported MIDI event",
                UnmatchedRelease => "Unmatched loop key release",
                VoiceLimitNotSounded => "Voice limit reached",
                Cancelled => "Loop event cancelled",
                SameFrameQuotaReached => "Too many events at the same frame",
                StreamCapacity => "Loop event queue full",
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::phrase::{self, Tone},
        document::Error,
        song::Song,
    };
    use synth_core_v2::DeviceSampleRate;
    use synth_project_v2::{
        authoring::operations::{MusicalEdit, PatternTarget, ProjectOperation as Op},
        notes::{ClipTick, TickSpan},
    };

    #[test]
    fn loop_monitor_resets_and_consumed_time_tracks_queue_depth() -> Result<(), Error> {
        let song = crate::app::tracker_lab()?;
        let snapshot = song.core.snapshot();
        let data = snapshot.document().data();
        let id = data.patterns[0].id;
        let source = Sequence::new(Bar::read(&snapshot, id)?, snapshot.revision());
        let mut plan = PatternLoopPlayback::prepare_pattern(
            &snapshot,
            id,
            data.instruments[0].id,
            DeviceSampleRate::DVD_QUALITY,
        )?;
        let mut cursor = Cursor::new(&snapshot);
        let velocity = NoteVelocity::new(synth_project_v2::sampling::UnitValue::MAX);
        for key in [60, 64, 67] {
            source.monitor(MidiNote::new(key)?, Some(velocity));
        }
        let mut pcm = [0.; 512];
        cursor.render(&source, &mut plan, &mut pcm)?;
        assert_eq!(plan.active_monitored_notes(), 3);
        assert_eq!(
            Cursor::consumed(&mut plan, FrameCount::new(256))?,
            Some(ClipTick::new(0))
        );
        source.monitor(MidiNote::C4, None);
        cursor.render(&source, &mut plan, &mut pcm)?;
        assert_eq!(plan.active_monitored_notes(), 2);
        Cursor::consumed(&mut plan, FrameCount::new(128))?;
        assert_eq!(plan.clock().consumed_frames(), FrameCount::new(384));
        source.release_keys();
        cursor.render(&source, &mut plan, &mut pcm)?;
        assert_eq!(plan.active_monitored_notes(), 0);
        assert!(plan.is_playing());
        for _ in 0..=MONITOR_CAPACITY {
            source.monitor(MidiNote::C4, Some(velocity));
        }
        cursor.render(&source, &mut plan, &mut pcm)?;
        assert_eq!(plan.active_monitored_notes(), 0);
        source.monitor(MidiNote::C4, None);
        cursor.render(&source, &mut plan, &mut pcm)?;
        let warning = cursor.warnings.summary().ok_or("lost warning")?;
        assert_eq!(warning, "Monitor input full · released all keys");
        Ok(())
    }

    #[test]
    fn piano_roll_late_edit_changes_the_next_pass_without_rewriting_rendered_audio()
    -> Result<(), Error> {
        let mut song = Song::phrase_lab()?;
        let mut draft = phrase::empty()?;
        let first = Tone {
            velocity: synth_project_v2::notes::NoteVelocity::new(
                synth_project_v2::sampling::UnitValue::MAX,
            ),
            pitch: MidiNote::new(69)?,
            start: ClipTick::new(960),
            length: TickSpan::new(480),
        };
        draft.notes.push(first.draft());
        song.apply(Op::CreatePattern(draft))?;
        let snapshot = song.core.snapshot();
        let data = snapshot.document().data();
        let pattern = data.patterns.first().ok_or("pattern")?;
        let bar = Bar::read(&snapshot, pattern.id)?;
        let next = Tone {
            pitch: MidiNote::new(60)?,
            length: TickSpan::new(1920),
            ..first
        };
        song.apply(Op::Musical(MusicalEdit::ReplaceNote {
            pattern: PatternTarget::Existing(bar.id),
            note: bar.notes[0].0,
            draft: next.draft(),
        }))?;
        let edited = song.core.snapshot();
        for rate in [
            DeviceSampleRate::CD_QUALITY,
            DeviceSampleRate::DVD_QUALITY,
            DeviceSampleRate::STUDIO_QUALITY,
        ] {
            let lane = Sequence::new(bar.clone(), snapshot.revision());
            let mut cursor = Cursor::new(&snapshot);
            let mut voice = PatternLoopPlayback::prepare_pattern(
                &snapshot,
                data.patterns[0].id,
                data.instruments[0].id,
                rate,
            )?;
            let hz = usize::try_from(rate.as_u32())?;
            let mut pcm = vec![0.; 8 * hz];
            let mut starts = Vec::new();
            for (i, block) in pcm.chunks_mut(480).enumerate() {
                if i == hz / 200 {
                    lane.update(&snapshot, &edited)?;
                }
                cursor.render(&lane, &mut voice, block)?;
                Cursor::consumed(&mut voice, FrameCount::ZERO)?;
                if starts.last() != Some(&voice.snapshot_revision()) {
                    starts.push(voice.snapshot_revision());
                }
            }
            assert_eq!(starts, [snapshot.revision(), edited.revision()]);
            let (a, b) = pcm.split_at(4 * hz);
            let crossings = |bar: &[f32]| {
                bar[hz + hz / 10..hz + hz * 3 / 10]
                    .windows(3)
                    .step_by(2)
                    .filter(|v| v[0] <= 0. && v[2] > 0.)
                    .count()
            };
            assert!((42..=46).contains(&crossings(a)), "A4: {}", crossings(a));
            assert!((24..=28).contains(&crossings(b)), "C4: {}", crossings(b));
            assert!(a[hz * 5 / 2..hz * 3].iter().all(|v| v.abs() < 1e-6));
            assert!(b[hz * 5 / 2..hz * 3].iter().any(|v| v.abs() > 0.001));
        }
        Ok(())
    }

    #[test]
    fn piano_roll_adjacent_steps_retrigger_across_wrap() -> Result<(), Error> {
        let mut song = Song::phrase_lab()?;
        let mut draft = phrase::empty()?;
        let key = MidiNote::new(69)?;
        for step in 0..16 {
            draft.notes.push(
                Tone {
                    velocity: synth_project_v2::notes::NoteVelocity::new(
                        synth_project_v2::sampling::UnitValue::MAX,
                    ),
                    start: ClipTick::new(step * phrase::STEP.as_u64()),
                    length: phrase::STEP,
                    pitch: key,
                }
                .draft(),
            );
        }
        song.apply(Op::CreatePattern(draft))?;
        let snapshot = song.core.snapshot();
        let data = snapshot.document().data();
        let bar = Bar::read(&snapshot, data.patterns[0].id)?;
        let source = Sequence::new(bar, snapshot.revision());
        let mut cursor = Cursor::new(&snapshot);
        let rate = DeviceSampleRate::CD_QUALITY;
        let mut voice = PatternLoopPlayback::prepare_pattern(
            &snapshot,
            data.patterns[0].id,
            data.instruments[0].id,
            rate,
        )?;

        for _ in 0..740 {
            let mut pcm = [0.; 480];
            cursor.render(&source, &mut voice, &mut pcm)?;
            Cursor::consumed(&mut voice, FrameCount::ZERO)?;
        }
        assert_eq!(voice.clock().producer_position()?.pass().as_u64(), 2);
        Ok(())
    }
    #[test]
    fn piano_roll_chord_releases_and_wraps_at_pattern_length() -> Result<(), Error> {
        let mut song = Song::phrase_lab()?;
        let mut draft = phrase::empty()?;
        draft.length = synth_project_v2::patterns::ClipLength::try_from(1920)?;
        for pitch in [60, 67] {
            draft.notes.push(
                Tone {
                    velocity: synth_project_v2::notes::NoteVelocity::new(
                        synth_project_v2::sampling::UnitValue::try_from(0.5)?,
                    ),
                    pitch: MidiNote::new(pitch)?,
                    start: ClipTick::new(0),
                    length: TickSpan::new(960),
                }
                .draft(),
            );
        }
        song.apply(Op::CreatePattern(draft))?;
        let snapshot = song.core.snapshot();
        let data = snapshot.document().data();
        let source = Sequence::new(
            Bar::read(&snapshot, data.patterns[0].id)?,
            snapshot.revision(),
        );
        let mut cursor = Cursor::new(&snapshot);
        let rate = DeviceSampleRate::DVD_QUALITY;
        let mut voice = PatternLoopPlayback::prepare_pattern(
            &snapshot,
            data.patterns[0].id,
            data.instruments[0].id,
            rate,
        )?;

        for i in 0..210 {
            let mut pcm = [0.; 480];
            cursor.render(&source, &mut voice, &mut pcm)?;
            Cursor::consumed(&mut voice, FrameCount::ZERO)?;
            if i == 10 {
                assert!(pcm.iter().any(|v| v.abs() > 0.001));
            }
            if i == 190 {
                assert!(voice.active_sequenced_notes() == 0);
            }
        }
        assert_eq!(voice.clock().producer_position()?.pass().as_u64(), 1);
        Ok(())
    }

    #[test]
    fn piano_roll_seek_retires_same_pitch_before_retrigger() -> Result<(), Error> {
        let mut song = Song::phrase_lab()?;
        let mut draft = phrase::empty()?;
        for (start, level) in [(0, 1.0), (961, 0.25)] {
            draft.notes.push(
                Tone {
                    start: ClipTick::new(start),
                    length: TickSpan::new(960),
                    pitch: MidiNote::C4,
                    velocity: synth_project_v2::notes::NoteVelocity::new(
                        synth_project_v2::sampling::UnitValue::try_from(level)?,
                    ),
                }
                .draft(),
            );
        }
        song.apply(Op::CreatePattern(draft))?;
        let snapshot = song.core.snapshot();
        let data = snapshot.document().data();
        let source = Sequence::new(
            Bar::read(&snapshot, data.patterns[0].id)?,
            snapshot.revision(),
        );
        let rate = DeviceSampleRate::DVD_QUALITY;
        let mut voice = PatternLoopPlayback::prepare_pattern(
            &snapshot,
            data.patterns[0].id,
            data.instruments[0].id,
            rate,
        )?;
        let mut cursor = Cursor::new(&snapshot);
        for tick in [100, 1200, 0, 961, 1921] {
            source.seek(ClipTick::new(tick))?;
            // The old gate releases for 250 ms. Check the new gate after 300 ms,
            // still before the release of the note chased at tick 1200.
            let mut pcm = vec![0.; 2 * 15_000];
            cursor.render(&source, &mut voice, &mut pcm)?;
            assert_eq!(voice.active_sequenced_notes() == 0, tick == 1921);
            if tick != 1921 {
                assert!(
                    pcm[2 * 14_400..].iter().any(|v| v.abs() > 0.001),
                    "silent after seek to {tick}"
                );
            }
            assert!(
                Cursor::consumed(&mut voice, FrameCount::ZERO)?
                    .ok_or("playhead")?
                    .as_u64()
                    >= tick
            );
        }
        Ok(())
    }
}
