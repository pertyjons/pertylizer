//! The application core behind an open Studio document.
use pert_ui::{ApplicationError, RuntimeError};
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
};

/// The most fields one edit may set together.
pub(crate) const OPERATIONS: usize = 4;

pub(crate) type Error = Box<dyn std::error::Error + Send + Sync>;

pub(crate) fn app_error(error: Error) -> RuntimeError {
    ApplicationError::from(error).into()
}

pub(crate) fn open_core(
    candidate: synth_project_v2::document::ProjectCandidate,
    assets: CanonicalAssets,
) -> Result<ApplicationCore, Error> {
    thread_local! {
        static REGISTRY: std::cell::RefCell<OpenInstanceRegistry> = std::cell::RefCell::new(OpenInstanceRegistry::new(OpenInstanceCount::new(65_536)));
    }
    let format = synth_project_v2::format::FormatReadLimits::DEFAULT;
    let envelope_bytes = u64::try_from(format.json.bytes.get())?;
    let snapshot_budget = format.total_decoded_bytes.get() + 8 * envelope_bytes;
    let owner = REGISTRY.with_borrow_mut(|registry| registry.open(candidate, assets))?;
    Ok(ApplicationCore::new(
        owner,
        ApplicationLimits {
            // One gesture of a composite editor sets at most an MSEG node's
            // time, level and following time.
            operations: OperationCount::new(OPERATIONS),
            document_bytes: DocumentByteCount::new(format.json.bytes.get()),
            history_units: HistoryUnitCount::new(32),
            history_bytes: HistoryByteCount::new(4 * snapshot_budget),
            restoration_bytes: HistoryByteCount::new(snapshot_budget),
            retained_asset_bytes: RetainedAssetByteCount::new(format.total_decoded_bytes.get()),
            preparation_bytes: PreparationByteCount::new(4 * envelope_bytes),
            copy_entities: CopyEntityCount::new(0),
            copy_choices: CopyChoiceCount::new(0),
        },
    )?)
}
pub(crate) fn apply(core: &mut ApplicationCore, operation: ProjectOperation) -> Result<(), Error> {
    apply_all(core, AtomicEdit::single(operation))
}

/// Applies several operations as one revision, or none of them.
pub(crate) fn apply_all(core: &mut ApplicationCore, edit: AtomicEdit) -> Result<(), Error> {
    // Studio has no undo command. Release previous history before the next edit.
    let retained = core.history_position().get();
    if retained > 0 {
        let _report = core.trim_history(HistoryUnitCount::new(retained))?;
    }
    let prepared = core.prepare(core.snapshot().revision().expected(), edit)?;
    publish(core, prepared)
}

pub(crate) fn publish(
    core: &mut ApplicationCore,
    prepared: PreparedOperation,
) -> Result<(), Error> {
    match core.reserve(prepared) {
        OperationReservation::Ready(edit) => {
            let result = edit.proposed_result();
            if !result.diagnostics().is_empty() || result.effect() == OperationEffect::Partial {
                return Err(format!("Project edit: {:?}", result.diagnostics()).into());
            }
            let _published = edit.publish();
            Ok(())
        }
        OperationReservation::Refused(result) => {
            Err(format!("Project edit: {:?}", result.diagnostics()).into())
        }
        OperationReservation::Foreign(_) => {
            Err("Prepared edit belongs to a different project".into())
        }
    }
}
