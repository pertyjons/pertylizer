//! Raw send identity census precedes target retention and scalar interpretation.
use super::super::metadata::field_path;
use super::*;
use crate::{
    conversion::{
        parameters::decimal_changed,
        source::{SourceArrayError, bounded_array},
    },
    sampling::UnitValue,
};
use synth_core::NormalizedValue;

struct Parsed {
    record: ProjectSourceRecord,
    target: Option<LegacyReturnKey>,
}
struct SendCensus {
    sends: Sends,
    rows: Vec<Parsed>,
    targets: BTreeMap<LegacyReturnKey, usize>,
}
fn row(
    rows: &mut Vec<Row>,
    owner: Owner,
    record: &ProjectSourceRecord,
    key: &str,
    field: String,
    action: Action,
) -> Result<(), ProjectSendError> {
    rows.push(Row {
        origin: if record.field(key)?.is_some() {
            RowOrigin::Source
        } else {
            RowOrigin::DefaultAnchor
        },
        source: field_path(record, key)?,
        owner,
        field,
        action,
    });
    Ok(())
}
fn normalized(reason: Normalization) -> Action {
    Action::Normalized {
        reason,
        native_zero: false,
    }
}
fn target(
    context: &ProjectSendContext<'_>,
    owners: &BTreeMap<Owner, SourceOwner>,
    key: LegacyReturnKey,
) -> Result<Result<BusId, Omission>, ProjectSendError> {
    Ok(
        match context.owners.resolve(
            context.owners.census().source(),
            context.allocation,
            context.authority,
            ProjectOwnerKey::ReturnBus(key),
        )? {
            ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(bus)) => {
                if owners.contains_key(&Owner::Return(bus.bus())) {
                    Ok(bus.bus())
                } else {
                    Err(Omission::DependentOmission)
                }
            }
            ReservedOwnerResolution::Ambiguous(_) | ReservedOwnerResolution::Undeclared => {
                Err(Omission::InvalidIdentity)
            }
            ReservedOwnerResolution::AbsentPool(_)
            | ReservedOwnerResolution::UnavailablePool(_) => Err(Omission::DependentOmission),
            _ => return Err(ProjectSendError::Context),
        },
    )
}
fn level(record: &ProjectSourceRecord) -> Result<(UnitValue, Vec<Action>, bool), ProjectSendError> {
    let field = record.field("level")?;
    let raw = field.as_ref().map(|field| field.raw());
    let scalar = raw.and_then(|raw| serde_json::from_str::<f32>(raw).ok());
    let source = raw.and_then(|raw| serde_json::from_str::<NormalizedValue>(raw).ok());
    let native = source.and_then(|source| UnitValue::try_from(source.as_f32()).ok());
    let Some(native) = native else {
        return Ok((
            UnitValue::MIN,
            vec![normalized(Normalization::NativeDefault)],
            field.is_some(),
        ));
    };
    let value = native.as_normalized().as_f32();
    let mut actions = Vec::new();
    if raw
        .zip(scalar)
        .is_some_and(|(raw, source)| decimal_changed(raw, source))
    {
        actions.push(normalized(Normalization::SourceNumeric));
    }
    if scalar.is_some_and(|source| source.to_bits() != value.to_bits()) {
        actions.push(Action::Normalized {
            reason: Normalization::SourceType,
            native_zero: scalar.is_some_and(|source| source == 0.0 && value == 0.0),
        });
    }
    if actions.is_empty() {
        actions.push(Action::Exact);
    }
    Ok((native, actions, false))
}
fn flag(
    record: &ProjectSourceRecord,
    key: &str,
    default: bool,
) -> Result<(bool, Action, bool), ProjectSendError> {
    Ok(match record.field(key)? {
        None => (default, normalized(Normalization::SourceDefault), false),
        Some(field) => match serde_json::from_str::<bool>(field.raw()) {
            Ok(value) => (value, Action::Exact, false),
            Err(_) => (default, normalized(Normalization::NativeDefault), true),
        },
    })
}
fn empty(owner: Owner, origin: &SourceOwner) -> Result<Sends, ProjectSendError> {
    Ok(match owner {
        Owner::Track(_) => Sends::Track(Vec::new()),
        Owner::Return(_) => Sends::Return {
            graph: origin.graph.ok_or(ProjectSendError::Context)?,
            routes: Vec::new(),
        },
    })
}
fn collect(
    context: &ProjectSendContext<'_>,
    owner: Owner,
    origin: &SourceOwner,
    rows: &mut Vec<Row>,
) -> Result<SendCensus, ProjectSendError> {
    let (kind, send_kind) = match (owner, origin.key) {
        (Owner::Track(_), ProjectOwnerKey::Track(_)) => {
            (ProjectRecordKind::Track, ProjectRecordKind::TrackSend)
        }
        (Owner::Return(_), ProjectOwnerKey::ReturnBus(_)) => {
            (ProjectRecordKind::ReturnBus, ProjectRecordKind::ReturnSend)
        }
        _ => return Err(ProjectSendError::Context),
    };
    let source = context.owners.census().source();
    let record = ProjectSourceRecord::capture(
        source.clone(),
        origin.path.clone(),
        kind,
        context.limits.fields,
    )?;
    let sends = empty(owner, origin)?;
    let Some(field) = record.field("sends")? else {
        row(
            rows,
            owner,
            &record,
            "sends",
            String::new(),
            normalized(Normalization::SourceDefault),
        )?;
        return Ok(SendCensus {
            sends,
            rows: Vec::new(),
            targets: BTreeMap::new(),
        });
    };
    if !field.raw().starts_with('[') {
        row(
            rows,
            owner,
            &record,
            "sends",
            String::new(),
            Action::RejectedValue,
        )?;
        row(
            rows,
            owner,
            &record,
            "sends",
            String::new(),
            normalized(Normalization::NativeDefault),
        )?;
        return Ok(SendCensus {
            sends,
            rows: Vec::new(),
            targets: BTreeMap::new(),
        });
    }
    let raw =
        bounded_array(field.raw(), context.limits.sends.get()).map_err(|error| match error {
            SourceArrayError::Limit => ProjectSendError::Limit,
            SourceArrayError::Json(error) => ProjectSendError::Json(error),
        })?;
    if raw.is_empty() {
        rows.push(Row {
            origin: RowOrigin::Source,
            source: field.path().clone(),
            owner,
            field: String::new(),
            action: Action::Exact,
        });
    }
    let mut parsed = Vec::new();
    let mut counts = BTreeMap::new();
    for (index, _) in raw.into_iter().enumerate() {
        let path = field.path().member(&index.to_string());
        let record = match ProjectSourceRecord::capture(
            source.clone(),
            path.clone(),
            send_kind,
            context.limits.fields,
        ) {
            Ok(record) => record,
            Err(SourceRecordError::Shape) => {
                rows.push(Row {
                    origin: RowOrigin::Source,
                    source: path,
                    owner,
                    field: String::new(),
                    action: Action::Omitted(Omission::InvalidTopology),
                });
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let target = record
            .field("target")?
            .and_then(|field| serde_json::from_str::<LegacyReturnKey>(field.raw()).ok());
        if let Some(target) = target {
            *counts.entry(target).or_default() += 1;
        }
        parsed.push(Parsed { record, target });
    }
    Ok(SendCensus {
        sends,
        rows: parsed,
        targets: counts,
    })
}
pub(super) fn prepare(
    context: &ProjectSendContext<'_>,
    owners: &BTreeMap<Owner, SourceOwner>,
    owner: Owner,
    origin: &SourceOwner,
    rows: &mut Vec<Row>,
) -> Result<Sends, ProjectSendError> {
    let SendCensus {
        mut sends,
        rows: parsed,
        targets: counts,
    } = collect(context, owner, origin, rows)?;
    for entry in parsed {
        let target = match entry.target {
            Some(key) if counts.get(&key) == Some(&1) => target(context, owners, key)?,
            Some(_) => Err(Omission::InvalidIdentity),
            None => Err(Omission::InvalidValue),
        };
        let target = match target {
            Ok(target) => target,
            Err(reason) => {
                rows.push(Row {
                    origin: RowOrigin::Source,
                    source: entry.record.path().clone(),
                    owner,
                    field: String::new(),
                    action: Action::Omitted(reason),
                });
                continue;
            }
        };
        let (level, actions, rejected_level) = level(&entry.record)?;
        if rejected_level {
            row(
                rows,
                owner,
                &entry.record,
                "level",
                String::new(),
                Action::RejectedValue,
            )?;
        }
        let (enabled, enabled_action, rejected_enabled) = flag(&entry.record, "enabled", true)?;
        if rejected_enabled {
            row(
                rows,
                owner,
                &entry.record,
                "enabled",
                String::new(),
                Action::RejectedValue,
            )?;
        }
        let index = match &mut sends {
            Sends::Track(sends) => {
                let index = sends.len();
                let (pre_fader, action, rejected) = flag(&entry.record, "pre_fader", false)?;
                if rejected {
                    row(
                        rows,
                        owner,
                        &entry.record,
                        "pre_fader",
                        String::new(),
                        Action::RejectedValue,
                    )?;
                }
                row(
                    rows,
                    owner,
                    &entry.record,
                    "pre_fader",
                    format!("/{index}/pre_fader"),
                    action,
                )?;
                sends.push(TrackSendBinding {
                    target,
                    level,
                    pre_fader,
                    enabled,
                });
                index
            }
            Sends::Return { routes, .. } => {
                let index = routes.len();
                routes.push(ReturnSend {
                    target,
                    level,
                    enabled,
                });
                index
            }
        };
        row(
            rows,
            owner,
            &entry.record,
            "target",
            format!("/{index}/target"),
            Action::Exact,
        )?;
        for action in actions {
            row(
                rows,
                owner,
                &entry.record,
                "level",
                format!("/{index}/level"),
                action,
            )?;
        }
        row(
            rows,
            owner,
            &entry.record,
            "enabled",
            format!("/{index}/enabled"),
            enabled_action,
        )?;
        for path in entry.record.unknown_fields() {
            rows.push(Row {
                origin: RowOrigin::Source,
                source: path.clone(),
                owner,
                field: String::new(),
                action: Action::Omitted(Omission::UnknownField),
            });
        }
    }
    Ok(sends)
}
