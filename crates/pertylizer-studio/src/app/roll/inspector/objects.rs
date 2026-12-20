use super::*;
use synth_core_v2::{Gain, Semitones};
use synth_project_v2::{
    authoring::operations::{PatternProperties, TrackEdit},
    automation::SongTick,
    document::{InstrumentTrack, ProjectCandidate, Track},
    patterns::{ClipLength, Pattern},
    timeline::{LoopMode, PatternPlacement, Placement},
    values::{LinearGain, Pan},
};

fn pattern(data: &ProjectCandidate, id: PatternId) -> Result<&Pattern, Error> {
    data.patterns
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "Pattern removed".into())
}
pub(super) fn track(data: &ProjectCandidate, id: TrackId) -> Result<&InstrumentTrack, Error> {
    data.tracks
        .iter()
        .find_map(|t| match t {
            Track::Instrument(i) if i.id == id => Some(i),
            _ => None,
        })
        .ok_or_else(|| "Instrument track unavailable".into())
}
pub(super) fn clips(data: &ProjectCandidate) -> impl Iterator<Item = &PatternPlacement> {
    data.placements.iter().filter_map(|p| match p {
        Placement::Pattern(p) => Some(p),
        _ => None,
    })
}
fn clip(data: &ProjectCandidate, id: PlacementId) -> Result<&PatternPlacement, Error> {
    clips(data)
        .find(|c| c.id == id)
        .ok_or_else(|| "Clip removed".into())
}
fn span(data: &ProjectCandidate, p: &PatternPlacement) -> Result<TickSpan, Error> {
    Ok(p.length_override
        .unwrap_or(TickSpan::new(pattern(data, p.pattern)?.length.as_u64())))
}
fn check_space(
    data: &ProjectCandidate,
    p: &PatternPlacement,
    length: TickSpan,
) -> Result<(), Error> {
    if length.as_u64() == 0 {
        return Err("Clip length must be positive. Enter Auto to use the pattern length".into());
    }
    let end = p
        .start
        .as_u64()
        .checked_add(length.as_u64())
        .ok_or("Clip extends past song range")?;
    for other in
        clips(data).filter(|c| c.track == p.track && c.id != p.id && c.start.as_u64() < end)
    {
        if p.start == other.start
            || p.start.as_u64()
                < other
                    .start
                    .as_u64()
                    .saturating_add(span(data, other)?.as_u64())
        {
            return Err("Destination occupied".into());
        }
    }
    Ok(())
}
fn pattern_edit(
    s: &ProjectSnapshot,
    id: PatternId,
    change: impl FnOnce(&mut PatternProperties) -> Result<(), Error>,
) -> Edits {
    let data = s.document().data();
    let p = pattern(data, id)?;
    let mut properties = PatternProperties {
        name: p.name.clone(),
        description: p.description.clone(),
        length: p.length,
        note_graph: p.note_graph,
    };
    change(&mut properties)?;
    if properties.length != p.length {
        let length = properties.length.as_u64();
        if length > 4096 * phrase::BAR.as_u64()
            || p.notes.iter().any(|n| {
                n.start
                    .as_u64()
                    .saturating_add(n.duration.map_or(1, TickSpan::as_u64))
                    > length
            })
        {
            return Err("Keep notes inside the pattern and length within 4096 bars".into());
        }
        for c in clips(data).filter(|c| c.pattern == id && c.length_override.is_none()) {
            check_space(data, c, TickSpan::new(length))?;
        }
    }
    Ok(vec![Op::Musical(MusicalEdit::SetPatternProperties {
        pattern: PatternTarget::Existing(id),
        properties,
    })])
}

fn clip_edit(
    s: &ProjectSnapshot,
    id: PlacementId,
    change: impl FnOnce(&mut PatternPlacement) -> Result<(), Error>,
) -> Edits {
    let data = s.document().data();
    let old = clip(data, id)?;
    let mut p = old.clone();
    change(&mut p)?;
    if p.start != old.start || p.length_override != old.length_override || p.track != old.track {
        if !crate::app::arrangement::regular_meter(s) || track(data, p.track)?.instrument.is_none()
        {
            return Err("Choose a bound track in a 4/4 project".into());
        }
        check_space(data, &p, span(data, &p)?)?;
    }
    Ok(vec![crate::app::arrangement::replace(&p)])
}

