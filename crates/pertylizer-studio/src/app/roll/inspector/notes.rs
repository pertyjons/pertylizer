use super::super::properties::{Field, NoteValue};
use super::*;
use synth_core_v2::{Hertz, Milliseconds, Semitones};
use synth_engine_v2::articulation::{
    MAX_GLIDE_SECONDS, MAX_GLIDE_SEMITONES, MAX_VIBRATO_FADE_SECONDS, MAX_VIBRATO_RATE_HZ,
    MAX_VIBRATO_SEMITONES,
};
use synth_project_v2::{
    authoring::operations::NoteDraft,
    automation::SongTick,
    document::Track,
    notes::{
        GlideFrom, GlideInterpolation, Note, NoteExpression, NoteGlide, Vibrato, VibratoShape,
    },
    timeline::Placement,
    tuning::{TuningDefinition, TuningSelection},
    values::{ModulationRate, NoteTime, PitchOffset},
};

pub(super) fn changes(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    ids: &BTreeSet<NoteId>,
    value: NoteValue,
    poly: bool,
) -> Edits {
    let mut bar = Bar::grid(snapshot, pattern)?;
    bar.poly |= poly;
    let selected: Vec<_> = bar
        .notes
        .iter()
        .copied()
        .filter(|(id, _)| ids.contains(id))
        .collect();
    if selected.len() != ids.len() {
        return Err("Note selection changed".into());
    }
    bar.notes.retain(|(id, _)| !ids.contains(id));
    let mut ops = Vec::new();
    for (id, old) in selected {
        let next = value.apply(old);
        bar.check(next, None)?;
        bar.notes.push((id, next));
        if next != old {
            ops.push(Op::Musical(MusicalEdit::ReplaceNote {
                pattern: PatternTarget::Existing(pattern),
                note: id,
                draft: bar.replacement(id, next),
            }));
        }
    }
    Ok(ops)
}

fn common(notes: &[&Note], show: impl Fn(&Note) -> String) -> String {
    let mut values = notes.iter().map(|n| show(n));
    let Some(first) = values.next() else {
        return "—".into();
    };
    if values.all(|v| v == first) {
        first
    } else {
        "—".into()
    }
}

fn parse_midi_note(text: &str) -> Result<MidiNote, Error> {
    let name = text.trim().replace('#', "♯");
    (0..=127u8)
        .filter_map(|v| MidiNote::new(v).ok())
        .find(|n| note_name(*n).eq_ignore_ascii_case(&name))
        .ok_or_else(|| "Enter a note such as C4 or F#3".into())
}

pub(super) fn parse_note(text: &str) -> Result<NoteValue, Error> {
    parse_midi_note(text).map(NoteValue::Pitch)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GlideMode {
    Semitones,
    Pitch,
}

fn note_draft(note: &Note) -> NoteDraft {
    NoteDraft {
        start: note.start,
        duration: note.duration,
        pitch: note.pitch,
        velocity: note.velocity,
        legato: note.legato,
        glide: note.glide.clone(),
        expression: note.expression.clone(),
        ornament: note.ornament.clone(),
        note_graph: note.note_graph,
    }
}

fn normalize_expression(expression: &mut Option<NoteExpression>) {
    if let Some(expr) = expression.as_ref()
        && expr.vibrato.is_none()
        && expr.accent.is_none()
        && expr.gate.is_none()
        && !expr.ghost
        && expr.probability.is_none()
    {
        *expression = None;
    }
}

fn default_glide() -> Result<NoteGlide, Error> {
    Ok(NoteGlide {
        from: GlideFrom::Semitones(PitchOffset::try_from(Semitones::new(-2.0)?)?),
        time: NoteTime::try_from(Milliseconds::new(50.0)?)?,
        interpolation: GlideInterpolation::Continuous,
    })
}

fn default_vibrato() -> Result<Vibrato, Error> {
    Ok(Vibrato {
        depth: PitchOffset::try_from(Semitones::new(0.5)?)?,
        rate: ModulationRate::try_from(Hertz::new(5.5)?)?,
        delay: NoteTime::try_from(Milliseconds::new(100.0)?)?,
        shape: VibratoShape::Sine,
    })
}

fn ensure_expression(draft: &mut NoteDraft) -> &mut NoteExpression {
    draft.expression.get_or_insert(NoteExpression {
        vibrato: None,
        accent: None,
        gate: None,
        ghost: false,
        probability: None,
    })
}

fn articulation_edits(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    ids: &BTreeSet<NoteId>,
    change: impl Fn(&mut NoteDraft) -> Result<(), Error>,
) -> Edits {
    let p = snapshot
        .document()
        .data()
        .patterns
        .iter()
        .find(|p| p.id == pattern)
        .ok_or("Pattern removed")?;
    let selected: Vec<_> = p.notes.iter().filter(|n| ids.contains(&n.id)).collect();
    if selected.len() != ids.len() {
        return Err("Note selection changed".into());
    }
    let mut ops = Vec::new();
    for old in selected {
        let original = note_draft(old);
        let mut next = original.clone();
        change(&mut next)?;
        normalize_expression(&mut next.expression);
        if next != original {
            ops.push(Op::Musical(MusicalEdit::ReplaceNote {
                pattern: PatternTarget::Existing(pattern),
                note: old.id,
                draft: next,
            }));
        }
    }
    Ok(ops)
}

fn strip_unit<'a>(text: &'a str, unit: &str) -> &'a str {
    let trimmed = text.trim();
    if trimmed.len() >= unit.len() {
        let split = trimmed.len() - unit.len();
        if trimmed.is_char_boundary(split) && trimmed[split..].eq_ignore_ascii_case(unit) {
            return trimmed[..split].trim();
        }
    }
    trimmed
}

