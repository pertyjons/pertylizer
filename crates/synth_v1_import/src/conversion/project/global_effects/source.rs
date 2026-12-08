//! Raw global carrier admission precedes target and module filtering.
use super::*;
use crate::conversion::source::{SourceArrayError, bounded_array};
struct List {
    origin: RowOrigin,
    path: JsonPointer,
    rows: Vec<JsonPointer>,
    normalization: Option<Normalization>,
}
fn read_list(
    parent: Option<&ProjectSourceRecord>,
    fallback: &JsonPointer,
    inherited: Normalization,
    fallback_origin: RowOrigin,
    name: &str,
    optional: bool,
    limit: usize,
) -> Result<List, GlobalEffectError> {
    let field = parent
        .map(|record| record.field(name))
        .transpose()?
        .flatten();
    let path = match &field {
        Some(field) => field.path().clone(),
        None => match parent {
            Some(record) => super::super::metadata::field_path(record, name)?,
            None => fallback.clone(),
        },
    };
    let origin = if field.is_some() {
        RowOrigin::Source
    } else if parent.is_none() {
        fallback_origin
    } else {
        RowOrigin::DefaultAnchor
    };
    let raw = field.as_ref().map(|field| field.raw());
    let missing = if parent.is_none() {
        inherited
    } else if optional {
        Normalization::SourceDefault
    } else {
        Normalization::NativeDefault
    };
    let Some(raw) = raw else {
        return Ok(List {
            origin,
            path,
            rows: Vec::new(),
            normalization: Some(missing),
        });
    };
    if !raw.starts_with('[') {
        return Ok(List {
            origin,
            path,
            rows: Vec::new(),
            normalization: Some(Normalization::NativeDefault),
        });
    }
    let rows = bounded_array(raw, limit).map_err(|error| match error {
        SourceArrayError::Limit => GlobalEffectError::Limit,
        SourceArrayError::Json(error) => GlobalEffectError::Json(error),
    })?;
    let normalization = (!rows.is_empty()).then_some(Normalization::SourceType);
    Ok(List {
        origin,
        rows: (0..rows.len())
            .map(|index| path.member(&index.to_string()))
            .collect(),
        path,
        normalization,
    })
}
fn count_modules(
    source: &Arc<SourceDocument>,
    list: &List,
    total: &mut usize,
    limits: GlobalEffectLimits,
) -> Result<(), GlobalEffectError> {
    *total = total
        .checked_add(list.rows.len())
        .filter(|total| *total <= limits.modules.get())
        .ok_or(GlobalEffectError::Limit)?;
    for path in &list.rows {
        if source
            .value(path)
            .is_some_and(|raw| raw.starts_with(['{', '[']))
        {
            let _record = ProjectSourceRecord::capture(
                source.clone(),
                path.clone(),
                ProjectRecordKind::Module,
                limits.fields,
            )?;
        }
    }
    Ok(())
}
fn order_rows(rows: &mut Vec<Row>, list: &List, buses: impl Iterator<Item = BusId>) {
    let buses: Vec<_> = buses.collect();
    if buses.is_empty() {
        rows.push(Row {
            origin: list.origin,
            source: list.path.clone(),
            action: Action::Order {
                bus: None,
                normalization: list.normalization,
                policy: OrderPolicy::Field,
            },
        });
    }
    for bus in buses {
        rows.push(Row {
            origin: list.origin,
            source: list.path.clone(),
            action: Action::Order {
                bus: Some(bus),
                normalization: list.normalization,
                policy: OrderPolicy::Field,
            },
        });
    }
}
pub(super) fn collect(
    context: &GlobalEffectContext<'_>,
    allocation: &AllocationBatch,
    source: &Arc<SourceDocument>,
    returns: &BTreeMap<BusId, GraphId>,
    records: &mut BTreeMap<BusId, Vec<JsonPointer>>,
    rows: &mut Vec<Row>,
) -> Result<(), GlobalEffectError> {
    let root = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Project,
        context.limits.fields,
    )?;
    let field = root.field("global")?;
    let path = super::super::metadata::field_path(&root, "global")?;
    let inherited = if field.is_none() {
        Normalization::SourceDefault
    } else {
        Normalization::NativeDefault
    };
    let fallback_origin = if field.is_some() {
        RowOrigin::Source
    } else {
        RowOrigin::DefaultAnchor
    };
    let global = if field
        .as_ref()
        .is_some_and(|field| field.raw().starts_with(['{', '[']))
    {
        Some(ProjectSourceRecord::capture(
            source.clone(),
            path.clone(),
            ProjectRecordKind::Global,
            context.limits.fields,
        )?)
    } else {
        None
    };
    let master = read_list(
        global.as_ref(),
        &path,
        inherited,
        fallback_origin,
        "master_effects",
        true,
        context.limits.modules.get(),
    )?;
    let carriers = read_list(
        global.as_ref(),
        &path,
        inherited,
        fallback_origin,
        "return_bus_effects",
        true,
        context.limits.carriers.get(),
    )?;
    let mut total = 0;
    count_modules(source, &master, &mut total, context.limits)?;
    order_rows(rows, &master, std::iter::once(context.master.id));
    records
        .get_mut(&context.master.id)
        .ok_or(GlobalEffectError::Context)?
        .extend(master.rows);
    if carriers.rows.is_empty() {
        order_rows(rows, &carriers, returns.keys().copied());
    }
    let nonempty = !carriers.rows.is_empty();
    let mut targeted = BTreeSet::new();
    let mut contributions = BTreeMap::<BusId, usize>::new();
    for path in carriers.rows {
        let Some(raw) = source.value(&path) else {
            return Err(GlobalEffectError::Context);
        };
        if !raw.starts_with(['{', '[']) {
            rows.push(Row {
                origin: RowOrigin::Source,
                source: path,
                action: Action::OmittedValue(Omission::InvalidTopology),
            });
            continue;
        }
        let carrier = ProjectSourceRecord::capture(
            source.clone(),
            path.clone(),
            ProjectRecordKind::ReturnEffects,
            context.limits.fields,
        )?;
        let effects = read_list(
            Some(&carrier),
            &path,
            Normalization::NativeDefault,
            RowOrigin::Source,
            "effects",
            false,
            context.limits.modules.get(),
        )?;
        count_modules(source, &effects, &mut total, context.limits)?;
        let target = carrier
            .field("id")?
            .and_then(|field| serde_json::from_str::<u16>(field.raw()).ok())
            .map(LegacyReturnKey::new);
        let bus = match target {
            None => Err(Omission::InvalidValue),
            Some(target) => match context.owners.resolve(
                source,
                allocation,
                context.authority,
                ProjectOwnerKey::ReturnBus(target),
            )? {
                ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(owner)) => {
                    if returns.get(&owner.bus()) == Some(&owner.effects()) {
                        Ok(owner.bus())
                    } else {
                        Err(Omission::DependentOmission)
                    }
                }
                ReservedOwnerResolution::Ambiguous(_) | ReservedOwnerResolution::Undeclared => {
                    Err(Omission::InvalidIdentity)
                }
                ReservedOwnerResolution::AbsentPool(_)
                | ReservedOwnerResolution::UnavailablePool(_) => Err(Omission::DependentOmission),
                ReservedOwnerResolution::Reserved(_) => return Err(GlobalEffectError::Context),
            },
        };
        let bus = match bus {
            Ok(bus) => bus,
            Err(reason) => {
                rows.push(Row {
                    origin: RowOrigin::Source,
                    source: path,
                    action: Action::OmittedValue(reason),
                });
                continue;
            }
        };
        rows.push(Row {
            origin: RowOrigin::Source,
            source: super::super::metadata::field_path(&carrier, "id")?,
            action: Action::Bus(bus),
        });
        targeted.insert(bus);
        *contributions.entry(bus).or_default() += 1;
        order_rows(rows, &effects, std::iter::once(bus));
        records
            .get_mut(&bus)
            .ok_or(GlobalEffectError::Context)?
            .extend(effects.rows);
        for path in carrier.unknown_fields() {
            rows.push(Row {
                origin: RowOrigin::Source,
                source: path.clone(),
                action: Action::OmittedValue(Omission::UnknownField),
            });
        }
    }
    if nonempty {
        for bus in returns.keys().filter(|bus| !targeted.contains(bus)) {
            rows.push(Row {
                origin: RowOrigin::Source,
                source: carriers.path.clone(),
                action: Action::Order {
                    bus: Some(*bus),
                    normalization: Some(Normalization::SourceDefault),
                    policy: OrderPolicy::Field,
                },
            });
        }
    }
    for row in rows {
        if let Action::Order {
            bus: Some(bus),
            normalization,
            policy,
        } = &mut row.action
            && contributions.get(bus).is_some_and(|count| *count > 1)
        {
            *policy = if *normalization == Some(Normalization::NativeDefault) {
                OrderPolicy::RepairedEmptyContribution
            } else {
                OrderPolicy::Contribution
            };
            // A missing object member cannot host a SourceType row. Anchor
            // its repaired contribution to the existing carrier record.
            if source.value(&row.source).is_none() {
                let (parent, _) = row
                    .source
                    .as_str()
                    .rsplit_once('/')
                    .ok_or(GlobalEffectError::Context)?;
                row.source = JsonPointer::parse(parent.to_owned())
                    .map_err(|_| GlobalEffectError::Context)?;
            }
            *normalization = Some(Normalization::SourceType);
        }
    }
    Ok(())
}
