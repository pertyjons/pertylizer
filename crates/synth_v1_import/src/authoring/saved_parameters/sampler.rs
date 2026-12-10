//! Saved sampler controls with separately checked selection and hydration binding.
use super::*;
use crate::authoring::copy::legacy_sampler::{
    LegacySamplerBindingError, LegacySamplerBindingPlan, LegacySamplerMapBinding,
};
use serde::Deserialize;
use std::sync::Arc;
use synth_core::{SampleId, params::SamplerParam};
use synth_project_v2::authoring::revision::{DocumentRevisionOwner, ProjectSnapshot};
use synth_project_v2::identity::SampleMapId;

/// Potentially audible V1 execution differences, separate from faithfully
/// storing the sampler's authored fields. No runtime admission is implied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum SamplerPlaybackDifference {
    HalfOpenCropEnd,
    BoundedLoopAdvance,
    ReflectedLoopEndpoints,
}
impl SamplerPlaybackDifference {
    pub const fn message(self) -> &'static str {
        match self {
            Self::HalfOpenCropEnd => {
                "Reverse native playback never reads the exclusive crop end: offset one ends finite playback, and a loop normalizes its phase before reading."
            }
            Self::ReflectedLoopEndpoints => {
                "Native PingPong visits each included endpoint once and folds arbitrary overshoot; V1 repeats the upper endpoint and clamps overshoot. The loop period and pitch can differ."
            }
            Self::BoundedLoopAdvance => {
                "Native loop advance has bounded work and a full half-open span. An initial in-crop head or tail is read before advancing, and zero rate holds it; V1 can normalize it before its first read. Reverse wrap and large-step rounding can also differ from V1."
            }
        }
    }
}

