//! Parameter identity separated from the explicit owner supplied by its target.
#[path = "snapshot_storage/parameter_reference.rs"]
mod snapshot_backing;

mod project;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    scripts::{ScriptDefinition, ScriptParameterId},
    values::ParameterKey,
};

/// Native descriptor keys and owner-local retained Script IDs are disjoint.
/// A Script ID must always be interpreted with the explicitly identified Script.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
#[must_use]
pub enum ParameterSelector {
    Native(ParameterKey),
    Script(ScriptParameterId),
}
impl From<ParameterKey> for ParameterSelector {
    fn from(value: ParameterKey) -> Self {
        Self::Native(value)
    }
}
impl From<ScriptParameterId> for ParameterSelector {
    fn from(value: ScriptParameterId) -> Self {
        Self::Script(value)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ParameterReferenceError {
    #[error("a dynamic Script parameter requires its retained local ID")]
    NativeOnScript,
    #[error("a Script parameter ID requires an explicitly identified DSP Script")]
    ScriptOnNative,
    #[error("Script parameter ID {0:?} is absent from this owner's retained history")]
    Unreserved(ScriptParameterId),
}
impl ParameterSelector {
    /// The caller must first identify and role-check a concrete owner. None here
    /// means a known non-Script owner, never an unbound relative target.
    pub(crate) fn validate_concrete(
        &self,
        script: Option<&ScriptDefinition>,
    ) -> Result<(), ParameterReferenceError> {
        match (self, script) {
            (Self::Native(_), None) => Ok(()),
            (Self::Native(_), Some(_)) => Err(ParameterReferenceError::NativeOnScript),
            (Self::Script(_), None) => Err(ParameterReferenceError::ScriptOnNative),
            (Self::Script(id), Some(script)) => {
                if script
                    .parameters()
                    .entries()
                    .iter()
                    .any(|row| row.id == *id)
                {
                    Ok(())
                } else {
                    Err(ParameterReferenceError::Unreserved(*id))
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        identity::ScriptStateId,
        script_bindings::ScriptBindingTable,
        script_parameters::ScriptParameterState,
        scripts::{ScriptDomain, ScriptParameterHistory},
    };
    fn key() -> ParameterKey {
        ParameterKey::try_from("retired".to_owned()).unwrap()
    }
    fn script() -> ScriptDefinition {
        let history = ScriptParameterHistory::empty().reserve([key()]).unwrap();
        ScriptDefinition::new(
            ScriptDomain::Control,
            "0".to_owned().into(),
            ScriptStateId::try_from(1_u64).unwrap(),
            ScriptParameterState::new(history, vec![]).unwrap(),
            ScriptBindingTable::empty(),
        )
    }
    #[test]
    fn concrete_parameter_spaces_and_retired_history_are_checked() {
        let script = script();
        assert_eq!(
            ParameterSelector::Native(key()).validate_concrete(None),
            Ok(())
        );
        assert_eq!(
            ParameterSelector::Native(key()).validate_concrete(Some(&script)),
            Err(ParameterReferenceError::NativeOnScript)
        );
        assert_eq!(
            ParameterSelector::Script(ScriptParameterId::new(0)).validate_concrete(None),
            Err(ParameterReferenceError::ScriptOnNative)
        );
        assert_eq!(
            ParameterSelector::Script(ScriptParameterId::new(0)).validate_concrete(Some(&script)),
            Ok(())
        );
        assert_eq!(
            ParameterSelector::Script(ScriptParameterId::new(1)).validate_concrete(Some(&script)),
            Err(ParameterReferenceError::Unreserved(ScriptParameterId::new(
                1
            )))
        );
    }
    #[test]
    fn closed_tagged_selectors_preserve_identity_and_reject_old_keys() {
        for selector in [
            ParameterSelector::Native(key()),
            ParameterSelector::Script(ScriptParameterId::new(u16::MAX)),
        ] {
            let encoded = serde_json::to_vec(&selector).unwrap();
            let decoded: ParameterSelector = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(decoded, selector);
            assert_eq!(serde_json::to_vec(&decoded).unwrap(), encoded);
        }
        for raw in [
            r#""retired""#,
            r#"{"script":0}"#,
            r#"{"script":"00"}"#,
            r#"{"script":"65536"}"#,
            r#"{"script":"0","native":"retired"}"#,
            r#"{"unknown":"retired"}"#,
            r#"{"native":null}"#,
        ] {
            assert!(
                serde_json::from_str::<ParameterSelector>(raw).is_err(),
                "{raw}"
            );
        }
    }
}
