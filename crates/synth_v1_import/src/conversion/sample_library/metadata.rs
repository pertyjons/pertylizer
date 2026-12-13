//! Per-leaf metadata salvage, explicitly distinguished from V1 whole-file decode.
use super::{reporting::*, *};
use crate::conversion::{
    report::{DiagnosticNumber, Normalization, NumericEvidence},
    source::CapturedMember,
};
use serde_json::value::RawValue;
use synth_core::MidiNote;
use synth_project_v2::{
    assets::{AssetEncoding, SourceFrameCount},
    identity::PersistentId,
    sampling::{SampleDefaults, SampleFrame, SampleFrameLength, SampleLoop, SampleRegion},
};

const ROOT_FIELDS: &[&str] = &["samples"];
const SAMPLE_FIELDS: &[&str] = &[
    "id",
    "name",
    "sample_rate",
    "channels",
    "frame_count",
    "root_note",
    "loop_region",
    "crop",
];
const CROP_FIELDS: &[&str] = &["start", "end"];
const LOOP_FIELDS: &[&str] = &["start", "end", "crossfade"];
struct Fields<'a> {
    values: std::collections::BTreeMap<String, &'a RawValue>,
    names: &'static [&'static str],
    sequence: bool,
    arity: bool,
}
impl<'a> std::ops::Deref for Fields<'a> {
    type Target = std::collections::BTreeMap<String, &'a RawValue>;
    fn deref(&self) -> &Self::Target {
        &self.values
    }
}
impl Fields<'_> {
    fn path(&self, parent: &JsonPointer, name: &str) -> JsonPointer {
        if !self.sequence {
            return parent.member(name);
        }
        // Missing sequence elements have no object-member absence witness.
        // Attribute their repair to the existing smallest sequence owner.
        if !self.contains_key(name) {
            return parent.clone();
        }
        let index = self
            .names
            .iter()
            .position(|key| *key == name)
            .map_or_else(|| name.to_owned(), |index| index.to_string());
        parent.member(&index)
    }
}
fn record<'a>(text: &'a str, names: &'static [&'static str]) -> Option<Fields<'a>> {
    if text.starts_with('{') {
        Some(Fields {
            values: serde_json::from_str(text).ok()?,
            names,
            sequence: false,
            arity: true,
        })
    } else if text.starts_with('[') {
        let values: Vec<&'a RawValue> = serde_json::from_str(text).ok()?;
        let arity = values.len() == names.len();
        let values = values
            .into_iter()
            .enumerate()
            .map(|(index, value)| {
                (
                    names
                        .get(index)
                        .map_or_else(|| index.to_string(), |name| (*name).to_owned()),
                    value,
                )
            })
            .collect();
        Some(Fields {
            values,
            names,
            sequence: true,
            arity,
        })
    } else {
        None
    }
}
fn region_fields(text: &str, looping: bool) -> Option<Fields<'_>> {
    record(text, if looping { LOOP_FIELDS } else { CROP_FIELDS })
}
fn integer(text: &str) -> Option<u64> {
    (!text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}
fn optional_valid(fields: &Fields<'_>, name: &str, validate: impl Fn(&str) -> bool) -> bool {
    fields
        .get(name)
        .is_none_or(|v| v.get() == "null" || validate(v.get()))
}
fn region_typed(text: &str, looping: bool) -> bool {
    region_fields(text, looping).is_some_and(|fields| {
        fields.arity
            && ["start", "end"]
                .into_iter()
                .chain(looping.then_some("crossfade"))
                .all(|key| fields.get(key).and_then(|v| integer(v.get())).is_some())
    })
}
fn source_typed(fields: &Fields<'_>) -> bool {
    fields.arity
        && fields.get("id").and_then(|v| integer(v.get())).is_some()
        && fields
            .get("name")
            .is_some_and(|v| serde_json::from_str::<String>(v.get()).is_ok())
        && fields
            .get("sample_rate")
            .and_then(|v| integer(v.get()))
            .is_some_and(|v| u32::try_from(v).is_ok())
        && fields
            .get("channels")
            .and_then(|v| integer(v.get()))
            .is_some_and(|v| u16::try_from(v).is_ok())
        && fields
            .get("frame_count")
            .and_then(|v| integer(v.get()))
            .is_some()
        && optional_valid(fields, "root_note", |v| {
            integer(v).is_some_and(|n| u8::try_from(n).is_ok())
        })
        && optional_valid(fields, "crop", |v| region_typed(v, false))
        && optional_valid(fields, "loop_region", |v| region_typed(v, true))
}
struct Metadata<'a> {
    member: Option<&'a CapturedMember>,
    rows: Vec<(JsonPointer, Fields<'a>)>,
    selected: HashMap<SourceSampleId, usize>,
    typed: bool,
}
fn omit(
    trace: &mut LibraryTrace,
    member: &SourceMemberName,
    path: JsonPointer,
    reason: Omission,
) -> Result<(), LibraryConversionError> {
    trace.rows.push(TraceRow {
        dependency: None,
        anchor_only: false,
        rejected_compound: false,
        coordinate: trace.capture.coordinate(member, path)?,
        target: None,
        disposition: Disposition::Omitted(reason),
    });
    Ok(())
}
fn unknowns(
    trace: &mut LibraryTrace,
    member: &SourceMemberName,
    path: &JsonPointer,
    fields: &Fields<'_>,
    known: &[&str],
) -> Result<(), LibraryConversionError> {
    for key in fields.keys().filter(|key| !known.contains(&key.as_str())) {
        omit(
            trace,
            member,
            fields.path(path, key),
            Omission::UnknownField,
        )?;
    }
    Ok(())
}
fn census<'a>(
    capture: &'a Arc<SourceCapture>,
    trace: &mut LibraryTrace,
    limit: LegacyMetadataEntryCount,
) -> Result<Metadata<'a>, LibraryConversionError> {
    let name = SourceMemberName::parse("metadata.json".into())?;
    let member = capture.member(&name);
    let mut out = Metadata {
        member,
        rows: Vec::new(),
        selected: HashMap::new(),
        typed: true,
    };
    let Some(member) = member else {
        return Ok(out);
    };
    let Some(root) = member
        .value(&JsonPointer::root())
        .and_then(|raw| record(raw, ROOT_FIELDS))
    else {
        omit(trace, &name, JsonPointer::root(), Omission::InvalidValue)?;
        out.typed = false;
        return Ok(out);
    };
    unknowns(trace, &name, &JsonPointer::root(), &root, &["samples"])?;
    out.typed &= root.arity;
    let path = root.path(&JsonPointer::root(), "samples");
    if !root
        .get("samples")
        .is_some_and(|v| v.get().starts_with('['))
    {
        // Missing required containers are attributed to the existing owner.
        omit(
            trace,
            &name,
            if root.contains_key("samples") {
                path
            } else {
                JsonPointer::root()
            },
            Omission::InvalidValue,
        )?;
        out.typed = false;
        return Ok(out);
    }
    if member.value(&path.member("0")).is_none() {
        trace.empty_metadata = Some((trace.capture.coordinate(&name, path.clone())?, out.typed));
    }
    for index in 0usize.. {
        let row_path = path.member(&index.to_string());
        let Some(raw) = member.value(&row_path) else {
            break;
        };
        if index >= limit.get() {
            return Err(LibraryConversionError::Budget);
        }
        let Some(fields) = record(raw, SAMPLE_FIELDS) else {
            omit(trace, &name, row_path, Omission::InvalidValue)?;
            out.typed = false;
            continue;
        };
        out.typed &= source_typed(&fields);
        let id = fields
            .get("id")
            .and_then(|v| integer(v.get()))
            .filter(|v| *v > 0);
        let Some(id) = id else {
            omit(trace, &name, row_path, Omission::InvalidIdentity)?;
            continue;
        };
        if let Some(previous) = out.selected.insert(SourceSampleId::new(id), out.rows.len()) {
            omit(
                trace,
                &name,
                out.rows[previous].0.clone(),
                Omission::SourceShadowed,
            )?;
        }
        out.rows.push((row_path, fields));
    }
    Ok(out)
}
fn row(
    trace: &mut LibraryTrace,
    member: &SourceMemberName,
    path: JsonPointer,
    id: SampleId,
    field: Field,
    disposition: Disposition,
    source: LeafSource,
) -> Result<(), LibraryConversionError> {
    trace.rows.push(TraceRow {
        dependency: None,
        anchor_only: !source.present,
        rejected_compound: source.rejected_compound,
        coordinate: trace.capture.coordinate(member, path)?,
        target: Some((id, field)),
        disposition,
    });
    Ok(())
}
fn normalized(reason: Normalization, policy: &'static str) -> Disposition {
    Disposition::Normalized(reason, policy, None)
}
#[derive(Clone, Copy)]
struct LeafSource {
    typed: bool,
    present: bool,
    rejected_compound: bool,
}
fn leaf(
    trace: &mut LibraryTrace,
    member: &SourceMemberName,
    path: JsonPointer,
    id: SampleId,
    field: Field,
    source: LeafSource,
    disposition: Disposition,
) -> Result<(), LibraryConversionError> {
    if !source.typed {
        row(
            trace,
            member,
            path.clone(),
            id,
            field,
            normalized(Normalization::SourceRepair, "v1_metadata_leaf_salvage_v1"),
            LeafSource {
                rejected_compound: false,
                ..source
            },
        )?;
    }
    let disposition = match disposition {
        Disposition::Exact if !source.typed => return Ok(()),
        Disposition::Normalized(Normalization::SourceDefault, _, _) if !source.typed => {
            normalized(Normalization::NativeDefault, "imported_sample_seed_v1")
        }
        other => other,
    };
    row(trace, member, path, id, field, disposition, source)
}
fn scalar_disposition(valid: bool, present: bool) -> Disposition {
    if valid {
        Disposition::Exact
    } else if present {
        normalized(Normalization::NativeDefault, "imported_sample_seed_v1")
    } else {
        normalized(
            Normalization::SourceDefault,
            "v1_optional_sample_metadata_v1",
        )
    }
}

