//! Operation-local off-thread consumption accounting, never publication authority.

use super::CopyModelError;
use crate::{identity::InstrumentId, identity_table::EntityIdentity};
use std::{
    collections::BTreeSet,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CopyUse {
    Reference(EntityIdentity),
    DefaultTuning(InstrumentId),
    InheritedGlide(InstrumentId),
    SidechainOmission(InstrumentId),
}

/// Private to one synchronous preparation. Guards cover only set access and are
/// never held while resolving a nested reference or calling a materializer.
#[derive(Debug, Default)]
pub(super) struct CopyUsageAudit {
    used: Mutex<BTreeSet<CopyUse>>,
    failed: AtomicBool,
}
impl CopyUsageAudit {
    pub(super) fn record(&self, usage: CopyUse) {
        match self.used.lock() {
            Ok(mut used) => {
                // Multiple references may legitimately consume one supplied pair.
                let _first_use = used.insert(usage);
            }
            Err(_) => {
                // Defer the diagnostic, never publication: finish must succeed
                // before the composite can return a prepared snapshot.
                self.failed.store(true, Ordering::Release);
            }
        }
    }
    pub(super) fn finish(&self, expected: &BTreeSet<CopyUse>) -> Result<(), CopyModelError> {
        if self.failed.load(Ordering::Acquire) {
            return Err(CopyModelError::BindingAuditUnavailable);
        }
        let used = self
            .used
            .lock()
            .map_err(|_| CopyModelError::BindingAuditUnavailable)?;
        if let Some(unused) = expected.difference(&used).next() {
            return Err(match unused {
                CopyUse::Reference(id) => CopyModelError::UnusedReferenceBinding(*id),
                CopyUse::DefaultTuning(id) => CopyModelError::UnusedDefaultTuningPolicy(*id),
                CopyUse::InheritedGlide(id) => CopyModelError::UnusedGlidePolicy(*id),
                CopyUse::SidechainOmission(id) => CopyModelError::UnusedSidechainOmission(*id),
            });
        }
        if used.difference(expected).next().is_some() {
            return Err(CopyModelError::BindingAuditUnavailable);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::NoteId;
    use std::sync::Arc;

    #[test]
    fn repeated_consumption_is_idempotent_and_trackers_do_not_share_history() {
        let usage = CopyUse::Reference(EntityIdentity::of(NoteId::try_from(1).unwrap()));
        let audit = CopyUsageAudit::default();
        audit.record(usage);
        audit.record(usage);
        let expected = BTreeSet::from([usage]);
        assert!(audit.finish(&expected).is_ok());
        assert!(matches!(
            CopyUsageAudit::default().finish(&expected),
            Err(CopyModelError::UnusedReferenceBinding(_))
        ));
    }
    #[test]
    fn unused_instrument_choices_are_distinct_from_external_pairs() {
        let id = InstrumentId::try_from(1).unwrap();
        let audit = CopyUsageAudit::default();
        assert!(
            matches!(audit.finish(&BTreeSet::from([CopyUse::DefaultTuning(id)])),Err(CopyModelError::UnusedDefaultTuningPolicy(found))if found==id)
        );
        assert!(
            matches!(audit.finish(&BTreeSet::from([CopyUse::SidechainOmission(id)])),Err(CopyModelError::UnusedSidechainOmission(found))if found==id)
        );
    }
    #[test]
    fn injected_poison_cannot_finish_even_with_no_expected_choices() {
        let audit = Arc::new(CopyUsageAudit::default());
        let injected = Arc::clone(&audit);
        let result = std::thread::spawn(move || {
            let _guard = injected.used.lock().unwrap();
            panic!("injected consumption-audit poison");
        })
        .join();
        assert!(result.is_err());
        assert!(matches!(
            audit.finish(&BTreeSet::new()),
            Err(CopyModelError::BindingAuditUnavailable)
        ));
        audit.record(CopyUse::DefaultTuning(InstrumentId::try_from(1).unwrap()));
        assert!(matches!(
            audit.finish(&BTreeSet::new()),
            Err(CopyModelError::BindingAuditUnavailable)
        ));
    }
}