fn transpose_midi(note: MidiNote, semitones: Semitones) -> Option<MidiNote> {
    let offset = semitones.as_f32().round();
    if !(-127.0..=127.0).contains(&offset) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    let shifted = i16::from(note.as_u8()) + offset as i16;
    u8::try_from(shifted)
        .ok()
        .and_then(|raw| MidiNote::new(raw).ok())
}

fn check_tuned_glide_interval(
    tuning: Option<&TuningDefinition>,
    src: MidiNote,
    dst: MidiNote,
) -> Result<(), Error> {
    let interval = if let Some(def) = tuning {
        let f_src = f64::from(def.frequency_at(src)?.as_f32());
        let f_dst = f64::from(def.frequency_at(dst)?.as_f32());
        if !(f_src.is_finite() && f_dst.is_finite() && f_src > 0.0 && f_dst > 0.0) {
            return Err("Tuned frequencies for per-note glide are invalid".into());
        }
        12.0 * (f_src / f_dst).log2()
    } else {
        f64::from(src.as_u8()) - f64::from(dst.as_u8())
    };
    if !interval.is_finite() || interval.abs() > f64::from(MAX_GLIDE_SEMITONES) {
        return Err(format!(
            "Glide interval must be within ±{MAX_GLIDE_SEMITONES} st of the note pitch"
        )
        .into());
    }
    Ok(())
}

fn validate_glide_pitch_source(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    target_pitch: MidiNote,
    src: MidiNote,
) -> Result<(), Error> {
    let data = snapshot.document().data();
    let default_tuning = data.tunings.iter().find(|t| t.id() == data.default_tuning);
    let mut checked_any_placement = false;

    for placement in &data.placements {
        let Placement::Pattern(placed) = placement else {
            continue;
        };
        if placed.pattern != pattern {
            continue;
        }
        let placed_target =
            transpose_midi(target_pitch, placed.transpose.as_semitones()).unwrap_or(target_pitch);
        let placed_src = transpose_midi(src, placed.transpose.as_semitones())
            .ok_or("Glide source pitch is outside MIDI 0–127 after clip transpose")?;
        let Some(instrument_id) = data.tracks.iter().find_map(|track| match track {
            Track::Instrument(t) if t.id == placed.track => t.instrument,
            _ => None,
        }) else {
            check_tuned_glide_interval(default_tuning, placed_src, placed_target)?;
            checked_any_placement = true;
            continue;
        };
        let Some(instance) = data.instruments.iter().find(|i| i.id == instrument_id) else {
            check_tuned_glide_interval(default_tuning, placed_src, placed_target)?;
            checked_any_placement = true;
            continue;
        };
        if !instance.performance.key_range.holds(placed_target) {
            continue;
        }
        let Some(inst_target) =
            transpose_midi(placed_target, instance.performance.transpose.as_semitones())
        else {
            continue;
        };
        let inst_src = transpose_midi(placed_src, instance.performance.transpose.as_semitones())
            .ok_or("Glide source pitch is outside MIDI 0–127 after instrument transpose")?;
        let tuning = match instance.performance.tuning {
            TuningSelection::ProjectDefault {} => default_tuning,
            TuningSelection::Definition { tuning } => {
                data.tunings.iter().find(|t| t.id() == tuning)
            }
        };
        check_tuned_glide_interval(tuning, inst_src, inst_target)?;
        checked_any_placement = true;
    }

    if !checked_any_placement {
        check_tuned_glide_interval(default_tuning, src, target_pitch)?;
    }
    Ok(())
}

