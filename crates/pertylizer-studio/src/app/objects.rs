//! Read-only project targets beside the illustrative editor surfaces.
use super::{
    SongOwner,
    preview::Workspace,
    workspace::{Editor, Navigation, Visit},
};
use pert_ui::prelude::*;
use synth_project_v2::{
    document::ProjectCandidate,
    identity::{GraphId, NoteId, PatternId, PlacementId, TrackId},
    mod_grid::ModGridScope,
    timeline::Placement,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Object {
    Placement(PlacementId),
    Pattern(PatternId),
    UnboundGrid(GraphId),
    NoteFx(PatternId, Option<NoteId>, GraphId),
    Modulation(GraphId, Option<TrackId>),
    Track(TrackId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    target: Object,
    caption: String,
}

impl Object {
    pub(super) fn grid(self) -> Option<GraphId> {
        match self {
            Self::NoteFx(_, _, id) | Self::UnboundGrid(id) | Self::Modulation(id, _) => Some(id),
            _ => None,
        }
    }

    pub(super) fn workspace(self) -> Workspace {
        match self {
            Self::Placement(..) => Workspace::Arrangement,
            Self::Pattern(_) => Workspace::Patterns,
            Self::UnboundGrid(_) | Self::NoteFx(..) => Workspace::Notes,
            Self::Modulation(..) => Workspace::Modulation,
            Self::Track(_) => Workspace::Mixer,
        }
    }
    pub(super) fn label(self) -> String {
        match self {
            Self::Placement(id) => format!("Placement {}", id.as_u64()),
            Self::Pattern(id) => format!("Pattern {}", id.as_u64()),
            Self::Track(id) => format!("Track {}", id.as_u64()),
            Self::UnboundGrid(id) => format!("Note Grid {}", id.as_u64()),
            Self::NoteFx(pattern, note, graph) => format!(
                "Pattern {}{} · Graph {}",
                pattern.as_u64(),
                note.map_or_else(String::new, |id| format!(" · Note {}", id.as_u64())),
                graph.as_u64()
            ),
            Self::Modulation(graph, track) => format!(
                "Grid {}{}",
                graph.as_u64(),
                track.map_or_else(String::new, |id| format!(" · Track {}", id.as_u64()))
            ),
        }
    }
    fn related(self) -> Self {
        match self {
            Self::NoteFx(pattern, ..) => Self::Pattern(pattern),
            Self::Modulation(_, Some(track)) => Self::Track(track),
            other => other,
        }
    }
}

// Follow a graph across its first or last binding, never between owners.
fn binding_transition(current: Object, rows: impl FnOnce() -> Vec<Item>) -> Option<Item> {
    let graph = current.grid()?;
    let unbound = |target| matches!(target, Object::UnboundGrid(_) | Object::Modulation(_, None));
    let mut candidates = rows()
        .into_iter()
        .filter(|row| row.target.grid() == Some(graph) && unbound(row.target) != unbound(current));
    let candidate = candidates.next()?;
    candidates.next().is_none().then_some(candidate)
}

fn inventory(data: &ProjectCandidate, view: Workspace) -> Vec<Item> {
    rows_for(data, view, None)
}

fn rows_for(data: &ProjectCandidate, view: Workspace, only: Option<Object>) -> Vec<Item> {
    let mut rows = Vec::new();
    let mut push = |target, caption| rows.push(Item { target, caption });
    match view {
        Workspace::Arrangement => {
            for placement in &data.placements {
                if let Placement::Pattern(p) = placement
                    && only.is_none_or(|id| id == Object::Placement(p.id))
                {
                    push(
                        Object::Placement(p.id),
                        format!(
                            "Placement {} · Track {} → Pattern {}",
                            p.id.as_u64(),
                            p.track.as_u64(),
                            p.pattern.as_u64()
                        ),
                    );
                }
            }
        }
        Workspace::Patterns => {
            for p in &data.patterns {
                push(
                    Object::Pattern(p.id),
                    format!(
                        "Pattern {} · {} · {} notes",
                        p.id.as_u64(),
                        p.name,
                        p.notes.len()
                    ),
                );
            }
        }
        Workspace::Notes => {
            let mut bound = std::collections::BTreeSet::new();
            for p in &data.patterns {
                let mut binding = |note: Option<NoteId>, graph: GraphId| {
                    bound.insert(graph);
                    if only.is_some_and(|id| id != Object::NoteFx(p.id, note, graph)) {
                        return;
                    }
                    let owner = note.map_or_else(
                        || "Pattern FX".to_owned(),
                        |id| format!("Note {} FX", id.as_u64()),
                    );
                    push(
                        Object::NoteFx(p.id, note, graph),
                        format!(
                            "Pattern {} · {owner} → Graph {}",
                            p.id.as_u64(),
                            graph.as_u64()
                        ),
                    );
                };
                if let Some(graph) = p.note_graph {
                    binding(None, graph);
                }
                for note in &p.notes {
                    if let Some(graph) = note.note_graph {
                        binding(Some(note.id), graph);
                    }
                }
            }
            for grid in &data.note_graphs {
                if !bound.contains(&grid.id)
                    && only.is_none_or(|o| o == Object::UnboundGrid(grid.id))
                {
                    push(
                        Object::UnboundGrid(grid.id),
                        format!("{} · Unbound", grid.name),
                    );
                }
            }
        }
        Workspace::Mixer => {
            for track in &data.tracks {
                use synth_project_v2::document::Track;
                if only.is_some_and(|id| id != Object::Track(track.id())) {
                    continue;
                }
                let name = match track {
                    Track::Instrument(t) => &t.metadata.name,
                    Track::Automation(t) => &t.metadata.name,
                };
                push(
                    Object::Track(track.id()),
                    format!("Track {} · {name}", track.id().as_u64()),
                );
            }
        }
        Workspace::Modulation => {
            for grid in &data.mod_grids {
                let g = grid.data();
                if let Some(Object::Modulation(id, _)) = only
                    && id != g.id
                {
                    continue;
                }
                let mut tracks = std::collections::BTreeMap::new();
                if g.scope == ModGridScope::Track {
                    for track in &g.assigned_tracks {
                        *tracks.entry(*track).or_insert(0usize) += 1;
                    }
                }
                let name = format!("Grid {} · {}", g.id.as_u64(), g.name);
                if tracks.is_empty() {
                    let scope = if g.scope == ModGridScope::Global {
                        "Global"
                    } else {
                        "Unassigned"
                    };
                    push(Object::Modulation(g.id, None), format!("{name} · {scope}"));
                }
                for (track, count) in tracks {
                    push(
                        Object::Modulation(g.id, Some(track)),
                        format!("{name} · Track {} × {count}", track.as_u64()),
                    );
                }
            }
        }
        _ => {}
    }
    rows
}

#[derive(Clone)]
pub(super) struct Browser {
    pub(super) jump: Signal<Option<PlacementId>>,
    owner: SongOwner,
    revision: Signal<synth_project_v2::authoring::revision::ProjectRevision>,
    selections: Vec<(Workspace, Signal<Option<Item>>)>,
}

impl Browser {
    pub(super) fn new(ui: &Runtime, owner: &SongOwner) -> Self {
        let snapshot = owner.borrow().core.snapshot();
        let selections = [
            Workspace::Arrangement,
            Workspace::Patterns,
            Workspace::Notes,
            Workspace::Modulation,
            Workspace::Mixer,
        ]
        .into_iter()
        .map(|view| {
            let first = inventory(snapshot.document().data(), view)
                .into_iter()
                .next();
            (view, ui.signal(first))
        })
        .collect();
        Self {
            owner: owner.clone(),
            revision: ui.signal(snapshot.revision()),
            jump: ui.signal(None),
            selections,
        }
    }
    // Retain only the signals. The document owns this callback and may be
    // mutably borrowed when it publishes a new immutable snapshot.
    pub(super) fn observer(&self, status: Signal<String>) -> crate::document::SnapshotObserver {
        let revision = self.revision.clone();
        let selections = self.selections.clone();
        Box::new(move |snapshot| {
            let mut failure = revision.set(snapshot.revision()).err();
            let mut missing = Vec::new();
            for (view, signal) in &selections {
                let mut refresh = || -> Result<(), RuntimeError> {
                    let Some(current) = signal.get()? else {
                        return Ok(());
                    };
                    let item = rows_for(snapshot.document().data(), *view, Some(current.target))
                        .into_iter()
                        .find(|row| row.target == current.target)
                        .or_else(|| {
                            binding_transition(current.target, || {
                                inventory(snapshot.document().data(), *view)
                            })
                        });
                    let removed = item.is_none();
                    signal.set(item)?;
                    if removed {
                        missing.push(current.target.label());
                    }
                    Ok(())
                };
                if let Err(error) = refresh() {
                    failure.get_or_insert(error);
                }
            }
            if !missing.is_empty()
                && let Err(error) = status.set(format!(
                    "Selection removed from the project · {}",
                    missing.join(", ")
                ))
            {
                failure.get_or_insert(error);
            }
            failure.map_or(Ok(()), Err)
        })
    }
    fn selection(&self, view: Workspace) -> Option<&Signal<Option<Item>>> {
        self.selections
            .iter()
            .find(|(v, _)| *v == view)
            .map(|(_, s)| s)
    }
    pub(super) fn revision(
        &self,
    ) -> ReadSignal<synth_project_v2::authoring::revision::ProjectRevision> {
        self.revision.read_only()
    }
    pub(super) fn pattern(&self) -> Result<ReadSignal<Option<PatternId>>, RuntimeError> {
        self.selection(Workspace::Patterns)
            .ok_or(RuntimeError::Unmounted)?
            .map(|item| match item.as_ref().map(|i| i.target) {
                Some(Object::Pattern(id)) => Some(id),
                _ => None,
            })
    }
    pub(super) fn clear_placement(&self) -> Result<(), RuntimeError> {
        self.selection(Workspace::Arrangement)
            .ok_or(RuntimeError::Unmounted)?
            .set(None)
    }
    pub(super) fn placement(&self) -> Result<ReadSignal<Option<PlacementId>>, RuntimeError> {
        self.selection(Workspace::Arrangement)
            .ok_or(RuntimeError::Unmounted)?
            .map(|item| match item.as_ref().map(|item| item.target) {
                Some(Object::Placement(id)) => Some(id),
                _ => None,
            })
    }
    pub(super) fn restore_selection(
        &self,
        view: Workspace,
        previous: Option<Object>,
    ) -> Result<(), RuntimeError> {
        let row = previous.and_then(|object| {
            self.items(view)
                .into_iter()
                .find(|item| item.target == object)
        });
        self.selection(view)
            .ok_or(RuntimeError::Unmounted)?
            .set(row)
    }
    fn items(&self, view: Workspace) -> Vec<Item> {
        inventory(self.owner.borrow().core.snapshot().document().data(), view)
    }
    pub(super) fn current(&self, view: Workspace) -> Result<Option<Object>, RuntimeError> {
        self.selection(view)
            .map_or(Ok(None), |s| Ok(s.get()?.map(|i| i.target)))
    }
    pub(super) fn select(&self, object: Object) -> Result<Option<String>, RuntimeError> {
        let view = object.workspace();
        let items = self.items(view);
        let item = items.into_iter().find(|item| item.target == object);
        if item.is_none() && object.grid().is_some() {
            return Ok(None);
        }
        let caption = item.as_ref().map(|i| i.caption.clone());
        if let Some(selection) = self.selection(view) {
            selection.set(item)?;
        }
        Ok(caption)
    }

    pub(super) fn strip(
        &self,
        nav: &Navigation,
        view: Workspace,
    ) -> Result<Option<Element>, RuntimeError> {
        let Some(selection) = self.selection(view) else {
            return Ok(None);
        };
        let label = selection.map(|item| {
            item.as_ref()
                .map_or_else(|| "No project selection".to_owned(), |i| i.caption.clone())
        })?;
        let mut controls = vec![Label::new("Project").key("source")];
        for (key, name, forward) in [
            ("previous-object", "Previous", false),
            ("next-object", "Next", true),
        ] {
            let nav = nav.clone();
            controls.push(
                Button::new(name, move |cx| {
                    let nav = nav.clone();
                    cx.defer(move |ui| {
                        let current = nav.objects.current(view)?;
                        let items = nav.objects.items(view);
                        let Some(edge) = (if forward { items.first() } else { items.last() })
                        else {
                            return nav.status.set("No project objects in this editor.".into());
                        };
                        let next = items
                            .iter()
                            .position(|i| Some(i.target) == current)
                            .and_then(|index| {
                                if forward {
                                    items.get(index + 1)
                                } else {
                                    index.checked_sub(1).and_then(|i| items.get(i))
                                }
                            })
                            .unwrap_or(edge);
                        nav.show(
                            ui,
                            Editor::Object(next.target),
                            if forward {
                                Visit::Next
                            } else {
                                Visit::Previous
                            },
                        )
                    })?;
                    Ok(())
                })
                .key(key),
            );
        }
        let title = match view {
            Workspace::Patterns => "Note FX",
            Workspace::Mixer => "Mod Grid",
            Workspace::Modulation => "Open track",
            _ => "Open pattern",
        };
        let nav = nav.clone();
        controls.push(
            Link::new(title, move |cx| {
                let nav = nav.clone();
                cx.defer(move |ui| nav.open_related(ui, view))?;
                Ok(())
            })
            .key("related-object"),
        );
        controls.push(Label::new(label).key("selection"));
        Ok(Some(Row::new(controls).key("project-objects")))
    }
}

impl Navigation {
    fn open_related(&self, ui: &mut Runtime, view: Workspace) -> Result<(), RuntimeError> {
        let Some(source) = self.objects.current(view)? else {
            return self.status.set("Select a project object first.".into());
        };
        if self.objects.select(source)?.is_none() {
            return self
                .status
                .set("The source object no longer exists.".into());
        }
        let target = match source {
            Object::Placement(id) => {
                let snapshot = self.objects.owner.borrow().core.snapshot();
                let Some(pattern) =
                    snapshot
                        .document()
                        .data()
                        .placements
                        .iter()
                        .find_map(|placement| match placement {
                            Placement::Pattern(p) if p.id == id => Some(p.pattern),
                            _ => None,
                        })
                else {
                    return self
                        .status
                        .set("The placement no longer has a pattern.".into());
                };
                Object::Pattern(pattern)
            }
            Object::Pattern(_) | Object::Track(_) => {
                let destination = if view == Workspace::Patterns {
                    Workspace::Notes
                } else {
                    Workspace::Modulation
                };
                let current = self.objects.current(destination)?;
                let Some(item) = self
                    .objects
                    .items(destination)
                    .into_iter()
                    .filter(|item| item.target.related() == source)
                    .min_by_key(|item| Some(item.target) != current)
                else {
                    return self.status.set(
                        if destination == Workspace::Notes {
                            "This pattern has no note processing."
                        } else {
                            "This track has no modulation grid."
                        }
                        .into(),
                    );
                };
                item.target
            }
            Object::UnboundGrid(_) => {
                return self.status.set("This grid has no pattern binding.".into());
            }
            Object::Modulation(_, None) => {
                return self
                    .status
                    .set("This grid has no active track binding.".into());
            }
            _ => source.related(),
        };
        self.show(ui, Editor::Object(target), Visit::Follow(source))
    }
}

#[test]
fn modulation_follows_only_unambiguous_binding_transitions() -> Result<(), crate::document::Error> {
    let graph = GraphId::try_from(1)?;
    let free = Object::Modulation(graph, None);
    let a = Object::Modulation(graph, Some(TrackId::try_from(2)?));
    let b = Object::Modulation(graph, Some(TrackId::try_from(3)?));
    let row = |target| Item {
        target,
        caption: String::new(),
    };
    assert_eq!(binding_transition(a, || vec![row(free)]), Some(row(free)));
    assert_eq!(binding_transition(free, || vec![row(b)]), Some(row(b)));
    assert_eq!(binding_transition(a, || vec![row(b)]), None);
    assert_eq!(binding_transition(free, || vec![row(a), row(b)]), None);
    Ok(())
}
