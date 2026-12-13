//! Compile immutable native project captures for offline execution.
// White-box compiler controls run with their canonical model and importer fixtures.
#[cfg(not(test))]
pub mod owned_patch;
#[cfg(not(test))]
pub mod sampler_core_bridge;
