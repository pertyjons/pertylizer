//! Private completion witness for the whole-project producer, never a wire tag.
use super::*;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ownership {
    Unproven,
    Interpreted,
}

#[derive(Debug, Clone, Copy)]
#[repr(usize)]
pub(crate) enum Stage {
    Library,
    Instruments,
    Returns,
    Tracks,
    Sections,
    Patterns,
    Arrangement,
    Metadata,
    Transport,
    Globals,
    Effects,
    Sends,
    ModGrids,
    Root,
}
const STAGE_COUNT: usize = 14;

pub(super) struct State {
    capture: Arc<SourceCapture>,
    stages: [bool; STAGE_COUNT],
}
impl State {
    pub(super) fn new(capture: Arc<SourceCapture>) -> Self {
        Self {
            capture,
            stages: [false; STAGE_COUNT],
        }
    }
    pub(super) fn mark(&mut self, stage: Stage) -> Result<(), ReportError> {
        let present = self
            .stages
            .get_mut(stage as usize)
            .ok_or(ReportError::Coverage)?;
        if *present {
            return Err(ReportError::Coverage);
        }
        *present = true;
        Ok(())
    }
    pub(super) fn finish(&self, rows: &[Row], limits: ReportLimits) -> Result<(), ReportError> {
        if self.stages.iter().any(|present| !present) {
            return Err(ReportError::Coverage);
        }
        if rows.len() > limits.entries.get() {
            return Err(ReportError::Budget);
        }
        // Borrow existing row coordinates: no second owned pointer inventory.
        // One slot per admitted row is the explicit cold metadata bound.
        std::alloc::Layout::array::<(&SourceCoordinate, &ReportAction)>(rows.len())
            .map_err(|_| ReportError::Budget)?;
        let mut addresses = Vec::new();
        addresses
            .try_reserve_exact(rows.len())
            .map_err(|_| ReportError::Budget)?;
        for row in rows {
            if row.ownership != Ownership::Interpreted
                || matches!(row.action, ReportAction::Unqualified { .. })
            {
                continue;
            }
            let coordinate = row.coordinate.as_ref().ok_or(ReportError::Source)?;
            if !coordinate.belongs_to(&self.capture) {
                return Err(ReportError::Source);
            }
            addresses.push((coordinate, &row.action));
        }
        addresses.sort_unstable_by(|(a, _), (b, _)| {
            (a.member(), a.pointer()).cmp(&(b.member(), b.pointer()))
        });
        #[cfg(test)]
        if std::env::var_os("PERTYLIZER_PROJECT_COVERAGE_INSPECT").is_some() {
            for member in self.capture.members() {
                if member.kind() == SourceMemberKind::Json {
                    for pointer in member.json_leaf_locations() {
                        if Self::require(&addresses, member.name(), pointer).is_err() {
                            eprintln!(
                                "uncovered source: {} {}",
                                member.name().as_str(),
                                pointer.as_str()
                            );
                        }
                    }
                } else if Self::require(&addresses, member.name(), &JsonPointer::root()).is_err() {
                    eprintln!("uncovered member: {}", member.name().as_str());
                }
            }
        }
        for member in self.capture.members() {
            if member.kind() == SourceMemberKind::Json {
                for pointer in member.json_leaf_locations() {
                    Self::require(&addresses, member.name(), pointer)?;
                }
            } else {
                Self::require(&addresses, member.name(), &JsonPointer::root())?;
            }
        }
        Ok(())
    }
    fn require(
        addresses: &[(&SourceCoordinate, &ReportAction)],
        member: &SourceMemberName,
        pointer: &JsonPointer,
    ) -> Result<(), ReportError> {
        if addresses
            .binary_search_by(|(coordinate, _)| {
                (coordinate.member(), coordinate.pointer()).cmp(&(member, pointer))
            })
            .is_err()
        {
            return Err(ReportError::ProjectCoverage {
                member: member.clone(),
                pointer: pointer.clone(),
            });
        }
        Ok(())
    }
}