impl Form {
    fn usage(&self, data: &ProjectCandidate, id: PatternId) -> Vec<Element> {
        let mut rows = Vec::new();
        for p in clips(data).filter(|p| p.pattern == id) {
            let pid = p.id;
            let name = track(data, p.track).map_or_else(
                |_| format!("Track {}", p.track.as_u64()),
                |t| t.metadata.name.clone(),
            );
            let form = self.clone();
            rows.push(
                Button::new(format!("{name} · tick {}", p.start.as_u64()), move |_| {
                    if form.objects.select(Object::Placement(pid))?.is_none() {
                        return form.message.set("Clip removed".into());
                    }
                    form.inspector.clip(pid)
                })
                .key(format!("placement-{}", pid.as_u64())),
            );
        }
        if rows.is_empty() {
            rows.push(Label::new("Unused pattern").key("unused"));
        }
        rows
    }

    pub(super) fn pattern(
        &self,
        ui: &impl StateOwner,
        s: &ProjectSnapshot,
        id: PatternId,
    ) -> Result<Element, Error> {
        let data = s.document().data();
        let p = pattern(data, id)?;
        let general = grid([
            self.text(ui, "pattern-name", "Name", p.name.clone(), move |s, v| {
                pattern_edit(s, id, |p| {
                    p.name = v.to_owned();
                    Ok(())
                })
            }),
            self.text(
                ui,
                "description",
                "Description",
                p.description.clone(),
                move |s, v| {
                    pattern_edit(s, id, |p| {
                        p.description = v.to_owned();
                        Ok(())
                    })
                },
            ),
            self.text(
                ui,
                "pattern-length",
                "Length (ticks)",
                p.length.as_u64().to_string(),
                move |s, v| {
                    pattern_edit(s, id, |p| {
                        p.length = ClipLength::try_from(v.trim().parse::<u64>()?)?;
                        Ok(())
                    })
                },
            ),
            info("count", "Notes", p.notes.len()),
            info(
                "range",
                "Pitch range",
                p.notes
                    .iter()
                    .map(|n| n.pitch)
                    .fold(None, |r: Option<(MidiNote, MidiNote)>, v| {
                        Some(r.map_or((v, v), |(a, b)| (a.min(v), b.max(v))))
                    })
                    .map_or_else(
                        || "—".into(),
                        |(a, b)| format!("{} – {}", note_name(a), note_name(b)),
                    ),
            ),
            info(
                "uses",
                "Placements",
                clips(data).filter(|c| c.pattern == id).count(),
            ),
            info(
                "graph",
                "Note graph",
                p.note_graph
                    .map_or_else(|| "None".into(), |g| g.as_u64().to_string()),
            ),
            info("slots", "Node slots", p.node_slots.len()),
            info("automation", "Automation lanes", p.automation.len()),
        ]);
        let mut notes = Vec::new();
        let by_id: std::collections::BTreeMap<_, _> = p.notes.iter().map(|n| (n.id, n)).collect();
        for note in &p.note_order {
            let n = by_id.get(note).ok_or("Missing ordered note")?;
            let inspector = self.inspector.clone();
            let key = *note;
            notes.push(
                Button::new(
                    format!("{} · tick {}", note_name(n.pitch), n.start.as_u64()),
                    move |_| inspector.notes(id, &BTreeSet::from([key])),
                )
                .key(format!("inspect-note-{}", note.as_u64())),
            );
        }
        if notes.is_empty() {
            notes.push(Label::new("No notes").key("empty"));
        }
        let tabs = Tabs::new([
            page("general", "General", vec![general]),
            page("notes", "Notes", notes),
            page("usage", "Usage", self.usage(data, id)),
        ]);
        Ok(titled(
            format!("Pattern · {}", p.name),
            tabs.key("music-tabs"),
            format!("pattern-inspector-{}", id.as_u64()),
        ))
    }

