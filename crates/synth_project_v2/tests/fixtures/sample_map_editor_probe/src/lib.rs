//! Non-shipping actual egui consumer of the public native map projection.
use synth_project_v2::{
    authoring::sample_map_editor::{
        SampleMapAction, SampleMapEditorError, SampleMapIntent, SampleMapSelection, SampleMapView,
    },
    identity::{SampleId, SampleZoneId},
    sampling::SampleZoneSettings,
};

/// Source/settings are explicit UI choices. Append identity belongs to Application.
#[derive(Debug, Clone, Copy)]
pub struct AppendZoneChoice {
    pub sample: SampleId,
    pub settings: SampleZoneSettings,
}
#[derive(Default)]
#[must_use]
pub struct WidgetOutcome {
    pub selection: Option<SampleMapSelection>,
    pub edits: Vec<SampleMapIntent>,
    pub add_rect: Option<egui::Rect>,
    pub rows: Vec<(SampleZoneId, egui::Rect)>,
    pub up: Vec<(SampleZoneId, egui::Rect)>,
    pub remove: Vec<(SampleZoneId, egui::Rect)>,
}
/// Draw every authored zone through one row path; no singleton data model exists.
pub fn show(
    ui: &mut egui::Ui,
    view: &SampleMapView<'_>,
    append: Option<AppendZoneChoice>,
) -> Result<WidgetOutcome, SampleMapEditorError> {
    ui.push_id((view.expected().instance(), view.map().id()), |ui| {
        let mut out = WidgetOutcome::default();
        ui.heading(view.map().name());
        let add = ui.add_enabled(append.is_some(), egui::Button::new("Add zone"));
        out.add_rect = Some(add.rect);
        if add.clicked()
            && let Some(choice) = append
        {
            out.edits.push(view.intent(SampleMapAction::Append {
                sample: choice.sample,
                settings: choice.settings,
            })?);
        }
        let mut previous = None;
        for zone in view.rows() {
            let sample = view.sample(zone.sample())?;
            let (select, up, remove) = ui
                .push_id(zone.id(), |ui| {
                    ui.horizontal(|ui| {
                        let selected =
                            ui.selectable_label(view.selected() == Some(zone.id()), sample.name());
                        let up = ui.add_enabled(previous.is_some(), egui::Button::new("Move up"));
                        let remove = ui.button("Remove");
                        (selected, up, remove)
                    })
                    .inner
                })
                .inner;
            out.rows.push((zone.id(), select.rect));
            out.up.push((zone.id(), up.rect));
            out.remove.push((zone.id(), remove.rect));
            if select.clicked() {
                out.selection = Some(view.selection(Some(zone.id()))?);
            }
            if up.clicked() {
                out.edits.push(view.intent(SampleMapAction::MoveBefore {
                    zone: zone.id(),
                    before: previous,
                })?);
            }
            if remove.clicked() {
                out.edits
                    .push(view.intent(SampleMapAction::Remove { zone: zone.id() })?);
            }
            previous = Some(zone.id());
        }
        if view.rows().len() == 0 {
            ui.label("No zones");
        }
        if let Some(waveform) = view.waveform()? {
            let settings = waveform.zone().settings();
            ui.label(format!(
                "Region {}–{}",
                settings.region().start().as_u64(),
                settings.region().end().as_u64()
            ));
            // This witness displays the actual selected canonical payload. A
            // production waveform cache may retain bins keyed by asset/region;
            // it must never become a second authored sample or mapping model.
            let (rect, _response) =
                ui.allocate_exact_size(egui::vec2(240.0, 60.0), egui::Sense::hover());
            let center = rect.center().y;
            let pcm = waveform
                .asset()
                .bytes()
                .get(24..)
                .ok_or(synth_project_v2::assets::AssetError::InvalidHeader)?;
            let (samples, remainder) = pcm.as_chunks::<4>();
            if !remainder.is_empty() {
                return Err(synth_project_v2::assets::AssetError::InvalidHeader.into());
            }
            for (offset, bytes) in (0_u8..=239).zip(samples) {
                // Clip only the visual amplitude; canonical PCM is unchanged.
                let sample = f32::from_le_bytes(*bytes);
                let x = rect.left() + f32::from(offset);
                ui.painter().line_segment(
                    [
                        egui::pos2(x, center),
                        egui::pos2(x, center - sample.clamp(-1.0, 1.0) * 20.0),
                    ],
                    egui::Stroke::new(1.0, egui::Color32::LIGHT_BLUE),
                );
            }
        }
        Ok(out)
    })
    .inner
}

#[cfg(test)]
#[path = "../../../support/note_rack_fixture.rs"]
mod canonical_fixture;
#[cfg(test)]
#[path = "../../../support/sample_map_fixture.rs"]
mod sample_map_fixture;
#[cfg(test)]
mod tests;
