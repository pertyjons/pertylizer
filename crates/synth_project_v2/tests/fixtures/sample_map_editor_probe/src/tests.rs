use super::*;
use synth_project_v2::{
    authoring::{
        AllocationAuthority,
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot,
            RevisionError,
        },
        sample_map_editor::SampleMapEditor,
    },
    sampling::{SampleMap, SampleZone, SamplingData},
};
fn open() -> DocumentRevisionOwner {
    let (data, assets) = super::sample_map_fixture::fixture();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    registry
        .open_with(data, assets, |b| {
            b.fill(71);
            Ok(())
        })
        .unwrap()
}
fn recipe(snapshot: &ProjectSnapshot) -> AppendZoneChoice {
    let zone = snapshot.document().data().sampling.maps()[0].zones()[0];
    AppendZoneChoice {
        sample: zone.sample(),
        settings: zone.settings(),
    }
}
fn frame(
    ctx: &egui::Context,
    view: &SampleMapView<'_>,
    choice: AppendZoneChoice,
    click: Option<egui::Pos2>,
) -> WidgetOutcome {
    let mut input = egui::RawInput::default();
    if let Some(pos) = click {
        input.events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
    }
    let mut result = None;
    ctx.run_ui(input, |root_ui| {
        egui::CentralPanel::default().show(root_ui, |ui| {
            result = Some(show(ui, view, Some(choice)).unwrap());
        });
    })
    .textures_delta
    .clear();
    result.unwrap()
}
// Privileged test host, deliberately outside both widget and projection. It
// consumes the opaque request, allocates only in Application and validates the
// complete candidate under the real owner before publishing.
fn apply(
    owner: &mut DocumentRevisionOwner,
    intent: &SampleMapIntent,
) -> Result<Option<SampleZoneId>, RevisionError> {
    let before = owner.snapshot();
    let mut candidate = before.document().candidate();
    if intent.expected() != before.revision().expected() {
        return Err(owner
            .prepare(intent.expected(), candidate, before.assets().clone())
            .unwrap_err());
    }
    let map = candidate
        .sampling
        .maps()
        .iter()
        .find(|map| map.id() == intent.map())
        .unwrap();
    let mut zones = map.zones().to_vec();
    let mut allocated = None;
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    match intent.action() {
        SampleMapAction::Append { sample, settings } => {
            let id: SampleZoneId = batch.allocate().unwrap();
            zones.push(SampleZone::new(id, sample, settings));
            allocated = Some(id);
        }
        SampleMapAction::SetZone {
            zone,
            sample,
            settings,
        } => {
            *zones.iter_mut().find(|z| z.id() == zone).unwrap() =
                SampleZone::new(zone, sample, settings);
        }
        SampleMapAction::Remove { zone } => zones.retain(|z| z.id() != zone),
        SampleMapAction::MoveBefore { zone, before } => {
            let index = zones.iter().position(|z| z.id() == zone).unwrap();
            let moved = zones.remove(index);
            let at = before.map_or(zones.len(), |id| {
                zones.iter().position(|z| z.id() == id).unwrap()
            });
            zones.insert(at, moved);
        }
    }
    let replacement =
        SampleMap::new(map.id(), map.name().to_owned(), map.selection(), zones).unwrap();
    let maps = candidate
        .sampling
        .maps()
        .iter()
        .map(|m| {
            if m.id() == replacement.id() {
                replacement.clone()
            } else {
                m.clone()
            }
        })
        .collect();
    candidate.sampling = SamplingData::new(candidate.sampling.samples().to_vec(), maps).unwrap();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let prepared = owner.prepare(intent.expected(), candidate, before.assets().clone())?;
    let _publication = owner.commit(prepared)?;
    Ok(allocated)
}
#[test]
fn actual_widget_adds_a_second_zone_without_changing_any_model_or_sampler_reference() {
    let mut owner = open();
    let mut editor = SampleMapEditor::default();
    let ctx = egui::Context::default();
    let initial = owner.snapshot();
    let choice = recipe(&initial);
    let map = initial.document().data().sampling.maps()[0].id();
    let source = initial.document().data().master.clone();
    let layout = initial.document().data().editor.clone();
    assert_eq!(layout.layouts.len(), 1);
    assert_eq!(source.effects.nodes.len(), 1);
    let view = editor.view(&initial, map).unwrap();
    let first = frame(&ctx, &view, choice, None);
    assert_eq!(first.rows.len(), 1);
    assert!(first.edits.is_empty());
    let click = frame(&ctx, &view, choice, Some(first.add_rect.unwrap().center()));
    assert_eq!(click.edits.len(), 1);
    assert!(
        matches!(click.edits[0].action(),SampleMapAction::Append {sample,..} if sample==choice.sample)
    );
    let added = apply(&mut owner, &click.edits[0]).unwrap().unwrap();
    let after = owner.snapshot();
    let view = editor.view(&after, map).unwrap();
    let second = frame(&ctx, &view, choice, None);
    assert_eq!(second.rows.len(), 2);
    assert!(second.rows.iter().any(|(id, _)| *id == added));
    assert_eq!(after.document().data().master, source);
    assert_eq!(after.document().data().editor, layout);
    assert_eq!(view.map().id(), map);
    assert_eq!(view.selected(), None);
    assert_eq!(
        initial.document().data().sampling.maps()[0].zones().len(),
        1
    );
    assert_eq!(after.document().data().sampling.maps()[0].zones().len(), 2);
}
#[test]
fn actual_widget_selection_survives_reorder_and_clears_after_its_zone_is_removed() {
    let mut owner = open();
    let mut editor = SampleMapEditor::default();
    let ctx = egui::Context::default();
    let initial = owner.snapshot();
    let choice = recipe(&initial);
    let map = initial.document().data().sampling.maps()[0].id();
    let view = editor.view(&initial, map).unwrap();
    let append = view
        .intent(SampleMapAction::Append {
            sample: choice.sample,
            settings: choice.settings,
        })
        .unwrap();
    let added = apply(&mut owner, &append).unwrap().unwrap();
    let two = owner.snapshot();
    let view = editor.view(&two, map).unwrap();
    let layout = frame(&ctx, &view, choice, None);
    let rect = layout.rows.iter().find(|(id, _)| *id == added).unwrap().1;
    let click = frame(&ctx, &view, choice, Some(rect.center()));
    editor
        .select(&two, click.selection.as_ref().unwrap())
        .unwrap();
    let view = editor.view(&two, map).unwrap();
    assert_eq!(view.selected(), Some(added));
    let layout = frame(&ctx, &view, choice, None);
    let rect = layout.up.iter().find(|(id, _)| *id == added).unwrap().1;
    let click = frame(&ctx, &view, choice, Some(rect.center()));
    assert_eq!(click.edits.len(), 1);
    assert!(apply(&mut owner, &click.edits[0]).unwrap().is_none());
    let moved = owner.snapshot();
    let view = editor.view(&moved, map).unwrap();
    assert_eq!(view.rows().next().unwrap().id(), added);
    assert_eq!(view.selected(), Some(added));
    let layout = frame(&ctx, &view, choice, None);
    let rect = layout.remove.iter().find(|(id, _)| *id == added).unwrap().1;
    let click = frame(&ctx, &view, choice, Some(rect.center()));
    assert_eq!(click.edits.len(), 1);
    assert!(apply(&mut owner, &click.edits[0]).unwrap().is_none());
    let removed = owner.snapshot();
    let view = editor.view(&removed, map).unwrap();
    assert_eq!(view.rows().len(), 1);
    assert_eq!(view.selected(), None);
    assert!(view.waveform().unwrap().is_none());
}
#[test]
fn stale_widget_request_is_refused_by_the_real_publication_owner() {
    let mut owner = open();
    let mut editor = SampleMapEditor::default();
    let ctx = egui::Context::default();
    let initial = owner.snapshot();
    let choice = recipe(&initial);
    let map = initial.document().data().sampling.maps()[0].id();
    let view = editor.view(&initial, map).unwrap();
    let layout = frame(&ctx, &view, choice, None);
    let click = frame(&ctx, &view, choice, Some(layout.add_rect.unwrap().center()));
    assert_eq!(click.edits.len(), 1);
    let mut candidate = initial.document().candidate();
    candidate.metadata.name = "Intervening edit".into();
    let prepared = owner
        .prepare(
            initial.revision().expected(),
            candidate,
            initial.assets().clone(),
        )
        .unwrap();
    let _publication = owner.commit(prepared).unwrap();
    let before = owner.snapshot();
    let bytes = serde_json::to_vec(before.document()).unwrap();
    assert!(apply(&mut owner, &click.edits[0]).is_err());
    assert_eq!(owner.snapshot().revision(), before.revision());
    assert_eq!(
        serde_json::to_vec(owner.snapshot().document()).unwrap(),
        bytes
    );
}
