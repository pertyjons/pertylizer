//! All timing arithmetic is in ticks. Check the selection before bounded timing arithmetic.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Tool {
    Quantize,
    Humanize,
    Transpose,
    Reverse,
    Stretch,
    Velocity,
}

impl Tool {
    // Field order also defines the numeric widget inputs below.
    pub(super) fn fields(self) -> &'static [(&'static str, i64, i64, i64)] {
        match self {
            Self::Quantize => &[("Strength %", 0, 100, 100), ("Swing %", 0, 100, 0)],
            Self::Humanize => &[
                ("Timing (ticks)", 0, 960, 12),
                ("Velocity ±", 0, 127, 6),
                ("Length (ticks)", 0, 960, 8),
                ("Seed", 0, 65535, 1),
            ],
            Self::Transpose => &[("Semitones", -127, 127, 1), ("Octaves", -10, 10, 0)],
            Self::Reverse => &[],
            Self::Stretch => &[("Time %", 1, 800, 75)],
            Self::Velocity => &[
                ("Scale %", 0, 400, 80),
                ("Offset", -127, 127, 0),
                ("Ramp end ±", -127, 127, 0),
            ],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Settings {
    tool: Tool,
    grid: TickSpan,
    inputs: [i64; 4],
}

impl Settings {
    pub(super) fn shows_velocity(self) -> bool {
        matches!(self.tool, Tool::Velocity | Tool::Humanize)
    }
    pub(super) fn new(tool: Tool, grid: TickSpan, inputs: [i64; 4]) -> Result<Self, Error> {
        if grid.as_u64() == 0
            || grid > phrase::BAR
            || tool
                .fields()
                .iter()
                .zip(inputs)
                .any(|((_, min, max, _), n)| !(*min..=*max).contains(&n))
        {
            return Err("Invalid transform settings".into());
        }
        Ok(Self { tool, grid, inputs })
    }

    pub(super) fn changes(self, bar: &Bar, ids: &BTreeSet<NoteId>) -> Result<Changes, Error> {
        let selected = bar.notes.iter().filter(|(id, _)| ids.contains(id));
        if ids.is_empty() || selected.clone().count() != ids.len() {
            return Err("Select notes in the Piano Roll".into());
        }
        if selected
            .clone()
            .any(|(_, n)| n.end().as_u64() > bar.length.as_u64() || n.length.as_u64() == 0)
        {
            return Err("Use individual fields to edit notes extending beyond the pattern".into());
        }
        let first = selected
            .clone()
            .map(|(_, n)| n.start)
            .min()
            .ok_or("Select notes")?;
        let last = selected
            .clone()
            .map(|(_, n)| n.start)
            .max()
            .ok_or("Select notes")?;
        let end = selected
            .clone()
            .map(|(_, n)| n.end())
            .max()
            .ok_or("Select notes")?;
        let mut changes = Changes::new();
        for &(id, original) in selected {
            let mut n = original;
            let start = n.start.as_u64();
            let length = n.length.as_u64();
            let velocity = n.velocity.as_unit().as_normalized().as_f32();
            match self.tool {
                Tool::Quantize => {
                    let [strength, swing, ..] = self.inputs;
                    let grid = self.grid.as_u64();
                    let base = start / (2 * grid) * (2 * grid);
                    let offbeat = base + grid + (grid * u64::try_from(swing)? + 100) / 200;
                    let target = [base, offbeat, base + 2 * grid]
                        .into_iter()
                        .min_by_key(|t| t.abs_diff(start))
                        .ok_or("Missing grid")?;
                    let strength = u64::try_from(strength)?;
                    n.start =
                        ClipTick::new((start * (100 - strength) + target * strength + 50) / 100);
                }
                Tool::Humanize => {
                    let [timing, amount, duration, seed] = self.inputs;
                    // Sample only legal offsets, including at the first and last tick.
                    let draw = |channel: u8, low: i64, high: i64| -> Result<i64, Error> {
                        let mut hash = DefaultHasher::new();
                        (seed, id, channel).hash(&mut hash);
                        Ok(low + i64::try_from(hash.finish() % u64::try_from(high - low + 1)?)?)
                    };
                    let slack = bar.length.as_u64() - n.end().as_u64();
                    let dt = draw(
                        0,
                        (-timing).max(-i64::try_from(start)?),
                        timing.min(i64::try_from(slack)?),
                    )?;
                    n.start = ClipTick::new(start.checked_add_signed(dt).ok_or("Invalid start")?);
                    let dl = draw(
                        1,
                        (-duration).max(1 - i64::try_from(length)?),
                        duration.min(i64::try_from(slack)? - dt),
                    )?;
                    n.length =
                        TickSpan::new(length.checked_add_signed(dl).ok_or("Invalid length")?);
                    n.velocity = level(
                        velocity + f32::from(i16::try_from(draw(2, -amount, amount)?)?) / 127.,
                    )?;
                }
                Tool::Transpose => {
                    let [semitones, octaves, ..] = self.inputs;
                    n.pitch = MidiNote::new(
                        u8::try_from(i64::from(n.pitch.as_u8()) + semitones + 12 * octaves)
                            .map_err(|_| "Pitch outside MIDI range")?,
                    )?;
                }
                Tool::Reverse => {
                    n.start = ClipTick::new(first.as_u64() + end.as_u64() - n.end().as_u64())
                }
                Tool::Stretch => {
                    let [percent, ..] = self.inputs;
                    let scale = u64::try_from(percent)?;
                    let at = |t: u64| first.as_u64() + ((t - first.as_u64()) * scale + 50) / 100;
                    n.start = ClipTick::new(at(start));
                    n.length = TickSpan::new(at(start + length) - at(start));
                }
                Tool::Velocity => {
                    let [scale, offset_steps, ramp, ..] = self.inputs;
                    let elapsed = u32::try_from(start - first.as_u64())?;
                    let span = u32::try_from(last.as_u64() - first.as_u64())?.max(1);
                    let offset = f64::from(i16::try_from(offset_steps)?)
                        + f64::from(i16::try_from(ramp)?) * f64::from(elapsed) / f64::from(span);
                    let scaled = f64::from(velocity) * f64::from(i16::try_from(scale)?) / 100.
                        + offset / 127.;
                    // The native velocity is stored at single precision.
                    #[allow(clippy::cast_possible_truncation)]
                    let value = scaled as f32;
                    n.velocity = level(value)?;
                }
            }
            // Auto has no stored length to scale or humanize.
            if bar.note(id)?.duration.is_none() {
                n.length = original.length;
            }
            if n != original {
                changes.insert(id, n);
            }
        }
        if changes.is_empty() {
            return Err("No notes would change".into());
        }
        let mut candidate = bar.clone();
        candidate.notes.retain(|(id, _)| !changes.contains_key(id));
        for (&id, &tone) in &changes {
            candidate.check(tone, None)?;
            candidate.notes.push((id, tone));
        }
        Ok(changes)
    }
}

/// Velocity effects saturate at silence and full scale.
fn level(value: f32) -> Result<NoteVelocity, Error> {
    Ok(NoteVelocity::new(UnitValue::try_from(value.clamp(0., 1.))?))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Result<Bar, Error> {
        let snapshot = crate::app::arrangement::lab()?.core.snapshot();
        Ok(Bar::grid(
            &snapshot,
            snapshot.document().data().patterns[0].id,
        )?)
    }

    #[test]
    fn stretch_preserves_auto_length() -> Result<(), Error> {
        let mut data = sample()?.source.document().candidate();
        let pattern = &mut data.patterns[0];
        let id = pattern.id;
        let first = pattern.notes[0].id;
        let second = pattern.notes[1].id;
        pattern.notes[1].duration = None;
        let snapshot = crate::song::Song::of(data)?.core.snapshot();
        let bar = Bar::grid(&snapshot, id)?;
        let changes = Settings::new(Tool::Stretch, STEP, [150, 0, 0, 0])?
            .changes(&bar, &BTreeSet::from([first, second]))?;
        let draft = bar.replacement(second, changes[&second])?;
        assert_eq!(draft.duration, None);
        assert_eq!(draft.start.as_u64(), 1440);
        Ok(())
    }

    #[test]
    fn timing_respects_selection_edges_and_swing() -> Result<(), Error> {
        let mut bar = sample()?;
        let (first, second) = (bar.notes[0].0, bar.notes[1].0);
        let ids = BTreeSet::from([first, second]);
        bar.notes[0].1.start = ClipTick::new(220);
        bar.notes[0].1.length = TickSpan::new(100);
        let quantized = Settings::new(Tool::Quantize, STEP, [50, 50, 0, 0])?.changes(&bar, &ids)?;
        assert_eq!(quantized[&first].start.as_u64(), 260);
        assert!(!quantized.contains_key(&second));
        let reversed = Settings::new(Tool::Reverse, STEP, [0; 4])?.changes(&bar, &ids)?;
        assert_eq!(reversed[&first].start.as_u64(), 1340);
        assert_eq!(reversed[&second].start.as_u64(), 220);
        let scaled = Settings::new(Tool::Stretch, STEP, [50, 0, 0, 0])?.changes(&bar, &ids)?;
        assert_eq!(scaled[&second].start.as_u64(), 590);
        assert_eq!(scaled[&second].length.as_u64(), 240);
        assert_eq!(scaled[&first].start.as_u64(), 220);
        Ok(())
    }

    #[test]
    fn repeatable_variation_and_velocity_ramp() -> Result<(), Error> {
        let bar = sample()?;
        let ids = bar.notes.iter().map(|(id, _)| *id).collect();
        let humanize =
            |seed| Settings::new(Tool::Humanize, STEP, [20, 10, 20, seed])?.changes(&bar, &ids);
        assert_eq!(humanize(1)?, humanize(1)?);
        assert_ne!(humanize(1)?, humanize(2)?);
        let levels = Settings::new(Tool::Velocity, STEP, [0, 20, 60, 0])?.changes(&bar, &ids)?;
        for ((id, _), expected) in bar.notes.iter().zip([20., 40., 60., 80.]) {
            assert!(
                (levels[id].velocity.as_unit().as_normalized().as_f32() * 127. - expected).abs()
                    < 0.001
            );
        }
        Ok(())
    }

    #[test]
    fn invalid_edits_and_no_ops_are_refused() -> Result<(), Error> {
        let mut bar = sample()?;
        let ids = bar.notes.iter().map(|(id, _)| *id).collect();
        for (tool, values) in [
            (Tool::Quantize, [100, 0, 0, 0]),
            (Tool::Transpose, [0, 6, 0, 0]),
            (Tool::Stretch, [200, 0, 0, 0]),
        ] {
            assert!(
                Settings::new(tool, STEP, values)?
                    .changes(&bar, &ids)
                    .is_err()
            );
        }
        assert!(Settings::new(Tool::Stretch, STEP, [0; 4]).is_err());
        bar.poly = true;
        bar.notes[1].1.start = ClipTick::new(0);
        let transpose = Settings::new(Tool::Transpose, STEP, [4, 0, 0, 0])?;
        assert!(
            transpose
                .changes(&bar, &BTreeSet::from([bar.notes[0].0]))
                .is_err()
        );
        Ok(())
    }
}
