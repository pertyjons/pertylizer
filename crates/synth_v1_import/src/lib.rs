#![forbid(unsafe_code)]

//! Isolated best-effort V1 project import bridge onto Core V2 (ADR-0102 / ADR-0104).
//!
//! Neither `synth_engine_v2` nor `synth_project_v2` depends on this crate.
//! Application frontends and tools that read V1 `.ptz` / `.ptz.zip` sources
//! depend on `synth_v1_import` rather than linking V1 vocabulary directly into
//! native V2 crates.

#[cfg(test)]
extern crate self as synth_v1_import;
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod canonical_test_fixture;

pub mod authoring;
pub mod conversion;
pub mod import_root;
pub(crate) mod legacy_json;

/// Convenience re-exports of extension traits for `DocumentRevisionOwner`,
/// `OpenInstanceRegistry`, and `ProjectFileRoot`.
pub mod prelude {
    pub use crate::authoring::{
        copy::{
            legacy_modules::{
                LegacyModulesPlanExt,
                library::{
                    LegacyLibraryPlanExt,
                    batch::LegacyBatchPlanExt,
                    instruments::{
                        LegacyInstrumentsPlanExt,
                        mixer::{
                            LegacyMixerPlanExt,
                            song::{
                                LegacySongPlanExt,
                                timeline::{
                                    LegacyTimelinePlanExt, note_pool::LegacyNotePoolPlanExt,
                                },
                            },
                        },
                    },
                },
            },
            legacy_sampler::LegacySamplerPlanExt,
        },
        saved_legacy_project::{LegacyProjectImportExt, LegacyProjectOpenExt},
    };
    pub use crate::import_root::{ImportRootExt, ImportRuntimeRootExt};
}
