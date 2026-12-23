//! The buttons that open the picker, and what each one offers.
use super::*;

impl Palette {
    pub(super) fn add_module(self: &Rc<Self>, picker: &QuickPickController) -> Element {
        let active = self.active.clone();
        let source = self.clone();
        let open = picker.clone();
        Button::new("Add module", move |_| {
            if active.get()?.is_some() {
                open.open(catalogue(&source.maps.get()?))?;
            }
            Ok(())
        })
        .leading_icon(pert_ui::Icon::Add)
        .key("add-module")
    }

    pub(super) fn connections(self: &Rc<Self>, picker: &QuickPickController) -> Element {
        let open_edges = picker.clone();
        let state = self.clone();
        Button::new("Connections", move |_| {
            let Some(key) = state.active.get()? else {
                return Ok(());
            };
            let Some(editor) = state.instruments.get(&key) else {
                return Ok(());
            };
            let song = editor.song.borrow();
            let snapshot = song.core.snapshot();
            let graph = &snapshot
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == editor.id)
                .ok_or(RuntimeError::Unmounted)?
                .patch
                .graph;
            let names = crate::views::patch::PatchNames::new(&graph.nodes)
                .map_err(pert_ui::ApplicationError::from)?;
            let mut items = Vec::new();
            for source in &graph.nodes {
                for target in graph
                    .nodes
                    .iter()
                    .filter(|t| crate::song::audio_pair(&source.definition, &t.definition))
                {
                    let cable = crate::song::audio_cable(graph, source.id, target.id)
                        .map_err(pert_ui::ApplicationError::from)?;
                    if crate::song::check_cable(graph, &cable).is_err() {
                        continue;
                    }
                    let label = names
                        .connection(&cable.from, &cable.to)
                        .map_err(pert_ui::ApplicationError::from)?;
                    items.push(PickItem::new(
                        format!("connect/{}/{}", source.id.as_u64(), target.id.as_u64()),
                        format!("Connect {label}"),
                    ));
                }
            }
            if items.is_empty() {
                items.push(
                    PickItem::new("no-connect", "No free compatible audio input")
                        .detail("Add an Oscillator and Filter or disconnect an occupied input.")
                        .disabled(true),
                );
            }
            for edge in &graph.edges {
                let label = names
                    .connection(&edge.from, &edge.to)
                    .map_err(pert_ui::ApplicationError::from)?;
                items.push(PickItem::new(
                    format!("disconnect-{}", edge.id.as_u64()),
                    format!("Disconnect {label}"),
                ));
            }
            open_edges.open(items)
        })
        .leading_icon(self.icons.patch_cable.clone())
        .key("connections")
    }

    pub(super) fn reset_parameter(
        self: &Rc<Self>,
        picker: &QuickPickController,
    ) -> Result<Element, RuntimeError> {
        let state = self.clone();
        let open_reset = picker.clone();
        let icon = self.icons.reset_default.clone();
        let selected_module = state.selection.active().map(|key| {
            key.as_deref()
                .is_some_and(|path| crate::views::graph::selection_node(path).is_some())
        })?;
        let reset = Button::icon(icon, "Reset parameter", move |_| {
            let Some(instrument) = state
                .active
                .get()?
                .and_then(|key| state.instruments.get(&key))
            else {
                return Ok(());
            };
            let selected = state.selection.active().get()?.unwrap_or_default();
            let key = selected.split('/').next().unwrap_or_default();
            let song = instrument.song.borrow();
            let snapshot = song.core.snapshot();
            let instance = snapshot
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == instrument.id)
                .ok_or(RuntimeError::Unmounted)?;
            let mut items = Vec::new();
            for node in instance
                .patch
                .graph
                .nodes
                .iter()
                .chain(&instance.channel.inserts.nodes)
                .filter(|n| crate::views::graph::selection_key(n.id) == key)
            {
                for field in crate::views::module::ModuleSpec::read(node)
                    .map_err(pert_ui::ApplicationError::from)?
                    .resets()
                {
                    items.push(
                        PickItem::new(
                            format!(
                                "reset/{}/{}{}",
                                node.id.as_u64(),
                                field.node.as_u64(),
                                field.path
                            ),
                            field.label,
                        )
                        .detail(field.detail),
                    );
                }
            }
            open_reset.open(items)
        })
        .enabled(selected_module)
        .frameless()
        .key("reset-parameter");
        Ok(Tooltip::new(reset, "Reset a parameter on the selected module").key("reset-help"))
    }
}
