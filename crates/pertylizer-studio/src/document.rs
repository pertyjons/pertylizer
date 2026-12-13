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

const HISTORY: usize = 32;

pub(crate) type Error = Box<dyn std::error::Error + Send + Sync>;

pub(crate) fn app_error(error: Error) -> RuntimeError {
    ApplicationError::from(error).into()
}

pub(crate) fn open_core(
    candidate: synth_project_v2::document::ProjectCandidate,
    assets: CanonicalAssets,
) -> Result<ApplicationCore, Error> {
    open_with_budget(candidate, assets, None)
}

fn snapshot_budget() -> Result<HistoryByteCount, Error> {
    let format = synth_project_v2::format::FormatReadLimits::DEFAULT;
    Ok(HistoryByteCount::new(
        format.total_decoded_bytes.get() + 8 * u64::try_from(format.json.bytes.get())?,
    ))
}

fn open_with_budget(
    candidate: synth_project_v2::document::ProjectCandidate,
    assets: CanonicalAssets,
    budget: Option<HistoryByteCount>,
) -> Result<ApplicationCore, Error> {
    thread_local! {
        static REGISTRY: std::cell::RefCell<OpenInstanceRegistry> = std::cell::RefCell::new(OpenInstanceRegistry::new(OpenInstanceCount::new(65_536)));
    }
    let format = synth_project_v2::format::FormatReadLimits::DEFAULT;
    let envelope_bytes = u64::try_from(format.json.bytes.get())?;
    let snapshot_budget = snapshot_budget()?.as_u64();
    let owner = REGISTRY.with_borrow_mut(|registry| registry.open(candidate, assets))?;
    Ok(ApplicationCore::new(
        owner,
        ApplicationLimits {
            // One gesture of a composite editor sets at most an MSEG node's
            // time, level and following time.
            operations: OperationCount::new(OPERATIONS),
            document_bytes: DocumentByteCount::new(format.json.bytes.get()),
            history_units: HistoryUnitCount::new(HISTORY + 1),
            history_bytes: budget.unwrap_or_else(|| HistoryByteCount::new(6 * snapshot_budget)),
            restoration_bytes: HistoryByteCount::new(snapshot_budget),
            retained_asset_bytes: RetainedAssetByteCount::new(format.total_decoded_bytes.get()),
            preparation_bytes: PreparationByteCount::new(4 * envelope_bytes),
            copy_entities: CopyEntityCount::new(0),
            copy_choices: CopyChoiceCount::new(0),
        },
    )?)
}
/// Applies several operations as one revision, or none of them.
pub(crate) fn apply_all(song: &mut crate::song::Song, edit: AtomicEdit) -> Result<(), Error> {
    let core = &mut song.core;
    let target = snapshot_budget()?;
    let before = core.snapshot().revision();
    let prepared = core.prepare(before.expected(), edit)?;
    publish(core, prepared)?;
    // Only successful changes retire history. Leave headroom for the next
    // transaction's before and after snapshots and affected references.
    if core.snapshot().revision() != before
        && let Err(error) = reclaim(core, target)
    {
        let warning = format!("Edit applied. Could not reclaim undo history: {error}");
        if let Some(status) = &song.history_warning {
            if let Err(display) = status.set(warning.clone()) {
                eprintln!("{warning}. Cannot update Studio status: {display}");
            }
        } else {
            eprintln!("{warning}");
        }
    }
    Ok(())
}

fn reclaim(core: &mut ApplicationCore, target: HistoryByteCount) -> Result<(), Error> {
    while core.history_position().get() > 1 {
        let charge = core
            .retained_history_bytes()
            .ok_or("Unknown history storage charge")?;
        if core.history_position().get() <= HISTORY && charge.as_u64() <= target.as_u64() {
            break;
        }
        let _report = core.trim_history(HistoryUnitCount::new(1))?;
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::Song;

    #[test]
    fn history_reclaims_applied_entries_under_byte_pressure() -> Result<(), Error> {
        let mut song = Song::connection_lab()?;
        let (_, node, _) = song
            .parameter_nodes()?
            .into_iter()
            .find(|(_, _, kind)| kind == "envelope")
            .ok_or("envelope")?;
        let charge = song.core.snapshot().retained_storage_bytes()?.as_u64();
        let base = song
            .core
            .retained_history_bytes()
            .ok_or("history charge")?
            .as_u64();
        let target = HistoryByteCount::new(base + 3 * charge);
        for attack in ["1.25", "2.25", "3.25"] {
            song.write_field_json(
                song.core.snapshot().revision().expected(),
                node,
                "/attack",
                attack,
            )?;
            reclaim(&mut song.core, target)?;
            assert_eq!(song.core.history().len(), 1);
        }
        let expected = song.core.snapshot().revision().expected();
        let prepared = song
            .core
            .prepare_history(expected, HistoryDirection::Undo)?;
        publish(&mut song.core, prepared)?;
        assert_eq!(song.read_field(node, "/attack")?["native_value"], 2.25);
        assert!(song.can_redo());
        Ok(())
    }
    #[test]
    fn history_refusal_keeps_the_applied_prefix() -> Result<(), Error> {
        let mut song = Song::connection_lab()?;
        let (_, node, _) = song
            .parameter_nodes()?
            .into_iter()
            .find(|(_, _, kind)| kind == "envelope")
            .ok_or("envelope")?;
        let charge = song.core.snapshot().retained_storage_bytes()?.as_u64();
        let base = song
            .core
            .retained_history_bytes()
            .ok_or("history charge")?
            .as_u64();
        song.core = open_with_budget(
            serde_json::from_value(Song::fixture()?)?,
            Default::default(),
            Some(HistoryByteCount::new(base + 3 * charge)),
        )?;
        song.write_field_json(
            song.core.snapshot().revision().expected(),
            node,
            "/attack",
            "1.25",
        )?;
        let before = song.core.snapshot().revision();
        assert!(
            song.write_field_json(before.expected(), node, "/attack", "2.25")
                .is_err()
        );
        assert_eq!(song.core.snapshot().revision(), before);
        assert_eq!(song.core.history_position().get(), 1);
        Ok(())
    }
}
