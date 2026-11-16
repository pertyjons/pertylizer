//! Standalone authoring bodies and export images, sharing canonical project types.
//!
//! Deserialization grants no authority. Complete body validation checks context,
//! census and exact resource closure, retaining its actual immutable assets.
//! Neither candidates nor validated bodies grant project/file/publication authority.
//! Versioned JSON-member admission lives in `format::package`; archive I/O and
//! application import remain separate.
//! External adapters must enforce trusted input and allocation limits before
//! decoding these owned candidate bodies.
//! Native JSON admission must use the crate's strict JSON adapter.

use serde::{Deserialize, Serialize};

mod extraction;
mod portability;
pub use extraction::{
    ExportItemCount, PackageExportError, PackageExportOptions, PackageExportSelection,
    PackageExtractionChange, PackageExtractionReport, PreparedPackageExport, PresetExportSelection,
    SelectionReportCount, TemplateGroupSelection, prepare_preset_export, prepare_template_export,
};
mod validation;
pub use portability::{
    PackageProvenanceRedaction, PortablePackageError, PreparedPortablePackage,
    ProvenanceRedactionCount, prepare_portable_package,
};
pub use validation::{PackageValidationError, ValidatedPreset, ValidatedTemplate};

use crate::{
    document::{InstrumentInstance, PatchDefinition},
    editor::GraphLayout,
    graph::{DspGraphRole, GraphDefinition},
    identity::{AllocationState, NodeId, TuningId},
    sampling::SamplingData,
    schema::required_option,
    tuning::TuningDefinition,
    values::{GlideTime, ProjectColor, ProjectSeed},
};

/// Candidate resources. Package admission must reject rows outside the exact
/// closure of its selected content and conditional inherited context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageResources {
    pub allocation: AllocationState,
    pub sampling: SamplingData,
    pub tunings: Vec<TuningDefinition>,
}

/// Historical source information only; importing it never replaces a project
/// seed or promises the same randomness after identities are remapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum SourceSeedProvenance {
    Unseeded,
    Value(ProjectSeed),
    Redacted,
}

/// Unvalidated conditional values from a declared source-project context.
/// Presence is not an attestation of origin and never creates an OpenInstance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceContextCandidate {
    #[serde(deserialize_with = "required_option")]
    pub inherited_tuning: Option<TuningId>,
    #[serde(deserialize_with = "required_option")]
    pub inherited_glide: Option<GlideTime>,
    pub seed_provenance: SourceSeedProvenance,
}

