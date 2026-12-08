//! Empty native owner projections retain the original source pool disposition.
use super::*;
use crate::conversion::{
    report::{
        Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
        ReportError, SnapshotFieldPath,
    },
    source::{JsonPointer, SourceDocument},
};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PoolTarget {
    Instruments,
    Tracks,
    Returns,
    Sections,
    Patterns,
    NoteGraphs,
    ModGrids,
}
impl PoolTarget {
    fn path(self) -> &'static str {
        match self {
            Self::Instruments => "/instruments",
            Self::Tracks => "/tracks",
            Self::Returns => "/returns",
            Self::Sections => "/transport/sections",
            Self::Patterns => "/patterns",
            Self::NoteGraphs => "/note_graphs",
            Self::ModGrids => "/mod_grids",
        }
    }
    fn policy(self) -> &'static str {
        match self {
            Self::Instruments => "v1_instrument_pool_empty_v1",
            Self::Tracks => "v1_track_pool_empty_v1",
            Self::Returns => "v1_return_pool_empty_v1",
            Self::Sections => "v1_section_pool_empty_v1",
            Self::Patterns => "v1_pattern_pool_empty_v1",
            Self::NoteGraphs => "v1_note_graph_pool_empty_v1",
            Self::ModGrids => "v1_mod_grid_pool_empty_v1",
        }
    }
}
#[derive(Debug, Clone, Copy)]
enum InputOrigin {
    Present,
    Rejected,
    Missing,
}
#[derive(Debug)]
pub(super) struct EmptyPoolProjection {
    origin: InputOrigin,
    source: JsonPointer,
    normalization: Option<Normalization>,
}
impl EmptyPoolProjection {
    pub(super) fn emit(
        self,
        report: &mut ReportBuilder<'_>,
        target: PoolTarget,
    ) -> Result<(), ReportError> {
        let native = report.candidate()?.data();
        let empty = match target {
            PoolTarget::Instruments => native.instruments.is_empty(),
            PoolTarget::Tracks => native.tracks.is_empty(),
            PoolTarget::Returns => native.returns.is_empty(),
            PoolTarget::Sections => native.transport.sections.is_empty(),
            PoolTarget::Patterns => native.patterns.is_empty(),
            PoolTarget::NoteGraphs => native.note_graphs.is_empty(),
            PoolTarget::ModGrids => native.mod_grids.is_empty(),
        };
        if !empty && !matches!(target, PoolTarget::Tracks | PoolTarget::NoteGraphs) {
            return Err(ReportError::Destination);
        }
        // Track-set validation separately proves that only fresh derived automation
        // remains when this source instrument-track projection is empty.
        let (reason, policy) = if empty {
            (self.normalization, target.policy())
        } else if target == PoolTarget::NoteGraphs {
            match self.normalization {
                None => (
                    Some(Normalization::SourceType),
                    "v1_empty_note_graph_pool_then_derived_graphs_v1",
                ),
                Some(Normalization::SourceDefault) => (
                    Some(Normalization::SourceRepair),
                    "v1_note_graph_pool_default_then_derived_graphs_v1",
                ),
                Some(_) => (
                    Some(Normalization::SourceRepair),
                    "native_empty_note_graph_pool_then_derived_graphs_v1",
                ),
            }
        } else {
            match self.normalization {
                None => (
                    Some(Normalization::SourceType),
                    "v1_empty_source_tracks_then_derived_tracks_v1",
                ),
                Some(Normalization::SourceDefault) => (
                    Some(Normalization::SourceRepair),
                    "v1_source_tracks_source_default_then_derived_tracks_v1",
                ),
                Some(_) => (
                    Some(Normalization::SourceRepair),
                    "v1_source_tracks_native_empty_repair_then_derived_tracks_v1",
                ),
            }
        };
        let destination = ReportDestination::SnapshotField {
            field: SnapshotFieldPath::parse(target.path().into())?,
        };
        let action = match reason {
            None => ReportAction::Exact { destination },
            Some(reason) => ReportAction::Normalized {
                destination,
                reason,
                policy: PolicyId::new(policy.into())?,
                evidence: None,
            },
        };
        if matches!(self.origin, InputOrigin::Rejected) && report.is_complete_project() {
            report.omit_interpreted_value(self.source.clone(), Omission::InvalidValue)?;
        }
        match self.origin {
            InputOrigin::Present | InputOrigin::Rejected => {
                report.record_interpreted(self.source, action)
            }
            InputOrigin::Missing => report.record(self.source, action),
        }
    }
}
pub(super) fn empty_pool_projection(
    source: &Arc<SourceDocument>,
    pool: &ProjectOwnerPool,
    fields: SourceRecordFieldCount,
) -> Result<Option<EmptyPoolProjection>, SourceRecordError> {
    let root = JsonPointer::root();
    let _bounded_root = ProjectSourceRecord::capture(
        source.clone(),
        root.clone(),
        ProjectRecordKind::Project,
        fields,
    )?;
    let parent = pool.path().parent().unwrap_or_else(JsonPointer::root);
    let parent_array = source
        .value(&parent)
        .is_some_and(|raw| raw.starts_with('['));
    if parent != root
        && source
            .value(&parent)
            .is_some_and(|raw| raw.starts_with(['{', '[']))
    {
        let _bounded_song = ProjectSourceRecord::capture(
            source.clone(),
            parent.clone(),
            ProjectRecordKind::Song,
            fields,
        )?;
    }
    let normalization = match pool.disposition() {
        ProjectPoolDisposition::Present if !pool.entries().is_empty() => return Ok(None),
        ProjectPoolDisposition::Present => None,
        ProjectPoolDisposition::Absent => Some(Normalization::SourceDefault),
        ProjectPoolDisposition::Invalid
        | ProjectPoolDisposition::MissingRequired
        | ProjectPoolDisposition::MissingParent
        | ProjectPoolDisposition::InvalidParent => Some(Normalization::NativeDefault),
    };
    let path = match pool.disposition() {
        ProjectPoolDisposition::MissingParent | ProjectPoolDisposition::InvalidParent => parent,
        ProjectPoolDisposition::Absent | ProjectPoolDisposition::MissingRequired
            if parent_array =>
        {
            parent
        }
        _ => pool.path().clone(),
    };
    let origin = match pool.disposition() {
        ProjectPoolDisposition::Present | ProjectPoolDisposition::InvalidParent => {
            InputOrigin::Present
        }
        ProjectPoolDisposition::Invalid => InputOrigin::Rejected,
        ProjectPoolDisposition::Absent
        | ProjectPoolDisposition::MissingRequired
        | ProjectPoolDisposition::MissingParent => InputOrigin::Missing,
    };
    Ok(Some(EmptyPoolProjection {
        origin,
        source: path,
        normalization,
    }))
}