pub(super) fn convert(
    stage: LibraryWaveStage,
    namespace: ProjectNamespace,
    catalogue: &Catalogue,
    limit: LegacyMetadataEntryCount,
) -> Result<LibraryConversion, LibraryConversionError> {
    let capture = stage.bindings.capture.clone();
    let mut trace = LibraryTrace {
        capture: capture.clone(),
        namespace,
        catalogue: catalogue.source_revision().to_owned(),
        expected: Vec::new(),
        decoded: Vec::new(),
        rows: Vec::new(),
        empty_metadata: None,
        source_records: std::collections::BTreeMap::new(),
    };
    let metadata = census(&capture, &mut trace, limit)?;
    let status = if metadata.member.is_none() {
        SourceMetadataStatus::Absent
    } else if metadata.typed {
        SourceMetadataStatus::Accepted
    } else {
        SourceMetadataStatus::Rejected
    };
    let mut roots = HashMap::new();
    if metadata.typed {
        for (source, index) in &metadata.selected {
            let (_, fields) = metadata
                .rows
                .get(*index)
                .ok_or(LibraryConversionError::DecoderQuote)?;
            let root = fields
                .get("root_note")
                .and_then(|v| integer(v.get()))
                .and_then(|v| u8::try_from(v).ok())
                .map_or(MidiNote::new(60), MidiNote::new);
            roots.insert(*source, root);
        }
    }
    let source_metadata = LibrarySourceMetadata {
        capture: capture.clone(),
        status,
        roots,
    };
    if !metadata.typed {
        trace.rows.push(TraceRow {
            dependency: None,
            anchor_only: false,
            rejected_compound: false,
            coordinate: capture.coordinate(
                &SourceMemberName::parse("metadata.json".into())?,
                JsonPointer::root(),
            )?,
            target: None,
            disposition: Disposition::Unqualified("v1_metadata_table_repair"),
        });
    }
    for omission in stage.omissions {
        trace.rows.push(TraceRow {
            dependency: None,
            anchor_only: false,
            rejected_compound: false,
            coordinate: omission.coordinate,
            target: None,
            disposition: Disposition::Omitted(omission.reason),
        });
    }
    // Selected foreign references to absent/omitted assets are explicit rows;
    // shadowed references were already reported as whole-row omissions.
    let mut selected = metadata.selected.iter().collect::<Vec<_>>();
    selected.sort_by_key(|(source, _)| source.as_u64());
    for (source, index) in selected {
        let kind = match stage.bindings.resolve(&capture, *source)? {
            LibrarySampleResolution::Retained(_) => continue,
            LibrarySampleResolution::Omitted => MetadataDependencyKind::Omitted,
            LibrarySampleResolution::Undeclared => MetadataDependencyKind::Undeclared,
        };
        let coordinate = capture.coordinate(
            &SourceMemberName::parse("metadata.json".into())?,
            metadata.rows[*index].0.clone(),
        )?;
        let dependency = MetadataDependency::new(*source, coordinate.clone(), kind);
        trace.rows.push(TraceRow {
            coordinate,
            target: None,
            disposition: Disposition::Omitted(dependency.reason()),
            anchor_only: false,
            rejected_compound: false,
            dependency: Some(dependency),
        });
    }
    let mut samples = Vec::new();
    for seed in stage.seeds {
        let source = seed.decoded.source_sample();
        let sample = if let Some(index) = metadata.selected.get(&source) {
            let (path, fields) = &metadata.rows[*index];
            let record = capture.coordinate(
                &SourceMemberName::parse("metadata.json".into())?,
                path.clone(),
            )?;
            if trace
                .source_records
                .insert(seed.sample.id(), record)
                .is_some()
            {
                return Err(
                    synth_project_v2::sampling::SamplingError::DuplicateIdentity(
                        seed.sample.id().ordinal(),
                    )
                    .into(),
                );
            }
            let frames = stage
                .assets
                .get(seed.sample.pcm(), AssetEncoding::PcmF32LeV1)?
                .pcm_shape()
                .ok_or(LibraryConversionError::DecoderQuote)?
                .frames();
            apply(
                &seed.sample,
                frames,
                path,
                fields,
                metadata.typed,
                &mut trace,
            )?
        } else {
            constructor(&seed.sample, &metadata, &mut trace)?;
            seed.sample
        };
        trace.decoded.push((sample.id(), seed.decoded));
        trace.expected.push(sample.clone());
        samples.push(sample);
    }
    Ok(LibraryConversion {
        sampling: SamplingData::new(samples, Vec::new())?,
        assets: stage.assets,
        bindings: stage.bindings,
        trace,
        allocation: stage.allocation,
        attempted_pcm: stage.attempted_pcm,
        source_metadata,
    })
}
fn constructor(
    sample: &SampleAsset,
    metadata: &Metadata<'_>,
    trace: &mut LibraryTrace,
) -> Result<(), LibraryConversionError> {
    let member = if metadata.member.is_some() || trace.capture.is_bundle() {
        SourceMemberName::parse("metadata.json".into())?
    } else {
        SourceMemberName::primary()
    };
    for field in [
        Field::Name,
        Field::Description,
        Field::Root,
        Field::Crop,
        Field::Loop,
        Field::Origin,
    ] {
        row(
            trace,
            &member,
            JsonPointer::root(),
            sample.id(),
            field,
            normalized(
                Normalization::SourceDefault,
                "v1_imported_sample_constructor_v1",
            ),
            LeafSource {
                typed: true,
                present: false,
                rejected_compound: false,
            },
        )?;
    }
    Ok(())
}
fn apply(
    seed: &SampleAsset,
    frames: SourceFrameCount,
    path: &JsonPointer,
    fields: &Fields<'_>,
    typed: bool,
    trace: &mut LibraryTrace,
) -> Result<SampleAsset, LibraryConversionError> {
    let member = SourceMemberName::parse("metadata.json".into())?;
    let id = seed.id();
    unknowns(
        trace,
        &member,
        path,
        fields,
        &[
            "id",
            "name",
            "sample_rate",
            "channels",
            "frame_count",
            "root_note",
            "crop",
            "loop_region",
        ],
    )?;
    for key in ["sample_rate", "channels", "frame_count"] {
        if fields.contains_key(key) {
            omit(
                trace,
                &member,
                fields.path(path, key),
                Omission::SourceIgnored,
            )?;
        }
    }
    // Exact records the checked foreign-reference mapping, not numerical
    // equality. Native ordinals come exclusively from the central batch.
    leaf(
        trace,
        &member,
        fields.path(path, "id"),
        id,
        Field::Id,
        LeafSource {
            typed,
            present: true,
            rejected_compound: false,
        },
        Disposition::Exact,
    )?;
    let name = fields
        .get("name")
        .and_then(|v| serde_json::from_str::<String>(v.get()).ok());
    leaf(
        trace,
        &member,
        fields.path(path, "name"),
        id,
        Field::Name,
        LeafSource {
            typed,
            present: fields.contains_key("name"),
            rejected_compound: name.is_none()
                && fields
                    .get("name")
                    .is_some_and(|v| v.get().starts_with(['{', '['])),
        },
        if name.is_some() {
            Disposition::Exact
        } else {
            normalized(Normalization::NativeDefault, "imported_sample_seed_v1")
        },
    )?;
    let root = fields
        .get("root_note")
        .and_then(|v| integer(v.get()))
        .and_then(|v| u8::try_from(v).ok());
    let root_value = root.map(MidiNote::new);
    let valid = fields.get("root_note").is_some_and(|v| v.get() == "null") || root.is_some();
    let disposition = if let Some(raw) = root.filter(|v| *v > 127) {
        Disposition::Normalized(
            Normalization::SourceType,
            "v1_midi_note_constructor_v1",
            Some(NumericEvidence {
                before: DiagnosticNumber::from_binary32(f32::from(raw)),
                after: DiagnosticNumber::from_binary32(127.0),
            }),
        )
    } else {
        scalar_disposition(valid, fields.contains_key("root_note"))
    };
    leaf(
        trace,
        &member,
        fields.path(path, "root_note"),
        id,
        Field::Root,
        LeafSource {
            typed,
            present: fields.contains_key("root_note"),
            rejected_compound: !valid
                && fields
                    .get("root_note")
                    .is_some_and(|v| v.get().starts_with(['{', '['])),
        },
        disposition,
    )?;
    let crop = region(fields.get("crop").map(|v| v.get()), frames, None, false);
    let loop_region = region(
        fields.get("loop_region").map(|v| v.get()),
        frames,
        crop.value,
        true,
    );
    regions(
        trace,
        &fields.path(path, "crop"),
        id,
        fields.get("crop").map(|v| v.get()),
        typed,
        &crop,
        false,
    )?;
    regions(
        trace,
        &fields.path(path, "loop_region"),
        id,
        fields.get("loop_region").map(|v| v.get()),
        typed,
        &loop_region,
        true,
    )?;
    let root_value = root_value
        .map(|note| {
            synth_core_v2::MidiNote::new(note.as_u8())
                .map_err(|_| LibraryConversionError::DecoderQuote)
        })
        .transpose()?;
    let defaults = SampleDefaults::new(
        root_value,
        crop.value,
        loop_region
            .value
            .map(|v| SampleLoop::new(v, loop_region.crossfade)),
    )?;
    for field in [Field::Description, Field::Origin] {
        row(
            trace,
            &member,
            path.clone(),
            id,
            field,
            normalized(
                Normalization::SourceDefault,
                "v1_imported_sample_constructor_v1",
            ),
            LeafSource {
                typed: true,
                present: false,
                rejected_compound: false,
            },
        )?;
    }
    Ok(SampleAsset::new(
        id,
        name.unwrap_or_else(|| seed.name().to_owned()),
        seed.description().to_owned(),
        seed.pcm(),
        defaults,
        seed.source().clone(),
    ))
}
struct RegionChoice {
    value: Option<SampleRegion>,
    crossfade: SampleFrameLength,
    bounded: bool,
    decoded: bool,
}
fn region(
    raw: Option<&str>,
    frames: SourceFrameCount,
    crop: Option<SampleRegion>,
    looping: bool,
) -> RegionChoice {
    let mut out = RegionChoice {
        value: None,
        crossfade: SampleFrameLength::new(0),
        bounded: false,
        decoded: false,
    };
    let Some(fields) = raw.and_then(|text| region_fields(text, looping)) else {
        return out;
    };
    let Some(start) = fields.get("start").and_then(|v| integer(v.get())) else {
        return out;
    };
    let Some(end) = fields.get("end").and_then(|v| integer(v.get())) else {
        return out;
    };
    if looping {
        let Some(fade) = fields.get("crossfade").and_then(|v| integer(v.get())) else {
            return out;
        };
        out.crossfade = SampleFrameLength::new(fade);
    }
    out.decoded = true;
    let low = crop.map_or(0, |v| v.start().as_u64());
    let high = crop.map_or(frames.as_u64(), |v| v.end().as_u64());
    if start < end && end <= high && start >= low {
        out.value = SampleRegion::new(SampleFrame::new(start), SampleFrame::new(end)).ok();
        return out;
    }
    let start = if looping { start.max(low) } else { start };
    let end = end.min(high);
    if start < end {
        out.value = SampleRegion::new(SampleFrame::new(start), SampleFrame::new(end)).ok();
        out.bounded = true;
    }
    out
}
fn regions(
    trace: &mut LibraryTrace,
    path: &JsonPointer,
    id: SampleId,
    raw: Option<&str>,
    typed: bool,
    choice: &RegionChoice,
    looping: bool,
) -> Result<(), LibraryConversionError> {
    let member = &SourceMemberName::parse("metadata.json".into())?;
    let owner = if looping { Field::Loop } else { Field::Crop };
    let disposition = if choice.bounded {
        normalized(
            Normalization::SourceSetter,
            "v1_sample_player_region_bounds_v1",
        )
    } else if choice.value.is_some() || raw == Some("null") {
        Disposition::Exact
    } else {
        scalar_disposition(false, raw.is_some())
    };
    leaf(
        trace,
        member,
        path.clone(),
        id,
        owner,
        LeafSource {
            typed,
            present: raw.is_some(),
            rejected_compound: raw
                .is_some_and(|raw| raw.starts_with(['{', '[']) && !choice.decoded),
        },
        disposition,
    )?;
    if let Some(fields) = raw.and_then(|text| region_fields(text, looping)) {
        unknowns(
            trace,
            member,
            path,
            &fields,
            if looping {
                &["start", "end", "crossfade"]
            } else {
                &["start", "end"]
            },
        )?;
        for (key, field) in if looping {
            vec![
                ("start", Field::LoopStart),
                ("end", Field::LoopEnd),
                ("crossfade", Field::Crossfade),
            ]
        } else {
            vec![("start", Field::CropStart), ("end", Field::CropEnd)]
        } {
            let destination = if choice.value.is_some() { field } else { owner };
            let reason = if choice.value.is_none() {
                normalized(Normalization::NativeDefault, "imported_sample_seed_v1")
            } else if fields.get(key).and_then(|raw| integer(raw.get()))
                != match key {
                    "start" => choice.value.map(|v| v.start().as_u64()),
                    "end" => choice.value.map(|v| v.end().as_u64()),
                    "crossfade" => Some(choice.crossfade.as_u64()),
                    _ => None,
                }
            {
                normalized(
                    Normalization::SourceSetter,
                    "v1_sample_player_region_bounds_v1",
                )
            } else {
                Disposition::Exact
            };
            leaf(
                trace,
                member,
                fields.path(path, key),
                id,
                destination,
                LeafSource {
                    typed,
                    present: fields.contains_key(key),
                    rejected_compound: fields.get(key).is_some_and(|raw| {
                        raw.get().starts_with(['{', '[']) && integer(raw.get()).is_none()
                    }),
                },
                reason,
            )?;
        }
    }
    Ok(())
}
