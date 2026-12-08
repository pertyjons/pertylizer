use super::note_pool::TimelineGraphBindings;
use super::source::{Entry, Fields, field, read, required};
use super::*;
use LegacyTimelineDisposition::{InterpretedV1, RemappedIdentity, Retained};
use synth_project_v2::{
    automation::SongTick,
    document::ProjectCandidate,
    editor::{NoteLaneIntent, VoiceLaneIndex},
    notes::{self, ClipTick, NoteVelocity, TickSpan},
    patterns::{ClipLength, Pattern},
    sampling::UnitValue,
    timeline::{LoopMode, PatternPlacement, Placement},
    values::{LinearGain, Transpose},
};
fn record<T: Serialize>(
    rows: &mut Vec<LegacyTimelineFieldResolution>,
    path: &str,
    raw: Option<&str>,
    projected: &T,
    disposition: LegacyTimelineDisposition,
) -> TimelineResult<()> {
    rows.push(LegacyTimelineFieldResolution {
        field: path.to_owned(),
        raw: raw.map(str::to_owned),
        projected: serde_json::to_string(projected).map_err(|e| invalid(path, e.to_string()))?,
        disposition: if raw.is_none() {
            LegacyTimelineDisposition::Defaulted
        } else {
            disposition
        },
    });
    Ok(())
}
fn value<T: serde::de::DeserializeOwned + Serialize>(
    f: &Fields,
    key: &str,
    default: &str,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<T> {
    let path = format!("{path}.{key}");
    let raw = field(f, key);
    let v = crate::legacy_json::parse_legacy_value(raw.unwrap_or(default))
        .map_err(|e| invalid(&path, e.to_string()))?;
    record(rows, &path, raw, &v, Retained)?;
    Ok(v)
}
fn unit(raw: &str, path: &str) -> TimelineResult<UnitValue> {
    let scalar =
        crate::legacy_json::parse_legacy_scalar(raw).map_err(|e| invalid(path, e.to_string()))?;
    UnitValue::try_from(synth_core::NormalizedValue::new(scalar).as_f32())
        .map_err(|e| invalid(path, e.to_string()))
}
fn unit_field(
    f: &Fields,
    key: &str,
    default: &str,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<UnitValue> {
    let raw = field(f, key);
    let path = format!("{path}.{key}");
    let v = unit(raw.unwrap_or(default), &path)?;
    record(rows, &path, raw, &v, InterpretedV1)?;
    Ok(v)
}
fn enum_field<T: serde::de::DeserializeOwned + Serialize>(
    f: &Fields,
    key: &str,
    default: &str,
    path: &str,
    pairs: &[(&str, &str)],
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<T> {
    let raw = field(f, key);
    let path = format!("{path}.{key}");
    let token: String = read(raw.unwrap_or(default), &path)?;
    let mapped = pairs
        .iter()
        .find(|(a, _)| *a == token)
        .ok_or_else(|| invalid(&path, "unknown source variant"))?
        .1;
    let v = read(&format!("\"{mapped}\""), &path)?;
    record(rows, &path, raw, &v, InterpretedV1)?;
    Ok(v)
}
fn present(raw: Option<&str>) -> Option<&str> {
    raw.filter(|v| v.trim() != "null")
}
fn glide(
    raw: &str,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<notes::NoteGlide> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    enum From {
        Semitones(Box<RawValue>),
        Pitch(synth_core::MidiNote),
    }
    let f = source::glide(raw, path)?;
    let from = match read::<From>(required(&f, "from", path)?, &format!("{path}.from"))? {
        From::Semitones(v) => notes::GlideFrom::Semitones(
            crate::legacy_json::parse_legacy_value(v.get())
                .map_err(|e| invalid(format!("{path}.from"), e.to_string()))?,
        ),
        From::Pitch(v) => notes::GlideFrom::Pitch(
            synth_core_v2::MidiNote::new(v.as_u8())
                .map_err(|e| invalid(format!("{path}.from"), e.to_string()))?,
        ),
    };
    record(
        rows,
        &format!("{path}.from"),
        field(&f, "from"),
        &from,
        InterpretedV1,
    )?;
    Ok(notes::NoteGlide {
        from,
        time: value(&f, "time", "null", path, rows)?,
        interpolation: enum_field(
            &f,
            "interp",
            "null",
            path,
            &[("Continuous", "continuous"), ("Stepped", "stepped")],
            rows,
        )?,
    })
}
fn vibrato(
    raw: &str,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<notes::Vibrato> {
    let f = source::vibrato(raw, path)?;
    Ok(notes::Vibrato {
        depth: value(&f, "depth", "null", path, rows)?,
        rate: value(&f, "rate", "null", path, rows)?,
        delay: value(&f, "delay", "null", path, rows)?,
        shape: enum_field(
            &f,
            "shape",
            "null",
            path,
            &[
                ("Sine", "sine"),
                ("Triangle", "triangle"),
                ("Square", "square"),
                ("Saw", "saw"),
            ],
            rows,
        )?,
    })
}
fn expression(
    raw: &str,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<Option<notes::NoteExpression>> {
    let f = source::expression(raw, path)?;
    let vib = present(field(&f, "vibrato"))
        .map(|v| vibrato(v, &format!("{path}.vibrato"), rows))
        .transpose()?;
    record(
        rows,
        &format!("{path}.vibrato"),
        field(&f, "vibrato"),
        &vib,
        InterpretedV1,
    )?;
    let accent: Option<LinearGain> = value(&f, "accent", "null", path, rows)?;
    let gate = present(field(&f, "gate"))
        .map(|v| unit(v, &format!("{path}.gate")))
        .transpose()?;
    record(
        rows,
        &format!("{path}.gate"),
        field(&f, "gate"),
        &gate,
        InterpretedV1,
    )?;
    let ghost: bool = value(&f, "ghost", "false", path, rows)?;
    let probability = present(field(&f, "probability"))
        .map(|v| unit(v, &format!("{path}.probability")))
        .transpose()?;
    record(
        rows,
        &format!("{path}.probability"),
        field(&f, "probability"),
        &probability,
        InterpretedV1,
    )?;
    if vib.is_none() && accent.is_none() && gate.is_none() && !ghost && probability.is_none() {
        Ok(None)
    } else {
        Ok(Some(notes::NoteExpression {
            vibrato: vib,
            accent,
            gate,
            ghost,
            probability,
        }))
    }
}
fn ornament(
    raw: &str,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<notes::Ornament> {
    let f = source::ornament(raw, path)?;
    let count: u8 = value(&f, "count", "2", path, rows)?;
    let spacing: u32 = value(&f, "spacing", "120", path, rows)?;
    Ok(notes::Ornament {
        count: notes::OrnamentHitCount::new(u32::from(count)),
        spacing: TickSpan::new(u64::from(spacing)),
        spacing_curve: enum_field(
            &f,
            "spacing_curve",
            "\"Even\"",
            path,
            &[
                ("Even", "even"),
                ("Accelerate", "accelerate"),
                ("Decelerate", "decelerate"),
            ],
            rows,
        )?,
        dynamics: enum_field(
            &f,
            "dynamics",
            "\"Flat\"",
            path,
            &[
                ("Flat", "flat"),
                ("Crescendo", "crescendo"),
                ("Decrescendo", "decrescendo"),
            ],
            rows,
        )?,
        placement: enum_field(
            &f,
            "placement",
            "\"LeadIn\"",
            path,
            &[("LeadIn", "lead_in"), ("OnBeat", "on_beat")],
            rows,
        )?,
        pitch_offset: value(&f, "pitch_offset", "0.0", path, rows)?,
        grace_gate: unit_field(&f, "grace_gate", "0.5", path, rows)?,
    })
}
fn note(
    entry: &Entry,
    id: NoteId,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
    bindings: &TimelineGraphBindings,
) -> TimelineResult<(notes::Note, VoiceLaneIndex)> {
    let f = &entry.fields;
    let note_graph = resolve_graph(f, path, bindings, rows)?;
    let _source_track: Option<LegacyTrackKey> = read(
        field(f, "track").unwrap_or("null"),
        &format!("{path}.track"),
    )?;
    record(
        rows,
        &format!("{path}.track"),
        field(f, "track"),
        &Option::<TrackId>::None,
        LegacyTimelineDisposition::RemovedVestigial,
    )?;
    record(
        rows,
        &format!("{path}.id"),
        field(f, "id"),
        &id,
        RemappedIdentity,
    )?;
    let start: u32 = value(f, "start", "null", path, rows)?;
    let duration: Option<u32> = value(f, "duration", "null", path, rows)?;
    let pitch: synth_core::MidiNote = value(f, "pitch", "null", path, rows)?;
    let pitch = synth_core_v2::MidiNote::new(pitch.as_u8())
        .map_err(|e| invalid(format!("{path}.pitch"), e.to_string()))?;
    let velocity = NoteVelocity::new(unit_field(f, "velocity", "null", path, rows)?);
    let legato = value(f, "legato", "false", path, rows)?;
    let glide = present(field(f, "glide"))
        .map(|v| glide(v, &format!("{path}.glide"), rows))
        .transpose()?;
    record(
        rows,
        &format!("{path}.glide"),
        field(f, "glide"),
        &glide,
        InterpretedV1,
    )?;
    let expression = present(field(f, "expression"))
        .map(|v| expression(v, &format!("{path}.expression"), rows))
        .transpose()?
        .flatten();
    let disposition = if present(field(f, "expression")).is_some() && expression.is_none() {
        LegacyTimelineDisposition::NormalizedEmptyExpression
    } else {
        InterpretedV1
    };
    record(
        rows,
        &format!("{path}.expression"),
        field(f, "expression"),
        &expression,
        disposition,
    )?;
    let ornament = present(field(f, "ornament"))
        .map(|v| ornament(v, &format!("{path}.ornament"), rows))
        .transpose()?;
    record(
        rows,
        &format!("{path}.ornament"),
        field(f, "ornament"),
        &ornament,
        InterpretedV1,
    )?;
    let lane: u8 = value(f, "lane", "0", path, rows)?;
    let note = notes::Note {
        id,
        start: ClipTick::new(u64::from(start)),
        duration: duration.map(|d| TickSpan::new(u64::from(d))),
        pitch,
        velocity,
        legato,
        glide,
        expression,
        ornament,
        note_graph,
    };
    note.validate().map_err(|e| invalid(path, e.to_string()))?;
    Ok((note, VoiceLaneIndex::new(lane)))
}
fn graph_value(
    f: &Fields,
    path: &str,
    bindings: &TimelineGraphBindings,
) -> TimelineResult<Option<GraphId>> {
    let raw = field(f, "note_graph");
    let source: Option<u32> = read(raw.unwrap_or("null"), &format!("{path}.note_graph"))?;
    let graph = source
        .map(|key| {
            bindings
                .pool
                .get(&crate::authoring::saved_note_pool::LegacyNoteGraphKey::new(
                    key,
                ))
                .copied()
                .ok_or_else(|| {
                    invalid(
                        format!("{path}.note_graph"),
                        "source Note Grid pool reference is not integrated or is missing",
                    )
                })
        })
        .transpose()?;
    Ok(graph)
}
fn resolve_graph(
    f: &Fields,
    path: &str,
    bindings: &TimelineGraphBindings,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<Option<GraphId>> {
    let graph = graph_value(f, path, bindings)?;
    record(
        rows,
        &format!("{path}.note_graph"),
        field(f, "note_graph"),
        &graph,
        if graph.is_some() {
            RemappedIdentity
        } else {
            Retained
        },
    )?;
    Ok(graph)
}
fn unjoined(
    entry: &source::PatternEntry,
    key: LegacyPatternKey,
    path: &str,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
    bindings: &TimelineGraphBindings,
) -> TimelineResult<Option<GraphId>> {
    let f = &entry.entry.fields;
    source::empty_array(
        field(f, "automation").unwrap_or("[]"),
        &format!("{path}.automation"),
    )?;
    record(
        rows,
        &format!("{path}.automation"),
        field(f, "automation"),
        &Vec::<()>::new(),
        Retained,
    )?;
    let rack = bindings.racks.get(&key).copied();
    if let Some(rack) = rack {
        record(
            rows,
            &format!("{path}.processors"),
            field(f, "processors"),
            &rack,
            InterpretedV1,
        )?;
    } else {
        source::empty_array(
            field(f, "processors").unwrap_or("[]"),
            &format!("{path}.processors"),
        )?;
        record(
            rows,
            &format!("{path}.processors"),
            field(f, "processors"),
            &Vec::<()>::new(),
            Retained,
        )?;
    }
    let pooled = graph_value(f, path, bindings)?;
    let selected = pooled.or(rack);
    record(
        rows,
        &format!("{path}.note_graph"),
        field(f, "note_graph"),
        &selected,
        if pooled.is_some() {
            RemappedIdentity
        } else if rack.is_some() {
            InterpretedV1
        } else {
            Retained
        },
    )?;
    Ok(selected)
}

fn patterns(
    candidate: &mut ProjectCandidate,
    source: &SavedLegacyTimeline,
    batch: &mut synth_project_v2::authoring::AllocationBatch,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
    graph_bindings: &TimelineGraphBindings,
) -> TimelineResult<(Vec<LegacyPatternBinding>, Vec<LegacyNoteBinding>)> {
    let mut map = BTreeMap::new();
    let mut note_map = BTreeMap::new();
    for (key, entry) in source
        .patterns
        .iter()
        .map(|(k, p)| (*k, p))
        .collect::<BTreeMap<_, _>>()
    {
        let id: PatternId = batch.allocate()?;
        let _old = map.insert(key, id);
        for nk in entry
            .notes
            .iter()
            .map(|(k, _)| *k)
            .collect::<std::collections::BTreeSet<_>>()
        {
            let id: NoteId = batch.allocate()?;
            let _old = note_map.insert(
                LegacyScopedNoteKey {
                    pattern: key,
                    note: nk,
                },
                id,
            );
        }
    }
    let mut bindings = Vec::new();
    let mut note_bindings = Vec::new();
    for (index, (key, entry)) in source.patterns.iter().enumerate() {
        let path = format!("patterns[{index}]");
        let note_graph = unjoined(entry, *key, &path, rows, graph_bindings)?;
        let id = *map
            .get(key)
            .ok_or_else(|| invalid(&path, "missing private pattern allocation"))?;
        let f = &entry.entry.fields;
        let name = value(f, "name", "null", &path, rows)?;
        let description = value(f, "description", "\"\"", &path, rows)?;
        let length: u32 = value(f, "length", "null", &path, rows)?;
        let length = ClipLength::try_from(u64::from(length))
            .map_err(|e| invalid(format!("{path}.length"), e.to_string()))?;
        record(
            rows,
            &format!("{path}.id"),
            field(f, "id"),
            &id,
            RemappedIdentity,
        )?;
        record(
            rows,
            &format!("{path}.next_note_id"),
            field(f, "next_note_id"),
            &"replaced by checked native document allocation authority",
            LegacyTimelineDisposition::ReplacedAllocationAuthority,
        )?;
        let mut notes = Vec::new();
        let mut order = Vec::new();
        for (ni, (nk, n)) in entry.notes.iter().enumerate() {
            let source = LegacyScopedNoteKey {
                pattern: *key,
                note: *nk,
            };
            let id = *note_map
                .get(&source)
                .ok_or_else(|| invalid(&path, "missing private note allocation"))?;
            let (note, lane) = note(n, id, &format!("{path}.notes[{ni}]"), rows, graph_bindings)?;
            notes.push(note);
            order.push(id);
            candidate
                .editor
                .note_lanes
                .push(NoteLaneIntent { note: id, lane });
            note_bindings.push(LegacyNoteBinding {
                source,
                note: id,
                source_index: LegacyTimelineIndex::new(ni),
            });
        }
        record(
            rows,
            &format!("{path}.notes"),
            field(f, "notes"),
            &notes,
            RemappedIdentity,
        )?;
        candidate.patterns.push(Pattern {
            id,
            name,
            description,
            length,
            notes,
            note_order: order,
            node_slots: Vec::new(),
            automation: Vec::new(),
            note_graph,
        });
        bindings.push(LegacyPatternBinding {
            source: *key,
            pattern: id,
            source_index: LegacyTimelineIndex::new(index),
            source_cursor: entry.cursor,
        });
    }
    Ok((bindings, note_bindings))
}
fn placements(
    candidate: &mut ProjectCandidate,
    source: &SavedLegacyTimeline,
    patterns: &[LegacyPatternBinding],
    tracks: &[LegacyTrackBinding],
    batch: &mut synth_project_v2::authoring::AllocationBatch,
    rows: &mut Vec<LegacyTimelineFieldResolution>,
) -> TimelineResult<Vec<LegacyArrangementBinding>> {
    let mut bindings = Vec::new();
    for (index, entry) in source.placements.iter().enumerate() {
        let path = format!("arrangement[{index}]");
        let f = &entry.fields;
        let pk: LegacyPatternKey = read(required(f, "pattern_id", &path)?, &path)?;
        let tk: LegacyTrackKey = read(required(f, "track_id", &path)?, &path)?;
        let pattern = patterns
            .iter()
            .find(|p| p.source == pk)
            .ok_or_else(|| invalid(format!("{path}.pattern_id"), "undeclared captured pattern"))?
            .pattern;
        let track = tracks
            .iter()
            .find(|t| t.source == tk)
            .ok_or_else(|| invalid(format!("{path}.track_id"), "undeclared imported track"))?
            .track;
        let id = batch.allocate()?;
        record(
            rows,
            &format!("{path}.pattern_id"),
            field(f, "pattern_id"),
            &pattern,
            RemappedIdentity,
        )?;
        record(
            rows,
            &format!("{path}.track_id"),
            field(f, "track_id"),
            &track,
            RemappedIdentity,
        )?;
        let start: SongTick = value(f, "start", "null", &path, rows)?;
        let length: Option<u32> = value(f, "length_override", "null", &path, rows)?;
        let length_override = length.map(|d| TickSpan::new(u64::from(d)));
        let loop_mode: LoopMode = enum_field(
            f,
            "loop_mode",
            "\"repeat\"",
            &path,
            &[("clip", "clip"), ("repeat", "repeat")],
            rows,
        )?;
        let transpose: Transpose = value(f, "transpose", "null", &path, rows)?;
        let gain: LinearGain = value(f, "gain", "null", &path, rows)?;
        candidate
            .placements
            .push(Placement::Pattern(PatternPlacement {
                id,
                pattern,
                track,
                start,
                length_override,
                loop_mode,
                transpose,
                gain,
                node_bindings: Vec::new(),
            }));
        bindings.push(LegacyArrangementBinding {
            source_index: LegacyTimelineIndex::new(index),
            placement: id,
            pattern,
            track,
        });
    }
    Ok(bindings)
}
pub(super) fn append(
    candidate: &mut ProjectCandidate,
    source: SavedLegacyTimeline,
    tracks: &[LegacyTrackBinding],
) -> TimelineResult<LegacyTimelineReport> {
    append_bound(candidate, source, tracks, &TimelineGraphBindings::default())
}
pub(super) fn append_bound(
    candidate: &mut ProjectCandidate,
    source: SavedLegacyTimeline,
    tracks: &[LegacyTrackBinding],
    graph_bindings: &TimelineGraphBindings,
) -> TimelineResult<LegacyTimelineReport> {
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut fields = Vec::new();
    let (patterns, notes) = patterns(candidate, &source, &mut batch, &mut fields, graph_bindings)?;
    let placements = placements(
        candidate,
        &source,
        &patterns,
        tracks,
        &mut batch,
        &mut fields,
    )?;
    candidate.allocation = batch.candidate_snapshot(&authority)?;
    Ok(LegacyTimelineReport {
        source,
        fields,
        patterns,
        notes,
        placements,
    })
}
