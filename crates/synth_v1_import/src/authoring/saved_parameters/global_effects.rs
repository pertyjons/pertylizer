//! Explicit V1 exact-type-ID filtering with a retained ignored-entry ledger.
use super::*;
use serde::Deserialize;
use synth_core::SampleId;
#[derive(Debug, Clone)]
#[must_use]
pub struct IgnoredGlobalParameter {
    key: String,
    raw: String,
}
impl IgnoredGlobalParameter {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
}
#[derive(Debug)]
#[must_use]
pub struct ReportedGlobalEffectDraft {
    native: SavedNativeParameterDraft,
    ignored: Vec<IgnoredGlobalParameter>,
}
impl ReportedGlobalEffectDraft {
    pub fn native(&self) -> &SavedNativeParameterDraft {
        &self.native
    }
    pub fn ignored(&self) -> &[IgnoredGlobalParameter] {
        &self.ignored
    }
    #[must_use = "admit the native values and retain the ignored-entry report together"]
    pub fn into_parts(self) -> (SavedNativeParameterDraft, Vec<IgnoredGlobalParameter>) {
        (self.native, self.ignored)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    #[serde(rename = "sample_id")]
    _id: SampleId,
}
fn validate_ignored(owner: NodeId, key: &str, source: &RawValue) -> Result<()> {
    match source.get().trim_start().as_bytes().first() {
        Some(b't' | b'f') => {
            let _value: bool = serde_json::from_str(source.get())
                .map_err(|source| SavedParameterError::Json { owner, source })?;
        }
        Some(b'"') => {
            let _value: String = serde_json::from_str(source.get())
                .map_err(|source| SavedParameterError::Json { owner, source })?;
        }
        Some(b'{') => {
            let _value: Reference = synth_project_v2::json::from_str(source.get())
                .map_err(|source| SavedParameterError::Json { owner, source })?;
        }
        Some(b'-' | b'0'..=b'9') => {
            let _value = numeric(owner, key, source)?;
        }
        _ => {
            return Err(input(
                owner,
                key,
                "ignored global value is not a qualified V1 ParamValue",
            ));
        }
    }
    Ok(())
}
/// Separate from the strict GlobalEffect API: every ignored key remains observable.
pub fn prepare_reported_global_effect_parameters(
    owner: NodeId,
    module: ModuleType,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
) -> Result<ReportedGlobalEffectDraft> {
    let mut selected = BTreeMap::new();
    let mut ignored = Vec::new();
    for (key, source) in &saved.entries {
        if descriptor
            .parameters
            .iter()
            .any(|parameter| parameter.type_id == *key)
        {
            let _previous = selected.insert(key.clone(), source.clone());
        } else {
            validate_ignored(owner, key, source)?;
            ignored.push(IgnoredGlobalParameter {
                key: key.clone(),
                raw: source.get().to_owned(),
            });
        }
    }
    let native = prepare_saved_native_parameters(
        owner,
        module,
        constructor,
        descriptor,
        &SavedNativeParameters { entries: selected },
        LegacyParameterLookup::GlobalEffect,
    )?;
    Ok(ReportedGlobalEffectDraft { native, ignored })
}
