//! Cold control lane. Neither the device callback nor the engine takes this lock.
use std::sync::Mutex;
use synth_engine_v2::host::live::UpdateVersion;
use synth_native_render::owned_patch::jobs::audition::Audition;
use synth_project_v2::{
    authoring::{
        jobs::{JobError, JobStage},
        revision::{ProjectRevision, ProjectSnapshot},
    },
    graph::NodeDefinition,
    identity::{InstrumentId, NodeId},
    values::Frequency,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Preview,
    Restored,
    Committed,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Edit {
    pub phase: Phase,
    pub revision: ProjectRevision,
    pub node: NodeId,
    pub frequency: Frequency,
}

/// The only permitted difference is one typed Filter.cutoff on the playing instrument.
/// Comparing the complete candidate also guards newly added project fields.
pub(super) fn classify(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    instrument: InstrumentId,
) -> Option<Edit> {
    let previous = before.revision();
    let revision = after.revision();
    if previous.instance() != revision.instance()
        || previous.ordinal().as_u64().checked_add(1)? != revision.ordinal().as_u64()
        || !before
            .assets()
            .iter()
            .map(|asset| (asset.id(), asset.encoding()))
            .eq(after
                .assets()
                .iter()
                .map(|asset| (asset.id(), asset.encoding())))
    {
        return None;
    }
    let old = before
        .document()
        .data()
        .instruments
        .iter()
        .find(|i| i.id == instrument)?;
    let new = after
        .document()
        .data()
        .instruments
        .iter()
        .find(|i| i.id == instrument)?;
    let (a, b) = old
        .patch
        .graph
        .nodes
        .iter()
        .zip(&new.patch.graph.nodes)
        .find(|(a, b)| a != b)?;
    let (NodeDefinition::Filter(left), NodeDefinition::Filter(right)) =
        (&a.definition, &b.definition)
    else {
        return None;
    };
    if a.id != b.id || left.cutoff == right.cutoff {
        return None;
    }
    let mut candidate = before.document().candidate();
    let node = candidate
        .instruments
        .iter_mut()
        .find(|i| i.id == instrument)?
        .patch
        .graph
        .nodes
        .iter_mut()
        .find(|node| node.id == a.id)?;
    let NodeDefinition::Filter(filter) = &mut node.definition else {
        return None;
    };
    filter.cutoff = right.cutoff;
    (&candidate == after.document().data()).then_some(Edit {
        phase: Phase::Committed,
        revision,
        node: b.id,
        frequency: right.cutoff,
    })
}

/// Scoped to one press. Equal values within a gesture can be separate writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use]
pub(super) struct PublicationId(u64);

#[derive(Clone, Copy, Debug)]
pub(super) struct Publication {
    pub id: PublicationId,
    pub edit: Edit,
}

#[derive(Default)]
struct Pending {
    last: PublicationId,
    entries: Vec<Publication>,
}

#[derive(Default)]
pub(super) struct Lane {
    pending: Mutex<Pending>,
    receipt: Mutex<Option<Publication>>,
}

fn lane_error<T>(_: std::sync::PoisonError<T>) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: "Preview cutoff queue failed".into(),
    }
}

impl Lane {
    /// One wake-up covers every newer receipt until the UI takes it.
    pub fn acknowledge(&self, publication: Publication) -> Result<bool, JobError> {
        Ok(self
            .receipt
            .lock()
            .map_err(lane_error)?
            .replace(publication)
            .is_none())
    }

    pub fn take_receipt(&self) -> Result<Option<Publication>, JobError> {
        Ok(self.receipt.lock().map_err(lane_error)?.take())
    }

    pub fn publish(&self, edit: Edit) -> Result<Publication, JobError> {
        // Bound by the instrument's unchanged filter set, independent of drag length.
        // A drag can publish many values at the same project revision.
        // Keep the most recent publication last even across different nodes.
        let mut pending = self.pending.lock().map_err(lane_error)?;
        let id = PublicationId(
            pending
                .last
                .0
                .checked_add(1)
                .ok_or(JobError::Limit("cutoff publications"))?,
        );
        pending.last = id;
        let publication = Publication { id, edit };
        pending
            .entries
            .retain(|previous| previous.edit.node != edit.node);
        pending.entries.push(publication);
        Ok(publication)
    }