fn parse_glide_source(text: &str) -> Result<GlideFrom, Error> {
    if let Ok(pitch) = parse_midi_note(text) {
        return Ok(GlideFrom::Pitch(pitch));
    }
    let raw: f32 = strip_unit(text, "st")
        .parse()
        .map_err(|_| "Enter semitones (e.g. -2) or a note (e.g. C4)")?;
    if !raw.is_finite() || raw.abs() > MAX_GLIDE_SEMITONES {
        return Err(format!(
            "Glide offset must be between -{MAX_GLIDE_SEMITONES} and {MAX_GLIDE_SEMITONES} st"
        )
        .into());
    }
    Ok(GlideFrom::Semitones(PitchOffset::try_from(
        Semitones::new(raw)?,
    )?))
}

fn parse_note_time_ms(text: &str, max_seconds: f32) -> Result<NoteTime, Error> {
    let raw: f32 = strip_unit(text, "ms")
        .parse()
        .map_err(|_| "Enter a time in milliseconds (e.g. 50)")?;
    let max_ms = max_seconds * 1000.0;
    if !raw.is_finite() || !(0.0..=max_ms).contains(&raw) {
        return Err(format!("Time must be between 0 and {max_ms} ms").into());
    }
    Ok(NoteTime::try_from(Milliseconds::new(raw)?)?)
}

fn parse_vibrato_rate(text: &str) -> Result<ModulationRate, Error> {
    let raw: f32 = strip_unit(text, "hz")
        .parse()
        .map_err(|_| "Enter a vibrato rate in Hz (e.g. 5.5)")?;
    if !raw.is_finite() || !(0.0..=MAX_VIBRATO_RATE_HZ).contains(&raw) {
        return Err(format!("Vibrato rate must be between 0 and {MAX_VIBRATO_RATE_HZ} Hz").into());
    }
    Ok(ModulationRate::try_from(Hertz::new(raw)?)?)
}

fn parse_vibrato_depth(text: &str) -> Result<PitchOffset, Error> {
    let raw: f32 = strip_unit(text, "st")
        .parse()
        .map_err(|_| "Enter a vibrato depth in semitones (e.g. 0.5)")?;
    if !raw.is_finite() || raw.abs() > MAX_VIBRATO_SEMITONES {
        return Err(format!(
            "Vibrato depth must be between -{MAX_VIBRATO_SEMITONES} and {MAX_VIBRATO_SEMITONES} st"
        )
        .into());
    }
    Ok(PitchOffset::try_from(Semitones::new(raw)?)?)
}

fn common_opt<T: Copy + PartialEq>(
    notes: &[&Note],
    extract: impl Fn(&Note) -> Option<T>,
) -> Option<T> {
    let mut values = notes.iter().filter_map(|n| extract(n));
    let first = values.next()?;
    if values.all(|v| v == first) {
        Some(first)
    } else {
        None
    }
}

pub(super) fn position(t: ClipTick) -> String {
    let beat = SongTick::TICKS_PER_QUARTER;
    let ticks = t.as_u64();
    format!(
        "{}.{}.{:03}",
        ticks / phrase::BAR.as_u64() + 1,
        ticks / beat % 4 + 1,
        ticks % beat
    )
}

pub(super) fn parse_position(text: &str) -> Result<NoteValue, Error> {
    let mut fields = text.trim().split('.');
    let mut part =
        || -> Result<u64, Error> { Ok(fields.next().ok_or("Enter bar.beat.tick")?.parse()?) };
    let (bar, beat, tick) = (part()?, part()?, part()?);
    if fields.next().is_some()
        || !(1..=4096).contains(&bar)
        || !(1..=4).contains(&beat)
        || tick >= SongTick::TICKS_PER_QUARTER
    {
        return Err("Use bar 1–4096, beat 1–4 and tick 0–959".into());
    }
    Ok(NoteValue::Start(ClipTick::new(
        ((bar - 1) * 4 + beat - 1) * SongTick::TICKS_PER_QUARTER + tick,
    )))
}

