use super::super::metadata::{Transfer, field_path, text};
use super::*;
use serde::de::DeserializeOwned;
use synth_project_v2::values::ProjectColor;
pub(super) fn read<T: DeserializeOwned>(
    record: &ProjectSourceRecord,
    key: &str,
) -> Result<Option<T>, SourceRecordError> {
    Ok(record
        .field(key)?
        .and_then(|field| serde_json::from_str(field.raw()).ok()))
}
fn transfer(
    rows: &mut Vec<Row>,
    record: &ProjectSourceRecord,
    key: &str,
    destination: String,
    normalization: Option<Normalization>,
) -> Result<(), SourceRecordError> {
    rows.push(Row::Field(Transfer {
        origin: super::super::metadata::TransferOrigin::field(record, key)?,
        source: field_path(record, key)?,
        destination,
        normalization,
    }));
    Ok(())
}
fn palette(kind: SectionKind) -> [u8; 4] {
    match kind {
        SectionKind::Intro => [66, 168, 117, 255],
        SectionKind::Verse => [66, 133, 214, 255],
        SectionKind::PreChorus => [55, 170, 190, 255],
        SectionKind::Chorus => [224, 142, 52, 255],
        SectionKind::Bridge => [150, 92, 190, 255],
        SectionKind::Break => [205, 91, 112, 255],
        SectionKind::Solo => [218, 183, 48, 255],
        SectionKind::Outro => [194, 72, 72, 255],
        SectionKind::Custom => [112, 122, 140, 255],
    }
}
fn color(
    source: &Arc<SourceDocument>,
    record: &ProjectSourceRecord,
    kind: SectionKind,
    destination: &str,
    limit: SourceRecordFieldCount,
    rows: &mut Vec<Row>,
) -> Result<ProjectColor, SourceRecordError> {
    let member = record.field("color")?;
    let color = match member {
        Some(field)
            if source
                .value(field.path())
                .is_some_and(|raw| raw.starts_with(['{', '['])) =>
        {
            Some(ProjectSourceRecord::capture(
                source.clone(),
                field.path().clone(),
                ProjectRecordKind::SectionColor,
                limit,
            )?)
        }
        _ => None,
    };
    let mut rgba = palette(kind);
    let Some(color) = color else {
        transfer(
            rows,
            record,
            "color",
            destination.into(),
            Some(Normalization::NativeDefault),
        )?;
        return Ok(ProjectColor::new(rgba));
    };
    let components = [
        read::<u8>(&color, "red")?,
        read::<u8>(&color, "green")?,
        read::<u8>(&color, "blue")?,
    ];
    let valid = components.iter().filter(|value| value.is_some()).count();
    let normalization = match valid {
        3 => Normalization::SourceType,
        0 => Normalization::NativeDefault,
        _ => Normalization::SourceRepair,
    };
    transfer(
        rows,
        record,
        "color",
        destination.into(),
        Some(normalization),
    )?;
    for (index, (key, raw)) in ["red", "green", "blue"]
        .into_iter()
        .zip(components)
        .enumerate()
    {
        if let Some(value) = raw {
            rgba[index] = value;
        }
        transfer(
            rows,
            &color,
            key,
            format!("{destination}/{index}"),
            raw.is_none().then_some(Normalization::NativeDefault),
        )?;
    }
    rows.extend(
        color
            .unknown_fields()
            .cloned()
            .map(|path| Row::Omitted(path, Omission::UnknownField)),
    );
    Ok(ProjectColor::new(rgba))
}
pub(super) fn materialize(
    source: &Arc<SourceDocument>,
    draft: Draft,
    index: usize,
    limit: SourceRecordFieldCount,
    rows: &mut Vec<Row>,
) -> Result<Section, SourceRecordError> {
    let record = draft.record;
    let destination = format!("/transport/sections/{index}");
    rows.push(Row::Mapped(field_path(&record, "id")?, draft.id));
    transfer(
        rows,
        &record,
        "id",
        format!("{destination}/id"),
        Some(Normalization::SourceType),
    )?;
    let mut texts = Vec::new();
    let name = text(
        Some(&record),
        record.path(),
        "name",
        &format!("{destination}/name"),
        "",
        false,
        &mut texts,
    )?;
    rows.extend(texts.into_iter().map(Row::Field));
    for key in ["kind", "start", "length"] {
        transfer(rows, &record, key, format!("{destination}/{key}"), None)?;
    }
    if let Some(source) = record
        .field("kind")?
        .and_then(|field| field.unit_variant_path::<SectionKind>())
    {
        rows.push(Row::Field(Transfer {
            origin: super::super::metadata::TransferOrigin::ProjectProjection,
            source,
            destination: format!("{destination}/kind"),
            normalization: Some(Normalization::SourceType),
        }));
    }
    let color = color(
        source,
        &record,
        draft.kind,
        &format!("{destination}/color"),
        limit,
        rows,
    )?;
    rows.extend(
        record
            .unknown_fields()
            .cloned()
            .map(|path| Row::Omitted(path, Omission::UnknownField)),
    );
    Ok(Section {
        id: draft.id,
        name,
        kind: draft.kind,
        start: draft.start,
        length: draft.length,
        color,
    })
}