    pub(super) fn clip(
        &self,
        ui: &impl StateOwner,
        s: &ProjectSnapshot,
        id: PlacementId,
    ) -> Result<Element, Error> {
        let data = s.document().data();
        let p = clip(data, id)?;
        let source = p.pattern;
        let name = pattern(data, source)?.name.clone();
        let form = self.clone();
        let initial = p.track;
        let choice = ui.signal(initial);
        let selector = pert_ui::Select::new(
            ui,
            choice.clone(),
            data.tracks.iter().filter_map(|t| match t {
                Track::Instrument(t) if t.instrument.is_some() => {
                    Some(pert_ui::Choice::new(t.id, t.metadata.name.clone()))
                }
                _ => None,
            }),
        )?
        .on_change(move |_, v| {
            if !form.save(|s| {
                clip_edit(s, id, |p| {
                    p.track = *v;
                    Ok(())
                })
            })? {
                choice.set(initial)?;
            }
            Ok(())
        });
        let form = self.clone();
        let general = grid([
            Property::new(
                "source",
                "Pattern",
                Button::new(name.clone(), move |_| {
                    if form.objects.select(Object::Pattern(source))?.is_none() {
                        return form.message.set("Pattern removed".into());
                    }
                    form.inspector.pattern(source)
                })
                .key("music-source"),
            ),
            Property::new("track", "Track", selector.key("music-track")),
            self.text(
                ui,
                "clip-start",
                "Start (ticks)",
                p.start.as_u64().to_string(),
                move |s, v| {
                    clip_edit(s, id, |p| {
                        p.start = SongTick::new(v.trim().parse()?);
                        Ok(())
                    })
                },
            ),
            self.text(
                ui,
                "clip-length",
                "Length (ticks)",
                p.length_override
                    .map_or_else(|| "Auto".into(), |t| t.as_u64().to_string()),
                move |s, v| {
                    clip_edit(s, id, |p| {
                        p.length_override = if v.trim().eq_ignore_ascii_case("auto") {
                            None
                        } else {
                            Some(TickSpan::new(v.trim().parse()?))
                        };
                        Ok(())
                    })
                },
            ),
            info("effective", "Effective ticks", span(data, p)?.as_u64()),
        ]);
        let playback = grid([
            self.toggle(
                ui,
                "repeat",
                "Repeat",
                p.loop_mode == LoopMode::Repeat,
                move |s, v| {
                    clip_edit(s, id, |p| {
                        p.loop_mode = if v { LoopMode::Repeat } else { LoopMode::Clip };
                        Ok(())
                    })
                },
            ),
            self.text(
                ui,
                "transpose",
                "Transpose (st)",
                p.transpose.as_semitones().as_f32().to_string(),
                move |s, v| {
                    clip_edit(s, id, |p| {
                        p.transpose = Semitones::new(v.trim().parse()?)?.try_into()?;
                        Ok(())
                    })
                },
            ),
            self.text(
                ui,
                "gain",
                "Linear gain",
                p.gain.as_gain().as_f32().to_string(),
                move |s, v| {
                    clip_edit(s, id, |p| {
                        p.gain = LinearGain::try_from(Gain::new(v.trim().parse()?)?)?;
                        Ok(())
                    })
                },
            ),
        ]);
        let mut links = vec![
            Label::new(format!("{} node bindings", p.node_bindings.len())).key("bindings"),
            Label::new("Make unique unavailable · use Independent copy when placing a new clip.")
                .key("unique"),
        ];
        links.extend(self.usage(data, source));
        let tabs = Tabs::new([
            page("general", "General", vec![general]),
            page("playback", "Playback", vec![playback]),
            page("links", "References", links),
        ]);
        Ok(titled(
            format!("Clip · {name}"),
            tabs.key("music-tabs"),
            format!("clip-inspector-{}", id.as_u64()),
        ))
    }

