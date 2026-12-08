//! Explicit legacy sample references in one captured conversion source/destination.
use crate::authoring::saved_parameters::SavedNativeParameters;
use std::{collections::HashMap, sync::Arc};
use synth_core::SampleId;
use synth_project_v2::{
    authoring::revision::{DocumentRevisionOwner, ProjectSnapshot},
    identity::{SampleId as CanonicalSampleId, SampleMapId},
    sampling::SamplingData,
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacySamplerBindingCount(usize);
impl LegacySamplerBindingCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
/// Trusted host declaration after source-library conversion, not PCM provenance proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacySamplerMapBinding {
    pub source: SampleId,
    pub sample: Option<CanonicalSampleId>,
    pub map: SampleMapId,
}
#[derive(Debug, Error)]
pub enum LegacySamplerBindingError {
    #[error("legacy sample bindings need {required:?}, capacity {limit:?}")]
    Count {
        required: LegacySamplerBindingCount,
        limit: LegacySamplerBindingCount,
    },
    #[error("legacy sample {legacy}: {reason}")]
    Binding {
        legacy: SampleId,
        reason: &'static str,
    },
    #[error("legacy sampler destination is foreign or no longer current")]
    DestinationNotCurrent,
    #[error("saved sampler belongs to another captured source plan")]
    ForeignSourcePlan,
}
type Result<T> = std::result::Result<T, LegacySamplerBindingError>;
fn bad(legacy: SampleId, reason: &'static str) -> LegacySamplerBindingError {
    LegacySamplerBindingError::Binding { legacy, reason }
}
/// Owns the exact parsed source; preparing against another source is not an operation.
#[derive(Debug)]
#[must_use]
pub struct LegacySamplerBindingPlan {
    source: SavedNativeParameters,
    destination: ProjectSnapshot,
    bindings: HashMap<SampleId, LegacySamplerMapBinding>,
    token: Arc<()>,
}
pub trait LegacySamplerPlanExt {
    fn plan_legacy_sampler_bindings(
        &self,
        source: SavedNativeParameters,
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
    ) -> Result<LegacySamplerBindingPlan>;
}
impl LegacySamplerPlanExt for DocumentRevisionOwner {
    fn plan_legacy_sampler_bindings(
        &self,
        source: SavedNativeParameters,
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
    ) -> Result<LegacySamplerBindingPlan> {
        LegacySamplerBindingPlan::capture(self.snapshot(), source, declarations, limit)
    }
}
impl LegacySamplerBindingPlan {
    pub(crate) fn capture(
        destination: ProjectSnapshot,
        source: SavedNativeParameters,
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
    ) -> Result<Self> {
        Self::capture_sampling(
            destination.clone(),
            source,
            declarations,
            limit,
            &destination.document().data().sampling,
        )
    }
    pub(crate) fn capture_sampling(
        destination: ProjectSnapshot,
        source: SavedNativeParameters,
        declarations: &[LegacySamplerMapBinding],
        limit: LegacySamplerBindingCount,
        data: &SamplingData,
    ) -> Result<Self> {
        let required = LegacySamplerBindingCount::new(declarations.len());
        if required.get() > limit.get() {
            return Err(LegacySamplerBindingError::Count { required, limit });
        }
        let mut bindings = HashMap::new();
        for declaration in declarations {
            let legacy = declaration.source;
            let map = data
                .maps()
                .iter()
                .find(|map| map.id() == declaration.map)
                .ok_or_else(|| bad(legacy, "canonical map is absent from destination"))?;
            if legacy.as_u64() == 0 {
                if declaration.sample.is_some() || !map.zones().is_empty() {
                    return Err(bad(
                        legacy,
                        "unassigned zero requires an empty map and no sample",
                    ));
                }
            } else {
                let sample = declaration
                    .sample
                    .ok_or_else(|| bad(legacy, "assigned source requires an explicit sample"))?;
                if !data.samples().iter().any(|value| value.id() == sample) {
                    return Err(bad(legacy, "canonical sample is absent from destination"));
                }
                if map.zones().len() != 1
                    || map.zones().first().map(|zone| zone.sample()) != Some(sample)
                {
                    return Err(bad(
                        legacy,
                        "legacy source requires exactly one zone referencing its bound sample",
                    ));
                }
            }
            if bindings.insert(legacy, *declaration).is_some() {
                return Err(bad(legacy, "duplicate source binding"));
            }
        }
        Ok(Self {
            source,
            destination,
            bindings,
            token: Arc::new(()),
        })
    }
}
impl LegacySamplerBindingPlan {
    pub fn destination(&self) -> &ProjectSnapshot {
        &self.destination
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        if owner.is_current(&self.destination) {
            Ok(())
        } else {
            Err(LegacySamplerBindingError::DestinationNotCurrent)
        }
    }
    pub(crate) fn source(&self) -> &SavedNativeParameters {
        &self.source
    }
    pub(crate) fn token(&self) -> Arc<()> {
        Arc::clone(&self.token)
    }
    pub(crate) fn binding(&self, source: SampleId) -> Result<LegacySamplerMapBinding> {
        self.bindings
            .get(&source)
            .copied()
            .ok_or_else(|| bad(source, "source has no explicit canonical binding"))
    }
    pub(crate) fn matches(&self, token: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.token, token)
    }
}