/// One canonical root. A bare patch has no invented performance/channel state.
/// External tagging preserves source tokens for canonical nested scalar readers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PresetContent {
    Patch(Box<PatchDefinition>),
    Instrument(Box<InstrumentInstance>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetCandidate {
    pub resources: PackageResources,
    #[serde(deserialize_with = "required_option")]
    pub source_context: Option<SourceContextCandidate>,
    pub content: PresetContent,
    pub layouts: Vec<GraphLayout>,
}

/// Closed template metadata vocabulary, independent of a module/graph schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TemplateCategory {
    Voice,
    Effect,
    Utility,
    Tutorial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateMetadata {
    pub name: String,
    #[serde(deserialize_with = "required_option")]
    pub author_text: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub description: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub category: Option<TemplateCategory>,
    pub tags: Vec<String>,
    #[serde(deserialize_with = "required_option")]
    pub color: Option<ProjectColor>,
}

/// Candidate origin. Role/order consistency needs contextual validation; a
/// captured role is not a claim that a backend can execute this graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TemplateOrigin {
    Unhosted {},
    Captured {
        role: DspGraphRole,
        #[serde(deserialize_with = "required_option")]
        processing_order: Option<Vec<NodeId>>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateCandidate {
    pub resources: PackageResources,
    #[serde(deserialize_with = "required_option")]
    pub source_context: Option<SourceContextCandidate>,
    pub metadata: TemplateMetadata,
    pub origin: TemplateOrigin,
    pub graph: GraphDefinition,
    pub layout: GraphLayout,
}

#[cfg(test)]
use crate::sample_test_fixture as sample_map_fixture;
#[cfg(test)]
#[path = "../tests/support/standalone_fixture.rs"]
mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn strict_decoder_accepts_canonical_bodies_with_ordered_chain_origins() {
        let mut candidate = fixture::template();
        for role in [
            DspGraphRole::Channel,
            DspGraphRole::Master,
            DspGraphRole::Return,
        ] {
            candidate.origin = TemplateOrigin::Captured {
                role,
                processing_order: Some(candidate.graph.nodes.iter().map(|node| node.id).collect()),
            };
            let text = serde_json::to_string(&candidate).unwrap();
            let decoded: TemplateCandidate = crate::schema::json::from_str(&text).unwrap();
            assert_eq!(decoded, candidate);
        }
        let candidate = fixture::preset();
        let text = serde_json::to_string(&candidate).unwrap();
        assert_eq!(
            crate::schema::json::from_str::<PresetCandidate>(&text).unwrap(),
            candidate
        );
    }

    #[test]
    fn strict_decoder_refuses_positional_bodies_contexts_graphs_and_metadata() {
        fn positional(object: &Value, fields: &[&str]) -> Value {
            Value::Array(fields.iter().map(|field| object[*field].clone()).collect())
        }
        let original = serde_json::to_value(fixture::template()).unwrap();
        for (path, fields) in [
            (
                "",
                &[
                    "resources",
                    "source_context",
                    "metadata",
                    "origin",
                    "graph",
                    "layout",
                ][..],
            ),
            ("/resources", &["allocation", "sampling", "tunings"][..]),
            (
                "/metadata",
                &[
                    "name",
                    "author_text",
                    "description",
                    "category",
                    "tags",
                    "color",
                ][..],
            ),
            ("/graph", &["id", "nodes", "edges", "output"][..]),
            (
                "/layout",
                &["version", "id", "scope", "nodes", "groups", "viewport"][..],
            ),
        ] {
            let mut invalid = original.clone();
            *invalid.pointer_mut(path).unwrap() =
                positional(original.pointer(path).unwrap(), fields);
            let text = invalid.to_string();
            assert!(
                serde_json::from_str::<TemplateCandidate>(&text).is_ok(),
                "ordinary decoder baseline: {path}"
            );
            assert!(
                crate::schema::json::from_str::<TemplateCandidate>(&text).is_err(),
                "{path}"
            );
        }
        let context = serde_json::to_value(fixture::preset().source_context.unwrap()).unwrap();
        let text = positional(
            &context,
            &["inherited_tuning", "inherited_glide", "seed_provenance"],
        )
        .to_string();
        assert!(serde_json::from_str::<SourceContextCandidate>(&text).is_ok());
        assert!(crate::schema::json::from_str::<SourceContextCandidate>(&text).is_err());
    }

    #[test]
    fn strict_decoder_refuses_unknown_and_multikey_content_and_origin() {
        let preset = serde_json::to_value(fixture::preset()).unwrap();
        let instrument = preset["content"]["instrument"].clone();
        for content in [
            json!({"unknown":{}}),
            json!({"instrument":instrument,"patch":{}}),
        ] {
            let mut invalid = preset.clone();
            invalid["content"] = content;
            assert!(
                crate::schema::json::from_str::<PresetCandidate>(&invalid.to_string()).is_err()
            );
        }
        let template = serde_json::to_value(fixture::template()).unwrap();
        for origin in [
            json!({"unknown":{}}),
            json!({"unhosted":{},"captured":{"role":"channel","processing_order":[]}}),
            json!({"unhosted":{"role":"patch"}}),
            json!({"captured":{"role":"channel"}}),
            json!({"captured":{"role":"channel","processing_order":[],"extra":true}}),
        ] {
            let mut invalid = template.clone();
            invalid["origin"] = origin;
            assert!(
                crate::schema::json::from_str::<TemplateCandidate>(&invalid.to_string()).is_err()
            );
        }
    }
}
