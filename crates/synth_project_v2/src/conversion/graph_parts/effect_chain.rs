//! Global effect entries selected in source order by their enclosing carrier pass.
//! No synthetic Patch or replacement source capture is used.
use super::{
    reporting::{Locations, graph_location},
    *,
};
use crate::{
    conversion::{
        project::{ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount},
        report::{CapabilityId, ReportAction, ReportBuilder, ReportOwner},
    },
    graph::{DspGraphRole, GraphDefinition},
};

#[derive(Debug, Clone, Copy)]
pub struct EffectChainLimits {
    pub modules: SavedModuleCount,
    pub fields: SourceRecordFieldCount,
}
#[derive(Debug, thiserror::Error)]
pub enum EffectChainError {
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Parameters(#[from] ParameterObjectError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error("effect entries exceed their raw trusted count")]
    Limit,
    #[error("effect source paths are missing or repeated")]
    SourceContext,
}
#[derive(Debug)]
#[must_use]
pub struct EffectChainBindings {
    source: Arc<SourceDocument>,
    graph: GraphId,
    declared: BTreeSet<LegacyModuleAddress>,
    retained: BTreeMap<LegacyModuleAddress, ModuleBinding>,
}
impl EffectChainBindings {
    pub fn resolve(
        &self,
        source: &Arc<SourceDocument>,
        graph: GraphId,
        address: &str,
    ) -> Result<ModuleResolution, EffectChainError> {
        if !Arc::ptr_eq(source, &self.source) || graph != self.graph {
            return Err(EffectChainError::SourceContext);
        }
        let Ok(address) = address.parse::<LegacyModuleAddress>() else {
            return Ok(ModuleResolution::InvalidAddress);
        };
        Ok(if let Some(binding) = self.retained.get(&address) {
            ModuleResolution::Retained(*binding)
        } else if self.declared.contains(&address) {
            ModuleResolution::Omitted
        } else {
            ModuleResolution::Undeclared
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct EffectChainParts {
    pub graph: GraphDefinition,
    pub order: Vec<NodeId>,
    pub positions: Vec<NodeLayout>,
    pub bindings: EffectChainBindings,
}
#[derive(Debug)]
#[must_use]
pub struct EffectChainTrace {
    source: Arc<SourceDocument>,
    revision: String,
    graph: GraphDefinition,
    order: Vec<NodeId>,
    rows: Vec<Row>,
    modules: Vec<ModuleTrace>,
}

/// The enclosing carrier pass supplies the complete raw module-row paths in
/// source order, bounds carrier/list sizes, and validates owner/allocation roles.
/// This stage bounds every selected record before filtering. Fatal errors require
/// abandoning the enclosing unpublished allocation batch.
pub fn convert_effect_chain(
    source: Arc<SourceDocument>,
    records: &[JsonPointer],
    graph: GraphId,
    catalogue: &Catalogue,
    allocation: &mut AllocationBatch,
    limits: EffectChainLimits,
) -> Result<(EffectChainParts, EffectChainTrace), EffectChainError> {
    if records.len() > limits.modules.get() {
        return Err(EffectChainError::Limit);
    }
    let mut seen = BTreeSet::new();
    let mut declarations = Vec::new();
    let mut counts = BTreeMap::<LegacyModuleAddress, usize>::new();
    for path in records {
        if !seen.insert(path.clone()) || source.value(path).is_none() {
            return Err(EffectChainError::SourceContext);
        }
        let raw = source.value(path).ok_or(EffectChainError::SourceContext)?;
        // Malformed scalar rows are recoverable, but a wide object/sequence
        // must fail its trusted field bound before any identity/kind filtering.
        if raw.starts_with(['{', '[']) {
            let _record = ProjectSourceRecord::capture(
                source.clone(),
                path.clone(),
                ProjectRecordKind::Module,
                limits.fields,
            )?;
        }
        let fields = graph_record_fields(raw, ProjectRecordKind::Module);
        let address = fields
            .as_ref()
            .and_then(|fields| string(fields, "id"))
            .and_then(|text| text.parse::<LegacyModuleAddress>().ok());
        if let Some(address) = address {
            *counts.entry(address).or_default() += 1;
        }
        declarations.push(Declaration {
            path: path.clone(),
            fields,
            address,
        });
    }
    let mut rows = Vec::new();
    let mut nodes = Vec::new();
    let mut positions = Vec::new();
    let mut modules = Vec::new();
    let mut retained = BTreeMap::new();
    for Declaration {
        path,
        fields,
        address,
    } in declarations
    {
        let Some(fields) = fields else {
            rows.push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        };
        let Some(address) = address.filter(|id| counts.get(id) == Some(&1)) else {
            rows.push(Row::omitted(path, Omission::InvalidIdentity));
            continue;
        };
        let Some(raw_kind) = fields.get("type") else {
            rows.push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        };
        let Ok(kind) = serde_json::from_str::<ModuleType>(raw_kind.get()) else {
            let reason = if raw_kind.get().starts_with('"') {
                Omission::UnsupportedKind
            } else {
                Omission::InvalidTopology
            };
            rows.push(Row::omitted(path, reason));
            continue;
        };
        if !kind.is_effect() {
            rows.push(Row::omitted(path, Omission::UnsupportedKind));
            continue;
        }
        let Some(module) = catalogue.module(source.version(), kind) else {
            rows.push(Row::omitted(path, Omission::UnsupportedKind));
            continue;
        };
        let node = allocation.allocate()?;
        let (definition, parameters) = convert_module_parameters(
            source.clone(),
            path.clone(),
            ParameterTarget { graph, node },
            module,
            LegacyParameterLookup::GlobalEffect,
        )?
        .into_parts();
        for key in fields.keys().filter(|key| {
            !matches!(
                key.as_str(),
                "id" | "type" | "description" | "position" | "parameters" | "scripts"
            )
        }) {
            rows.push(Row::omitted(
                graph_field_path(&source, &path, ProjectRecordKind::Module, key),
                Omission::UnknownField,
            ));
        }
        if fields.contains_key("scripts") {
            rows.push(Row::omitted(
                graph_field_path(&source, &path, ProjectRecordKind::Module, "scripts"),
                Omission::SourceIgnored,
            ));
        }
        for key in ["id", "type"] {
            let (target, disposition) = module_field_mapping(key, kind, node);
            rows.push(Row::mapped(
                graph_field_path(&source, &path, ProjectRecordKind::Module, key),
                target,
                disposition,
            ));
        }
        if let Some(unit) =
            graph_unit_variant_path::<ModuleType>(&source, &path, ProjectRecordKind::Module, "type")
        {
            rows.push(
                Row::mapped(
                    unit,
                    Destination::Definition(node),
                    Disposition::Normalized(
                        Normalization::SourceType,
                        "v1_module_unit_type_definition_v1",
                    ),
                )
                .with_origin(RowOrigin::ProjectOnlySource),
            );
        }
        let description = description(&source, &fields, &path, node, &mut rows);
        let position = NodeLayout {
            node,
            position: position(&source, &fields, &path, node, &mut rows)?,
        };
        let native = GraphNode {
            id: node,
            description,
            definition,
        };
        retained.insert(address, ModuleBinding { node, graph, kind });
        nodes.push(native.clone());
        positions.push(position.clone());
        modules.push(ModuleTrace {
            path,
            graph,
            source_kind: kind,
            stale_prefix: address.kind() != kind,
            node: native,
            position,
            parameters: ModuleParameters::Scalar(Box::new(parameters)),
        });
    }
    let order: Vec<_> = nodes.iter().map(|node| node.id).collect();
    let native = GraphDefinition {
        id: graph,
        nodes,
        edges: Vec::new(),
        output: None,
    };
    let trace = EffectChainTrace {
        source: source.clone(),
        revision: catalogue.source_revision().to_owned(),
        graph: native.clone(),
        order: order.clone(),
        rows,
        modules,
    };
    Ok((
        EffectChainParts {
            graph: native,
            order,
            positions,
            bindings: EffectChainBindings {
                source,
                graph,
                declared: counts.into_keys().collect(),
                retained,
            },
        },
        trace,
    ))
}
impl EffectChainTrace {
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) || !report.binds_catalogue(&self.revision) {
            return Err(ReportError::Source);
        }
        let capture = report
            .candidate()?
            .dsp_graph_capture(self.graph.id)
            .ok_or(ReportError::Destination)?;
        if !matches!(capture.role(), DspGraphRole::Master | DspGraphRole::Return)
            || capture.graph() != &self.graph
            || capture.processing_order() != Some(self.order.as_slice())
        {
            return Err(ReportError::Destination);
        }
        let mut locations = Locations {
            empty_nodes: BTreeMap::new(),
            empty_edges: BTreeMap::new(),
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            positions: BTreeMap::new(),
        };
        let (_, prefix) =
            graph_location(report.candidate()?, self.graph.id).ok_or(ReportError::Destination)?;
        for (index, module) in self.modules.iter().enumerate() {
            locations.nodes.insert(
                module.node.id,
                prefix.member("nodes").member(&index.to_string()),
            );
            let matches: Vec<_> = report
                .candidate()?
                .data()
                .editor
                .layouts
                .iter()
                .enumerate()
                .filter(|(_, layout)| layout.scope.graph() == Some(self.graph.id))
                .flat_map(|(layout_index, layout)| {
                    layout
                        .nodes
                        .iter()
                        .enumerate()
                        .filter(|(_, position)| position.node == module.node.id)
                        .map(move |(node_index, position)| (layout_index, node_index, position))
                })
                .collect();
            let [(layout_index, node_index, position)] = matches.as_slice() else {
                return Err(ReportError::Destination);
            };
            if *position != &module.position {
                return Err(ReportError::Destination);
            }
            locations.positions.insert(
                module.node.id,
                JsonPointer::root()
                    .member("editor")
                    .member("layouts")
                    .member(&layout_index.to_string())
                    .member("nodes")
                    .member(&node_index.to_string())
                    .member("position"),
            );
        }
        for row in self.rows {
            reporting::emit_structural_row(&row, Some(&locations), report)?;
        }
        for module in self.modules {
            if module.stale_prefix {
                report.record_interpreted(
                    graph_field_path(&self.source, &module.path, ProjectRecordKind::Module, "id"),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new("v1_id_prefix_type_disagreement".into())?,
                    },
                )?;
            }
            report.record_interpreted(
                module.path,
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(module.node.id),
                    capability: CapabilityId::new("v1_global_effect_execution".into())?,
                },
            )?;
            let ModuleParameters::Scalar(trace) = module.parameters else {
                return Err(ReportError::Destination);
            };
            (*trace).emit_report(report)?;
        }
        Ok(())
    }
}
