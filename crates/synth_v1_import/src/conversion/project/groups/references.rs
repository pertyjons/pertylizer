//! Resolve memberships and exposed ports across both owned instrument graphs.
use super::*;
use crate::conversion::graph_parts::{ModuleBinding, ModuleResolution};
use synth_core::ModuleType;
use synth_project_v2::{editor::ExposedPort, values::PortKey};
fn resolve(
    parts: &impl GroupGraphs,
    source: &Arc<SourceDocument>,
    key: &str,
) -> Result<Result<ModuleBinding, Omission>, ProjectGroupError> {
    let resolution = parts
        .bindings()
        .resolve(source, parts.bindings().scope(), key)?;
    let binding = match resolution {
        ModuleResolution::Retained(binding) => binding,
        ModuleResolution::Omitted => return Ok(Err(Omission::DependentOmission)),
        ModuleResolution::Undeclared | ModuleResolution::InvalidAddress => {
            return Ok(Err(Omission::InvalidIdentity));
        }
    };
    let graph = parts
        .graph(binding.graph())
        .ok_or(ProjectGroupError::Context)?;
    let node = graph
        .nodes
        .iter()
        .find(|node| node.id == binding.node())
        .ok_or(ProjectGroupError::Context)?;
    if super::super::outputs::native_kind(&node.definition) != Some(binding.kind()) {
        return Err(ProjectGroupError::Context);
    }
    Ok(Ok(binding))
}
pub(super) fn members(
    list: &List,
    source: &Arc<SourceDocument>,
    parts: &impl GroupGraphs,
    rows: &mut Vec<Row>,
) -> Result<Members, ProjectGroupError> {
    if list.rejected {
        rows.push(Row::captured_omission(list.path.clone()));
    }
    let mut entries = Vec::new();
    let mut all = BTreeSet::new();
    for path in &list.entries {
        let key = source
            .value(path)
            .and_then(|raw| serde_json::from_str::<String>(raw).ok());
        let Some(key) = key else {
            rows.push(Row::omitted(path.clone(), Omission::InvalidValue));
            continue;
        };
        match resolve(parts, source, &key)? {
            Ok(binding) => {
                all.insert(binding.node());
                entries.push((path.clone(), binding.node()));
            }
            Err(reason) => rows.push(Row::omitted(path.clone(), reason)),
        }
    }
    Ok(Members { entries, all })
}
pub(super) struct PortTarget<'a> {
    pub group: GroupId,
    pub kept: &'a [NodeId],
    pub source_members: &'a BTreeSet<NodeId>,
    pub direction: PortDirection,
}
struct PendingPort {
    record: ProjectSourceRecord,
    node: NodeId,
    port: PortKey,
    renamed: bool,
}
pub(super) fn ports(
    context: &PortContext<'_>,
    parts: &impl GroupGraphs,
    list: &List,
    target: PortTarget<'_>,
    rows: &mut Vec<Row>,
) -> Result<Vec<ExposedPort>, ProjectGroupError> {
    if list.rejected {
        rows.push(Row::captured_omission(list.path.clone()));
    }
    let source = context.source;
    let mut pending = Vec::new();
    for path in &list.entries {
        let Some(record) = capture(
            source,
            path.clone(),
            ProjectRecordKind::ExposedPort,
            context.fields,
        )?
        else {
            rows.push(Row::omitted(path.clone(), Omission::InvalidValue));
            continue;
        };
        let key = record
            .field("module_id")?
            .and_then(|field| serde_json::from_str::<String>(field.raw()).ok());
        let port = record
            .field("port")?
            .and_then(|field| serde_json::from_str::<String>(field.raw()).ok());
        let Some((key, port)) = key.zip(port) else {
            rows.push(Row::omitted(path.clone(), Omission::InvalidValue));
            continue;
        };
        let binding = match resolve(parts, source, &key)? {
            Ok(binding) => binding,
            Err(reason) => {
                rows.push(Row::omitted(path.clone(), reason));
                continue;
            }
        };
        // A shared unhosted destination does not make source effect ports
        // connectable under the selected patch-load law. Instrument group
        // presentation retains its existing cross-graph descriptor policy.
        if parts.bindings().unhosted_target().is_some() && !binding.kind().is_voice_module() {
            rows.push(Row::omitted(path.clone(), Omission::InvalidTopology));
            continue;
        }
        if !target.kept.contains(&binding.node()) {
            let reason = if target.source_members.contains(&binding.node()) {
                Omission::DependentOmission
            } else {
                Omission::InvalidTopology
            };
            rows.push(Row::omitted(path.clone(), reason));
            continue;
        }
        let address = key
            .parse::<crate::authoring::copy::legacy_modules::LegacyModuleAddress>()
            .map_err(|_| ProjectGroupError::Context)?;
        let name = match (target.direction, address.kind(), port.as_str()) {
            (PortDirection::Output, ModuleType::Amplifier | ModuleType::StereoOutput, "left") => {
                "out_l"
            }
            (PortDirection::Output, ModuleType::Amplifier | ModuleType::StereoOutput, "right") => {
                "out_r"
            }
            _ => port.as_str(),
        };
        let module = context
            .catalogue
            .module(source.version(), binding.kind())
            .ok_or(ProjectGroupError::Context)?;
        let mut matches = module.ports().filter(|port| port.name().as_str() == name);
        let Some(descriptor) = matches.next() else {
            rows.push(Row::omitted(path.clone(), Omission::InvalidTopology));
            continue;
        };
        if matches.next().is_some() || *descriptor.direction() != target.direction {
            rows.push(Row::omitted(path.clone(), Omission::InvalidTopology));
            continue;
        }
        pending.push(PendingPort {
            node: binding.node(),
            port: PortKey::try_from(name.to_owned())?,
            renamed: name != port,
            record,
        });
    }
    let mut counts = BTreeMap::new();
    for port in &pending {
        *counts
            .entry((port.node, port.port.clone()))
            .or_insert(0usize) += 1;
    }
    let field = if target.direction == PortDirection::Input {
        "inputs"
    } else {
        "outputs"
    };
    let mut converted = Vec::new();
    for port in pending {
        if counts.get(&(port.node, port.port.clone())) != Some(&1) {
            rows.push(Row::omitted(
                port.record.path().clone(),
                Omission::InvalidTopology,
            ));
            continue;
        }
        let index = converted.len();
        let prefix = format!("/{field}/{index}");
        let mut transfers = Vec::new();
        let label = text(
            Some(&port.record),
            port.record.path(),
            "label",
            &format!("{prefix}/label"),
            "",
            false,
            &mut transfers,
        )?;
        for Transfer {
            source,
            destination,
            normalization,
            origin: _,
        } in transfers
        {
            if normalization == Some(Normalization::NativeDefault)
                && let Some(field) = port.record.field("label")?
                && field.raw().starts_with(['{', '['])
            {
                rows.push(Row::captured_omission(field.path().clone()));
            }
            rows.push(Row::mapped(
                source,
                Target::Group(target.group, destination),
                normalization,
            ));
        }
        for path in port.record.unknown_fields() {
            rows.push(Row::omitted(path.clone(), Omission::UnknownField));
        }
        rows.push(Row::mapped(
            field_path(&port.record, "module_id")?,
            Target::Group(target.group, format!("{prefix}/node")),
            None,
        ));
        rows.push(Row::mapped(
            field_path(&port.record, "port")?,
            Target::Group(target.group, format!("{prefix}/port")),
            port.renamed.then_some(Normalization::SourceType),
        ));
        converted.push(ExposedPort {
            label,
            node: port.node,
            port: port.port,
        });
    }
    rows.push(Row::mapped(
        list.path.clone(),
        Target::Group(target.group, format!("/{field}")),
        list.normalization.or(Some(Normalization::SourceSetter)),
    ));
    Ok(converted)
}
