//! Cold preview worker only. The device callback continues to consume stereo frames.
use super::super::phrase::{BAR, BEATS, Bar, TEMPO};
use std::sync::{Arc, Mutex};
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::time::{FrameCount, QUANTUM_FRAMES};
use synth_native_render::owned_patch::jobs::audition::Audition;
use synth_project_v2::{
    authoring::{
        jobs::JobError,
        revision::{ProjectRevision, ProjectSnapshot},
    },
    identity::PatternId,
};

pub(super) struct Sequence {
    id: PatternId,
    next: Mutex<(Arc<Bar>, ProjectRevision)>,
}
impl Sequence {
    pub fn new(bar: Bar, revision: ProjectRevision) -> Self {
        Self {
            id: bar.id,
            next: Mutex::new((Arc::new(bar), revision)),
        }
    }

    pub fn id(&self) -> PatternId {
        self.id
    }
    pub fn pending(&self, revision: ProjectRevision) -> Result<bool, JobError> {
        Ok(self.next.lock().map_err(|_| JobError::Poisoned)?.1 != revision)
    }

    // Only the playing pattern and ID reservation for newly inserted notes may change.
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

pub(super) struct Cursor {
    current: Option<Arc<Bar>>,
    position: FrameCount,
    index: usize,
    held: bool,
    pub(super) triggered: bool,
}

impl Cursor {
    pub fn new() -> Self {
        Self {
            current: None,
            position: FrameCount::ZERO,
            index: 0,
            held: false,
            triggered: false,
        }
    }
    // At 120 BPM a 4/4 bar lasts two seconds. Round absolute boundaries so
    // fractional sixteenths at 44.1 kHz never accumulate drift.
    pub fn render(
        &mut self,
        source: &Sequence,
        rate: DeviceSampleRate,
        plan: &mut Audition,
        mut samples: &mut [f32],
    ) -> Result<Option<ProjectRevision>, JobError> {
        let duration =
            std::time::Duration::from_secs_f64(TEMPO.beat_period_seconds() * f64::from(BEATS));
        let frames = FrameCount::new(
            u64::try_from(duration.as_nanos() * u128::from(rate.as_u32()) / 1_000_000_000)
                .map_err(|_| JobError::State)?,
        );
        let at = |tick: synth_project_v2::notes::ClipTick| {
            (tick.as_u64() * frames.as_u64() + BAR.as_u64() / 2) / BAR.as_u64()
        };
        let mut started = None;
        while !samples.is_empty() {
            let pos = self.position.as_u64();
            if self.current.is_none() {
                let (bar, revision) = source.next.lock().map_err(|_| JobError::Poisoned)?.clone();
                self.current = Some(bar);
                self.index = 0;
                started = Some(revision);
            }
            let bar = self.current.as_ref().ok_or(JobError::State)?;
            let mut end = frames.as_u64();
            if let Some((_, tone)) = bar.notes.get(self.index) {
                if pos == at(tone.start) && !self.held {
                    plan.press_key(tone.pitch)?;
                    self.held = true;
                    self.triggered = true;
                }
                // Settle note-off before a possible retrigger, including wrap.
                let boundary = at(tone.end());
                let adjacent = boundary == frames.as_u64()
                    || bar
                        .notes
                        .get(self.index + 1)
                        .is_some_and(|(_, next)| next.start == tone.end());
                let off = if adjacent {
                    boundary
                        .checked_sub(u64::from(QUANTUM_FRAMES))
                        .ok_or(JobError::State)?
                } else {
                    boundary
                };
                if self.held && pos == off {
                    plan.release()?;
                    self.held = false;
                    self.index += 1;
                    continue;
                }
                end = if self.held { off } else { at(tone.start) };
            }
            let available = usize::try_from(end.checked_sub(pos).ok_or(JobError::State)?)
                .map_err(|_| JobError::State)?;
            let count = available.min(samples.len() / 2);
            if count == 0 {
                return Err(JobError::State);
            }
            let (block, rest) = samples.split_at_mut(count * 2);
            plan.render(block)?;
            samples = rest;
            let next = pos + u64::try_from(count).map_err(|_| JobError::State)?;
            if next == frames.as_u64() {
                self.current = None;
                self.position = FrameCount::ZERO;
            } else {
                self.position = FrameCount::new(next);
            }
        }
        Ok(started)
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
    use synth_core_v2::MidiNote;
    use synth_native_render::owned_patch::jobs::audition::CutoffControls;
    use synth_project_v2::{
        authoring::operations::{MusicalEdit, PatternTarget, ProjectOperation as Op},
        notes::{ClipTick, TickSpan},
    };

    #[test]
    fn piano_roll_next_bar_changes_pitch_and_gate_without_rewriting_current_audio()
    -> Result<(), Error> {
        let mut song = Song::phrase_lab()?;
        let mut draft = phrase::empty()?;
        let first = Tone {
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
            let mut cursor = Cursor::new();
            let mut voice = Audition::prepare(
                &snapshot,
                data.instruments[0].id,
                first.pitch,
                rate,
                CutoffControls::Disabled,
            )?;
            let hz = usize::try_from(rate.as_u32())?;
            let mut pcm = vec![0.; 8 * hz];
            let mut starts = Vec::new();
            for (i, block) in pcm.chunks_mut(480).enumerate() {
                if i == 1 {
                    lane.update(&snapshot, &edited)?;
                }
                if let Some(rev) = cursor.render(&lane, rate, &mut voice, block)? {
                    starts.push(rev);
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
        let mut cursor = Cursor::new();
        let rate = DeviceSampleRate::CD_QUALITY;
        let mut voice = Audition::prepare(
            &snapshot,
            data.instruments[0].id,
            key,
            rate,
            CutoffControls::Disabled,
        )?;
        let mut starts = 0;
        for _ in 0..740 {
            let mut pcm = [0.; 480];
            if cursor
                .render(&source, rate, &mut voice, &mut pcm)?
                .is_some()
            {
                starts += 1;
            }
        }
        assert_eq!(starts, 3);
        Ok(())
    }
}