/// A bounded, allocation-free part of the V1 conversion report. It reports the
/// relevant native execution policy even when another runtime feature refuses.
pub fn playback_differences(
    definition: &NodeDefinition,
) -> impl Iterator<Item = SamplerPlaybackDifference> {
    let NodeDefinition::Sampler(sampler) = definition else {
        return [None, None, None].into_iter().flatten();
    };
    [
        (sampler.start_offset == synth_project_v2::sampling::UnitValue::MAX
            && sampler.direction == synth_project_v2::choices::PlayDirection::Reverse)
            .then_some(SamplerPlaybackDifference::HalfOpenCropEnd),
        (sampler.play_mode == synth_project_v2::choices::SamplerPlayMode::Loop
            && sampler.direction != synth_project_v2::choices::PlayDirection::PingPong)
            .then_some(SamplerPlaybackDifference::BoundedLoopAdvance),
        (sampler.play_mode == synth_project_v2::choices::SamplerPlayMode::Loop
            && sampler.direction == synth_project_v2::choices::PlayDirection::PingPong)
            .then_some(SamplerPlaybackDifference::ReflectedLoopEndpoints),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod playback_report_tests {
    use super::*;
    use synth_core::params::{PlayDirection, SamplerPlayMode};
    #[test]
    fn converted_sampler_reports_boundary_and_loop_differences_without_rewriting_fields() {
        for (direction, mode, offset, expected) in [
            (
                PlayDirection::PingPong,
                SamplerPlayMode::Loop,
                0.0,
                vec![SamplerPlaybackDifference::ReflectedLoopEndpoints],
            ),
            (
                PlayDirection::Forward,
                SamplerPlayMode::Sustain,
                0.25,
                vec![],
            ),
            (
                PlayDirection::Reverse,
                SamplerPlayMode::Sustain,
                0.25,
                vec![],
            ),
            (
                PlayDirection::Forward,
                SamplerPlayMode::Sustain,
                1.0,
                vec![],
            ),
            (
                PlayDirection::Reverse,
                SamplerPlayMode::Sustain,
                1.0,
                vec![SamplerPlaybackDifference::HalfOpenCropEnd],
            ),
            (
                PlayDirection::Reverse,
                SamplerPlayMode::Loop,
                0.25,
                vec![SamplerPlaybackDifference::BoundedLoopAdvance],
            ),
            (
                PlayDirection::Reverse,
                SamplerPlayMode::Loop,
                1.0,
                vec![
                    SamplerPlaybackDifference::HalfOpenCropEnd,
                    SamplerPlaybackDifference::BoundedLoopAdvance,
                ],
            ),
        ] {
            let definition: NodeDefinition = serde_json::from_value(serde_json::json!({"sampler": {
                "map":"1","pitch_tracking":false,"level":0.75,"play_mode":mode,
                "direction":direction,"velocity_sensitivity":0.6,"fine_tune":-3.0,"start_offset":offset
            }})).unwrap();
            let before = serde_json::to_value(&definition).unwrap();
            let mut count = 0;
            let observed = allocation_counter::measure(|| {
                count = playback_differences(&definition).count();
            });
            assert_eq!(observed.count_total, 0);
            assert_eq!(count, expected.len());
            let mut found = Vec::new();
            found.extend(playback_differences(&definition));
            assert_eq!(found, expected);
            assert!(found.iter().all(|row| !row.message().is_empty()));
            assert_eq!(serde_json::to_value(&definition).unwrap(), before);
        }
    }
}

#[derive(Debug, Error)]
pub enum SavedSamplerError {
    #[error(transparent)]
    Parameters(#[from] SavedParameterError),
    #[error(transparent)]
    Binding(#[from] LegacySamplerBindingError),
    #[error("node {owner}: selected sample {selected} differs from exact-key hydration {hydrated}")]
    Hydration {
        owner: NodeId,
        selected: SampleId,
        hydrated: SampleId,
    },
    #[error("node {owner}: effective sample {effective} differs from saved selection {saved}")]
    Selection {
        owner: NodeId,
        saved: SampleId,
        effective: SampleId,
    },
}
type Result<T> = std::result::Result<T, SavedSamplerError>;
#[derive(Debug, Clone)]
#[must_use]
pub struct SavedSamplerReferenceUpdate {
    key: String,
    raw: String,
    source: SampleId,
    shadowed: bool,
}
impl SavedSamplerReferenceUpdate {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn source(&self) -> SampleId {
        self.source
    }
    pub const fn is_shadowed(&self) -> bool {
        self.shadowed
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    sample_id: u64,
}
fn reference(owner: NodeId, raw: &RawValue) -> Result<SampleId> {
    let value: Reference = synth_project_v2::json::from_str(raw.get())
        .map_err(|source| SavedParameterError::Json { owner, source })?;
    Ok(SampleId::new(value.sample_id))
}
pub(crate) fn snapshot(
    owner: NodeId,
    parameters: &[Param],
    map: SampleMapId,
) -> Result<(NodeDefinition, SampleId, Vec<Param>)> {
    let mut fields = serde_json::json!({"map":map,"pitch_tracking":null,"level":null,
        "play_mode":null,"direction":null,"velocity_sensitivity":null,
        "fine_tune":null,"start_offset":null});
    let mut selected = None;
    let mut scalars = Vec::new();
    let mut seen = BTreeSet::new();
    for parameter in parameters {
        if let Param::Sampler(SamplerParam::SampleSelect(value)) = parameter {
            if selected.replace(*value).is_some() {
                return Err(input(owner, "sample_select", "duplicate snapshot reference").into());
            }
        } else {
            let (path, value) = native_parameter_assignment(owner, ModuleType::Sampler, *parameter)
                .map_err(SavedParameterError::from)?;
            if !seen.insert(path.clone()) {
                return Err(input(owner, &path, "duplicate snapshot field").into());
            }
            *fields
                .pointer_mut(&path)
                .ok_or_else(|| input(owner, &path, "foreign sampler snapshot field"))? = value;
            scalars.push(*parameter);
        }
    }
    let selected =
        selected.ok_or_else(|| input(owner, "sample_select", "missing snapshot reference"))?;
    if let Some((field, _)) = fields
        .as_object()
        .and_then(|fields| fields.iter().find(|(_, value)| value.is_null()))
    {
        return Err(input(owner, field, "missing sampler snapshot field").into());
    }
    let tree = RawTree::from_value(owner, serde_json::json!({"sampler":fields}))?;
    Ok((decode(owner, &tree)?, selected, scalars))
}
#[derive(Debug, Clone)]
#[must_use]
pub struct SavedSamplerParameterDraft {
    scalar: SavedNativeParameterDraft,
    destination: ProjectSnapshot,
    token: Arc<()>,
    binding: LegacySamplerMapBinding,
    reference_updates: Vec<SavedSamplerReferenceUpdate>,
    hydration_raw: Option<String>,
}
impl SavedSamplerParameterDraft {
    pub fn definition(&self) -> &NodeDefinition {
        self.scalar.definition()
    }
    pub fn resolutions(&self) -> &[SavedParameterResolution] {
        self.scalar.resolutions()
    }
    pub fn defaulted_fields(&self) -> &[String] {
        self.scalar.defaulted_fields()
    }
    pub fn reference_updates(&self) -> &[SavedSamplerReferenceUpdate] {
        &self.reference_updates
    }
    /// None means the exact hydration key was absent; Some preserves explicit zero.
    pub fn hydration_raw(&self) -> Option<&str> {
        self.hydration_raw.as_deref()
    }
    pub const fn binding(&self) -> LegacySamplerMapBinding {
        self.binding
    }
    pub fn check_source(&self, plan: &LegacySamplerBindingPlan) -> Result<()> {
        if plan.matches(&self.token) {
            Ok(())
        } else {
            Err(LegacySamplerBindingError::ForeignSourcePlan.into())
        }
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        if owner.is_current(&self.destination) {
            Ok(())
        } else {
            Err(LegacySamplerBindingError::DestinationNotCurrent.into())
        }
    }
    /// Qualifies parameter agreement and checked reference binding, not decoded PCM fidelity.
    pub fn admit(&self, effective: &[Param]) -> Result<AdmittedSavedSamplerParameters> {
        let (definition, selected, _) = snapshot(self.scalar.owner, effective, self.binding.map)?;
        if selected != self.binding.source {
            return Err(SavedSamplerError::Selection {
                owner: self.scalar.owner,
                saved: self.binding.source,
                effective: selected,
            });
        }
        self.scalar.check_definition(definition)?;
        Ok(AdmittedSavedSamplerParameters(self.clone()))
    }
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedSavedSamplerParameters(SavedSamplerParameterDraft);
impl AdmittedSavedSamplerParameters {
    pub fn draft(&self) -> &SavedSamplerParameterDraft {
        &self.0
    }
    pub fn definition(&self) -> &NodeDefinition {
        self.0.definition()
    }
    /// DTO extraction is not publication; full candidate validation and revision checks remain required.
    pub fn into_definition(self) -> NodeDefinition {
        self.0.scalar.definition
    }
}
impl LegacySamplerBindingPlan {
    /// Mod Grid selects a numeric reference but its V1 builder does not hydrate it.
    /// This private adapter qualifies selection/ownership and scalar agreement only.
    pub(crate) fn prepare_mod_grid_sampler_parameters(
        &self,
        owner: NodeId,
        constructor: &[Param],
        descriptor: &ModuleDescriptor,
    ) -> Result<SavedSamplerParameterDraft> {
        let mut scalars = BTreeMap::new();
        let mut updates = Vec::new();
        let mut selected = SampleId::new(0);
        for (key, raw) in &self.source().entries {
            let declaration = descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.type_id == *key)
                .ok_or_else(|| input(owner, key, "unknown saved Mod Grid sampler parameter"))?;
            let value = ParameterContext::ModGrid.numeric(owner, key, raw)?;
            if matches!(
                declaration.id,
                Param::Sampler(SamplerParam::SampleSelect(_))
            ) {
                let Param::Sampler(SamplerParam::SampleSelect(reference)) =
                    declaration.id.with_f32(value)
                else {
                    return Err(
                        input(owner, key, "sampler reference conversion changed kind").into(),
                    );
                };
                selected = reference;
                updates.push(SavedSamplerReferenceUpdate {
                    key: key.clone(),
                    raw: raw.get().to_owned(),
                    source: selected,
                    shadowed: false,
                });
            } else {
                scalars.insert(key.clone(), raw.clone());
            }
        }
        let binding = self.binding(selected)?;
        let (definition, initial, constructor) = snapshot(owner, constructor, binding.map)?;
        if initial.as_u64() != 0 {
            return Err(input(
                owner,
                "sample_select",
                "constructor must be the fresh unassigned V1 sampler",
            )
            .into());
        }
        let scalar = prepare_definition(
            owner,
            ModuleType::Sampler,
            &constructor,
            descriptor,
            &SavedNativeParameters { entries: scalars },
            ParameterContext::ModGrid,
            definition,
        )?;
        Ok(SavedSamplerParameterDraft {
            scalar,
            destination: self.destination().clone(),
            token: self.token(),
            binding,
            reference_updates: updates,
            hydration_raw: None,
        })
    }

    pub fn prepare_sampler_parameters(
        &self,
        owner: NodeId,
        constructor: &[Param],
        descriptor: &ModuleDescriptor,
    ) -> Result<SavedSamplerParameterDraft> {
        let mut scalars = BTreeMap::new();
        let mut updates = Vec::<SavedSamplerReferenceUpdate>::new();
        let mut selected = SampleId::new(0);
        let mut hydrated = SampleId::new(0);
        let mut hydration_raw = None;
        for (key, raw) in &self.source().entries {
            let declaration = descriptor
                .find_parameter(key)
                .ok_or_else(|| input(owner, key, "unknown saved sampler parameter"))?;
            if matches!(
                declaration.id,
                Param::Sampler(SamplerParam::SampleSelect(_))
            ) {
                selected = reference(owner, raw)?;
                if let Some(previous) = updates.last_mut() {
                    previous.shadowed = true;
                }
                updates.push(SavedSamplerReferenceUpdate {
                    key: key.clone(),
                    raw: raw.get().to_owned(),
                    source: selected,
                    shadowed: false,
                });
                if key == "sample_select" {
                    hydrated = selected;
                    hydration_raw = Some(raw.get().to_owned());
                }
            } else {
                scalars.insert(key.clone(), raw.clone());
            }
        }
        if selected != hydrated {
            return Err(SavedSamplerError::Hydration {
                owner,
                selected,
                hydrated,
            });
        }
        let binding = self.binding(hydrated)?;
        let (definition, initial, constructor) = snapshot(owner, constructor, binding.map)?;
        if initial.as_u64() != 0 {
            return Err(input(
                owner,
                "sample_select",
                "constructor must be the fresh unassigned V1 sampler",
            )
            .into());
        }
        let saved = SavedNativeParameters { entries: scalars };
        let scalar = prepare_definition(
            owner,
            ModuleType::Sampler,
            &constructor,
            descriptor,
            &saved,
            ParameterContext::Patch,
            definition,
        )?;
        Ok(SavedSamplerParameterDraft {
            scalar,
            destination: self.destination().clone(),
            token: self.token(),
            binding,
            reference_updates: updates,
            hydration_raw,
        })
    }
}