pub(super) fn length(text: &str) -> Result<NoteValue, Error> {
    let Some((a, b)) = text.trim().split_once('/') else {
        return Ok(NoteValue::Length(TickSpan::new(text.trim().parse()?)));
    };
    let ticks = phrase::BAR
        .as_u64()
        .checked_mul(a.parse()?)
        .ok_or("Length overflow")?;
    let divisor = b.parse::<u64>()?;
    if divisor == 0 || !ticks.is_multiple_of(divisor) {
        return Err("Use a fraction with a whole number of ticks".into());
    }
    Ok(NoteValue::Length(TickSpan::new(ticks / divisor)))
}

impl Form {
    pub(super) fn notes(
        &self,
        ui: &impl StateOwner,
        s: &ProjectSnapshot,
        id: PatternId,
        ids: &BTreeSet<NoteId>,
    ) -> Result<Element, Error> {
        let p = s
            .document()
            .data()
            .patterns
            .iter()
            .find(|p| p.id == id)
            .ok_or("Pattern removed")?;
        let notes: Vec<_> = p.notes.iter().filter(|n| ids.contains(&n.id)).collect();
        let first = notes.first().ok_or("Note removed")?;
        if notes.len() != ids.len() {
            return Err("Selection changed. Select the notes again".into());
        }
        let title = if notes.len() == 1 {
            format!("{} · {}", note_name(first.pitch), p.name)
        } else {
            format!("{} notes · {}", notes.len(), p.name)
        };
        let name = common(&notes, |n| note_name(n.pitch));
        let pitch = common(&notes, |n| n.pitch.as_u8().to_string());
        let start = common(&notes, |n| n.start.as_u64().to_string());
        let duration = common(&notes, |n| {
            n.duration
                .map_or_else(|| "Until boundary".into(), |d| d.as_u64().to_string())
        });
        let velocity = common(&notes, |n| {
            (n.velocity.as_unit().as_normalized().as_f32() * 127.)
                .round()
                .to_string()
        });
        let mut general = Vec::new();
        if let Err(reason) = Bar::grid(s, id) {
            general.push(Label::new(format!("Read only · {reason}")).key("reason"));
            general.push(grid([
                info("name", "Note", name),
                info("pitch", "MIDI", pitch),
                info("start", "Start (ticks)", start),
                info("duration", "Length (ticks)", duration),
                info("velocity", "Velocity", velocity),
            ]));
        } else {
            let mut rows = Vec::new();
            for (key, label, initial, parse) in [
                (
                    "note-name",
                    "Note",
                    name,
                    parse_note as fn(&str) -> Result<NoteValue, Error>,
                ),
                (
                    "position",
                    "Bar.beat.tick",
                    common(&notes, |n| position(n.start)),
                    parse_position,
                ),
                ("duration", "Length (ticks or 1/4)", duration, length),
            ] {
                if key == "position" && !crate::app::arrangement::regular_meter(s) {
                    continue;
                }
                let ids = ids.clone();
                let poly = self.inspector.poly.clone();
                rows.push(self.text(ui, key, label, initial, move |s, text| {
                    changes(s, id, &ids, parse(text)?, poly.get()?)
                }));
            }
            for (key, label, initial, field, upper) in [
                ("pitch", "MIDI", pitch, Field::Pitch, 127),
                (
                    "start",
                    "Start (ticks)",
                    start,
                    Field::Start,
                    i64::try_from(p.length.as_u64())? - 1,
                ),
                ("velocity", "Velocity", velocity, Field::Velocity, 127),
            ] {
                let ids = ids.clone();
                let poly = self.inspector.poly.clone();
                if initial == "—" {
                    let key = match field {
                        Field::Pitch => "mixed-pitch",
                        Field::Velocity => "mixed-velocity",
                        Field::Start => "mixed-start",
                        Field::Length => "mixed-length",
                    };
                    rows.push(self.text(ui, key, label, initial, move |s, v| {
                        changes(
                            s,
                            id,
                            &ids,
                            field.parse_integer(v.trim().parse()?)?,
                            poly.get()?,
                        )
                    }));
                } else {
                    let n = initial.parse::<i64>()?;
                    let signal = ui.signal(n);
                    let form = self.clone();
                    let control = pert_ui::InlineInteger::new(signal.clone())
                        .range(0, upper)?
                        .on_save(move |_, v| {
                            if !form.save(|s| {
                                changes(s, id, &ids, field.parse_integer(v)?, poly.get()?)
                            })? {
                                signal.set(n)?;
                            }
                            Ok(())
                        });
                    rows.push(Property::new(
                        key,
                        label,
                        control.key(format!("music-{key}")),
                    ));
                }
            }
            general.push(grid(rows));
        }
        let form = self.clone();
        general.push(
            Button::new("Inspect pattern", move |_| {
                if form.objects.select(Object::Pattern(id))?.is_none() {
                    return form.message.set("Pattern removed".into());
                }
                form.inspector.pattern(id)
            })
            .key("parent-pattern"),
        );
        let tabs = Tabs::new([
            page("general", "General", general),
            page(
                "expression",
                "Expression",
                self.expression(ui, id, ids, &notes)?,
            ),
            page("ornament", "Ornament", ornament(&notes)),
        ]);
        Ok(titled(
            title,
            tabs.key("music-tabs"),
            format!("note-inspector-{}-{}", id.as_u64(), first.id.as_u64()),
        ))
    }

