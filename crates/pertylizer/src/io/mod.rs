//! I/O operations for the synthesizer.
//!
//! This module provides:
//! - File system operations for patches and settings
//! - MIDI input handling via midir

pub mod atomic;
mod group_template_manager;
mod midi;
pub(crate) mod native_project;
pub(crate) mod native_recovery_root;
// The Linux storage prototype remains test-only until native file authority is integrated.
#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod native_recovery;
mod patch_manager;
pub mod settings;

pub use atomic::AtomicWriteError;
pub use group_template_manager::{GroupTemplateInfo, GroupTemplateManager, GroupTemplateSource};
pub use midi::{MidiError, MidiHandler};
pub use patch_manager::{PatchInfo, PatchManager};
pub use settings::AppSettings;
