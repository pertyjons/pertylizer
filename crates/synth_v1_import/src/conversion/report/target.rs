//! Borrow actual canonical result data; this view grants no owner authority.
use super::{ReportError, encode};
use crate::conversion::source::{JsonPointer, StandaloneSourceKind};
use std::collections::{BTreeMap, BTreeSet};
use synth_project_v2::{
    document::{InstrumentInstance, ProjectDocument},
    editor::GraphLayout,
    format::{
        SemanticProjectDigest,
        package::{SemanticPackageDigest, ValidatedPackage},
    },
    graph::{GraphDefinition, NodeDefinition},
    identity::{GraphId, NodeId, ProjectNamespace},
    identity_table::EntityIdentity,
    standalone::PresetContent,
};

#[derive(Clone, Copy)]
pub(crate) enum NativeReportTarget<'a> {
    Project(&'a ProjectDocument),
    Package(&'a ValidatedPackage),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetDigest {
    Project(SemanticProjectDigest),
    Package(SemanticPackageDigest),
}
impl TargetDigest {
    pub(super) fn project(self) -> Result<SemanticProjectDigest, ReportError> {
        match self {
            Self::Project(digest) => Ok(digest),
            Self::Package(_) => Err(ReportError::ProjectTargetRequired),
        }
    }
    pub(super) fn hex(self) -> String {
        let bytes = match self {
            Self::Project(digest) => digest.bytes(),
            Self::Package(digest) => digest.bytes(),
        };
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}
impl<'a> NativeReportTarget<'a> {
    pub(crate) fn sampling(self) -> &'a synth_project_v2::sampling::SamplingData {
        match self {
            Self::Project(project) => &project.data().sampling,
            Self::Package(synth_project_v2::format::package::ValidatedPackage::Preset(preset)) => {
                &preset.body().resources.sampling
            }
            Self::Package(synth_project_v2::format::package::ValidatedPackage::Template(
                template,
            )) => &template.body().resources.sampling,
        }
    }
    pub(crate) fn project(self) -> Result<&'a ProjectDocument, ReportError> {
        match self {
            Self::Project(project) => Ok(project),
            Self::Package(_) => Err(ReportError::ProjectTargetRequired),
        }
    }
    pub(super) fn package_kind(self) -> Option<&'static str> {
        match self {
            Self::Project(_) => None,
            Self::Package(ValidatedPackage::Preset(_)) => Some("preset"),
            Self::Package(ValidatedPackage::Template(_)) => Some("template"),
        }
    }
    pub(super) fn matches_source(self, kind: StandaloneSourceKind) -> bool {
        match (kind, self) {
            (StandaloneSourceKind::Patch, Self::Package(ValidatedPackage::Preset(preset))) => {
                preset.body().source_context.is_none()
                    && matches!(preset.body().content, PresetContent::Instrument(_))
            }
            (
                StandaloneSourceKind::GroupTemplate,
                Self::Package(ValidatedPackage::Template(template)),
            ) => {
                template.body().source_context.is_none()
                    && matches!(
                        template.body().origin,
                        synth_project_v2::standalone::TemplateOrigin::Unhosted {}
                    )
            }
            _ => false,
        }
    }
    pub(crate) fn namespace(self) -> ProjectNamespace {
        match self {
            Self::Project(project) => project.data().allocation.namespace(),
            Self::Package(ValidatedPackage::Preset(preset)) => {
                preset.body().resources.allocation.namespace()
            }
            Self::Package(ValidatedPackage::Template(template)) => {
                template.body().resources.allocation.namespace()
            }
        }
    }
    pub(super) fn identities(self) -> Result<BTreeSet<EntityIdentity>, ReportError> {
        Ok(match self {
            Self::Project(project) => project.identity_table()?.identities().collect(),
            Self::Package(ValidatedPackage::Preset(preset)) => {
                preset.identity_table().identities().collect()
            }
            Self::Package(ValidatedPackage::Template(template)) => {
                template.identity_table().identities().collect()
            }
        })
    }
    pub(crate) fn standalone_patch_metadata(
        self,
    ) -> Result<&'a synth_project_v2::document::PatchMetadata, ReportError> {
        Ok(&self.standalone_instrument()?.patch.metadata)
    }
    pub(crate) fn standalone_instrument(self) -> Result<&'a InstrumentInstance, ReportError> {
        match self {
            Self::Package(ValidatedPackage::Preset(preset)) => match &preset.body().content {
                PresetContent::Instrument(instrument) if preset.body().source_context.is_none() => {
                    Ok(instrument)
                }
                _ => Err(ReportError::Destination),
            },
            _ => Err(ReportError::Destination),
        }
    }
    pub(crate) fn unhosted_template(
        self,
    ) -> Result<&'a synth_project_v2::standalone::TemplateCandidate, ReportError> {
        match self {
            Self::Package(ValidatedPackage::Template(template))
                if template.body().source_context.is_none()
                    && template.body().graph.output.is_none()
                    && matches!(
                        template.body().origin,
                        synth_project_v2::standalone::TemplateOrigin::Unhosted {}
                    ) =>
            {
                Ok(template.body())
            }
            _ => Err(ReportError::Destination),
        }
    }
    pub(crate) fn is_unhosted_graph(self, graph: GraphId) -> bool {
        matches!(self, Self::Package(ValidatedPackage::Template(template))
            if template.body().graph.id == graph && template.body().graph.output.is_none()
                && template.body().source_context.is_none()
                && matches!(template.body().origin, synth_project_v2::standalone::TemplateOrigin::Unhosted {}))
    }
    pub(crate) fn instrument_pair(self, voice: GraphId, effects: GraphId) -> bool {
        let matches = |instrument: &InstrumentInstance| {
            instrument.patch.graph.id == voice && instrument.channel.inserts.id == effects
        };
        match self {
            Self::Project(project) => project.data().instruments.iter().any(matches),
            Self::Package(ValidatedPackage::Preset(preset)) => match &preset.body().content {
                PresetContent::Instrument(instrument) => matches(instrument),
                PresetContent::Patch(_) => false,
            },
            Self::Package(ValidatedPackage::Template(_)) => false,
        }
    }
    pub(crate) fn graph_location(self, id: GraphId) -> Option<(&'a GraphDefinition, JsonPointer)> {
        match self {
            Self::Project(project) => crate::conversion::graph_parts::graph_location(project, id),
            Self::Package(ValidatedPackage::Preset(preset)) => match &preset.body().content {
                PresetContent::Instrument(instrument) => {
                    let prefix = JsonPointer::root().member("content").member("instrument");
                    if instrument.patch.graph.id == id {
                        Some((
                            &instrument.patch.graph,
                            prefix.member("patch").member("graph"),
                        ))
                    } else if instrument.channel.inserts.id == id {
                        Some((
                            &instrument.channel.inserts,
                            prefix.member("channel").member("inserts"),
                        ))
                    } else {
                        None
                    }
                }
                PresetContent::Patch(patch) if patch.graph.id == id => Some((
                    &patch.graph,
                    JsonPointer::root()
                        .member("content")
                        .member("patch")
                        .member("graph"),
                )),
                PresetContent::Patch(_) => None,
            },
            Self::Package(ValidatedPackage::Template(template))
                if template.body().graph.id == id =>
            {
                Some((&template.body().graph, JsonPointer::root().member("graph")))
            }
            Self::Package(ValidatedPackage::Template(_)) => None,
        }
    }
    pub(crate) fn dsp_graph(self, id: GraphId) -> Option<&'a GraphDefinition> {
        self.graph_location(id).map(|(graph, _)| graph)
    }
    pub(crate) fn layout_locations(self) -> Vec<(&'a GraphLayout, JsonPointer)> {
        let (layouts, prefix) = match self {
            Self::Project(project) => (
                &project.data().editor.layouts,
                JsonPointer::root().member("editor").member("layouts"),
            ),
            Self::Package(ValidatedPackage::Preset(preset)) => (
                &preset.body().layouts,
                JsonPointer::root().member("layouts"),
            ),
            Self::Package(ValidatedPackage::Template(template)) => {
                return vec![(
                    &template.body().layout,
                    JsonPointer::root().member("layout"),
                )];
            }
        };
        layouts
            .iter()
            .enumerate()
            .map(|(index, layout)| (layout, prefix.member(&index.to_string())))
            .collect()
    }
    pub(super) fn nodes(self) -> BTreeMap<(GraphId, NodeId), &'a NodeDefinition> {
        let mut nodes = BTreeMap::new();
        let mut add = |graph: &'a GraphDefinition| {
            for node in &graph.nodes {
                nodes.insert((graph.id, node.id), &node.definition);
            }
        };
        match self {
            Self::Project(project) => {
                for capture in project.data().dsp_graph_captures() {
                    add(capture.graph());
                }
                for grid in &project.data().mod_grids {
                    for (node, definition) in grid.module_definitions() {
                        nodes.insert((grid.data().id, node), definition);
                    }
                }
            }
            Self::Package(ValidatedPackage::Preset(preset)) => match &preset.body().content {
                PresetContent::Instrument(instrument) => {
                    add(&instrument.patch.graph);
                    add(&instrument.channel.inserts);
                }
                PresetContent::Patch(patch) => add(&patch.graph),
            },
            Self::Package(ValidatedPackage::Template(template)) => add(&template.body().graph),
        }
        nodes
    }
    pub(super) fn body_json(self, limit: usize) -> Result<String, ReportError> {
        match self {
            Self::Project(project) => encode(project, limit),
            Self::Package(ValidatedPackage::Preset(preset)) => encode(preset.body(), limit),
            Self::Package(ValidatedPackage::Template(template)) => encode(template.body(), limit),
        }
    }
    pub(super) fn digest(self) -> Result<TargetDigest, ReportError> {
        Ok(match self {
            Self::Project(project) => TargetDigest::Project(SemanticProjectDigest::of(project)?),
            Self::Package(package) => TargetDigest::Package(package.semantic_digest()?),
        })
    }
}