    fn expression(
        &self,
        ui: &impl StateOwner,
        pattern: PatternId,
        ids: &BTreeSet<NoteId>,
        notes: &[&Note],
    ) -> Result<Vec<Element>, Error> {
        let mut rows = Vec::new();

        let all_legato = notes.iter().all(|n| n.legato);
        let any_legato = notes.iter().any(|n| n.legato);
        let legato_label = if any_legato && !all_legato {
            "Legato (mixed)"
        } else {
            "Legato"
        };
        let legato_ids = ids.clone();
        rows.push(
            self.toggle(ui, "legato", legato_label, all_legato, move |s, enabled| {
                articulation_edits(s, pattern, &legato_ids, |draft| {
                    draft.legato = enabled;
                    Ok(())
                })
            }),
        );

        self.push_glide_rows(ui, pattern, ids, notes, &mut rows)?;
        self.push_vibrato_rows(ui, pattern, ids, notes, &mut rows)?;
        rows.extend(readonly_expression_rows(notes));

        Ok(vec![
            Label::new(
                "Arrangement playback supports per-note legato, glide and vibrato. Legato ignores gate shaping; pattern preview requires plain notes.",
            )
            .key("support"),
            grid(rows),
        ])
    }

    fn push_glide_rows(
        &self,
        ui: &impl StateOwner,
        pattern: PatternId,
        ids: &BTreeSet<NoteId>,
        notes: &[&Note],
        rows: &mut Vec<Property>,
    ) -> Result<(), Error> {
        let all_glide = notes.iter().all(|n| n.glide.is_some());
        let any_glide = notes.iter().any(|n| n.glide.is_some());
        let glide_label = if any_glide && !all_glide {
            "Glide (mixed)"
        } else {
            "Glide"
        };
        let glide_ids = ids.clone();
        rows.push(
            self.toggle(ui, "glide", glide_label, all_glide, move |s, enabled| {
                articulation_edits(s, pattern, &glide_ids, |draft| {
                    if enabled {
                        if draft.glide.is_none() {
                            draft.glide = Some(default_glide()?);
                        }
                    } else {
                        draft.glide = None;
                    }
                    Ok(())
                })
            }),
        );

        if !any_glide {
            return Ok(());
        }

        let mode_initial = if all_glide {
            common_opt(notes, |n| {
                n.glide.as_ref().map(|g| match g.from {
                    GlideFrom::Semitones(_) => GlideMode::Semitones,
                    GlideFrom::Pitch(_) => GlideMode::Pitch,
                })
            })
        } else {
            None
        };
        let mut mode_choices = Vec::new();
        if mode_initial.is_none() {
            mode_choices.push(pert_ui::Choice::new(None, "—"));
        }
        mode_choices.push(pert_ui::Choice::new(
            Some(GlideMode::Semitones),
            "Semitones",
        ));
        mode_choices.push(pert_ui::Choice::new(Some(GlideMode::Pitch), "Pitch"));
        let mode_signal = ui.signal(mode_initial);
        let mode_form = self.clone();
        let mode_ids = ids.clone();
        let mode_select = pert_ui::Select::new(ui, mode_signal.clone(), mode_choices)?.on_change(
            move |_, selected| {
                let Some(mode) = *selected else {
                    return Ok(());
                };
                if !mode_form.save(|s| {
                    articulation_edits(s, pattern, &mode_ids, |draft| {
                        convert_glide_mode(s, pattern, draft, mode)
                    })
                })? {
                    mode_signal.set(mode_initial)?;
                }
                Ok(())
            },
        );
        rows.push(Property::new(
            "glide-mode",
            "Glide mode",
            mode_select.key("music-glide-mode"),
        ));

        let source_initial = common(notes, |n| {
            n.glide.as_ref().map_or_else(
                || "—".into(),
                |g| match g.from {
                    GlideFrom::Pitch(p) => note_name(p),
                    GlideFrom::Semitones(st) => format!("{} st", st.as_semitones().as_f32()),
                },
            )
        });
        let src_ids = ids.clone();
        rows.push(self.text(
            ui,
            "glide-from",
            "Glide from",
            source_initial,
            move |s, value| {
                let from = parse_glide_source(value)?;
                articulation_edits(s, pattern, &src_ids, |draft| {
                    if let GlideFrom::Pitch(src) = from {
                        validate_glide_pitch_source(s, pattern, draft.pitch, src)?;
                    }
                    let glide = match draft.glide.as_mut() {
                        Some(existing) => existing,
                        None => draft.glide.insert(default_glide()?),
                    };
                    glide.from = from.clone();
                    Ok(())
                })
            },
        ));

        let time_initial = common(notes, |n| {
            n.glide.as_ref().map_or_else(
                || "—".into(),
                |g| g.time.as_milliseconds().as_f32().to_string(),
            )
        });
        let time_ids = ids.clone();
        rows.push(self.text(
            ui,
            "time",
            "Glide time (ms)",
            time_initial,
            move |s, value| {
                let time = parse_note_time_ms(value, MAX_GLIDE_SECONDS)?;
                articulation_edits(s, pattern, &time_ids, |draft| {
                    let glide = match draft.glide.as_mut() {
                        Some(existing) => existing,
                        None => draft.glide.insert(default_glide()?),
                    };
                    glide.time = time;
                    Ok(())
                })
            },
        ));

        let curve_initial = if all_glide {
            common_opt(notes, |n| n.glide.as_ref().map(|g| g.interpolation))
        } else {
            None
        };
        let mut curve_choices = Vec::new();
        if curve_initial.is_none() {
            curve_choices.push(pert_ui::Choice::new(None, "—"));
        }
        curve_choices.push(pert_ui::Choice::new(
            Some(GlideInterpolation::Continuous),
            "Continuous",
        ));
        curve_choices.push(pert_ui::Choice::new(
            Some(GlideInterpolation::Stepped),
            "Stepped",
        ));
        let curve_signal = ui.signal(curve_initial);
        let curve_form = self.clone();
        let curve_ids = ids.clone();
        let curve_select = pert_ui::Select::new(ui, curve_signal.clone(), curve_choices)?
            .on_change(move |_, selected| {
                let Some(interpolation) = *selected else {
                    return Ok(());
                };
                if !curve_form.save(|s| {
                    articulation_edits(s, pattern, &curve_ids, |draft| {
                        let glide = match draft.glide.as_mut() {
                            Some(existing) => existing,
                            None => draft.glide.insert(default_glide()?),
                        };
                        glide.interpolation = interpolation;
                        Ok(())
                    })
                })? {
                    curve_signal.set(curve_initial)?;
                }
                Ok(())
            });
        rows.push(Property::new(
            "curve",
            "Interpolation",
            curve_select.key("music-curve"),
        ));
        Ok(())
    }

