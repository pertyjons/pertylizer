//! Checked original-WAV/PCM witnesses and intended resource identity, never native asset pins.
use super::{CapabilityId, ReportAction, ReportError, ReportOwner, sources};
use crate::{
    authoring::legacy_sample_assets::LegacyWaveCapture,
    conversion::report::NativeReportTarget,
    conversion::source::{SourceCapture, SourceCoordinate, SourceMemberKind, SourceMemberName},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};
use synth_core::SampleId as SourceSampleId;
use synth_project_v2::{
    assets::AssetId,
    identity::{ProjectNamespace, SampleId},
    sampling::{SampleAsset, SampleOrigin},
};

pub(super) const POLICY: &str = "v1_wav_decode_v1";
/// Explicit intended identity; equal content never merges resource entities.
#[derive(Debug)]
#[must_use]
pub struct SampleMappings {
    capture: Arc<SourceCapture>,
    namespace: ProjectNamespace,
    rows: HashMap<SourceSampleId, SampleId>,
}
impl SampleMappings {
    pub fn new(
        capture: Arc<SourceCapture>,
        namespace: ProjectNamespace,
        pairs: impl IntoIterator<Item = (SourceSampleId, SampleId)>,
    ) -> Result<Self, ReportError> {
        let mut rows = HashMap::new();
        let mut targets = BTreeSet::new();
        for (source, target) in pairs {
            capture
                .wave_member(source)
                .map_err(|_| ReportError::Source)?;
            if rows.insert(source, target).is_some() || !targets.insert(target) {
                return Err(ReportError::Source);
            }
        }
        Ok(Self {
            capture,
            namespace,
            rows,
        })
    }
    pub fn target(&self, source: SourceSampleId) -> Option<SampleId> {
        self.rows.get(&source).copied()
    }
}
/// Prepared before the wave is consumed into canonical assets. Private fields
/// prevent claims from caller-supplied hashes or independently supplied PCM.
#[derive(Debug, Clone)]
#[must_use]
pub struct SampleDecodeEvidence {
    coordinate: SourceCoordinate,
    source: SourceSampleId,
    pcm: AssetId,
    original: AssetId,
}
impl SampleDecodeEvidence {
    pub fn capture(
        coordinate: SourceCoordinate,
        wave: &LegacyWaveCapture,
    ) -> Result<Self, ReportError> {
        let member = coordinate
            .capture()
            .wave_member(wave.key().source())
            .map_err(|_| ReportError::Source)?;
        if member.kind() != SourceMemberKind::Blob
            || !coordinate.pointer().as_str().is_empty()
            || member.name() != coordinate.member()
            || member.name().as_str() != wave.key().as_str()
            || member.bytes() != wave.original().bytes()
        {
            return Err(ReportError::Source);
        }
        Ok(Self {
            source: wave.key().source(),
            pcm: wave.pcm().id(),
            original: wave.original().id(),
            coordinate,
        })
    }
    pub fn coordinate(&self) -> &SourceCoordinate {
        &self.coordinate
    }
    pub const fn source_sample(&self) -> SourceSampleId {
        self.source
    }
    pub const fn pcm(&self) -> AssetId {
        self.pcm
    }
}
/// Holds only intended IDs, source coordinates and captured scalar diagnostics.
#[derive(Default)]
pub(super) struct DecodeState {
    mappings: Option<SampleMappings>,
    decoded: BTreeMap<ReportOwner, SampleDecodeEvidence>,
    decoded_members: BTreeSet<SourceMemberName>,
    omitted: BTreeSet<SourceMemberName>,
    captured: BTreeMap<SampleId, String>,
}
impl DecodeState {
    pub(super) fn binds_capture(&self, capture: &Arc<SourceCapture>) -> bool {
        self.mappings
            .as_ref()
            .is_some_and(|mappings| Arc::ptr_eq(&mappings.capture, capture))
    }
    pub(super) fn binds_reference(
        &self,
        capture: &Arc<SourceCapture>,
        source: SourceSampleId,
        sample: Option<SampleId>,
    ) -> bool {
        self.mappings.as_ref().is_some_and(|mappings| {
            Arc::ptr_eq(&mappings.capture, capture)
                && if source.as_u64() == 0 {
                    sample.is_none()
                } else {
                    mappings.target(source).is_some() && mappings.target(source) == sample
                }
        })
    }

