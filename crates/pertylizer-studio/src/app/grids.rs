//! Project-backed Note Grid and Mod Grid workspaces.
use super::{
    SongOwner,
    objects::{Browser, Object},
    preview::Workspace,
    workspace::Navigation,
};
use crate::{
    document::{Error, app_error},
    views::{
        graph::{CanvasMemory, Origin},
        grid::{self, Grid, layouts},
        outline::ModuleNavigation,
    },
};
use pert_ui::{RegionLayout, prelude::*};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_project_v2::{
    authoring::{
        operations::{AtomicEdit, EditorEdit, GridEdit, ProjectOperation},
        revision::ProjectSnapshot,
    },
    identity::GraphId,
};
mod bindings;
mod inspect;
mod palette;
mod panels;
mod tools;

pub(super) struct Editors {
    icons: pert_ui_material_icons::MaterialIcons,
    owner: SongOwner,
    objects: Browser,
    root: Rc<RefCell<Option<WidgetId>>>,
    states: RefCell<BTreeMap<GraphId, panels::State>>,
    memories: RefCell<BTreeMap<GraphId, CanvasMemory<GridEdit>>>,
}
impl Editors {
    pub(super) fn new(
        owner: SongOwner,
        objects: Browser,
        root: Rc<RefCell<Option<WidgetId>>>,
        icons: pert_ui_material_icons::MaterialIcons,
    ) -> Rc<Self> {
        Rc::new(Self {
            icons,
            owner,
            objects,
            root,
            states: RefCell::default(),
            memories: RefCell::default(),
        })
    }
    fn selected(&self, view: Workspace) -> Result<Option<GraphId>, Error> {
        Ok(self.objects.current(view)?.and_then(Object::grid))
    }

    pub(super) fn view(
        self: &Rc<Self>,
        ui: &mut Runtime,
        nav: &Navigation,
        view: Workspace,
    ) -> Result<Element, RuntimeError> {
        let mut header = Vec::new();
        for dest in [Workspace::Patterns, Workspace::Mixer] {
            if dest == Workspace::Mixer && view == Workspace::Notes {
                continue;
            }
            let (key, label) = dest.destination();
            header.push(
                Link::new(label, nav.open(super::workspace::Editor::Preview(dest)))
                    .key(format!("open-{key}")),
            );
        }
        if let Some(strip) = self.objects.strip(nav, view)? {
            header.push(strip);
        }
        let body = self.body(ui, view).map_err(app_error)?;
        Ok(RegionLayout::new()
            .fixed()
            .top(Row::new(header).gap(6).key("grid-header"))
            .center(Container::new(body).key(host(view)))
            .key("grid-workspace"))
    }

    fn body(self: &Rc<Self>, ui: &mut Runtime, view: Workspace) -> Result<Element, Error> {
        let snapshot = self.owner.borrow().core.snapshot();
        let data = snapshot.document().data();
        let grid = self.selected(view)?.and_then(|id| Grid::find(data, id));
        let status = ui.signal(String::new());
        let state = if let Some(g) = grid {
            use std::collections::btree_map::Entry;
            match self.states.borrow_mut().entry(g.id()) {
                Entry::Occupied(mut entry) => {
                    entry.get_mut().reconcile(ui, g)?;
                    entry.get().clone()
                }
                Entry::Vacant(entry) => entry.insert(panels::State::new(ui)?).clone(),
            }
        } else {
            panels::State::new(ui)?
        };
        let tools = self.tools(ui, view, grid, &status, &state.gate)?;
        let center = self.editor(ui, view, grid, status.clone(), &state)?;
        Ok(RegionLayout::new()
            .fixed()
            .top(tools)
            .center(center)
            .bottom(Label::new(status.read_only()).key("grid-status"))
            .key("grid-body"))
    }

    fn root(&self) -> Result<WidgetId, Error> {
        self.root
            .borrow()
            .clone()
            .ok_or_else(|| "Studio closed".into())
    }

    pub(super) fn refresh(self: &Rc<Self>, ui: &mut Runtime, view: Workspace) -> Result<(), Error> {
        let host = ui
            .find_descendant(&self.root()?, &host(view))?
            .ok_or("Grid workspace missing")?;
        let body = self.body(ui, view)?;
        ui.reconcile_children(&host, vec![body])?;
        Ok(())
    }