    fn push_vibrato_rows(
        &self,
        ui: &impl StateOwner,
        pattern: PatternId,
        ids: &BTreeSet<NoteId>,
        notes: &[&Note],
        rows: &mut Vec<Property>,
    ) -> Result<(), Error> {
        let all_vibrato = notes
            .iter()
            .all(|n| n.expression.as_ref().is_some_and(|e| e.vibrato.is_some()));
        let any_vibrato = notes
            .iter()
            .any(|n| n.expression.as_ref().is_some_and(|e| e.vibrato.is_some()));
        let vibrato_label = if any_vibrato && !all_vibrato {
            "Vibrato (mixed)"
        } else {
            "Vibrato"
        };
        let vib_ids = ids.clone();
        rows.push(self.toggle(
            ui,
            "vibrato",
            vibrato_label,
            all_vibrato,
            move |s, enabled| {
                articulation_edits(s, pattern, &vib_ids, |draft| {
                    if enabled {
                        let expr = ensure_expression(draft);
                        if expr.vibrato.is_none() {
                            expr.vibrato = Some(default_vibrato()?);
                        }
                    } else if let Some(expr) = draft.expression.as_mut() {
                        expr.vibrato = None;
                    }
                    Ok(())
                })
            },
        ));

        if !any_vibrato {
            return Ok(());
        }

        let shape_initial = if all_vibrato {
            common_opt(notes, |n| {
                n.expression
                    .as_ref()
                    .and_then(|e| e.vibrato.as_ref())
                    .map(|v| v.shape)
            })
        } else {
            None
        };
        let mut shape_choices = Vec::new();
        if shape_initial.is_none() {
            shape_choices.push(pert_ui::Choice::new(None, "—"));
        }
        for (variant, label) in [
            (VibratoShape::Sine, "Sine"),
            (VibratoShape::Triangle, "Triangle"),
            (VibratoShape::Square, "Square"),
            (VibratoShape::Saw, "Saw"),
        ] {
            shape_choices.push(pert_ui::Choice::new(Some(variant), label));
        }
        let shape_signal = ui.signal(shape_initial);
        let shape_form = self.clone();
        let shape_ids = ids.clone();
        let shape_select = pert_ui::Select::new(ui, shape_signal.clone(), shape_choices)?
            .on_change(move |_, selected| {
                let Some(shape) = *selected else {
                    return Ok(());
                };
                if !shape_form.save(|s| {
                    articulation_edits(s, pattern, &shape_ids, |draft| {
                        let expr = ensure_expression(draft);
                        let vib = match expr.vibrato.as_mut() {
                            Some(existing) => existing,
                            None => expr.vibrato.insert(default_vibrato()?),
                        };
                        vib.shape = shape;
                        Ok(())
                    })
                })? {
                    shape_signal.set(shape_initial)?;
                }
                Ok(())
            });
        rows.push(Property::new(
            "shape",
            "Waveform",
            shape_select.key("music-shape"),
        ));

        let rate_initial = common(notes, |n| {
            n.expression
                .as_ref()
                .and_then(|e| e.vibrato.as_ref())
                .map_or_else(|| "—".into(), |v| v.rate.as_hertz().as_f32().to_string())
        });
        let rate_ids = ids.clone();
        rows.push(
            self.text(ui, "rate", "Rate (Hz)", rate_initial, move |s, value| {
                let rate = parse_vibrato_rate(value)?;
                articulation_edits(s, pattern, &rate_ids, |draft| {
                    let expr = ensure_expression(draft);
                    let vib = match expr.vibrato.as_mut() {
                        Some(existing) => existing,
                        None => expr.vibrato.insert(default_vibrato()?),
                    };
                    vib.rate = rate;
                    Ok(())
                })
            }),
        );

        let depth_initial = common(notes, |n| {
            n.expression
                .as_ref()
                .and_then(|e| e.vibrato.as_ref())
                .map_or_else(
                    || "—".into(),
                    |v| v.depth.as_semitones().as_f32().to_string(),
                )
        });
        let depth_ids = ids.clone();
        rows.push(
            self.text(ui, "depth", "Depth (st)", depth_initial, move |s, value| {
                let depth = parse_vibrato_depth(value)?;
                articulation_edits(s, pattern, &depth_ids, |draft| {
                    let expr = ensure_expression(draft);
                    let vib = match expr.vibrato.as_mut() {
                        Some(existing) => existing,
                        None => expr.vibrato.insert(default_vibrato()?),
                    };
                    vib.depth = depth;
                    Ok(())
                })
            }),
        );

        let delay_initial = common(notes, |n| {
            n.expression
                .as_ref()
                .and_then(|e| e.vibrato.as_ref())
                .map_or_else(
                    || "—".into(),
                    |v| v.delay.as_milliseconds().as_f32().to_string(),
                )
        });
        let delay_ids = ids.clone();
        rows.push(self.text(
            ui,
            "delay",
            "Fade-in (ms)",
            delay_initial,
            move |s, value| {
                let delay = parse_note_time_ms(value, MAX_VIBRATO_FADE_SECONDS)?;
                articulation_edits(s, pattern, &delay_ids, |draft| {
                    let expr = ensure_expression(draft);
                    let vib = match expr.vibrato.as_mut() {
                        Some(existing) => existing,
                        None => expr.vibrato.insert(default_vibrato()?),
                    };
                    vib.delay = delay;
                    Ok(())
                })
            },
        ));
        Ok(())
    }
}