    pub(super) fn bind(
        &mut self,
        mappings: SampleMappings,
        capture: &Arc<SourceCapture>,
        native: NativeReportTarget<'_>,
    ) -> Result<(), ReportError> {
        if self.mappings.is_some()
            || !Arc::ptr_eq(&mappings.capture, capture)
            || mappings.namespace != native.namespace()
        {
            return Err(ReportError::Source);
        }
        for target in mappings.rows.values() {
            sample(native, *target)?;
        }
        self.mappings = Some(mappings);
        Ok(())
    }
    pub(super) fn target(&self, evidence: &SampleDecodeEvidence) -> Result<SampleId, ReportError> {
        let mappings = self.mappings.as_ref().ok_or(ReportError::Source)?;
        if !evidence.coordinate.belongs_to(&mappings.capture) {
            return Err(ReportError::Source);
        }
        mappings.target(evidence.source).ok_or(ReportError::Source)
    }
    pub(super) fn validate(
        &self,
        coordinate: &SourceCoordinate,
        target: SampleId,
        evidence: &SampleDecodeEvidence,
        native: NativeReportTarget<'_>,
        capabilities: &BTreeMap<sources::CapabilitySource, SourceCoordinate>,
    ) -> Result<bool, ReportError> {
        if self.target(evidence)? != target
            || !sources::same_coordinate(coordinate, evidence.coordinate())
            || self.omitted.contains(coordinate.member())
        {
            return Err(ReportError::Source);
        }
        let key = (
            ReportOwner::entity(target),
            CapabilityId::new("pcm_decoding".into())?,
        );
        if capabilities
            .get(&key)
            .is_some_and(|previous| !sources::same_coordinate(previous, coordinate))
        {
            return Err(ReportError::Source);
        }
        let sample = sample(native, target)?;
        if sample.pcm() != evidence.pcm
            || !matches!(
                sample.source().origin(),
                SampleOrigin::Imported { path_hint: None }
            )
            || sample
                .source()
                .original_bytes()
                .is_some_and(|id| id != evidence.original)
        {
            return Err(ReportError::Destination);
        }
        if let Some(previous) = self.decoded.get(&ReportOwner::entity(target)) {
            if !sources::same_coordinate(previous.coordinate(), coordinate)
                || previous.pcm != evidence.pcm
                || previous.original != evidence.original
            {
                return Err(ReportError::Source);
            }
            return Ok(true);
        }
        Ok(false)
    }
    pub(super) fn check_action(
        &self,
        coordinate: &SourceCoordinate,
        action: &ReportAction,
    ) -> Result<(), ReportError> {
        if matches!(action, ReportAction::Omitted { .. })
            && coordinate
                .capture()
                .member(coordinate.member())
                .is_some_and(|member| member.kind() == SourceMemberKind::Blob)
            && self.decoded_members.contains(coordinate.member())
        {
            return Err(ReportError::Source);
        }
        if let ReportAction::Unqualified { owner, capability } = action
            && capability.as_str() == "pcm_decoding"
            && self.decoded.get(owner).is_some_and(|evidence| {
                !sources::same_coordinate(evidence.coordinate(), coordinate)
            })
        {
            return Err(ReportError::Source);
        }
        Ok(())
    }
    pub(super) fn cached(&self, sample: SampleId) -> Option<&str> {
        self.captured.get(&sample).map(String::as_str)
    }
    pub(super) fn capture(&mut self, sample: SampleId, json: String) {
        self.captured.insert(sample, json);
    }
    pub(super) fn accept(&mut self, coordinate: &SourceCoordinate, action: &ReportAction) {
        match action {
            ReportAction::DecodedSample { sample, evidence } => {
                self.decoded
                    .insert(ReportOwner::entity(*sample), evidence.clone());
                self.decoded_members.insert(coordinate.member().clone());
            }
            ReportAction::Omitted { .. }
                if coordinate
                    .capture()
                    .member(coordinate.member())
                    .is_some_and(|member| member.kind() == SourceMemberKind::Blob) =>
            {
                self.omitted.insert(coordinate.member().clone());
            }
            _ => {}
        }
    }
    pub(super) fn finish(
        &self,
        capabilities: &BTreeMap<sources::CapabilitySource, SourceCoordinate>,
    ) -> Result<(), ReportError> {
        if let Some(mappings) = &self.mappings {
            for target in mappings.rows.values() {
                let evidence = self
                    .decoded
                    .get(&ReportOwner::entity(*target))
                    .ok_or(ReportError::Source)?;
                let key = (
                    ReportOwner::entity(*target),
                    CapabilityId::new("pcm_decoding".into())?,
                );
                let disclaimer = capabilities.get(&key).ok_or(ReportError::Source)?;
                if !sources::same_coordinate(evidence.coordinate(), disclaimer) {
                    return Err(ReportError::Source);
                }
            }
        }
        Ok(())
    }
}
pub(super) fn sample<'a>(
    native: NativeReportTarget<'a>,
    id: SampleId,
) -> Result<&'a SampleAsset, ReportError> {
    // SamplingData construction sorts the private collection by stable SampleId.
    let samples = native.sampling().samples();
    samples
        .binary_search_by_key(&id, SampleAsset::id)
        .ok()
        .and_then(|index| samples.get(index))
        .ok_or(ReportError::Destination)
}
