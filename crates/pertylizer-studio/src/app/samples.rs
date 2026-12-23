//! Document-owned sample library and first-match key/velocity maps.
mod analysis;
mod audio;
pub(super) use analysis::Source as AnalysisSource;
mod browser;
mod chart;
mod fields;
mod library;
#[cfg(test)]
mod tests;

use super::{SongOwner, playback};
use crate::document::{Error, app_error};
pub(super) use audio::Preview;
use pert_ui::{
    Icon, RegionLayout, ScrollArea, TextField, ToolEdge, ToolWindow, component::EventContext,
    prelude::*,
};
use std::{cell::Cell, rc::Rc};
use synth_core_v2::MidiNote;
use synth_project_v2::{
    assets::{AssetEncoding, CanonicalAsset},
    authoring::{
        operations::ProjectOperation,
        revision::ProjectSnapshot,
        sample_map_editor::{SampleMapAction, SampleMapEditor},
    },
    identity::{SampleId, SampleMapId, SampleZoneId},
    sampling::*,
};

#[derive(Default, Copy, Clone, PartialEq)]
struct Selection {
    mapping: bool,
    sample: Option<SampleId>,
    map: Option<SampleMapId>,
    zone: Option<SampleZoneId>,
}

pub(super) struct Editor {
    owner: SongOwner,
    nav: super::workspace::Navigation,
    playback: Rc<playback::Controller>,
    browsers: browser::Browsers,
    selection: Cell<Selection>,
    status: Signal<String>,
}

impl Editor {
    pub(super) fn new(
        ui: &Runtime,
        owner: SongOwner,
        nav: super::workspace::Navigation,
        playback: Rc<playback::Controller>,
    ) -> Rc<Self> {
        Rc::new(Self {
            owner,
            nav,
            playback,
            browsers: browser::Browsers::new(ui),
            selection: Cell::default(),
            status: ui.signal(String::new()),
        })
    }
    pub(super) fn view(self: &Rc<Self>, ui: &Runtime) -> Result<Element, RuntimeError> {
        Ok(Container::new(self.body(ui).map_err(app_error)?).key("samples-host"))
    }
    pub(super) fn refresh(self: &Rc<Self>, ui: &mut Runtime) -> Result<(), Error> {
        let root = self.nav.root.borrow().clone().ok_or("Session closed")?;
        if let Some(host) = ui.find_descendant(&root, "samples-host")? {
            ui.reconcile_children(&host, vec![self.body(ui)?])?;
        }
        Ok(())
    }
    fn button(
        self: &Rc<Self>,
        key: &str,
        label: impl Into<String>,
        run: impl Fn(&Self, &ProjectSnapshot) -> Result<(), Error> + 'static,
    ) -> Element {
        let weak = Rc::downgrade(self);
        let run = Rc::new(run);
        Button::new(label.into(), move |cx: &mut EventContext| {
            let weak = weak.clone();
            let run = run.clone();
            cx.defer(move |ui| {
                let Some(editor) = weak.upgrade() else {
                    return Ok(());
                };
                let snapshot = editor.owner.borrow().core.snapshot();
                let selection = editor.selection.get();
                editor.status.set(String::new())?;
                match run(&editor, &snapshot) {
                    Ok(()) => {
                        if editor.selection.get() != selection
                            || editor.owner.borrow().core.snapshot().revision()
                                != snapshot.revision()
                        {
                            editor.refresh(ui).map_err(app_error)?;
                        }
                    }
                    Err(err) => editor.status.set(err.to_string())?,
                }
                Ok(())
            })?;
            Ok(())
        })
        .key(key.to_owned())
    }
    fn select(self: &Rc<Self>, key: &str, label: impl Into<String>, next: Selection) -> Element {
        self.button(key, label, move |editor, _| {
            editor.selection.set(next);
            Ok(())
        })
    }

    fn body(self: &Rc<Self>, ui: &Runtime) -> Result<Element, Error> {
        let snap = self.owner.borrow().core.snapshot();
        let data = &snap.document().data().sampling;
        let mut state = self.selection.get();
        let samples = data.samples();
        let maps = data.maps();
        let sample = samples
            .iter()
            .find(|s| Some(s.id()) == state.sample)
            .or(samples.first());
        let map = maps
            .iter()
            .find(|m| Some(m.id()) == state.map)
            .or_else(|| {
                maps.iter().find(|m| {
                    m.zones()
                        .iter()
                        .any(|z| Some(z.sample()) == sample.map(SampleAsset::id))
                })
            })
            .or(maps.first());
        state.sample = sample.map(SampleAsset::id);
        state.map = map.map(SampleMap::id);
        let zone = map
            .and_then(|m| {
                m.zones()
                    .iter()
                    .find(|z| Some(z.id()) == state.zone)
                    .or_else(|| m.zones().iter().find(|z| Some(z.sample()) == state.sample))
                    .or(m.zones().first())
            })
            .copied();
        state.zone = zone.map(SampleZone::id);
        self.selection.set(state);
        let mut tools = vec![self.button("sample-stop", "Stop", |e, _| Ok(e.playback.stop()?))];
        tools.push(
            Link::new(
                "Analyze",
                self.nav.open(super::workspace::Editor::Preview(
                    super::preview::Workspace::Analyze,
                )),
            )
            .key("open-analyze"),
        );
        let mut properties = Vec::new();
        let center = if state.mapping {
            if let Some(m) = map {
                self.mapping(ui, &snap, m, zone, &mut properties, &mut tools)?
            } else {
                Label::new("Import a WAV to create a sample map.").key("empty-map")
            }
        } else if let Some(s) = sample {
            self.waveform(ui, &snap, s, &mut properties, &mut tools)?
        } else {
            Label::new("Import a WAV or add a test tone to begin.").key("empty-library")
        };
        let layout = self.layout(ui, data, center, properties)?;
        Ok(RegionLayout::new()
            .fixed()
            .top(Row::new(tools).gap(6).key("sample-tools"))
            .center(layout)
            .bottom(Label::new(self.status.read_only()).key("sample-status"))
            .key("samples-body"))
    }
}

fn asset<'a>(snap: &'a ProjectSnapshot, s: &SampleAsset) -> Result<&'a CanonicalAsset, Error> {
    Ok(snap.assets().get(s.pcm(), AssetEncoding::PcmF32LeV1)?)
}
