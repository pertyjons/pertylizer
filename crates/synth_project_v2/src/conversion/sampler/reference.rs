//! Exact interpreted reference values; no native ordinal or scalar identity proxy.
use super::SamplerError;
use crate::conversion::{
    catalogue::ModuleProvenance,
    parameters::{InterpretedParameter, decimal_changed},
};
use synth_core::{
    SampleId,
    params::{ModuleType, Param, SamplerParam},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SamplerReferenceRoute {
    ObjectId,
    Numeric,
    Bool,
    Choice,
    SourceDefault,
    NativeDefault,
}
#[derive(Debug, Clone)]
#[must_use]
pub struct SamplerReferenceInput {
    source: SampleId,
    provenance: ModuleProvenance,
    route: SamplerReferenceRoute,
    numeric_changed: bool,
    type_changed: bool,
    unknown_choice: bool,
}
impl SamplerReferenceInput {
    pub(super) fn default(provenance: ModuleProvenance, native: bool) -> Self {
        Self {
            source: SampleId::new(0),
            provenance,
            route: if native {
                SamplerReferenceRoute::NativeDefault
            } else {
                SamplerReferenceRoute::SourceDefault
            },
            numeric_changed: false,
            type_changed: false,
            unknown_choice: false,
        }
    }
    /// Scalar assignments return None. A valid sample object on any recognized
    /// Sampler descriptor is a reference, matching ParamValue::to_param.
    pub fn capture(input: &InterpretedParameter) -> Result<Option<Self>, SamplerError> {
        if input.provenance().kind() != ModuleType::Sampler {
            return Err(SamplerError::LibraryContext);
        }
        let Param::Sampler(SamplerParam::SampleSelect(source)) = input.requested() else {
            return Ok(None);
        };
        let route = match input.source().as_bytes().first() {
            Some(b'{') => SamplerReferenceRoute::ObjectId,
            Some(b'-' | b'0'..=b'9') => SamplerReferenceRoute::Numeric,
            Some(b't' | b'f') => SamplerReferenceRoute::Bool,
            Some(b'"') => SamplerReferenceRoute::Choice,
            _ => return Err(SamplerError::LibraryContext),
        };
        // The integer stays exact decimal text. A u64 -> f32 round trip would
        // miss saturation at 2^64, because MAX rounds back to that same scalar.
        let type_changed = input
            .scalar()
            .is_some_and(|scalar| decimal_changed(&source.as_u64().to_string(), scalar));
        Ok(Some(Self {
            source: *source,
            provenance: input.provenance().clone(),
            route,
            numeric_changed: input.source_numeric_changed_value(),
            type_changed,
            unknown_choice: input.unknown_choice_fell_back_to_zero(),
        }))
    }
    pub const fn source(&self) -> SampleId {
        self.source
    }
    pub fn provenance(&self) -> &ModuleProvenance {
        &self.provenance
    }
    pub const fn route(&self) -> SamplerReferenceRoute {
        self.route
    }
    pub const fn numeric_changed(&self) -> bool {
        self.numeric_changed
    }
    pub const fn type_changed(&self) -> bool {
        self.type_changed
    }
    pub const fn unknown_choice(&self) -> bool {
        self.unknown_choice
    }
}
