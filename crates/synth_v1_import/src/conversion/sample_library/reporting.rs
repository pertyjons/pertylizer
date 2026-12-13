//! Immutable value traces, resolved against stable IDs in the final candidate.
use super::*;
use crate::conversion::report::{
    CapabilityId, Normalization, NumericEvidence, PolicyId, ReportAction, ReportBuilder,
    ReportDestination, ReportOwner, SampleMappings, SnapshotFieldPath,
};

#[derive(Debug, Clone, Copy)]
pub(super) enum Field {
    Id,
    Name,
    Description,
    Root,
    Crop,
    Loop,
    Origin,
    CropStart,
    CropEnd,
    LoopStart,
    LoopEnd,
    Crossfade,
}
impl Field {
    fn path(self) -> &'static str {
        match self {
            Self::Id => "/id",
            Self::Name => "/name",
            Self::Description => "/description",
            Self::Root => "/defaults/root_key",
            Self::Crop => "/defaults/crop",
            Self::Loop => "/defaults/loop_region",
            Self::Origin => "/source/origin",
            Self::CropStart => "/defaults/crop/start",
            Self::CropEnd => "/defaults/crop/end",
            Self::LoopStart => "/defaults/loop_region/region/start",
            Self::LoopEnd => "/defaults/loop_region/region/end",
            Self::Crossfade => "/defaults/loop_region/crossfade",
        }
    }
}
#[derive(Debug)]
pub(super) enum Disposition {
    Exact,
    Normalized(Normalization, &'static str, Option<NumericEvidence>),
    Omitted(Omission),
    Unqualified(&'static str),
}
#[derive(Debug)]
pub(super) struct TraceRow {
    pub coordinate: SourceCoordinate,
    pub target: Option<(SampleId, Field)>,
    pub disposition: Disposition,
    pub anchor_only: bool,
    pub rejected_compound: bool,
    pub dependency: Option<MetadataDependency>,
}
#[derive(Debug, Clone, Copy)]
pub(super) enum MetadataDependencyKind {
    Omitted,
    Undeclared,
}
/// Created only by the actual metadata/resource census, without a native ID.
#[derive(Debug)]
pub(super) struct MetadataDependency {
    source: SourceSampleId,
    coordinate: SourceCoordinate,
    kind: MetadataDependencyKind,
}
impl MetadataDependency {
    pub(super) fn new(
        source: SourceSampleId,
        coordinate: SourceCoordinate,
        kind: MetadataDependencyKind,
    ) -> Self {
        Self {
            source,
            coordinate,
            kind,
        }
    }
    pub(super) fn reason(&self) -> Omission {
        match self.kind {
            MetadataDependencyKind::Omitted => Omission::DependentOmission,
            MetadataDependencyKind::Undeclared => Omission::MissingAsset,
        }
    }
    fn emit(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let pair = report
            .captured_pair()
            .ok_or(ReportError::StandaloneCaptureRequired)?;
        self.validate_coordinate(pair)?;
        report.record_at_interpreted(
            self.coordinate.clone(),
            ReportAction::Omitted {
                reason: self.reason(),
            },
        )
    }
    fn validate_coordinate(
        &self,
        pair: &crate::conversion::source::StandaloneSamplerCapture,
    ) -> Result<(), ReportError> {
        if !self.coordinate.belongs_to(pair.library_export())
            || self.coordinate.member().as_str() != "metadata.json"
            || self.coordinate.pointer().as_str().is_empty()
        {
            return Err(ReportError::Source);
        }
        let member = self
            .coordinate
            .capture()
            .member(self.coordinate.member())
            .ok_or(ReportError::Source)?;
        let object = member
            .value(self.coordinate.pointer())
            .is_some_and(|raw| raw.starts_with('{'));
        let id_path = self
            .coordinate
            .pointer()
            .member(if object { "id" } else { "0" });
        let source = member
            .value(&id_path)
            .and_then(|raw| raw.parse::<u64>().ok())
            .map(SourceSampleId::new);
        if source != Some(self.source) {
            return Err(ReportError::Source);
        }
        Ok(())
    }
}
/// Source capture and expected immutable Sample records, without native asset
/// leases. Consumed once into the final candidate's report or rejected atomically.
#[derive(Debug)]
#[must_use]
pub struct LibraryTrace {
    pub(super) capture: Arc<SourceCapture>,
    pub(super) namespace: ProjectNamespace,
    pub(super) catalogue: String,
    pub(super) expected: Vec<SampleAsset>,
    pub(super) decoded: Vec<(SampleId, SampleDecodeEvidence)>,
    pub(super) rows: Vec<TraceRow>,
    pub(super) empty_metadata: Option<(SourceCoordinate, bool)>,
    pub(super) source_records: std::collections::BTreeMap<SampleId, SourceCoordinate>,
}
impl LibraryTrace {
    pub(crate) fn emit_captured_report(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<(), ReportError> {
        use crate::conversion::report::{CapturedEvidence, CapturedOrigin, CapturedStage};
        let pair = Arc::clone(
            report
                .captured_pair()
                .ok_or(ReportError::StandaloneCaptureRequired)?,
        );
        if !self.belongs_to(pair.library_export())
            || self.namespace != report.target().namespace()
            || !report.binds_catalogue(&self.catalogue)
        {
            return Err(report.reject(ReportError::Source));
        }
        report.with_captured_origin(CapturedOrigin::Library, |report| {
            let mut locations = std::collections::BTreeMap::new();
            for (index, actual) in report.target().sampling().samples().iter().enumerate() {
                if self
                    .expected
                    .iter()
                    .find(|expected| expected.id() == actual.id())
                    != Some(actual)
                {
                    return Err(ReportError::Destination);
                }
                locations.insert(actual.id(), index);
            }
            report.bind_sample_mappings(SampleMappings::new(
                Arc::clone(pair.library_export()),
                self.namespace,
                self.decoded
                    .iter()
                    .filter(|(id, _)| locations.contains_key(id))
                    .map(|(id, proof)| (proof.source_sample(), *id)),
            )?)?;
            report.record_captured(CapturedEvidence::export_project(Arc::clone(&pair))?)?;
            if let Some(empty) = CapturedEvidence::empty_metadata(Arc::clone(&pair))? {
                report.record_captured(empty)?;
            }
            for (id, proof) in &self.decoded {
                if locations.contains_key(id) {
                    report.record_sample_decode(proof.clone())?;
                    report.record_at_interpreted(
                        proof.coordinate().clone(),
                        ReportAction::Unqualified {
                            owner: ReportOwner::entity(*id),
                            capability: CapabilityId::new("pcm_decoding".into())?,
                        },
                    )?;
                } else {
                    report.record_captured(CapturedEvidence::unused(
                        Arc::clone(&pair),
                        &self,
                        *id,
                        false,
                    )?)?;
                    if self.source_records.contains_key(id) {
                        report.record_captured(CapturedEvidence::unused(
                            Arc::clone(&pair),
                            &self,
                            *id,
                            true,
                        )?)?;
                    }
                }
            }
            for row in self.rows {
                if let Some(dependency) = row.dependency {
                    dependency.emit(report)?;
                    continue;
                }
                if row.coordinate.member().as_str() == "metadata.json"
                    && matches!(
                        row.disposition,
                        Disposition::Omitted(Omission::MissingAsset | Omission::DependentOmission)
                    )
                {
                    return Err(ReportError::Source);
                }
                let action = match row.disposition {
                    Disposition::Omitted(reason) => ReportAction::Omitted { reason },
                    Disposition::Unqualified(capability) => ReportAction::Unqualified {
                        owner: ReportOwner::Document,
                        capability: CapabilityId::new(capability.into())?,
                    },
                    disposition => {
                        let (id, field) = row.target.ok_or(ReportError::Destination)?;
                        let Some(index) = locations.get(&id) else {
                            continue;
                        };
                        let destination = ReportDestination::SnapshotField {
                            field: SnapshotFieldPath::parse(format!(
                                "/resources/sampling/samples/{index}{}",
                                field.path()
                            ))?,
                        };
                        match disposition {
                            Disposition::Exact => ReportAction::Exact { destination },
                            Disposition::Normalized(reason, policy, evidence) => {
                                ReportAction::Normalized {
                                    destination,
                                    reason,
                                    policy: PolicyId::new(policy.into())?,
                                    evidence,
                                }
                            }
                            _ => return Err(ReportError::Destination),
                        }
                    }
                };
                let origin = if row.anchor_only {
                    CapturedOrigin::LibraryAnchor
                } else {
                    CapturedOrigin::Library
                };
                report.with_captured_origin(origin, |report| {
                    if row.rejected_compound {
                        report.record_at_interpreted(
                            row.coordinate.clone(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidValue,
                            },
                        )?;
                    }
                    report.record_at_interpreted(row.coordinate, action)
                })?;
            }
            Ok(())
        })?;
        report.complete_captured_stage(CapturedStage::Library)
    }
    /// Actual selected metadata record for a staged sample. Constructor/default
    /// anchors are absent; this observation does not prove package membership.
    pub fn source_record(&self, sample: SampleId) -> Option<&SourceCoordinate> {
        self.source_records.get(&sample)
    }
    pub(crate) fn decoded_sample(&self, sample: SampleId) -> Option<&SampleDecodeEvidence> {
        self.decoded
            .iter()
            .find_map(|(id, proof)| (*id == sample).then_some(proof))
    }
    pub(crate) fn belongs_to(&self, capture: &Arc<SourceCapture>) -> bool {
        Arc::ptr_eq(&self.capture, capture)
    }
    pub(crate) const fn namespace(&self) -> ProjectNamespace {
        self.namespace
    }
    pub(crate) fn catalogue(&self) -> &str {
        &self.catalogue
    }
    pub(crate) fn verifies_samples(&self, sampling: &SamplingData) -> bool {
        self.expected == sampling.samples()
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        match self.emit_checked(report) {
            Ok(()) => Ok(()),
            Err(error) => Err(report.reject(error)),
        }
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_catalogue(&self.catalogue) || !report.binds_source(self.capture.primary())
        {
            return Err(ReportError::Source);
        }
        let mut locations = HashMap::new();
        for expected in &self.expected {
            let (index, actual) = report
                .candidate()?
                .data()
                .sampling
                .samples()
                .iter()
                .enumerate()
                .find(|(_, actual)| actual.id() == expected.id())
                .ok_or(ReportError::Destination)?;
            if actual != expected {
                return Err(ReportError::Destination);
            }
            locations.insert(actual.id(), format!("/sampling/samples/{index}"));
        }
        if let Some((coordinate, typed)) = self.empty_metadata {
            // Captured reports already use their EmptySourceContainer evidence.
            // A complete project instead binds this empty source pool to the
            // native pool, which may also contain independently decoded WAVs.
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse("/sampling/samples".into())?,
            };
            let action = if !typed {
                ReportAction::Normalized {
                    destination,
                    reason: Normalization::SourceRepair,
                    policy: PolicyId::new("v1_metadata_empty_pool_salvage_v1".into())?,
                    evidence: None,
                }
            } else if report.candidate()?.data().sampling.samples().is_empty() {
                ReportAction::Exact { destination }
            } else {
                ReportAction::Normalized {
                    destination,
                    reason: Normalization::SourceType,
                    policy: PolicyId::new("v1_empty_metadata_pool_then_decoded_samples_v1".into())?,
                    evidence: None,
                }
            };
            report.record_at_interpreted(coordinate, action)?;
        }
        let pairs = self
            .decoded
            .iter()
            .map(|(id, proof)| (proof.source_sample(), *id));
        report.bind_sample_mappings(SampleMappings::new(
            self.capture.clone(),
            self.namespace,
            pairs,
        )?)?;
        for (id, proof) in self.decoded {
            report.record_sample_decode(proof.clone())?;
            report.record_at_interpreted(
                proof.coordinate().clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(id),
                    capability: CapabilityId::new("pcm_decoding".into())?,
                },
            )?;
        }
        for row in self.rows {
            let action = match row.disposition {
                Disposition::Omitted(reason) => ReportAction::Omitted { reason },
                Disposition::Unqualified(capability) => ReportAction::Unqualified {
                    owner: ReportOwner::Document,
                    capability: CapabilityId::new(capability.into())?,
                },
                disposition => {
                    let (id, field) = row.target.ok_or(ReportError::Destination)?;
                    let base = locations.get(&id).ok_or(ReportError::Destination)?;
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(format!("{base}{}", field.path()))?,
                    };
                    match disposition {
                        Disposition::Exact => ReportAction::Exact { destination },
                        Disposition::Normalized(reason, policy, evidence) => {
                            ReportAction::Normalized {
                                destination,
                                reason,
                                policy: PolicyId::new(policy.into())?,
                                evidence,
                            }
                        }
                        _ => return Err(ReportError::Destination),
                    }
                }
            };
            if let ReportAction::Omitted { reason } = action {
                report.omit_at_interpreted_value(row.coordinate, reason)?;
            } else {
                if row.rejected_compound {
                    report.omit_at_interpreted_value(
                        row.coordinate.clone(),
                        Omission::InvalidValue,
                    )?;
                }
                report.record_at_interpreted(row.coordinate, action)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod dependency_controls {
    use super::*;
    use crate::conversion::source::*;
    #[test]
    fn resource_dependency_witness_rejects_a_different_record_id_and_scope() {
        let limits = CaptureLimits {
            members: SourceMemberCount::new(3),
            names: SourceNameBytes::new(1000),
            payload: SourcePayloadBytes::new(10000),
            values: JsonValueCount::new(1000),
            pointers: JsonPointerBytes::new(10000),
            depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            primary: synth_project_v2::format::FormatReadLimits::DEFAULT,
        };
        let mut export = SourceCaptureBuilder::bundle(SourceMemberCount::new(2), limits).unwrap();
        let member = SourceMemberName::parse("metadata.json".into()).unwrap();
        export
            .admit_member(
                &SourceMemberName::parse("project.json".into()).unwrap(),
                br#"{"file_type":"project","version":"1.0"}"#,
            )
            .unwrap();
        export
            .admit_member(&member, br#"{"samples":[{"id":7},[8]]}"#)
            .unwrap();
        let pair = StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            b"{}",
            Arc::new(export.finish().unwrap()),
            limits,
        )
        .unwrap();
        for (index, id) in [(0, 7), (1, 8)] {
            let coordinate = pair
                .library_export()
                .coordinate(
                    &member,
                    JsonPointer::parse(format!("/samples/{index}")).unwrap(),
                )
                .unwrap();
            MetadataDependency::new(
                SourceSampleId::new(id),
                coordinate.clone(),
                MetadataDependencyKind::Undeclared,
            )
            .validate_coordinate(&pair)
            .unwrap();
            assert!(matches!(
                MetadataDependency::new(
                    SourceSampleId::new(id + 1),
                    coordinate,
                    MetadataDependencyKind::Undeclared
                )
                .validate_coordinate(&pair),
                Err(ReportError::Source)
            ));
        }
        let foreign = pair
            .source()
            .coordinate(&pair.source().primary_member_name(), JsonPointer::root())
            .unwrap();
        assert!(matches!(
            MetadataDependency::new(
                SourceSampleId::new(7),
                foreign,
                MetadataDependencyKind::Omitted
            )
            .validate_coordinate(&pair),
            Err(ReportError::Source)
        ));
    }
}
