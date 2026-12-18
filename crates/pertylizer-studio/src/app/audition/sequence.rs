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
    seek: Mutex<Option<synth_project_v2::notes::ClipTick>>,
    next: Mutex<(Arc<Bar>, ProjectRevision)>,
}
impl Sequence {
    pub fn new(bar: Bar, revision: ProjectRevision) -> Self {
        Self {
            id: bar.id,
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
        old.length = new.length;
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
    events: Vec<(
        FrameCount,
        synth_core_v2::MidiNote,
        Option<synth_project_v2::notes::NoteVelocity>,
    )>,
    pub(super) triggered: bool,
}

impl Cursor {
    pub fn new() -> Self {
        Self {
            current: None,
            position: FrameCount::ZERO,
            index: 0,
            events: Vec::new(),
            triggered: false,
        }
    }
    pub fn tick(
        &self,
        rate: DeviceSampleRate,
        queued: FrameCount,
    ) -> synth_project_v2::notes::ClipTick {
        let frames = u64::from(rate.as_u32()) * 2;
        let ticks = |frame: u64| frame * BAR.as_u64() / frames;
        let now = ticks(self.position.as_u64());
        let delay = ticks(queued.as_u64());
        let length = self.current.as_ref().map_or(BAR, |b| b.length).as_u64();
        synth_project_v2::notes::ClipTick::new((now + length - delay % length) % length)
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
        let mut request = source.seek.lock().map_err(|_| JobError::Poisoned)?.take();
        let mut started = None;
        while !samples.is_empty() {
            if self.current.is_none() {
                let (bar, revision) = source.next.lock().map_err(|_| JobError::Poisoned)?.clone();
                self.events.clear();
                let mut next = [None; 128];
                for (_, tone) in bar.notes.iter().rev() {
                    if tone.velocity.as_unit() == synth_project_v2::sampling::UnitValue::MIN {
                        continue;
                    }
                    let pitch = usize::from(tone.pitch.as_u8());
                    let on = at(tone.start);
                    let mut off = at(tone.end());
                    // Leave the engine one quantum to retire a key before a retrigger.
                    let next_on = at(next[pitch]
                        .unwrap_or(synth_project_v2::notes::ClipTick::new(bar.length.as_u64())));
                    off = off.min(next_on.saturating_sub(u64::from(QUANTUM_FRAMES)));
                    if off <= on {
                        return Err(JobError::Limit("Note too short to retrigger"));
                    }
                    next[pitch] = Some(tone.start);
                    self.events
                        .push((FrameCount::new(on), tone.pitch, Some(tone.velocity)));
                    self.events.push((FrameCount::new(off), tone.pitch, None));
                }
                self.events.sort_by_key(|e| (e.0, e.2.is_some()));
                self.current = Some(bar);
                self.index = 0;
                started = Some(revision);
            }
            let bar = self.current.as_ref().ok_or(JobError::State)?;
            let cycle = at(synth_project_v2::notes::ClipTick::new(bar.length.as_u64()));
            if let Some(tick) = request
                .take()
                .filter(|tick| tick.as_u64() < bar.length.as_u64())
            {
                let destination = at(tick);
                // Rebuild gates after the discontinuity, including edges exactly at the
                // destination. Retire the old gates before any new onset. This discarded
                // quantum belongs to the old position, never to the device queue.
                let next = self
                    .events
                    .partition_point(|edge| edge.0.as_u64() <= destination);
                let gates = |count: usize| {
                    let mut keys = [None; 128];
                    for &(_, key, value) in self.events.iter().take(count) {
                        keys[usize::from(key.as_u8())] = value.map(|velocity| (key, velocity));
                    }
                    keys
                };
                for (key, _) in gates(self.index).into_iter().flatten() {
                    plan.sequence_edge(key, None)?;
                }
                if !plan.released() {
                    let mut discard = [0.; QUANTUM_FRAMES as usize * 2];
                    plan.render(&mut discard)?;
                }
                for (key, velocity) in gates(next).into_iter().flatten() {
                    plan.sequence_edge(key, Some(velocity))?;
                    self.triggered = true;
                }
                self.position = FrameCount::new(destination);
                self.index = next;
            }
            let pos = self.position.as_u64();
            let mut end = cycle;
            while let Some(&(time, key, velocity)) = self.events.get(self.index) {
                if time.as_u64() != pos {
                    end = time.as_u64();
                    break;
                }
                plan.sequence_edge(key, velocity)?;
                self.triggered |= velocity.is_some();
                self.index += 1;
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
            if next == cycle {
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
        let mut cursor = Cursor::new();
        let rate = DeviceSampleRate::DVD_QUALITY;
        let mut voice = Audition::prepare(
            &snapshot,
            data.instruments[0].id,
            MidiNote::C4,
            rate,
            CutoffControls::Disabled,
        )?;
        let mut starts = 0;
        for i in 0..210 {
            let mut pcm = [0.; 480];
            if cursor
                .render(&source, rate, &mut voice, &mut pcm)?
                .is_some()
            {
                starts += 1;
            }
            if i == 10 {
                assert!(pcm.iter().any(|v| v.abs() > 0.001));
            }
            if i == 190 {
                assert!(voice.released());
            }
        }
        assert_eq!(starts, 2);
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
        let mut voice = Audition::prepare(
            &snapshot,
            data.instruments[0].id,
            MidiNote::C4,
            rate,
            CutoffControls::Disabled,
        )?;
        let mut cursor = Cursor::new();
        for tick in [100, 1200, 0, 961, 1921] {
            source.seek(ClipTick::new(tick))?;
            let mut pcm = [0.; 480];
            cursor.render(&source, rate, &mut voice, &mut pcm)?;
            assert_eq!(voice.released(), tick == 1921);
            assert!(cursor.tick(rate, FrameCount::ZERO).as_u64() >= tick);
        }
        Ok(())
    }
}
