//! Additional captured standalone profile; old profile serializers stay unchanged.
use super::*;
#[cfg(test)]
mod tests;
use crate::conversion::{
    parameter_object::ParameterTarget,
    sampler::{
        SamplerMapBindings, SamplerReferenceInput, SamplerReferenceOutcome, SamplerReferenceRoute,
        StandaloneSamplerNodeTrace,
    },
    source::StandaloneSamplerCapture,
};
use synth_project_v2::{
    graph::{NodeDefinition, SamplerDefinition},
    identity::SampleMapId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapturedSourceScope {
    Standalone,
    LibraryExport,
}

pub(super) struct Inventories(pub Arc<StandaloneSamplerCapture>);
impl Serialize for Inventories {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        #[derive(Serialize)]
        struct Inventory {
            scope: CapturedSourceScope,
            #[serde(skip_serializing_if = "Option::is_none")]
            source_version: Option<&'static str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            binding_policy: Option<&'static str>,
            members: sources::SourceMembers,
        }
        let mut seq = serializer.serialize_seq(Some(2))?;
        seq.serialize_element(&Inventory {
            scope: CapturedSourceScope::Standalone,
            source_version: None,
            binding_policy: None,
            members: sources::SourceMembers(Arc::clone(self.0.source())),
        })?;
        seq.serialize_element(&Inventory {
            scope: CapturedSourceScope::LibraryExport,
            source_version: Some(match self.0.library_export().primary().version() {
                synth_project_v2::format::LegacyProjectVersion::V1_0 => "1.0",
                synth_project_v2::format::LegacyProjectVersion::V1_1 => "1.1",
            }),
            binding_policy: Some("explicit_declared_library_export_v1"),
            members: sources::SourceMembers(Arc::clone(self.0.library_export())),
        })?;
        seq.end()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Library,
    Graph,
    Metadata,
    Settings,
    Groups,
    Outputs,
    Interfaces,
    Creation,
}
/// Origins distinguish creation/default anchors from actual source rows. They
/// grant no descendant coverage; immutable emitters record each omitted leaf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    Graph,
    Parameters,
    Metadata,
    Settings,
    Groups,
    Outputs,
    Interfaces,
    Library,
    LibraryAnchor,
    Creation,
}
#[derive(Default)]
struct Pointers {
    direct: BTreeSet<JsonPointer>,
    subtrees: BTreeSet<JsonPointer>,
}
pub(super) struct State {
    pub(super) pair: Arc<StandaloneSamplerCapture>,
    stages: BTreeSet<Stage>,
    covered: BTreeMap<CapturedSourceScope, BTreeMap<SourceMemberName, Pointers>>,
}
impl State {
    pub(super) fn new(pair: Arc<StandaloneSamplerCapture>) -> Self {
        Self {
            pair,
            stages: BTreeSet::new(),
            covered: BTreeMap::new(),
        }
    }
    pub(super) fn scope(
        &self,
        coordinate: &SourceCoordinate,
    ) -> Result<CapturedSourceScope, ReportError> {
        if coordinate.belongs_to(self.pair.source()) {
            Ok(CapturedSourceScope::Standalone)
        } else if coordinate.belongs_to(self.pair.library_export()) {
            Ok(CapturedSourceScope::LibraryExport)
        } else {
            Err(ReportError::Source)
        }
    }
    pub(super) fn mark(&mut self, stage: Stage) -> Result<(), ReportError> {
        if !self.stages.insert(stage) {
            return Err(ReportError::Source);
        }
        Ok(())
    }
    pub(super) fn accept(&mut self, row: &Row) -> Result<(), ReportError> {
        let origin = row.origin;
        let coordinate = row.coordinate.as_ref().ok_or(ReportError::Source)?;
        let scope = self.scope(coordinate)?;
        if matches!(row.action, ReportAction::Unqualified { .. })
            || matches!(origin, Some(Origin::Creation | Origin::LibraryAnchor))
        {
            return Ok(());
        }
        let pointers = self
            .covered
            .entry(scope)
            .or_default()
            .entry(coordinate.member().clone())
            .or_default();
        pointers.direct.insert(coordinate.pointer().clone());
        let subtree = match &row.action {
            ReportAction::Captured { evidence } => evidence.subtree(),
            _ => false,
        };
        // Native creation rows and arbitrary primary-root omissions cannot
        // replace the complete standalone source owner's field dispositions.
        if subtree
            && !(scope == CapturedSourceScope::Standalone
                && coordinate.pointer().as_str().is_empty())
        {
            pointers.subtrees.insert(coordinate.pointer().clone());
        }
        Ok(())
    }
    fn covers(
        &self,
        scope: CapturedSourceScope,
        member: &SourceMemberName,
        path: &JsonPointer,
    ) -> bool {
        let Some(pointers) = self
            .covered
            .get(&scope)
            .and_then(|members| members.get(member))
        else {
            return false;
        };
        if pointers.direct.contains(path) {
            return true;
        }
        let mut parent = path.as_str();
        loop {
            if pointers.subtrees.contains(parent) {
                return true;
            }
            let Some((prefix, _)) = parent.rsplit_once('/') else {
                return false;
            };
            parent = prefix;
        }
    }
    pub(super) fn finish(&self) -> Result<(), ReportError> {
        use crate::conversion::source::{ConversionSourceKind, StandaloneSourceKind};
        let required = match self.pair.source().primary().kind() {
            ConversionSourceKind::Standalone(StandaloneSourceKind::Patch) => &[
                Stage::Library,
                Stage::Graph,
                Stage::Metadata,
                Stage::Settings,
                Stage::Groups,
                Stage::Outputs,
                Stage::Creation,
            ][..],
            ConversionSourceKind::Standalone(StandaloneSourceKind::GroupTemplate) => &[
                Stage::Library,
                Stage::Graph,
                Stage::Metadata,
                Stage::Interfaces,
                Stage::Creation,
            ][..],
            _ => return Err(ReportError::Source),
        };
        if required.iter().any(|stage| !self.stages.contains(stage)) {
            return Err(ReportError::Coverage);
        }
        for (scope, capture) in [
            (CapturedSourceScope::Standalone, self.pair.source()),
            (
                CapturedSourceScope::LibraryExport,
                self.pair.library_export(),
            ),
        ] {
            for member in capture.members() {
                if member.kind() == SourceMemberKind::Json {
                    for path in member.json_leaf_locations() {
                        if !self.covers(scope, member.name(), path) {
                            return Err(ReportError::Coverage);
                        }
                    }
                } else if !self.covers(scope, member.name(), &JsonPointer::root()) {
                    return Err(ReportError::Coverage);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Resolution {
    Available,
    Omitted,
    Undeclared,
}
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Assignment {
    Superseded,
    Final,
    OwnerOmitted,
}
#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct ReferenceOwner {
    graph: GraphId,
    node: NodeId,
}
#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct FinalBinding {
    map: SampleMapId,
    sample: Option<SampleId>,
}
#[derive(Serialize)]
pub(super) struct ReferenceWire {
    owner: Option<ReferenceOwner>,
    source_sample: synth_core::SampleId,
    route: SamplerReferenceRoute,
    resolution: Resolution,
    assignment: Assignment,
    final_binding: Option<FinalBinding>,
    numeric_changed: bool,
    type_changed: bool,
    unknown_choice: bool,
    policy: &'static str,
}
#[derive(Debug, Clone)]
enum Kind {
    Reference {
        target: ParameterTarget,
        expected: Option<SamplerDefinition>,
        bindings: Arc<SamplerMapBindings>,
        input: SamplerReferenceInput,
        outcome: SamplerReferenceOutcome,
        assignment: Assignment,
    },
    Unused {
        namespace: ProjectNamespace,
        sample: SampleId,
        proof: SampleDecodeEvidence,
        metadata: bool,
    },
    ExportProject,
    Empty {
        policy: &'static str,
    },
}
/// Issued by checked captured trace consumers. It is not a native asset pin,
/// decoder, storage grant or a public constructor for arbitrary claims.
#[derive(Debug, Clone)]
#[must_use]
pub struct CapturedEvidence {
    pair: Arc<StandaloneSamplerCapture>,
    coordinate: SourceCoordinate,
    kind: Kind,
}
impl CapturedEvidence {
    pub fn coordinate(&self) -> &SourceCoordinate {
        &self.coordinate
    }
    pub(crate) fn reference(
        trace: &StandaloneSamplerNodeTrace,
        index: usize,
    ) -> Result<Self, ReportError> {
        let event = trace
            .reference_events()
            .get(index)
            .ok_or(ReportError::Source)?;
        let pair = Arc::clone(trace.capture());
        let coordinate = if event.input().route() == SamplerReferenceRoute::ObjectId {
            pair.source()
                .coordinate(
                    event.coordinate().member(),
                    event.coordinate().pointer().member("sample_id"),
                )
                .map_err(|_| ReportError::Source)?
        } else {
            event.coordinate().clone()
        };
        let expected = match trace.expected() {
            Some(NodeDefinition::Sampler(expected)) => Some(expected.clone()),
            None => None,
            _ => return Err(ReportError::Destination),
        };
        let assignment = if expected.is_none() {
            Assignment::OwnerOmitted
        } else if index + 1 == trace.reference_events().len() {
            Assignment::Final
        } else {
            Assignment::Superseded
        };
        Ok(Self {
            pair,
            coordinate,
            kind: Kind::Reference {
                target: trace.target(),
                expected,
                bindings: Arc::clone(trace.bindings()),
                input: event.input().clone(),
                outcome: event.outcome(),
                assignment,
            },
        })
    }
    pub(crate) fn unused(
        pair: Arc<StandaloneSamplerCapture>,
        library: &crate::conversion::sample_library::LibraryTrace,
        sample: SampleId,
        metadata: bool,
    ) -> Result<Self, ReportError> {
        if !library.belongs_to(pair.library_export()) {
            return Err(ReportError::Source);
        }
        // The immutable census owns both the intended native ID and decode
        // witness; callers cannot pair an arbitrary absent ID with another WAV.
        let proof = library
            .decoded_sample(sample)
            .ok_or(ReportError::Source)?
            .clone();
        let coordinate = if metadata {
            library
                .source_record(sample)
                .ok_or(ReportError::Source)?
                .clone()
        } else {
            proof.coordinate().clone()
        };
        let evidence = Self {
            pair,
            coordinate,
            kind: Kind::Unused {
                namespace: library.namespace(),
                sample,
                proof,
                metadata,
            },
        };
        evidence.validate_unused_record()?;
        Ok(evidence)
    }
    fn validate_unused_record(&self) -> Result<(), ReportError> {
        let Kind::Unused {
            proof, metadata, ..
        } = &self.kind
        else {
            return Err(ReportError::Source);
        };
        if !proof.coordinate().belongs_to(self.pair.library_export())
            || !self.coordinate.belongs_to(self.pair.library_export())
        {
            return Err(ReportError::Source);
        }
        if *metadata {
            if self.coordinate.member().as_str() != "metadata.json"
                || self.coordinate.pointer().as_str().is_empty()
            {
                return Err(ReportError::Source);
            }
            let member = self
                .coordinate
                .capture()
                .member(self.coordinate.member())
                .ok_or(ReportError::Source)?;
            let raw = member
                .value(self.coordinate.pointer())
                .ok_or(ReportError::Source)?;
            let field = if raw.starts_with('{') {
                "id"
            } else if raw.starts_with('[') {
                "0"
            } else {
                return Err(ReportError::Source);
            };
            if member
                .value(&self.coordinate.pointer().member(field))
                .and_then(|raw| raw.parse::<u64>().ok())
                != Some(proof.source_sample().as_u64())
            {
                return Err(ReportError::Source);
            }
        }
        Ok(())
    }
    pub(crate) fn export_project(pair: Arc<StandaloneSamplerCapture>) -> Result<Self, ReportError> {
        let coordinate = pair
            .library_export()
            .coordinate(
                &pair.library_export().primary_member_name(),
                JsonPointer::root(),
            )
            .map_err(|_| ReportError::Source)?;
        Ok(Self {
            pair,
            coordinate,
            kind: Kind::ExportProject,
        })
    }
    pub(crate) fn empty_parameters(
        pair: Arc<StandaloneSamplerCapture>,
        module: &JsonPointer,
    ) -> Result<Option<Self>, ReportError> {
        let path = crate::conversion::project::graph_field_path(
            pair.source().primary(),
            module,
            crate::conversion::project::ProjectRecordKind::Module,
            "parameters",
        );
        Self::empty_at(
            pair,
            CapturedSourceScope::Standalone,
            path,
            "v1_empty_parameter_pool_v1",
        )
    }
    pub(crate) fn empty_metadata(
        pair: Arc<StandaloneSamplerCapture>,
    ) -> Result<Option<Self>, ReportError> {
        let name =
            SourceMemberName::parse("metadata.json".into()).map_err(|_| ReportError::Source)?;
        let Some(member) = pair.library_export().member(&name) else {
            return Ok(None);
        };
        let path = if member
            .value(&JsonPointer::root())
            .is_some_and(|raw| raw.starts_with('['))
        {
            JsonPointer::root().member("0")
        } else {
            JsonPointer::root().member("samples")
        };
        Self::empty_at(
            pair,
            CapturedSourceScope::LibraryExport,
            path,
            "v1_empty_metadata_pool_v1",
        )
    }
    fn empty_at(
        pair: Arc<StandaloneSamplerCapture>,
        scope: CapturedSourceScope,
        path: JsonPointer,
        policy: &'static str,
    ) -> Result<Option<Self>, ReportError> {
        let (capture, member) = match scope {
            CapturedSourceScope::Standalone => (pair.source(), pair.source().primary_member_name()),
            CapturedSourceScope::LibraryExport => (
                pair.library_export(),
                SourceMemberName::parse("metadata.json".into()).map_err(|_| ReportError::Source)?,
            ),
        };
        let Some(raw) = capture
            .member(&member)
            .and_then(|member| member.value(&path))
        else {
            return Ok(None);
        };
        if !empty_container(raw) {
            return Ok(None);
        }
        let coordinate = capture
            .coordinate(&member, path)
            .map_err(|_| ReportError::Source)?;
        Ok(Some(Self {
            pair,
            coordinate,
            kind: Kind::Empty { policy },
        }))
    }
    pub(super) fn subtree(&self) -> bool {
        matches!(
            self.kind,
            Kind::ExportProject | Kind::Unused { metadata: true, .. }
        )
    }
    pub(super) fn document_presence(&self) -> bool {
        matches!(self.kind, Kind::ExportProject)
    }
    pub(super) fn default_reference(&self) -> bool {
        matches!(&self.kind, Kind::Reference { input, .. } if matches!(input.route(), SamplerReferenceRoute::SourceDefault | SamplerReferenceRoute::NativeDefault))
    }
    pub(super) fn validate(
        &self,
        report: &ReportBuilder<'_>,
        coordinate: &SourceCoordinate,
    ) -> Result<(), ReportError> {
        if !report.binds_captured(&self.pair)
            || !sources::same_coordinate(coordinate, &self.coordinate)
        {
            return Err(ReportError::Source);
        }
        match &self.kind {
            Kind::Reference {
                target,
                expected,
                bindings,
                input,
                outcome,
                assignment,
            } => {
                if !Arc::ptr_eq(bindings.capture(), self.pair.library_export())
                    || bindings.namespace() != report.native.namespace()
                    || !report.binds_catalogue(input.provenance().revision())
                {
                    return Err(ReportError::Source);
                }
                match expected {
                    Some(expected)
                        if report.binds_node(
                            target.graph,
                            target.node,
                            &NodeDefinition::Sampler(expected.clone()),
                        ) => {}
                    None if !report.contains_node_allocation(target.node) => {}
                    _ => return Err(ReportError::Destination),
                }
                if matches!(assignment, Assignment::Final) {
                    let SamplerReferenceOutcome::Mapped(resource) = outcome else {
                        return Err(ReportError::Destination);
                    };
                    if expected
                        .as_ref()
                        .is_none_or(|node| node.map != resource.map())
                    {
                        return Err(ReportError::Destination);
                    }
                    bindings
                        .verify_projected_map(report.native.sampling(), resource.map())
                        .map_err(|_| ReportError::Destination)?;
                }
            }
            Kind::Unused {
                namespace,
                sample,
                proof,
                ..
            } => {
                if *namespace != report.native.namespace() {
                    return Err(ReportError::Source);
                }
                self.validate_unused_record()?;
                if report.identities.contains(&EntityIdentity::of(*sample))
                    || !proof.coordinate().belongs_to(self.pair.library_export())
                {
                    return Err(ReportError::Destination);
                }
            }
            Kind::ExportProject => {
                if !coordinate.belongs_to(self.pair.library_export())
                    || coordinate.member() != &self.pair.library_export().primary_member_name()
                    || !coordinate.pointer().as_str().is_empty()
                {
                    return Err(ReportError::Source);
                }
            }
            Kind::Empty { .. } => {
                if !coordinate
                    .capture()
                    .member(coordinate.member())
                    .and_then(|member| member.value(coordinate.pointer()))
                    .is_some_and(empty_container)
                {
                    return Err(ReportError::Source);
                }
            }
        }
        Ok(())
    }
    pub(super) fn wire(&self) -> ActionWire<'_> {
        match &self.kind {
            Kind::Reference {
                target,
                expected,
                input,
                outcome,
                assignment,
                ..
            } => ActionWire::StandaloneSamplerReference {
                observation: ReferenceWire {
                    owner: expected.as_ref().map(|_| ReferenceOwner {
                        graph: target.graph,
                        node: target.node,
                    }),
                    source_sample: input.source(),
                    route: input.route(),
                    resolution: match outcome {
                        SamplerReferenceOutcome::Mapped(_) => Resolution::Available,
                        SamplerReferenceOutcome::Omitted => Resolution::Omitted,
                        SamplerReferenceOutcome::Undeclared => Resolution::Undeclared,
                    },
                    assignment: *assignment,
                    final_binding: match (assignment, outcome) {
                        (Assignment::Final, SamplerReferenceOutcome::Mapped(resource)) => {
                            Some(FinalBinding {
                                map: resource.map(),
                                sample: resource.sample(),
                            })
                        }
                        _ => None,
                    },
                    numeric_changed: input.numeric_changed(),
                    type_changed: input.type_changed(),
                    unknown_choice: input.unknown_choice(),
                    policy: "v1_standalone_sampler_reference_v1",
                },
            },
            Kind::Unused {
                proof, metadata, ..
            } => ActionWire::ResourceNotSelected {
                source_sample: proof.source_sample(),
                resource_kind: if *metadata { "metadata_record" } else { "wave" },
                policy: "v1_standalone_resource_not_selected_v1",
            },
            Kind::ExportProject => ActionWire::ExportProjectExcluded {
                policy: "declared_library_export_project_excluded_v1",
            },
            Kind::Empty { policy } => ActionWire::EmptySourceContainer { policy },
        }
    }
}
fn empty_container(raw: &str) -> bool {
    raw.strip_prefix('{')
        .and_then(|inside| inside.strip_suffix('}'))
        .or_else(|| {
            raw.strip_prefix('[')
                .and_then(|inside| inside.strip_suffix(']'))
        })
        .is_some_and(|inside| inside.trim().is_empty())
}
