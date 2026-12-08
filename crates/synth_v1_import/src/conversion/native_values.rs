//! Off-thread best-effort value selection for frozen reference-free V1 modules.
//! Native authored requests and V1 effective setter state remain separate.
use super::{
    catalogue::{Module, ModuleProvenance, Parameter},
    parameters::{InterpretedParameter, ModuleValues, ParameterError},
    report::{DiagnosticNumber, NativeFieldPath},
    source::{JsonIndex, JsonIndexLimits, JsonPointer, JsonPointerBytes, JsonValueCount},
};
use crate::authoring::native_parameters::{
    NativeParameterError, convert_native_parameters, native_parameter_assignment,
};
use serde_json::Value;
use std::sync::Arc;
use synth_core::{ModuleParam, params::*};
use synth_project_v2::{
    graph::NodeDefinition,
    identity::{NodeId, SampleMapId},
};

/// The frozen source constructor is also the declared invalid-leaf native
/// fallback, after checking that its complete configuration is native-valid.
pub const NATIVE_DEFAULT_POLICY: &str = "frozen_constructor_native_defaults_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueOrigin {
    AuthoredRequest,
    SourceType,
    SourceSetter,
    NativeDefault,
}
#[derive(Debug)]
#[must_use]
pub struct SelectedField {
    field: NativeFieldPath,
    typed_target_request: Param,
    selected_value: SelectedValue,
    selected_json: String,
    origin: ValueOrigin,
    native_json: String,
    canonicalized: bool,
    refusals: Vec<ValueRefusal>,
}
#[derive(Debug)]
#[must_use]
pub struct ValueRefusal {
    origin: ValueOrigin,
    reason: ValueRefusalReason,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueRefusalReason {
    Nonfinite,
    NativeDomain,
    SourceRepresentation,
    UnknownChoice,
}
impl ValueRefusal {
    pub const fn origin(&self) -> ValueOrigin {
        self.origin
    }
    pub const fn reason(&self) -> ValueRefusalReason {
        self.reason
    }
    pub const fn diagnostic(&self) -> &'static str {
        match self.reason {
            ValueRefusalReason::Nonfinite => "nonfinite input cannot enter the native field",
            ValueRefusalReason::NativeDomain => "input violates the native field domain",
            ValueRefusalReason::SourceRepresentation => {
                "source representation requires V1 type interpretation"
            }
            ValueRefusalReason::UnknownChoice => "source choice is unknown to the frozen catalogue",
        }
    }
}
impl SelectedField {
    pub fn field(&self) -> &NativeFieldPath {
        &self.field
    }
    /// V1-typed target after address expansion; not the raw source scalar.
    pub const fn typed_target_request(&self) -> &Param {
        &self.typed_target_request
    }
    /// Actual selected value before native construction/canonicalization.
    pub const fn selected_value(&self) -> &SelectedValue {
        &self.selected_value
    }
    /// Stable selected value text before native representation/canonicalization.
    pub fn selected_json(&self) -> &str {
        &self.selected_json
    }
    pub const fn origin(&self) -> ValueOrigin {
        self.origin
    }
    /// Actual canonical native value after construction, never an input proxy.
    pub fn native_json(&self) -> &str {
        &self.native_json
    }
    pub const fn canonicalized(&self) -> bool {
        self.canonicalized
    }
    pub fn refusals(&self) -> &[ValueRefusal] {
        &self.refusals
    }
}
#[derive(Debug)]
#[must_use]
pub enum SelectedValue {
    SourceScalar(DiagnosticNumber),
    Typed(Param),
    NativeDefault,
}
#[derive(Debug)]
#[must_use]
pub struct NativeRequest {
    typed: Param,
    source_json: Option<String>,
    source_scalar: Option<DiagnosticNumber>,
    provenance: Option<ModuleProvenance>,
}
impl NativeRequest {
    fn capture(typed: Param, input: Option<&InterpretedParameter>) -> Self {
        Self {
            typed,
            source_json: input.map(|input| input.source().to_owned()),
            source_scalar: input
                .and_then(InterpretedParameter::scalar)
                .map(DiagnosticNumber::from_binary32),
            provenance: input.map(|input| input.provenance().clone()),
        }
    }
    pub const fn typed(&self) -> &Param {
        &self.typed
    }
    pub fn source_json(&self) -> Option<&str> {
        self.source_json.as_deref()
    }
    pub const fn source_scalar(&self) -> Option<&DiagnosticNumber> {
        self.source_scalar.as_ref()
    }
    pub const fn provenance(&self) -> Option<&ModuleProvenance> {
        self.provenance.as_ref()
    }
}
#[derive(Debug)]
#[must_use]
pub enum NativeAssignment {
    Fields {
        request: NativeRequest,
        fields: Vec<SelectedField>,
        address_rule: AddressRule,
        /// The V1 law produced nonfinite state, unavailable as a finite fallback.
        /// This does not mean that the actual V1 setter rejected the request.
        source_state_unrepresentable: bool,
    },
    IgnoredForeignSampleIdentity(NativeRequest),
}
impl NativeAssignment {
    pub const fn request(&self) -> &NativeRequest {
        match self {
            Self::Fields { request, .. } | Self::IgnoredForeignSampleIdentity(request) => request,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressRule {
    Direct,
    DelayTimeBothChannels,
    MsegFixedSlotClamp,
}
#[derive(Debug, thiserror::Error)]
pub enum NativeValueError {
    #[error(transparent)]
    Sampler(#[from] crate::authoring::saved_parameters::sampler::SavedSamplerError),
    #[error("reference-free native conversion previously failed")]
    Failed,
    #[error("typed assignment is not a parameter of this source module")]
    Parameter,
    #[error("interpreted source belongs to another frozen module, version or catalogue")]
    SourceContext,
    #[error("frozen native field mapping is inconsistent")]
    Mapping,
    #[error(transparent)]
    Native(#[from] NativeParameterError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Index(#[from] super::source::SourceError),
}

/// A complete constructor-seeded native node plus independent source setter
/// state. Any unexpected error poisons this candidate; no partial node escapes.
#[derive(Debug)]
#[must_use]
pub struct NativeModuleValues {
    owner: NodeId,
    kind: ModuleType,
    provenance: ModuleProvenance,
    variant: String,
    source: ModuleValues,
    defaults: Value,
    native: NodeDefinition,
    failed: bool,
}
#[derive(Debug)]
pub(crate) struct RestoredField {
    pub(crate) field: NativeFieldPath,
    pub(crate) json: String,
}
impl NativeModuleValues {
    /// Restore declared native defaults after an invalid source leaf. The
    /// descriptor payload identifies fields only; it is never used as a value.
    pub(crate) fn restore_defaults(
        &mut self,
        parameter: Parameter<'_>,
    ) -> Result<Vec<RestoredField>, NativeValueError> {
        if self.failed {
            return Err(NativeValueError::Failed);
        }
        let result = self.restore_defaults_checked(parameter);
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    fn restore_defaults_checked(
        &mut self,
        parameter: Parameter<'_>,
    ) -> Result<Vec<RestoredField>, NativeValueError> {
        if parameter.provenance() != self.provenance {
            return Err(NativeValueError::SourceContext);
        }
        let mut candidate = self.native.clone();
        let mut fields = Vec::new();
        for target in targets(*parameter.template()).0 {
            let (path, _) = native_parameter_assignment(self.owner, self.kind, target)?;
            let path = format!("/{}{path}", self.variant);
            let value = self
                .defaults
                .pointer(&path)
                .ok_or(NativeValueError::Mapping)?
                .clone();
            candidate =
                write_field(&candidate, &path, value)?.map_err(|_| NativeValueError::Mapping)?;
            fields.push(RestoredField {
                json: native_field_text(&candidate, &path)?,
                field: NativeFieldPath::parse(path).map_err(|_| NativeValueError::Mapping)?,
            });
        }
        self.native = candidate;
        Ok(fields)
    }
    pub fn new(owner: NodeId, module: Module<'_>) -> Result<Self, NativeValueError> {
        let native = convert_native_parameters(owner, module.kind(), module.constructor())?;
        Self::with_native_seed(owner, module, native)
    }
    /// Scalar state around a separately bound resource. This constructor never
    /// interprets foreign IDs as map ordinals or applies reference assignments.
    pub fn sampler(
        owner: NodeId,
        module: Module<'_>,
        map: SampleMapId,
    ) -> Result<Self, NativeValueError> {
        if module.kind() != ModuleType::Sampler {
            return Err(NativeValueError::SourceContext);
        }
        let (native, selected, _) = crate::authoring::saved_parameters::sampler::snapshot(
            owner,
            module.constructor(),
            map,
        )?;
        if selected.as_u64() != 0 {
            return Err(NativeValueError::Mapping);
        }
        Self::with_native_seed(owner, module, native)
    }
    fn with_native_seed(
        owner: NodeId,
        module: Module<'_>,
        native: NodeDefinition,
    ) -> Result<Self, NativeValueError> {
        let defaults = serde_json::to_value(&native)?;
        let object = defaults.as_object().ok_or(NativeValueError::Mapping)?;
        if object.len() != 1 {
            return Err(NativeValueError::Mapping);
        }
        let variant = object
            .keys()
            .next()
            .ok_or(NativeValueError::Mapping)?
            .clone();
        Ok(Self {
            owner,
            kind: module.kind(),
            provenance: module.provenance(),
            variant,
            source: ModuleValues::new(module),
            defaults,
            native,
            failed: false,
        })
    }
    pub(crate) fn constructor_json(&self) -> &Value {
        &self.defaults
    }
    pub fn source_effective_values(&self) -> &[Param] {
        self.source.values()
    }
    pub fn apply(&mut self, requested: Param) -> Result<NativeAssignment, NativeValueError> {
        self.apply_input(requested, None)
    }
    /// Prefer the interpreted source scalar before a lossy V1 type constructor.
    pub fn apply_interpreted(
        &mut self,
        input: &InterpretedParameter,
    ) -> Result<NativeAssignment, NativeValueError> {
        self.apply_input(*input.requested(), Some(input))
    }
    fn apply_input(
        &mut self,
        requested: Param,
        input: Option<&InterpretedParameter>,
    ) -> Result<NativeAssignment, NativeValueError> {
        if self.failed {
            return Err(NativeValueError::Failed);
        }
        let result = self.apply_checked(requested, input);
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    fn apply_checked(
        &mut self,
        requested: Param,
        input: Option<&InterpretedParameter>,
    ) -> Result<NativeAssignment, NativeValueError> {
        if input.is_some_and(|input| *input.provenance() != self.provenance) {
            return Err(NativeValueError::SourceContext);
        }
        let request = NativeRequest::capture(requested, input);
        if matches!(requested, Param::Sampler(SamplerParam::SampleSelect(_))) {
            if self.kind == ModuleType::Sampler {
                return Err(NativeValueError::Parameter);
            }
            return Ok(NativeAssignment::IgnoredForeignSampleIdentity(request));
        }
        let (targets, address_rule) = targets(requested);
        let effective = match self.source.apply(requested) {
            Ok(outcome) => Some(outcome),
            Err(ParameterError::Nonfinite) => None,
            Err(ParameterError::Unknown) => return Err(NativeValueError::Parameter),
        };
        let source_state_unrepresentable = effective.is_none();
        let mut candidate = self.native.clone();
        let mut selections = Vec::with_capacity(targets.len());
        for target in targets {
            let mut refusals = Vec::new();
            let source_value = effective.as_ref().and_then(|outcome| {
                outcome
                    .changes()
                    .iter()
                    .find(|change| change.after().same_kind(&target))
                    .map(|change| *change.after())
            });
            let (path, typed_value) =
                match native_parameter_assignment(self.owner, self.kind, target) {
                    Ok((path, value)) => (path, Some(value)),
                    Err(NativeParameterError::Value { field, .. })
                        if !target.as_f32().is_finite() =>
                    {
                        (field, None)
                    }
                    Err(error) => return Err(error.into()),
                };
            let full_path = format!("/{}{path}", self.variant);
            let default = self
                .defaults
                .pointer(&full_path)
                .ok_or(NativeValueError::Mapping)?;
            let primary = primary_value(input, typed_value, default, target)?;
            let mut chosen = None;
            match primary {
                Ok((value, selected)) => {
                    match write_field(&candidate, &full_path, value.clone())? {
                        Ok(result) => {
                            chosen = Some((result, ValueOrigin::AuthoredRequest, value, selected))
                        }
                        Err(reason) => refusals.push(ValueRefusal {
                            origin: ValueOrigin::AuthoredRequest,
                            reason,
                        }),
                    }
                }
                Err(reason) => refusals.push(ValueRefusal {
                    origin: ValueOrigin::AuthoredRequest,
                    reason,
                }),
            }
            if chosen.is_none()
                && let Some(source_value) = source_value
            {
                let (effective_path, value) =
                    native_parameter_assignment(self.owner, self.kind, source_value)?;
                if effective_path != path {
                    return Err(NativeValueError::Mapping);
                }
                let origin = if input.is_some()
                    && source_value.same_kind(&target)
                    && source_value.as_f32().to_bits() == target.as_f32().to_bits()
                {
                    ValueOrigin::SourceType
                } else {
                    ValueOrigin::SourceSetter
                };
                match write_field(&candidate, &full_path, value.clone())? {
                    Ok(result) => {
                        chosen = Some((result, origin, value, SelectedValue::Typed(source_value)))
                    }
                    Err(reason) => refusals.push(ValueRefusal { origin, reason }),
                }
            }
            let (next, origin, encoded_input, selected_value) = match chosen {
                Some(chosen) => chosen,
                None => {
                    let value = default.clone();
                    let next = write_field(&candidate, &full_path, value.clone())?
                        .map_err(|_| NativeValueError::Mapping)?;
                    (
                        next,
                        ValueOrigin::NativeDefault,
                        value,
                        SelectedValue::NativeDefault,
                    )
                }
            };
            let actual = serde_json::to_value(&next)?;
            let actual = actual
                .pointer(&full_path)
                .ok_or(NativeValueError::Mapping)?;
            let native_json = native_field_text(&next, &full_path)?;
            let canonicalized = if origin == ValueOrigin::NativeDefault {
                false
            } else if matches!(selected_value, SelectedValue::SourceScalar(_)) {
                let before = input
                    .and_then(InterpretedParameter::scalar)
                    .ok_or(NativeValueError::Mapping)?;
                let after: f32 = native_json.parse().map_err(|_| NativeValueError::Mapping)?;
                before.to_bits() != after.to_bits()
            } else {
                match (encoded_input.as_f64(), actual.as_f64()) {
                    (Some(before), Some(after)) => before.to_bits() != after.to_bits(),
                    _ => encoded_input != *actual,
                }
            };
            selections.push(SelectedField {
                field: NativeFieldPath::parse(full_path).map_err(|_| NativeValueError::Mapping)?,
                typed_target_request: target,
                selected_json: match &selected_value {
                    SelectedValue::SourceScalar(_) => serde_json::to_string(
                        &input
                            .and_then(InterpretedParameter::scalar)
                            .ok_or(NativeValueError::Mapping)?,
                    )?,
                    SelectedValue::Typed(parameter)
                        if encoded_input
                            .as_number()
                            .is_some_and(serde_json::Number::is_f64) =>
                    {
                        serde_json::to_string(&parameter.as_f32())?
                    }
                    SelectedValue::Typed(_) => serde_json::to_string(&encoded_input)?,
                    SelectedValue::NativeDefault => native_json.clone(),
                },
                selected_value,
                origin,
                native_json,
                canonicalized,
                refusals,
            });
            candidate = next;
        }
        self.native = candidate;
        Ok(NativeAssignment::Fields {
            request,
            fields: selections,
            address_rule,
            source_state_unrepresentable,
        })
    }
    pub fn finish(self) -> Result<NodeDefinition, NativeValueError> {
        if self.failed {
            Err(NativeValueError::Failed)
        } else {
            Ok(self.native)
        }
    }
}

// The baseline is a checked native field, so its representation distinguishes
// numeric fields from booleans/choices without inferring a schema from source.
fn primary_value(
    input: Option<&InterpretedParameter>,
    typed: Option<Value>,
    baseline: &Value,
    typed_request: Param,
) -> Result<Result<(Value, SelectedValue), ValueRefusalReason>, NativeValueError> {
    let Some(input) = input else {
        return Ok(typed
            .map(|value| (value, SelectedValue::Typed(typed_request)))
            .ok_or(ValueRefusalReason::Nonfinite));
    };
    let source = input.source().trim();
    if input.unknown_choice_fell_back_to_zero() {
        return Ok(Err(ValueRefusalReason::UnknownChoice));
    }
    if matches!(source.as_bytes().first(), Some(b'-' | b'0'..=b'9')) && baseline.is_number() {
        let scalar = input.scalar().ok_or(NativeValueError::Mapping)?;
        if !scalar.is_finite() {
            return Ok(Err(ValueRefusalReason::Nonfinite));
        }
        let integer_field = baseline
            .as_number()
            .is_some_and(|number| number.is_u64() || number.is_i64());
        // Convert only an exactly integral binary32 value to integer text. A
        // fractional request must be refused before V1's rounding law is used.
        // Integers have one zero representation. The selected scalar still
        // records the original sign, and canonicalized reports its removal.
        let value = if integer_field && scalar == 0.0 {
            Value::from(0_u64)
        } else if integer_field && scalar.fract() == 0.0 {
            serde_json::from_str(&format!("{scalar:.0}"))?
        } else if matches!(
            typed_request,
            Param::DriftGenerator(synth_core::DriftGeneratorParam::Rate(_))
                | Param::ChaoticOsc(synth_core::ChaoticOscParam::Rate(_))
        ) {
            let token = synth_project_v2::native::DriftHertzToken::try_new(scalar)
                .map_err(|_| NativeValueError::Mapping)?;
            serde_json::to_value(token)?
        } else if matches!(
            typed_request,
            Param::Fooglers(
                synth_core::FooglersParam::Tap1(_)
                    | synth_core::FooglersParam::Tap2(_)
                    | synth_core::FooglersParam::Feedback(_)
            )
        ) {
            let token = synth_project_v2::native::FooglersFractionToken::try_new(
                synth_core::NormalizedValue::new(scalar).as_f32(),
            )
            .map_err(|_| NativeValueError::Mapping)?;
            serde_json::to_value(token)?
        } else if matches!(
            typed_request,
            Param::BbdDelay(synth_core::BbdDelayParam::Time(_))
                | Param::Kinetic(synth_core::KineticParam::Duration(_))
        ) {
            let token = synth_project_v2::native::BbdSecondsToken::try_new(scalar)
                .map_err(|_| NativeValueError::Mapping)?;
            serde_json::to_value(token)?
        } else {
            serde_json::to_value(scalar)?
        };
        return Ok(Ok((
            value,
            SelectedValue::SourceScalar(DiagnosticNumber::from_binary32(scalar)),
        )));
    }
    let same_representation = (matches!(source.as_bytes().first(), Some(b't' | b'f'))
        && baseline.is_boolean())
        || (source.starts_with('"')
            && baseline.is_string()
            && !input.unknown_choice_fell_back_to_zero());
    if same_representation {
        Ok(typed
            .map(|value| (value, SelectedValue::Typed(typed_request)))
            .ok_or(ValueRefusalReason::Nonfinite))
    } else {
        Ok(Err(ValueRefusalReason::SourceRepresentation))
    }
}

pub(crate) fn native_field_text(
    node: &NodeDefinition,
    path: &str,
) -> Result<String, NativeValueError> {
    // These scalar configurations contain only fixed fields, fixed MSEG slots
    // and closed scalar/enum values. Index their direct typed serialization;
    // a Value buffer promotes binary32 to binary64 and changes decimal spelling.
    let encoded = serde_json::to_string(node)?;
    let bytes = encoded.len();
    let pointer_bytes = bytes.checked_mul(bytes).ok_or(NativeValueError::Mapping)?;
    let index = JsonIndex::decode(
        Arc::from(encoded),
        JsonIndexLimits {
            json: synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(bytes),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            },
            // At most one indexed value per byte, and each pointer is shorter
            // than the complete encoded object. These bounds derive from this
            // trusted typed serialization, not an unbounded source input.
            values: JsonValueCount::new(bytes),
            pointer_bytes: JsonPointerBytes::new(pointer_bytes),
        },
    )?;
    index
        .value(&JsonPointer::parse(path.to_owned())?)
        .map(str::to_owned)
        .ok_or(NativeValueError::Mapping)
}

/// Only a known scalar field is replaced in an already valid configuration.
/// A typed native decode refusal therefore means this value is out of domain.
fn write_field(
    current: &NodeDefinition,
    path: &str,
    value: Value,
) -> Result<Result<NodeDefinition, ValueRefusalReason>, NativeValueError> {
    let mut candidate = serde_json::to_value(current)?;
    *candidate
        .pointer_mut(path)
        .ok_or(NativeValueError::Mapping)? = value;
    let encoded = serde_json::to_string(&candidate)?;
    match serde_json::from_str(&encoded) {
        Ok(node) => Ok(Ok(node)),
        // Report the checked domain refusal explicitly. Parser positions inside
        // synthesized JSON are not stable diagnostics across feature unions.
        Err(error) if error.is_data() => Ok(Err(ValueRefusalReason::NativeDomain)),
        Err(error) => Err(error.into()),
    }
}

fn targets(request: Param) -> (Vec<Param>, AddressRule) {
    match request {
        Param::Delay(DelayParam::Time(value)) => (
            vec![
                Param::Delay(DelayParam::TimeLeft(value)),
                Param::Delay(DelayParam::TimeRight(value)),
            ],
            AddressRule::DelayTimeBothChannels,
        ),
        Param::Mseg(MsegParam::SegmentTime(slot, value)) => (
            vec![Param::Mseg(MsegParam::SegmentTime(slot.min(15), value))],
            if slot > 15 {
                AddressRule::MsegFixedSlotClamp
            } else {
                AddressRule::Direct
            },
        ),
        Param::Mseg(MsegParam::SegmentLevel(slot, value)) => (
            vec![Param::Mseg(MsegParam::SegmentLevel(slot.min(15), value))],
            if slot > 15 {
                AddressRule::MsegFixedSlotClamp
            } else {
                AddressRule::Direct
            },
        ),
        Param::Mseg(MsegParam::SegmentCurve(slot, value)) => (
            vec![Param::Mseg(MsegParam::SegmentCurve(slot.min(15), value))],
            if slot > 15 {
                AddressRule::MsegFixedSlotClamp
            } else {
                AddressRule::Direct
            },
        ),
        other => (vec![other], AddressRule::Direct),
    }
}