fn convert_glide_mode(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    draft: &mut NoteDraft,
    mode: GlideMode,
) -> Result<(), Error> {
    let target_pitch = draft.pitch;
    let glide = match draft.glide.as_mut() {
        Some(existing) => existing,
        None => draft.glide.insert(default_glide()?),
    };
    match (mode, &glide.from) {
        (GlideMode::Semitones, GlideFrom::Semitones(_))
        | (GlideMode::Pitch, GlideFrom::Pitch(_)) => {}
        (GlideMode::Semitones, GlideFrom::Pitch(src)) => {
            let diff = f32::from(src.as_u8()) - f32::from(target_pitch.as_u8());
            if diff.abs() > MAX_GLIDE_SEMITONES {
                return Err(format!(
                    "Glide offset must be between -{MAX_GLIDE_SEMITONES} and {MAX_GLIDE_SEMITONES} st"
                )
                .into());
            }
            glide.from = GlideFrom::Semitones(PitchOffset::try_from(Semitones::new(diff)?)?);
        }
        (GlideMode::Pitch, GlideFrom::Semitones(offset)) => {
            let midi = transpose_midi(target_pitch, offset.as_semitones())
                .ok_or("Converted glide source pitch is outside MIDI 0–127")?;
            validate_glide_pitch_source(snapshot, pattern, target_pitch, midi)?;
            glide.from = GlideFrom::Pitch(midi);
        }
    }
    Ok(())
}

