//! V1-import-driven runtime file-root replacement tests mounted under `v1_owned_patch_bridge`.
use super::owned_patch::pcm::runtime::tests::replacement;
use super::owned_patch::pcm::runtime::tests::*;
use super::owned_patch::{ManagedNativeProgram, MixPolicy};
use super::owned_patch_cases::{fixture, limits, profile, requests};
use super::sampler_core_bridge;
use synth_engine_v2::render::AudioBlockMut;

#[path = "owned_patch_runtime_import_tests.rs"]
mod imports;
