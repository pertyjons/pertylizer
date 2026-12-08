//! Best-effort instrument groups with source-local keys and fresh native owners.
mod references;
mod reporting;
mod unhosted;
use super::{
    ProjectOwnerKey, ProjectOwnerResolution, ProjectRecordKind, ProjectReservationError,
    ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution, ReservedProjectOwner,
    ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount,
    metadata::{Transfer, field_path, text},
    patch_metadata,
};
use crate::{
    authoring::copy::legacy_modules::library::instruments::SourceGroupId,
    conversion::{
        catalogue::Catalogue,
        graph_parts::{GraphConversionError, GraphParts, InstrumentGraphTargets, bounded_rows},
        parameters::decimal_changed,
        report::{Normalization, Omission},
        source::{ConversionSourceKind, JsonPointer, SourceDocument, StandaloneSourceKind},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_core::{InstrumentId as LegacyInstrumentId, PortDirection};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    editor::{CanvasPosition, EditorLayoutScope, EditorLayoutVersion, GraphLayout, ModuleGroup},
    identity::{AllocationError, GroupId, InstrumentId, NodeId},
    values::{CanvasCoordinate, ValueError},
};
pub(crate) use unhosted::convert_unhosted_interfaces;
macro_rules! quantity {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[must_use]
        pub struct $name(usize);
        impl $name {
            pub const fn new(value: usize) -> Self {
                Self(value)
            }
            pub const fn get(self) -> usize {
                self.0
            }
        }
    };
}
quantity!(ProjectGroupCount);
quantity!(ProjectGroupMemberCount);
quantity!(ProjectExposedPortCount);
#[derive(Debug, Clone, Copy)]
pub struct ProjectGroupLimits {
    pub fields: SourceRecordFieldCount,
    pub groups: ProjectGroupCount,
    pub members: ProjectGroupMemberCount,
    pub ports: ProjectExposedPortCount,
}
#[derive(Debug, Clone, Copy)]
pub struct ProjectGroupContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub source_id: LegacyInstrumentId,
    pub catalogue: &'a Catalogue,
    pub limits: ProjectGroupLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectGroupError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error("group source, owner, allocation or graph binding differs")]
    Context,
}
#[derive(Debug)]
enum Target {
    LayoutEntity,
    GroupEntity(GroupId),
    Layout(String),
    Group(GroupId, String),
}
#[derive(Debug)]
enum Disposition {
    Exact,
    Normalized(Normalization),
    Omitted(Omission),
    Unqualified(GroupId, &'static str),
}
#[derive(Debug)]
struct Row {
    captured_only: bool,
    source: JsonPointer,
    target: Option<Target>,
    disposition: Disposition,
}
impl Row {
    fn mapped(source: JsonPointer, target: Target, normalization: Option<Normalization>) -> Self {
        Self {
            captured_only: false,
            source,
            target: Some(target),
            disposition: normalization.map_or(Disposition::Exact, Disposition::Normalized),
        }
    }
    fn captured_omission(source: JsonPointer) -> Self {
        Self {
            captured_only: true,
            ..Self::omitted(source, Omission::InvalidValue)
        }
    }
    fn omitted(source: JsonPointer, reason: Omission) -> Self {
        Self {
            captured_only: false,
            source,
            target: None,
            disposition: Disposition::Omitted(reason),
        }
    }
}
#[derive(Debug)]
struct List {
    rejected: bool,
    path: JsonPointer,
    entries: Vec<JsonPointer>,
    normalization: Option<Normalization>,
}
#[derive(Debug)]
struct PendingGroup {
    record: ProjectSourceRecord,
    key: Option<SourceGroupId>,
    members: List,
    inputs: List,
    outputs: List,
}
#[derive(Debug)]
struct Members {
    entries: Vec<(JsonPointer, NodeId)>,
    all: BTreeSet<NodeId>,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedInstrumentGroups {
    owner: ReservedInstrumentOwner,
    fields: BoundGroups,
}
#[derive(Debug)]
struct BoundGroups {
    source: Arc<SourceDocument>,
    instrument: InstrumentId,
    targets: InstrumentGraphTargets,
    revision: String,
    layout: GraphLayout,
    rows: Vec<Row>,
    graphs: [synth_project_v2::graph::GraphDefinition; 2],
}
impl ConvertedInstrumentGroups {
    pub fn layout(&self) -> &GraphLayout {
        &self.fields.layout
    }
    pub const fn owner(&self) -> ReservedInstrumentOwner {
        self.owner
    }
}
#[derive(Debug)]
#[must_use]
pub struct InstrumentGroupConversion {
    pub converted: ConvertedInstrumentGroups,
    pub allocation: AllocationBatch,
}
fn list(record: &ProjectSourceRecord, name: &str, limit: usize) -> Result<List, ProjectGroupError> {
    let field = record.field(name)?;
    let path = field_path(record, name)?;
    let rejected = field
        .as_ref()
        .is_some_and(|field| !field.raw().starts_with('['));
    let (entries, normalization) = match field {
        Some(field) if field.raw().starts_with('[') => {
            let rows = bounded_rows(field.raw(), limit)?;
            (
                (0..rows.len())
                    .map(|index| path.member(&index.to_string()))
                    .collect(),
                None,
            )
        }
        None => (
            Vec::new(),
            Some(if name == "members" {
                Normalization::NativeDefault
            } else {
                Normalization::SourceDefault
            }),
        ),
        Some(_) => (Vec::new(), Some(Normalization::NativeDefault)),
    };
    Ok(List {
        rejected,
        path,
        entries,
        normalization,
    })
}
fn capture(
    source: &Arc<SourceDocument>,
    path: JsonPointer,
    kind: ProjectRecordKind,
    limit: SourceRecordFieldCount,
) -> Result<Option<ProjectSourceRecord>, ProjectGroupError> {
    match ProjectSourceRecord::capture(source.clone(), path, kind, limit) {
        Ok(record) => Ok(Some(record)),
        Err(SourceRecordError::Shape) => Ok(None),
        Err(error) => Err(error.into()),
    }
}
fn pending(
    patch: &ProjectSourceRecord,
    limits: ProjectGroupLimits,
    rows: &mut Vec<Row>,
) -> Result<(List, Vec<PendingGroup>), ProjectGroupError> {
    let groups = list(patch, "groups", limits.groups.get())?;
    if groups.rejected {
        rows.push(Row::captured_omission(groups.path.clone()));
    }
    let mut pending = Vec::new();
    for path in &groups.entries {
        let Some(record) = capture(
            patch.source(),
            path.clone(),
            ProjectRecordKind::Group,
            limits.fields,
        )?
        else {
            rows.push(Row::omitted(path.clone(), Omission::InvalidValue));
            continue;
        };
        // Charge every nested pool before identity/collision/owner filtering.
        let members = list(&record, "members", limits.members.get())?;
        let inputs = list(&record, "exposed_inputs", limits.ports.get())?;
        let outputs = list(&record, "exposed_outputs", limits.ports.get())?;
        if let Some(field) = record.field("position")? {
            let _record = capture(
                patch.source(),
                field.path().clone(),
                ProjectRecordKind::Position,
                limits.fields,
            )?;
        }
        for path in inputs.entries.iter().chain(&outputs.entries) {
            let _record = capture(
                patch.source(),
                path.clone(),
                ProjectRecordKind::ExposedPort,
                limits.fields,
            )?;
        }
        let key = record
            .field("id")?
            .and_then(|field| serde_json::from_str::<SourceGroupId>(field.raw()).ok());
        pending.push(PendingGroup {
            record,
            key,
            members,
            inputs,
            outputs,
        });
    }
    Ok((groups, pending))
}
/// All source group IDs are censused before retaining siblings. Cross-group
/// member conflicts remove that reference everywhere, never choosing a first row.
pub fn convert_instrument_groups(
    context: ProjectGroupContext<'_>,
    parts: &GraphParts,
    allocation: AllocationBatch,
) -> Result<InstrumentGroupConversion, ProjectGroupError> {
    let source = context.owners.census().source();
    let key = ProjectOwnerKey::Instrument(context.source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = context
        .owners
        .resolve(source, &allocation, context.authority, key)?
    else {
        return Err(ProjectGroupError::Context);
    };
    let owner = *owner;
    let ProjectOwnerResolution::Unique(path) = context
        .owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(ProjectGroupError::Context);
    };
    let instrument = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        context.limits.fields,
    )?;
    let patch = instrument
        .field("patch")?
        .ok_or(ProjectGroupError::Context)?;
    let patch = ProjectSourceRecord::capture(
        source.clone(),
        patch.path().clone(),
        ProjectRecordKind::Patch,
        context.limits.fields,
    )?;
    if parts.bindings.targets() != Some(owner.graphs()) {
        return Err(ProjectGroupError::Context);
    }
    let (fields, allocation) = convert_groups(
        GroupContext {
            source,
            catalogue: context.catalogue,
            limits: context.limits,
        },
        owner.instrument(),
        patch,
        parts,
        allocation,
    )?;
    Ok(InstrumentGroupConversion {
        converted: ConvertedInstrumentGroups { owner, fields },
        allocation,
    })
}
struct GroupContext<'a> {
    source: &'a Arc<SourceDocument>,
    catalogue: &'a Catalogue,
    limits: ProjectGroupLimits,
}
struct PortContext<'a> {
    source: &'a Arc<SourceDocument>,
    catalogue: &'a Catalogue,
    fields: SourceRecordFieldCount,
}
impl GroupContext<'_> {
    fn port_context(&self) -> PortContext<'_> {
        PortContext {
            source: self.source,
            catalogue: self.catalogue,
            fields: self.limits.fields,
        }
    }
}
trait GroupGraphs {
    fn bindings(&self) -> &crate::conversion::graph_parts::GraphBindings;
    fn graph(
        &self,
        id: synth_project_v2::identity::GraphId,
    ) -> Option<&synth_project_v2::graph::GraphDefinition>;
}
impl GroupGraphs for GraphParts {
    fn bindings(&self) -> &crate::conversion::graph_parts::GraphBindings {
        &self.bindings
    }
    fn graph(
        &self,
        id: synth_project_v2::identity::GraphId,
    ) -> Option<&synth_project_v2::graph::GraphDefinition> {
        if self.voice.id == id {
            Some(&self.voice)
        } else if self.effects.id == id {
            Some(&self.effects)
        } else {
            None
        }
    }
}
impl GroupGraphs for crate::conversion::graph_parts::UnhostedGraphParts {
    fn bindings(&self) -> &crate::conversion::graph_parts::GraphBindings {
        &self.bindings
    }
    fn graph(
        &self,
        id: synth_project_v2::identity::GraphId,
    ) -> Option<&synth_project_v2::graph::GraphDefinition> {
        (self.graph.id == id).then_some(&self.graph)
    }
}
fn convert_groups(
    context: GroupContext<'_>,
    instrument: InstrumentId,
    patch: ProjectSourceRecord,
    parts: &GraphParts,
    mut allocation: AllocationBatch,
) -> Result<(BoundGroups, AllocationBatch), ProjectGroupError> {
    let source = context.source;
    if !parts.bindings.binds_source(source, patch.path())
        || parts.voice.id
            != parts
                .bindings
                .targets()
                .ok_or(ProjectGroupError::Context)?
                .voice()
        || parts.effects.id
            != parts
                .bindings
                .targets()
                .ok_or(ProjectGroupError::Context)?
                .effects()
    {
        return Err(ProjectGroupError::Context);
    }
    let mut rows = Vec::new();
    let (group_list, pending) = pending(&patch, context.limits, &mut rows)?;
    let mut counts = BTreeMap::new();
    for group in &pending {
        if let Some(key) = group.key {
            *counts.entry(key).or_insert(0usize) += 1;
        }
    }
    let mut retained = Vec::new();
    for group in pending {
        if group.key.is_none_or(|key| counts.get(&key) != Some(&1)) {
            rows.push(Row::omitted(
                group.record.path().clone(),
                Omission::InvalidIdentity,
            ));
            continue;
        }
        let members = references::members(&group.members, source, parts, &mut rows)?;
        retained.push((group, members));
    }
    let mut memberships = BTreeMap::<NodeId, usize>::new();
    for (_, members) in &retained {
        for node in &members.all {
            *memberships.entry(*node).or_default() += 1;
        }
    }
    let mut groups = Vec::new();
    for (pending, members) in retained {
        let id = allocation.allocate::<GroupId>()?;
        groups.push(convert_group(
            &context,
            parts,
            id,
            pending,
            members,
            &memberships,
            &mut rows,
        )?);
    }
    rows.push(Row::mapped(
        group_list.path,
        Target::Layout("/groups".into()),
        group_list
            .normalization
            .or(Some(Normalization::SourceSetter)),
    ));
    let layout = GraphLayout {
        version: EditorLayoutVersion,
        id: allocation.allocate()?,
        scope: EditorLayoutScope::Instrument { instrument },
        nodes: parts.positions.clone(),
        groups,
        viewport: None,
    };
    rows.push(Row::mapped(
        patch.path().clone(),
        Target::LayoutEntity,
        None,
    ));
    rows.push(Row::mapped(
        patch.path().clone(),
        Target::Layout("/viewport".into()),
        Some(Normalization::NativeAbsence),
    ));
    let mut graphs = [parts.voice.clone(), parts.effects.clone()];
    for graph in &mut graphs {
        graph.output = None;
        graph.canonicalize();
    }
    Ok((
        BoundGroups {
            source: source.clone(),
            instrument,
            targets: parts.bindings.targets().ok_or(ProjectGroupError::Context)?,
            revision: context.catalogue.source_revision().to_owned(),
            layout,
            rows,
            graphs,
        },
        allocation,
    ))
}
/// Groups/layout constructed from a real standalone Patch, with no project owner.
#[derive(Debug)]
#[must_use]
pub struct ConvertedStandaloneGroups {
    fields: BoundGroups,
}
impl ConvertedStandaloneGroups {
    pub fn layout(&self) -> &GraphLayout {
        &self.fields.layout
    }
}
#[derive(Debug)]
#[must_use]
pub struct StandaloneGroupConversion {
    pub converted: ConvertedStandaloneGroups,
    pub allocation: AllocationBatch,
}
pub fn convert_standalone_groups(
    source: Arc<SourceDocument>,
    instrument: InstrumentId,
    catalogue: &Catalogue,
    limits: ProjectGroupLimits,
    parts: &GraphParts,
    allocation: AllocationBatch,
) -> Result<StandaloneGroupConversion, ProjectGroupError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::Patch) {
        return Err(ProjectGroupError::Context);
    }
    let patch = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Patch,
        limits.fields,
    )?;
    let (fields, allocation) = convert_groups(
        GroupContext {
            source: &source,
            catalogue,
            limits,
        },
        instrument,
        patch,
        parts,
        allocation,
    )?;
    Ok(StandaloneGroupConversion {
        converted: ConvertedStandaloneGroups { fields },
        allocation,
    })
}

