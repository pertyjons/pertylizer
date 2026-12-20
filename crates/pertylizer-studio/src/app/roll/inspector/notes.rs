use super::super::properties::{Field, NoteValue};
use super::*;
use synth_project_v2::{
    automation::SongTick,
    notes::{GlideFrom, Note},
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

pub(super) fn parse_note(text: &str) -> Result<NoteValue, Error> {
    let name = text.trim().replace('#', "♯");
    (0..=127u8)
        .filter_map(|v| MidiNote::new(v).ok())
        .find(|n| note_name(*n).eq_ignore_ascii_case(&name))
        .map(NoteValue::Pitch)
        .ok_or_else(|| "Enter a note such as C4 or F#3".into())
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
            page("expression", "Expression", expression(&notes)),
            page("ornament", "Ornament", ornament(&notes)),
        ]);
        Ok(titled(
            title,
            tabs.key("music-tabs"),
            format!("note-inspector-{}-{}", id.as_u64(), first.id.as_u64()),
        ))
    }
}

fn expression(notes: &[&Note]) -> Vec<Element> {
    let mut rows = vec![
        info(
            "legato",
            "Legato",
            common(notes, |n| if n.legato { "On" } else { "Off" }.into()),
        ),
        info(
            "glide",
            "Glide from",
            common(notes, |n| {
                n.glide.as_ref().map_or_else(
                    || "Off".into(),
                    |g| match g.from {
                        GlideFrom::Pitch(p) => note_name(p),
                        GlideFrom::Semitones(st) => format!("{} st", st.as_semitones().as_f32()),
                    },
                )
            }),
        ),
        info(
            "time",
            "Glide time",
            common(notes, |n| {
                n.glide.as_ref().map_or_else(
                    || "None".into(),
                    |g| format!("{} ms", g.time.as_milliseconds().as_f32()),
                )
            }),
        ),
        info(
            "curve",
            "Interpolation",
            common(notes, |n| {
                n.glide
                    .as_ref()
                    .map_or_else(|| "None".into(), |g| format!("{:?}", g.interpolation))
            }),
        ),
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
    ];
    for (key, label) in [
        ("shape", "Vibrato"),
        ("rate", "Rate"),
        ("depth", "Depth"),
        ("delay", "Delay"),
    ] {
        rows.push(info(
            key,
            label,
            common(notes, |n| {
                n.expression
                    .as_ref()
                    .and_then(|e| e.vibrato.as_ref())
                    .map_or_else(
                        || "None".into(),
                        |v| match key {
                            "shape" => format!("{:?}", v.shape),
                            "rate" => format!("{} Hz", v.rate.as_hertz().as_f32()),
                            "depth" => format!("{} st", v.depth.as_semitones().as_f32()),
                            _ => format!("{} ms", v.delay.as_milliseconds().as_f32()),
                        },
                    )
            }),
        ));
    }
    vec![
        Label::new(
            "Read only · Per-note legato, glide and vibrato are unavailable in native playback.",
        )
        .key("support"),
        grid(rows),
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