    pub(super) fn track(
        &self,
        ui: &impl StateOwner,
        s: &ProjectSnapshot,
        id: TrackId,
    ) -> Result<Element, Error> {
        let data = s.document().data();
        let t = track(data, id)?;
        let form = self.clone();
        let initial = t.instrument;
        let choice = ui.signal(initial);
        let selector = pert_ui::Select::new(
            ui,
            choice.clone(),
            data.instruments
                .iter()
                .map(|i| pert_ui::Choice::new(Some(i.id), i.name.clone())),
        )?
        .on_change(move |_, v| {
            if !form.save(|_| {
                Ok(vec![Op::Track(TrackEdit::BindInstrument {
                    track: id,
                    instrument: *v,
                })])
            })? {
                choice.set(initial)?;
            }
            Ok(())
        });
        let [r, g, b, a] = t.metadata.color.as_rgba();
        let initial = pert_ui::Color::from_srgb8(r, g, b, a);
        let color = ui.signal(initial);
        let form = self.clone();
        let picker = pert_ui::ColorPicker::new(color.clone())
            .name("Track color")
            .on_change(move |_, v| {
                if !form.save(|s| {
                    let mut metadata = track(s.document().data(), id)?.metadata.clone();
                    metadata.color = synth_project_v2::values::ProjectColor::new(v.to_srgb8());
                    Ok(vec![Op::Track(TrackEdit::SetMetadata {
                        track: id,
                        metadata,
                    })])
                })? {
                    color.set(initial)?;
                }
                Ok(())
            });
        let general = grid([
            self.text(
                ui,
                "track-name",
                "Name",
                t.metadata.name.clone(),
                move |s, v| {
                    let mut metadata = track(s.document().data(), id)?.metadata.clone();
                    metadata.name = v.to_owned();
                    Ok(vec![Op::Track(TrackEdit::SetMetadata {
                        track: id,
                        metadata,
                    })])
                },
            ),
            self.text(
                ui,
                "description",
                "Description",
                t.metadata.description.clone(),
                move |s, v| {
                    let mut metadata = track(s.document().data(), id)?.metadata.clone();
                    metadata.description = v.to_owned();
                    Ok(vec![Op::Track(TrackEdit::SetMetadata {
                        track: id,
                        metadata,
                    })])
                },
            ),
            Property::new("instrument", "Instrument", selector.key("music-instrument")),
            Property::new("color", "Color", picker.key("music-color")),
        ]);
        let mix = grid([
            self.text(
                ui,
                "volume",
                "Volume (0–1)",
                t.mix.volume.as_normalized().as_f32().to_string(),
                move |s, v| {
                    let mut mix = track(s.document().data(), id)?.mix.clone();
                    mix.volume = UnitValue::try_from(v.trim().parse::<f32>()?)?;
                    Ok(vec![Op::Track(TrackEdit::SetMix { track: id, mix })])
                },
            ),
            self.text(
                ui,
                "pan",
                "Pan (−1 to 1)",
                t.mix.pan.as_f32().to_string(),
                move |s, v| {
                    let mut mix = track(s.document().data(), id)?.mix.clone();
                    mix.pan = Pan::try_from(v.trim().parse::<f32>()?)?;
                    Ok(vec![Op::Track(TrackEdit::SetMix { track: id, mix })])
                },
            ),
            self.toggle(ui, "mute", "Mute", t.mix.mute, move |s, v| {
                let mut mix = track(s.document().data(), id)?.mix.clone();
                mix.mute = v;
                Ok(vec![Op::Track(TrackEdit::SetMix { track: id, mix })])
            }),
        ]);
        let mut routing = vec![
            Label::new(format!(
                "{} sends · {} automation lanes",
                t.sends.len(),
                t.automation.len()
            ))
            .key("routing-summary"),
        ];
        for send in &t.sends {
            let target = send.target;
            let mut rows = vec![info("bus", "Bus", target.as_u64())];
            rows.push(self.text(
                ui,
                "level",
                "Level (0–1)",
                send.level.as_normalized().as_f32().to_string(),
                move |s, v| {
                    let mut sends = track(s.document().data(), id)?.sends.clone();
                    let send = sends
                        .iter_mut()
                        .find(|send| send.target == target)
                        .ok_or("Send removed")?;
                    send.level = UnitValue::try_from(v.trim().parse::<f32>()?)?;
                    Ok(vec![Op::Track(TrackEdit::SetSends { track: id, sends })])
                },
            ));
            for (key, label, initial) in [
                ("enabled", "Enabled", send.enabled),
                ("pre", "Pre-fader", send.pre_fader),
            ] {
                rows.push(self.toggle(ui, key, label, initial, move |s, v| {
                    let mut sends = track(s.document().data(), id)?.sends.clone();
                    let send = sends
                        .iter_mut()
                        .find(|send| send.target == target)
                        .ok_or("Send removed")?;
                    if key == "enabled" {
                        send.enabled = v;
                    } else {
                        send.pre_fader = v;
                    }
                    Ok(vec![Op::Track(TrackEdit::SetSends { track: id, sends })])
                }));
            }
            routing.push(PropertyGrid::new(rows).key(format!("send-{}", target.as_u64())));
        }
        let tabs = Tabs::new([
            page("general", "General", vec![general]),
            page("mix", "Mix", vec![mix]),
            page("routing", "Routing", routing),
        ]);
        Ok(titled(
            format!("Track · {}", t.metadata.name),
            tabs.key("music-tabs"),
            format!("track-inspector-{}", id.as_u64()),
        ))
    }
}