fn convert_group(
    context: &GroupContext<'_>,
    parts: &GraphParts,
    id: GroupId,
    pending: PendingGroup,
    members: Members,
    memberships: &BTreeMap<NodeId, usize>,
    rows: &mut Vec<Row>,
) -> Result<ModuleGroup, ProjectGroupError> {
    let record = pending.record;
    let mut transfers = Vec::new();
    let name = text(
        Some(&record),
        record.path(),
        "name",
        "/name",
        "",
        false,
        &mut transfers,
    )?;
    let color = patch_metadata::color(&record, &mut transfers)?;
    let collapsed_field = record.field("collapsed")?;
    let collapsed = collapsed_field
        .as_ref()
        .and_then(|field| serde_json::from_str::<bool>(field.raw()).ok());
    if let Some(field) = &collapsed_field
        && collapsed.is_none()
        && field.raw().starts_with(['{', '['])
    {
        rows.push(Row::captured_omission(field.path().clone()));
    }
    rows.push(Row::mapped(
        field_path(&record, "collapsed")?,
        Target::Group(id, "/collapsed".into()),
        collapsed.is_none().then_some(Normalization::NativeDefault),
    ));
    let position = position(&record, id, context.limits.fields, rows)?;
    for Transfer {
        source,
        destination,
        normalization,
        origin: _,
    } in transfers
    {
        if matches!(
            normalization,
            Some(Normalization::NativeDefault | Normalization::NativeAbsence)
        ) && let Some(field) = record.field(destination.trim_start_matches('/'))?
            && field.raw().starts_with(['{', '['])
        {
            rows.push(Row::captured_omission(field.path().clone()));
        }
        rows.push(Row::mapped(
            source,
            Target::Group(id, destination),
            normalization,
        ));
    }
    let mut kept = Vec::new();
    let mut seen = BTreeMap::new();
    for (path, node) in members.entries {
        if memberships.get(&node) != Some(&1) {
            rows.push(Row::omitted(path, Omission::InvalidTopology));
            continue;
        }
        let (index, duplicate) = match seen.get(&node) {
            Some(index) => (*index, true),
            None => {
                let index = kept.len();
                kept.push(node);
                seen.insert(node, index);
                (index, false)
            }
        };
        rows.push(Row::mapped(
            path,
            Target::Group(id, format!("/members/{index}")),
            duplicate.then_some(Normalization::SourceSetter),
        ));
    }
    rows.push(Row::mapped(
        pending.members.path,
        Target::Group(id, "/members".into()),
        pending
            .members
            .normalization
            .or(Some(Normalization::SourceSetter)),
    ));
    let inputs = references::ports(
        &context.port_context(),
        parts,
        &pending.inputs,
        references::PortTarget {
            group: id,
            kept: &kept,
            source_members: &members.all,
            direction: PortDirection::Input,
        },
        rows,
    )?;
    let outputs = references::ports(
        &context.port_context(),
        parts,
        &pending.outputs,
        references::PortTarget {
            group: id,
            kept: &kept,
            source_members: &members.all,
            direction: PortDirection::Output,
        },
        rows,
    )?;
    for path in record.unknown_fields() {
        rows.push(Row::omitted(path.clone(), Omission::UnknownField));
    }
    rows.push(Row::mapped(
        field_path(&record, "id")?,
        Target::GroupEntity(id),
        None,
    ));
    rows.push(Row {
        captured_only: false,
        source: record.path().clone(),
        target: None,
        disposition: Disposition::Unqualified(id, "v1_group_editor_load_projection"),
    });
    Ok(ModuleGroup {
        id,
        name,
        color,
        position,
        collapsed: collapsed.unwrap_or(false),
        members: kept,
        inputs,
        outputs,
    })
}
fn position(
    record: &ProjectSourceRecord,
    id: GroupId,
    limit: SourceRecordFieldCount,
    rows: &mut Vec<Row>,
) -> Result<CanvasPosition, ProjectGroupError> {
    let position_path = field_path(record, "position")?;
    let position = record
        .field("position")?
        .map(|field| {
            capture(
                record.source(),
                field.path().clone(),
                ProjectRecordKind::Position,
                limit,
            )
        })
        .transpose()?
        .flatten();
    if let Some(position) = &position {
        for path in position.unknown_fields() {
            rows.push(Row::omitted(path.clone(), Omission::UnknownField));
        }
    }
    let mut coordinate = |axis: &str| -> Result<CanvasCoordinate, ProjectGroupError> {
        let field = position
            .as_ref()
            .map(|position| position.field(axis))
            .transpose()?
            .flatten();
        let decoded = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<f32>(field.raw()).ok())
            .filter(|value| value.is_finite());
        if let Some(field) = &field
            && decoded.is_none()
            && field.raw().starts_with(['{', '['])
        {
            rows.push(Row::captured_omission(field.path().clone()));
        }
        let value = CanvasCoordinate::try_from(decoded.unwrap_or(0.0))?;
        let normalization = match decoded {
            None => Some(Normalization::NativeDefault),
            Some(decoded) if decoded.to_bits() != value.as_f32().to_bits() => {
                Some(Normalization::SourceType)
            }
            Some(decoded)
                if field
                    .as_ref()
                    .is_some_and(|field| decimal_changed(field.raw(), decoded)) =>
            {
                Some(Normalization::SourceNumeric)
            }
            Some(_) => None,
        };
        let path = match &position {
            Some(position) => field_path(position, axis)?,
            None => position_path.clone(),
        };
        rows.push(Row::mapped(
            path,
            Target::Group(id, format!("/position/{axis}")),
            normalization,
        ));
        Ok(value)
    };
    Ok(CanvasPosition {
        x: coordinate("x")?,
        y: coordinate("y")?,
    })
}
