//! The project browser and its selection per workspace.
use super::*;

#[derive(Clone)]
pub(in crate::app) struct Browser {
    pub(in crate::app) jump: Signal<Option<PlacementId>>,
    pub(super) owner: SongOwner,
    revision: Signal<synth_project_v2::authoring::revision::ProjectRevision>,
    selections: Vec<(Workspace, Signal<Option<Item>>)>,
}

impl Browser {
    pub(in crate::app) fn new(ui: &Runtime, owner: &SongOwner) -> Self {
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
    pub(in crate::app) fn observer(
        &self,
        status: Signal<String>,
    ) -> crate::document::SnapshotObserver {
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
    pub(in crate::app) fn revision(
        &self,
    ) -> ReadSignal<synth_project_v2::authoring::revision::ProjectRevision> {
        self.revision.read_only()
    }
    pub(in crate::app) fn pattern(&self) -> Result<ReadSignal<Option<PatternId>>, RuntimeError> {
        self.selection(Workspace::Patterns)
            .ok_or(RuntimeError::Unmounted)?
            .map(|item| match item.as_ref().map(|i| i.target) {
                Some(Object::Pattern(id)) => Some(id),
                _ => None,
            })
    }
    pub(in crate::app) fn clear_placement(&self) -> Result<(), RuntimeError> {
        self.selection(Workspace::Arrangement)
            .ok_or(RuntimeError::Unmounted)?
            .set(None)
    }
    pub(in crate::app) fn placement(
        &self,
    ) -> Result<ReadSignal<Option<PlacementId>>, RuntimeError> {
        self.selection(Workspace::Arrangement)
            .ok_or(RuntimeError::Unmounted)?
            .map(|item| match item.as_ref().map(|item| item.target) {
                Some(Object::Placement(id)) => Some(id),
                _ => None,
            })
    }
    pub(in crate::app) fn restore_selection(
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
    pub(super) fn items(&self, view: Workspace) -> Vec<Item> {
        inventory(self.owner.borrow().core.snapshot().document().data(), view)
    }
    pub(in crate::app) fn current(&self, view: Workspace) -> Result<Option<Object>, RuntimeError> {
        self.selection(view)
            .map_or(Ok(None), |s| Ok(s.get()?.map(|i| i.target)))
    }
    pub(in crate::app) fn select(&self, object: Object) -> Result<Option<String>, RuntimeError> {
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

    pub(in crate::app) fn strip(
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
