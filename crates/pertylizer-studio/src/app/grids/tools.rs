//! Toolbar actions use stable project IDs, including the explicit Note Grid output.
use super::*;
use pert_ui::{InlineToggle, Menu, MenuItem};
use synth_project_v2::note_grid::NoteGridOutput;

impl Editors {
    pub(super) fn tools(
        self: &Rc<Self>,
        ui: &Runtime,
        view: Workspace,
        grid: Option<Grid<'_>>,
        status: &Signal<String>,
        gate: &Signal<bool>,
    ) -> Result<Element, Error> {
        let action = |edit| self.action(view, status, edit, None);
        let create = if view == Workspace::Notes {
            GridEdit::CreateNote
        } else {
            GridEdit::CreateMod
        };
        let mut items = vec![Button::new("New grid", action(create)).key("new-grid")];
        if let Some(grid) = grid {
            let graph = grid.id();
            items.push(Label::new(grid.name().to_owned()).key("grid-name"));
            let add = self.palette(view, grid, status, false)?;
            let names = grid::Names::new(grid)?;
            let name = |node| names.node(node).map(str::to_owned);
            let mut cables = Vec::new();
            for route in names.routes(grid)? {
                cables.push(MenuItem::new(
                    format!("edge-{}", route.edge.as_u64()),
                    route.label,
                    action(GridEdit::Disconnect {
                        graph,
                        edge: route.edge,
                    }),
                ));
            }
            if let Grid::Notes(g) = grid {
                let weak = Rc::downgrade(self);
                let message = status.clone();
                items.push(
                    pert_ui::Dynamic::new(self.objects.revision(), move |cx, _| {
                        let Some(editors) = weak.upgrade() else {
                            return Label::new("").key("closed");
                        };
                        match editors.patterns(cx, graph, &message) {
                            Ok(Some(menu)) => menu,
                            Ok(None) => Label::new("No available patterns").key("none"),
                            Err(error) => Label::new(error.to_string()).key("error"),
                        }
                    })
                    .key("pattern-menu"),
                );
                let mut outputs = vec![MenuItem::new(
                    "source",
                    "Source",
                    action(GridEdit::Output {
                        graph,
                        output: NoteGridOutput::Source,
                    }),
                )];
                for n in &g.nodes {
                    if n.config.stream_output() {
                        outputs.push(MenuItem::new(
                            format!("node-{}", n.id.as_u64()),
                            name(n.id)?,
                            action(GridEdit::Output {
                                graph,
                                output: NoteGridOutput::Node(n.id),
                            }),
                        ));
                    }
                }
                let output = match g.output {
                    NoteGridOutput::Source => "Source".to_owned(),
                    NoteGridOutput::Node(n) => name(n)?,
                };
                items.push(Menu::new(ui, format!("Output · {output}"), outputs)?.key("output"));
                items.push(InlineToggle::new(gate.clone(), "Gate cables").key("gate"));
            }
            items.push(
                Menu::new(ui, "Add module", add)?
                    .key(format!("{}-add-module", view.destination().0)),
            );
            let mut remove = Vec::new();
            for (id, title) in names.into_nodes() {
                remove.push(MenuItem::new(
                    format!("remove-{}", id.as_u64()),
                    title,
                    action(GridEdit::Remove { graph, node: id }),
                ));
            }
            if !remove.is_empty() {
                items.push(Menu::new(ui, "Remove", remove)?.key("remove-module"));
            }
            if !cables.is_empty() {
                items.push(Menu::new(ui, "Disconnect", cables)?.key("disconnect"));
            }
        }
        Ok(Row::new(items).gap(6).key("grid-tools"))
    }
}
