use super::source::{Fields, field, read, required};
use super::*;
use synth_project_v2::{
    document::{Author, ProjectMetadata},
    editor::{EditorRowCount, EditorRowGrid, EditorTicksPerRow},
    transport::{
        BeatDenominator, BeatsPerBar, Meter, MeterChange, Section, SectionKind, SectionLength,
        TempoBpm, TempoChange, TempoShape, Transport, TransportLoop,
    },
    values::ProjectColor,
};
fn record<T: Serialize>(
    rows: &mut Vec<LegacySongFieldResolution>,
    path: &str,
    raw: Option<&str>,
    projected: &T,
    disposition: LegacySongFieldDisposition,
) -> SongResult<()> {
    rows.push(LegacySongFieldResolution {
        field: path.to_owned(),
        raw: raw.map(str::to_owned),
        projected: serde_json::to_string(projected).map_err(|e| invalid(path, e.to_string()))?,
        disposition: if raw.is_none() {
            LegacySongFieldDisposition::Defaulted
        } else {
            disposition
        },
    });
    Ok(())
}
fn tempo(raw: &str, path: &str) -> SongResult<TempoBpm> {
    let scalar =
        crate::legacy_json::parse_legacy_scalar(raw).map_err(|e| invalid(path, e.to_string()))?;
    if scalar <= 0.0 {
        return Err(invalid(
            path,
            "nonpositive source tempo's legacy fallback is unqualified for canonical authored tempo",
        ));
    }
    TempoBpm::try_from(f64::from(scalar)).map_err(|e| invalid(path, e.to_string()))
}
fn meter(raw: &str, path: &str, rows: &mut Vec<LegacySongFieldResolution>) -> SongResult<Meter> {
    use LegacySongFieldDisposition::Retained;
    let fields = source::signature(raw, path)?;
    let a: u8 = read(required(&fields, "numerator", path)?, path)?;
    let b: u8 = read(required(&fields, "denominator", path)?, path)?;
    let numerator =
        BeatsPerBar::try_from(u16::from(a)).map_err(|e| invalid(path, e.to_string()))?;
    let denominator =
        BeatDenominator::try_from(u16::from(b)).map_err(|e| invalid(path, e.to_string()))?;
    record(
        rows,
        &format!("{path}.numerator"),
        field(&fields, "numerator"),
        &numerator,
        Retained,
    )?;
    record(
        rows,
        &format!("{path}.denominator"),
        field(&fields, "denominator"),
        &denominator,
        Retained,
    )?;
    Ok(Meter {
        numerator,
        denominator,
    })
}
fn metadata(
    fields: &Fields,
    rows: &mut Vec<LegacySongFieldResolution>,
) -> SongResult<ProjectMetadata> {
    use LegacySongFieldDisposition::Retained;
    let name: String = read(required(fields, "name", "song")?, "name")?;
    record(rows, "name", field(fields, "name"), &name, Retained)?;
    let song_author: String = read(required(fields, "author", "song")?, "author")?;
    record(
        rows,
        "author",
        field(fields, "author"),
        &song_author,
        Retained,
    )?;
    let description: String = read(
        field(fields, "description").unwrap_or("\"\""),
        "description",
    )?;
    record(
        rows,
        "description",
        field(fields, "description"),
        &description,
        Retained,
    )?;
    let raw = field(fields, "project_author");
    let author = match raw {
        None | Some("null") => None,
        Some(text) => {
            let fields = source::credit(text)?;
            let mut member = |key| -> SongResult<String> {
                let value = read(
                    field(&fields, key).unwrap_or("\"\""),
                    &format!("project_author.{key}"),
                )?;
                record(
                    rows,
                    &format!("project_author.{key}"),
                    field(&fields, key),
                    &value,
                    Retained,
                )?;
                Ok(value)
            };
            Some(Author {
                name: member("name")?,
                email: member("email")?,
                website: member("website")?,
                license: member("license")?,
            })
        }
    };
    record(rows, "project_author", raw, &author, Retained)?;
    Ok(ProjectMetadata {
        name,
        description,
        song_author,
        author,
    })
}
pub(super) fn append(
    candidate: &mut ProjectCandidate,
    source: SavedLegacySong,
    interpretation: LegacySongTempoInterpretation,
) -> SongResult<LegacySongImportReport> {
    use LegacySongFieldDisposition::{
        AcceptedPeriodLaw, InterpretedV1, RemappedIdentity, Retained,
    };
    let mut fields = Vec::new();
    let metadata = metadata(&source.fields, &mut fields)?;
    let default_tempo = tempo(
        required(&source.fields, "default_tempo", "song")?,
        "default_tempo",
    )?;
    record(
        &mut fields,
        "default_tempo",
        field(&source.fields, "default_tempo"),
        &default_tempo,
        InterpretedV1,
    )?;
    let default_meter = meter(
        required(&source.fields, "default_time_signature", "song")?,
        "default_time_signature",
        &mut fields,
    )?;
    record(
        &mut fields,
        "default_time_signature",
        field(&source.fields, "default_time_signature"),
        &default_meter,
        Retained,
    )?;
    let mut tempo_changes = Vec::new();
    let mut changed = Vec::new();
    for (index, entry) in source.tempos.iter().enumerate() {
        let path = format!("tempo_changes[{index}]");
        let at: SongTick = read(
            required(&entry.fields, "tick", &path)?,
            &format!("{path}.tick"),
        )?;
        let bpm = tempo(
            required(&entry.fields, "bpm", &path)?,
            &format!("{path}.bpm"),
        )?;
        let ramp: bool = read(
            field(&entry.fields, "ramp").unwrap_or("false"),
            &format!("{path}.ramp"),
        )?;
        let followed = ramp && index + 1 < source.tempos.len();
        if followed && interpretation == LegacySongTempoInterpretation::RequireV1Timing {
            return Err(LegacySongError::TempoLaw {
                index: LegacySongEntryIndex::new(index),
                at,
            });
        }
        if followed {
            let next_entry = source
                .tempos
                .get(index + 1)
                .ok_or_else(|| invalid(&path, "following tempo source absent"))?;
            let next = read(required(&next_entry.fields, "tick", &path)?, &path)?;
            changed.push(LegacySongTempoLawChange {
                source_index: LegacySongEntryIndex::new(index),
                at,
                next,
            });
        }
        let shape = if ramp {
            TempoShape::LinearPeriod
        } else {
            TempoShape::Step
        };
        record(
            &mut fields,
            &format!("{path}.tick"),
            field(&entry.fields, "tick"),
            &at,
            Retained,
        )?;
        record(
            &mut fields,
            &format!("{path}.bpm"),
            field(&entry.fields, "bpm"),
            &bpm,
            InterpretedV1,
        )?;
        record(
            &mut fields,
            &format!("{path}.ramp"),
            field(&entry.fields, "ramp"),
            &shape,
            if followed {
                AcceptedPeriodLaw
            } else {
                Retained
            },
        )?;
        tempo_changes.push(TempoChange { at, bpm, shape });
    }
    let mut meter_changes = Vec::new();
    for (index, entry) in source.meters.iter().enumerate() {
        let path = format!("time_signature_changes[{index}]");
        let at = read(
            required(&entry.fields, "tick", &path)?,
            &format!("{path}.tick"),
        )?;
        let meter = meter(
            required(&entry.fields, "signature", &path)?,
            &format!("{path}.signature"),
            &mut fields,
        )?;
        record(
            &mut fields,
            &format!("{path}.tick"),
            field(&entry.fields, "tick"),
            &at,
            Retained,
        )?;
        record(
            &mut fields,
            &format!("{path}.signature"),
            field(&entry.fields, "signature"),
            &meter,
            Retained,
        )?;
        meter_changes.push(MeterChange { at, meter });
    }
    let raw = field(&source.fields, "row_resolution");
    let grid = source::grid(raw.unwrap_or(r#"{"rows":64,"ticks_per_row":240}"#))?;
    let a: u16 = read(
        required(&grid, "rows", "row_resolution")?,
        "row_resolution.rows",
    )?;
    let b: u16 = read(
        required(&grid, "ticks_per_row", "row_resolution")?,
        "row_resolution.ticks_per_row",
    )?;
    let row_grid = EditorRowGrid {
        rows: EditorRowCount::try_from(u32::from(a))
            .map_err(|e| invalid("row_resolution.rows", e.to_string()))?,
        ticks_per_row: EditorTicksPerRow::try_from(u64::from(b))
            .map_err(|e| invalid("row_resolution.ticks_per_row", e.to_string()))?,
    };
    record(&mut fields, "row_resolution", raw, &row_grid, Retained)?;
    record(
        &mut fields,
        "row_resolution.rows",
        raw.and_then(|_| field(&grid, "rows")),
        &row_grid.rows,
        Retained,
    )?;
    record(
        &mut fields,
        "row_resolution.ticks_per_row",
        raw.and_then(|_| field(&grid, "ticks_per_row")),
        &row_grid.ticks_per_row,
        Retained,
    )?;
    let raw = field(&source.fields, "transport_loop");
    let loop_region = match raw {
        None | Some("null") => None,
        Some(text) => {
            let source = source::loop_region(text)?;
            let start = read(
                required(&source, "start", "transport_loop")?,
                "transport_loop.start",
            )?;
            let end = read(
                required(&source, "end", "transport_loop")?,
                "transport_loop.end",
            )?;
            let enabled = read(
                required(&source, "enabled", "transport_loop")?,
                "transport_loop.enabled",
            )?;
            record(
                &mut fields,
                "transport_loop.start",
                field(&source, "start"),
                &start,
                Retained,
            )?;
            record(
                &mut fields,
                "transport_loop.end",
                field(&source, "end"),
                &end,
                Retained,
            )?;
            record(
                &mut fields,
                "transport_loop.enabled",
                field(&source, "enabled"),
                &enabled,
                Retained,
            )?;
            Some(TransportLoop {
                start,
                end,
                enabled,
            })
        }
    };
    record(&mut fields, "transport_loop", raw, &loop_region, Retained)?;
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut ids = BTreeMap::new();
    let sorted: BTreeMap<_, _> = source
        .sections
        .iter()
        .enumerate()
        .map(|(index, (key, _))| (*key, index))
        .collect();
    for (key, index) in sorted {
        let id = batch.allocate()?;
        let _previous = ids.insert(
            key,
            LegacySectionBinding {
                source: key,
                section: id,
                source_index: LegacySongEntryIndex::new(index),
            },
        );
    }
    let mut sections = candidate.transport.sections.clone();
    let mut bindings = Vec::new();
    for (index, (key, entry)) in source.sections.iter().enumerate() {
        let path = format!("sections[{index}]");
        let binding = *ids
            .get(key)
            .ok_or_else(|| invalid(&path, "planned SectionId absent"))?;
        let name: String = read(
            required(&entry.fields, "name", &path)?,
            &format!("{path}.name"),
        )?;
        let kind: SectionKind = read(
            required(&entry.fields, "kind", &path)?,
            &format!("{path}.kind"),
        )?;
        let start = read(
            required(&entry.fields, "start", &path)?,
            &format!("{path}.start"),
        )?;
        let raw_length: u32 = read(
            required(&entry.fields, "length", &path)?,
            &format!("{path}.length"),
        )?;
        let length = SectionLength::try_from(u64::from(raw_length))
            .map_err(|e| invalid(&path, e.to_string()))?;
        let color_fields = source::color(
            required(&entry.fields, "color", &path)?,
            &format!("{path}.color"),
        )?;
        let red: u8 = read(
            required(&color_fields, "red", &path)?,
            &format!("{path}.color.red"),
        )?;
        let green: u8 = read(
            required(&color_fields, "green", &path)?,
            &format!("{path}.color.green"),
        )?;
        let blue: u8 = read(
            required(&color_fields, "blue", &path)?,
            &format!("{path}.color.blue"),
        )?;
        let color = ProjectColor::new([red, green, blue, 255]);
        record(
            &mut fields,
            &format!("{path}.id"),
            field(&entry.fields, "id"),
            &binding.section,
            RemappedIdentity,
        )?;
        record(
            &mut fields,
            &format!("{path}.name"),
            field(&entry.fields, "name"),
            &name,
            Retained,
        )?;
        record(
            &mut fields,
            &format!("{path}.kind"),
            field(&entry.fields, "kind"),
            &kind,
            Retained,
        )?;
        record(
            &mut fields,
            &format!("{path}.start"),
            field(&entry.fields, "start"),
            &start,
            Retained,
        )?;
        record(
            &mut fields,
            &format!("{path}.length"),
            field(&entry.fields, "length"),
            &length,
            Retained,
        )?;
        record(
            &mut fields,
            &format!("{path}.color"),
            field(&entry.fields, "color"),
            &color,
            InterpretedV1,
        )?;
        for key in ["red", "green", "blue"] {
            let channel: u8 = read(required(&color_fields, key, &path)?, &path)?;
            record(
                &mut fields,
                &format!("{path}.color.{key}"),
                field(&color_fields, key),
                &channel,
                Retained,
            )?;
        }
        sections.push(Section {
            id: binding.section,
            name,
            kind,
            start,
            length,
            color,
        });
        bindings.push(binding);
    }
    let transport = Transport {
        default_tempo,
        tempo_changes,
        meter_changes,
        default_meter,
        loop_region,
        sections,
    };
    transport
        .validate_structure()
        .map_err(|e| invalid("transport", e.to_string()))?;
    record(
        &mut fields,
        "tempo_changes",
        field(&source.fields, "tempo_changes"),
        &transport.tempo_changes,
        if changed.is_empty() {
            InterpretedV1
        } else {
            AcceptedPeriodLaw
        },
    )?;
    record(
        &mut fields,
        "time_signature_changes",
        field(&source.fields, "time_signature_changes"),
        &transport.meter_changes,
        Retained,
    )?;
    record(
        &mut fields,
        "sections",
        field(&source.fields, "sections"),
        &bindings.iter().map(|b| b.section).collect::<Vec<_>>(),
        RemappedIdentity,
    )?;
    candidate.metadata = metadata;
    candidate.transport = transport;
    candidate.editor.row_grid = row_grid;
    candidate.allocation = batch.candidate_snapshot(&authority)?;
    Ok(LegacySongImportReport {
        source,
        fields,
        sections: bindings,
        tempo_changes: changed,
    })
}
