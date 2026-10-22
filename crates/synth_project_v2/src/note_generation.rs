//! Finite generator trigger windows, separate from playback/window admission.

use crate::{notes::TickSpan, occurrence::LocalNoteTick};
use thiserror::Error;

/// Half-open signed local trigger window. Downstream events may lie outside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct GeneratorWindow {
    start: LocalNoteTick,
    end: LocalNoteTick,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_validate_order_and_find_signed_half_open_boundaries() {
        let window =
            |start, end| GeneratorWindow::new(LocalNoteTick::new(start), LocalNoteTick::new(end));
        assert_eq!(window(5, 4), Err(GeneratorWindowError));
        assert_eq!(window(5, 5).unwrap().first_boundary(TickSpan::new(1)), None);
        assert_eq!(
            window(-19, 0).unwrap().first_boundary(TickSpan::new(10)),
            Some(LocalNoteTick::new(-10))
        );
        assert_eq!(
            window(-9, 0).unwrap().first_boundary(TickSpan::new(10)),
            None
        );
        assert_eq!(
            window(1, 10).unwrap().first_boundary(TickSpan::new(0)),
            None
        );
    }
    #[test]
    fn a_next_boundary_beyond_the_signed_domain_is_absent_not_wrapped() {
        let window = GeneratorWindow::new(
            LocalNoteTick::new(i128::MAX - 1),
            LocalNoteTick::new(i128::MAX),
        )
        .unwrap();
        assert_eq!(window.first_boundary(TickSpan::new(4)), None);
        let window = GeneratorWindow::new(
            LocalNoteTick::new(i128::MIN),
            LocalNoteTick::new(i128::MIN + 1),
        )
        .unwrap();
        assert_eq!(
            window.first_boundary(TickSpan::new(4)),
            Some(LocalNoteTick::new(i128::MIN))
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("generator window end precedes its start")]
pub struct GeneratorWindowError;

impl GeneratorWindow {
    pub fn new(start: LocalNoteTick, end: LocalNoteTick) -> Result<Self, GeneratorWindowError> {
        if end < start {
            return Err(GeneratorWindowError);
        }
        Ok(Self { start, end })
    }
    pub const fn start(self) -> LocalNoteTick {
        self.start
    }
    pub const fn end(self) -> LocalNoteTick {
        self.end
    }
    pub(crate) fn first_boundary(self, step: TickSpan) -> Option<LocalNoteTick> {
        if step.as_u64() == 0 || self.start == self.end {
            return None;
        }
        let step = i128::from(step.as_u64());
        let remainder = self.start.get().rem_euclid(step);
        let offset = if remainder == 0 { 0 } else { step - remainder };
        // Overflow means the next boundary lies beyond every representable end.
        let first = self.start.get().checked_add(offset)?;
        (first < self.end.get()).then_some(LocalNoteTick::new(first))
    }
}