    pub fn submit(
        &self,
        plan: &mut Audition,
        batch: &mut Vec<(Publication, UpdateVersion)>,
    ) -> Result<(), JobError> {
        let changes = std::mem::take(&mut self.pending.lock().map_err(lane_error)?.entries);
        batch.clear();
        for publication in changes {
            let edit = publication.edit;
            batch.push((publication, plan.set_cutoff(edit.node, edit.frequency)?));
        }
        Ok(())
    }
}

/// Each 240-frame render crosses a 64-frame control boundary. Confirm every
/// submitted slot before acknowledging the latest UI publication.
pub(super) fn applied(
    plan: &Audition,
    batch: &[(Publication, UpdateVersion)],
) -> Result<Option<Publication>, JobError> {
    if batch
        .iter()
        .any(|(publication, version)| plan.applied_cutoff(publication.edit.node) != Some(*version))
    {
        return Err(JobError::Execution {
            stage: JobStage::Rendering,
            message: "Renderer did not confirm the submitted cutoff version".into(),
        });
    }
    Ok(batch.last().map(|(publication, _)| *publication))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_consecutive_edits_on_the_playing_instrument_qualify()
    -> Result<(), crate::document::Error> {
        let mut song = crate::song::Song::connection_lab()?;
        let instrument = InstrumentId::try_from(23)?;
        let filter = NodeId::try_from(43)?;
        let before = song.core.snapshot();
        song.write_field_json(before.revision().expected(), filter, "/cutoff", "1000")?;
        let middle = song.core.snapshot();
        song.write_field_json(middle.revision().expected(), filter, "/cutoff", "500")?;
        let after = song.core.snapshot();
        assert!(classify(&before, &after, instrument).is_none());
        assert!(classify(&before, &middle, InstrumentId::try_from(24)?).is_none());
        let first = classify(&before, &middle, instrument).ok_or("first cutoff")?;
        let last = classify(&middle, &after, instrument).ok_or("second cutoff")?;
        let lane = Lane::default();
        let first = lane.publish(first)?;
        let last = lane.publish(last)?;
        {
            let pending = lane.pending.lock().map_err(lane_error)?;
            assert_eq!(pending.entries.len(), 1);
            assert_eq!(pending.entries[0].edit.revision, after.revision());
        }
        assert!(lane.acknowledge(first)?);
        assert!(!lane.acknowledge(last)?);
        assert_eq!(
            lane.take_receipt()?.ok_or("receipt")?.edit.revision,
            after.revision()
        );
        assert!(lane.take_receipt()?.is_none());
        Ok(())
    }

    #[test]
    fn rejects_non_cutoff_and_compound_edits() -> Result<(), crate::document::Error> {
        let mut song = crate::song::Song::connection_lab()?;
        let instrument = InstrumentId::try_from(23)?;
        let filter = NodeId::try_from(43)?;
        let before = song.core.snapshot();
        song.write_field_json(before.revision().expected(), filter, "/resonance", "0.4")?;
        let middle = song.core.snapshot();
        assert!(classify(&before, &middle, instrument).is_none());
        song.write_fields_json(
            middle.revision().expected(),
            filter,
            &[
                ("/cutoff".into(), "800".into()),
                ("/resonance".into(), "0.3".into()),
            ],
        )?;
        assert!(classify(&middle, &song.core.snapshot(), instrument).is_none());
        Ok(())
    }

    #[test]
    fn batch_confirms_both_filters_and_acknowledges_by_revision()
    -> Result<(), crate::document::Error> {
        use synth_core_v2::{DeviceSampleRate, MidiNote};
        use synth_native_render::owned_patch::jobs::audition::CutoffControls;
        let mut song = crate::song::Song::of(serde_json::from_value(
            crate::audition_tests::two_filters()?,
        )?)?;
        let instrument = InstrumentId::try_from(23)?;
        let mut plan = Audition::prepare(
            &song.core.snapshot(),
            instrument,
            MidiNote::new(69)?,
            DeviceSampleRate::DVD_QUALITY,
            CutoffControls::Available,
        )?;
        plan.press()?;
        let lane = Lane::default();
        for (id, value) in [(43, "800"), (55, "900"), (43, "700")] {
            let before = song.core.snapshot();
            song.write_field_json(
                before.revision().expected(),
                NodeId::try_from(id)?,
                "/cutoff",
                value,
            )?;
            lane.publish(classify(&before, &song.core.snapshot(), instrument).ok_or("cutoff")?)?;
        }
        let mut batch = Vec::new();
        lane.submit(&mut plan, &mut batch)?;
        assert_eq!(batch.len(), 2);
        assert!(applied(&plan, &batch).is_err());
        plan.render(&mut [0.; super::super::device::BLOCK * 2])?;
        let newest = applied(&plan, &batch)?.ok_or("missing receipt")?;
        assert!(lane.acknowledge(newest)?);
        assert_eq!(
            lane.take_receipt()?.ok_or("no receipt")?.edit.revision,
            song.core.snapshot().revision()
        );
        for (publication, version) in batch {
            assert_eq!(plan.applied_cutoff(publication.edit.node), Some(version));
        }
        plan.interrupt()?;
        Ok(())
    }

    #[test]
    fn rejects_other_nodes_and_other_instruments() -> Result<(), crate::document::Error> {
        let mut song = crate::song::Song::connection_lab()?;
        let before = song.core.snapshot();
        song.write_field_json(
            before.revision().expected(),
            NodeId::try_from(44)?,
            "/release",
            "0.1",
        )?;
        assert!(classify(&before, &song.core.snapshot(), InstrumentId::try_from(23)?).is_none());

        let mut song = crate::song::Song::open()?;
        let before = song.core.snapshot();
        song.write_field_json(
            before.revision().expected(),
            NodeId::try_from(506)?,
            "/cutoff",
            "654",
        )?;
        let after = song.core.snapshot();
        assert!(classify(&before, &after, InstrumentId::try_from(15)?).is_some());
        assert!(
            before
                .document()
                .data()
                .instruments
                .iter()
                .any(|i| i.id.as_u64() == 5)
        );
        assert!(classify(&before, &after, InstrumentId::try_from(5)?).is_none());
        Ok(())
    }

    #[test]
    fn rejects_added_pcm_assets() -> Result<(), crate::document::Error> {
        use synth_project_v2::{
            assets::{
                CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate,
            },
            authoring::operations::{PcmSampleImport, ProjectOperation, SampleImportMetadata},
            sampling::{SampleDefaults, SampleOrigin, SampleSource},
        };
        let mut song = crate::song::Song::connection_lab()?;
        let before = song.core.snapshot();
        let shape = PcmShape::new(
            SourceSampleRate::try_from(synth_core_v2::DeviceSampleRate::DVD_QUALITY)?,
            SourceChannelCount::try_from(1)?,
            SourceFrameCount::try_from(8)?,
        );
        let sample = PcmSampleImport::new(
            CanonicalAsset::from_pcm(shape, &[0.25; 8])?,
            None,
            SampleImportMetadata {
                name: "Preview sample".into(),
                description: String::new(),
                defaults: SampleDefaults::new(None, None, None)?,
                source: SampleSource::new(SampleOrigin::Imported { path_hint: None }, None),
            },
            None,
        )?;
        song.apply(ProjectOperation::ImportPcmSample(sample))?;
        let after = song.core.snapshot();
        assert_eq!(
            after.assets().iter().count(),
            before.assets().iter().count() + 1
        );
        assert!(classify(&before, &after, InstrumentId::try_from(23)?).is_none());
        Ok(())
    }
}
