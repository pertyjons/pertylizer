//! Cold backing inspection; no renderer or VM execution calls this module.
use super::{CompiledScript, Op};
impl CompiledScript {
    /// Actual heap backing layouts, including unused code and constant capacity.
    /// Returns `None` if either layout cannot be represented.
    #[must_use]
    pub fn storage_layouts(&self) -> Option<[std::alloc::Layout; 2]> {
        Some([
            std::alloc::Layout::array::<Op>(self.code.capacity()).ok()?,
            std::alloc::Layout::array::<f32>(self.constants.capacity()).ok()?,
        ])
    }
}
