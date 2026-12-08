//! Separate standalone syntax and explicitly chosen V1 library-export evidence.
use super::{
    CaptureError, CaptureLimits, ConversionSourceKind, SourceCapture, SourceCaptureBuilder,
    SourceMemberCount, SourceMemberName, StandaloneSourceKind,
};
use std::sync::Arc;

/// A declared resource binding scope, not original-session provenance, archive
/// I/O, project context for the standalone package, or native publication authority.
/// Missing resources belong only to the actual supplied V1 export's inventory.
#[derive(Debug)]
#[must_use]
pub struct StandaloneSamplerCapture {
    source: Arc<SourceCapture>,
    library_export: Arc<SourceCapture>,
}
impl StandaloneSamplerCapture {
    /// Re-admit both actual sources under cumulative data/work limits. The caller
    /// separately admits its held input and construction peak; these are no heap
    /// or physical-retention grants. Original export bytes/ordinals are preserved.
    pub fn from_library_export(
        kind: StandaloneSourceKind,
        primary: &[u8],
        library_export: Arc<SourceCapture>,
        limits: CaptureLimits,
    ) -> Result<Self, CaptureError> {
        if !library_export.is_bundle()
            || library_export.primary().kind() != ConversionSourceKind::Project
        {
            return Err(CaptureError::ResourceExportRequired);
        }
        let primary_builder = SourceCaptureBuilder::standalone_primary(kind, primary, limits)?;
        let remaining = primary_builder.remaining_limits()?;
        let mut resources = SourceCaptureBuilder::bundle(
            SourceMemberCount::new(library_export.members().count()),
            remaining,
        )?;
        let source = Arc::new(primary_builder.finish()?);
        let mut members: Vec<_> = library_export.members().collect();
        members.sort_unstable_by_key(|member| member.ordinal().get());
        let primary_name = library_export.primary_member_name();
        let project_file = SourceMemberName::parse("project.json".into())?;
        for member in members {
            let name = if member.name() == &primary_name {
                &project_file
            } else {
                member.name()
            };
            resources.admit_member(name, member.bytes())?;
        }
        let library_export = Arc::new(resources.finish()?);
        Ok(Self {
            source,
            library_export,
        })
    }
    pub fn source(&self) -> &Arc<SourceCapture> {
        &self.source
    }
    /// Actual declared export scope; using it does not assert an original session.
    pub fn library_export(&self) -> &Arc<SourceCapture> {
        &self.library_export
    }
}