    pub(super) fn history(
        self: &Rc<Self>,
        ui: &mut Runtime,
        old: &ProjectSnapshot,
    ) -> Result<(), Error> {
        let snapshot = self.owner.borrow().core.snapshot();
        let before = old.document().data();
        let after = snapshot.document().data();
        for (id, memory) in self.memories.borrow().iter() {
            memory.follow(layouts(before, *id), layouts(after, *id))?;
        }
        let bindings = |data: &synth_project_v2::document::ProjectCandidate| {
            data.patterns
                .iter()
                .map(|p| {
                    (
                        p.id,
                        p.note_graph,
                        p.notes
                            .iter()
                            .filter_map(|n| n.note_graph.map(|graph| (n.id, graph)))
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<_>>()
        };
        for (view, changed) in [
            (
                Workspace::Notes,
                before.note_graphs != after.note_graphs || bindings(before) != bindings(after),
            ),
            (Workspace::Modulation, before.mod_grids != after.mod_grids),
        ] {
            if changed
                || self
                    .selected(view)?
                    .is_some_and(|id| layouts(before, id) != layouts(after, id))
            {
                self.refresh(ui, view)?;
            }
        }
        Ok(())
    }

    pub(super) fn submit(
        self: &Rc<Self>,
        ui: &mut Runtime,
        view: Workspace,
        edit: GridEdit,
    ) -> Result<(), Error> {
        self.commit(ui, view, ProjectOperation::Grid(edit), None)
    }

    fn commit(
        self: &Rc<Self>,
        ui: &mut Runtime,
        view: Workspace,
        operation: ProjectOperation,
        select: Option<Object>,
    ) -> Result<(), Error> {
        let before = self.owner.borrow().core.snapshot();
        let previous = self.objects.current(view)?;
        let memories = self.memories.borrow().clone();
        let states = self.states.borrow().clone();
        self.owner.borrow_mut().apply(operation)?;
        let after = self.owner.borrow().core.snapshot();
        if after.revision() == before.revision() {
            return Ok(());
        }
        let mut show = || -> Result<(), Error> {
            let data = after.document().data();
            let old = before.document().data();
            if let Some(object) = select {
                self.objects.select(object)?.ok_or("Missing grid binding")?;
            }
            if let Some(g) = data
                .note_graphs
                .iter()
                .find(|g| Grid::find(old, g.id).is_none())
            {
                self.objects.select(Object::UnboundGrid(g.id))?;
            }
            if let Some(g) = data
                .mod_grids
                .iter()
                .find(|g| Grid::find(old, g.data().id).is_none())
            {
                self.objects.select(Object::Modulation(g.data().id, None))?;
            }
            self.refresh(ui, view)?;
            super::palette::refresh_parameters(ui, &self.owner, &self.root()?)
        };
        if let Err(error) = show() {
            let recovery = (|| -> Result<(), Error> {
                // Restore the selection before publishing the old document so a
                // discarded graph never produces a selection-removed warning.
                let cleared = self.objects.restore_selection(view, None);
                crate::song::restore(&mut self.owner.borrow_mut(), after.revision())?;
                self.memories.replace(memories);
                self.states.replace(states);
                self.objects.restore_selection(view, previous)?;
                cleared?;
                self.refresh(ui, view)?;
                super::palette::refresh_parameters(ui, &self.owner, &self.root()?)
            })();
            if let Err(repair) = recovery {
                return Err(format!("{error}. Grid recovery failed: {repair}").into());
            }
            return Err(error);
        }
        Ok(())
    }

    fn save(&self, id: GraphId) -> Result<(), Error> {
        let snapshot = self.owner.borrow().core.snapshot();
        let memories = self.memories.borrow();
        let memory = memories.get(&id).ok_or("Grid closed")?;
        let edits =
            memory.position_edits(layouts(snapshot.document().data(), id), |node, position| {
                Some(ProjectOperation::Editor(EditorEdit::SetGridPosition {
                    graph: id,
                    node,
                    position,
                }))
            })?;
        if !edits.is_empty() {
            crate::document::apply_all(&mut self.owner.borrow_mut(), AtomicEdit::new(edits))?;
        }
        Ok(())
    }
}
fn host(view: Workspace) -> String {
    format!("{}-host", view.destination().0)
}