fn readonly_expression_rows(notes: &[&Note]) -> [Property; 5] {
    [
        info(
            "accent",
            "Accent",
            common(notes, |n| {
                n.expression
                    .as_ref()
                    .and_then(|e| e.accent)
                    .map_or_else(|| "None".into(), |g| g.as_gain().as_f32().to_string())
            }),
        ),
        info(
            "gate",
            "Gate",
            common(notes, |n| {
                n.expression
                    .as_ref()
                    .and_then(|e| e.gate)
                    .map_or_else(|| "None".into(), |g| g.as_normalized().as_f32().to_string())
            }),
        ),
        info(
            "ghost",
            "Ghost",
            common(notes, |n| {
                n.expression.as_ref().is_some_and(|e| e.ghost).to_string()
            }),
        ),
        info(
            "chance",
            "Probability",
            common(notes, |n| {
                n.expression
                    .as_ref()
                    .and_then(|e| e.probability)
                    .map_or_else(|| "None".into(), |g| g.as_normalized().as_f32().to_string())
            }),
        ),
        info(
            "graph",
            "Note graph",
            common(notes, |n| {
                n.note_graph
                    .map_or_else(|| "None".into(), |g| g.as_u64().to_string())
            }),
        ),
    ]
}

fn ornament(notes: &[&Note]) -> Vec<Element> {
    let rows = [
        ("count", "Hits"),
        ("spacing", "Spacing (ticks)"),
        ("curve", "Spacing curve"),
        ("dynamics", "Dynamics"),
        ("placement", "Placement"),
        ("offset", "Pitch offset"),
        ("gate", "Grace gate"),
    ]
    .map(|(key, label)| {
        info(
            key,
            label,
            common(notes, |n| {
                n.ornament.as_ref().map_or_else(
                    || "None".into(),
                    |o| match key {
                        "count" => o.count.as_u32().to_string(),
                        "spacing" => o.spacing.as_u64().to_string(),
                        "curve" => format!("{:?}", o.spacing_curve),
                        "dynamics" => format!("{:?}", o.dynamics),
                        "placement" => format!("{:?}", o.placement),
                        "offset" => format!("{} st", o.pitch_offset.as_semitones().as_f32()),
                        _ => o.grace_gate.as_normalized().as_f32().to_string(),
                    },
                )
            }),
        )
    });
    vec![
        Label::new("Read only · Pattern preview requires plain notes.").key("support"),
        grid(rows),
    ]
}
