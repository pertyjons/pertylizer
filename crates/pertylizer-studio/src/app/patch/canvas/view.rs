//! The canvas element and its context menu.
use super::*;

impl Palette {
    pub fn context_menu(
        self: &Rc<Self>,
        ui: &impl pert_ui::StateOwner,
        maps: &[(synth_project_v2::identity::SampleMapId, String)],
        canvas: Element,
    ) -> Result<Element, RuntimeError> {
        let mut groups = Vec::new();
        let modules = catalogue(maps);
        for category in presentation::Category::ALL {
            let mut items = Vec::new();
            for entry in modules
                .iter()
                .filter(|e| e.kind.as_deref() == Some(category.name()))
            {
                let owner = self.clone();
                let kind = entry.key.clone();
                let label = entry.label.clone();
                let item = MenuItem::new(entry.key.clone(), entry.label.clone(), move |cx| {
                    let kind = kind.clone();
                    let label = label.clone();
                    let Some(key) = owner.active.get()? else {
                        return Ok(());
                    };
                    let owner = owner.clone();
                    cx.defer(move |ui| {
                        let position = owner
                            .instruments
                            .get(&key)
                            .and_then(|e| e.memory.menu_position.take());
                        let result = owner.apply_action(ui, &key, &kind, position, None);
                        owner.action_status.set(match result {
                            Ok(()) => format!("Added {label}"),
                            Err(error) => error.to_string(),
                        })
                    })?;
                    Ok(())
                });
                let item = item.leading_icon(self.icons.module(&entry.key));
                items.push(if entry.disabled {
                    item.disabled()
                } else {
                    item
                });
            }
            groups.push(
                MenuItem::submenu(category.name(), category.name(), items)
                    .leading_icon(self.icons.category(category)),
            );
        }
        Ok(Element::new(
            "module-context",
            pert_ui::ContextMenu::new(
                ui,
                canvas,
                vec![MenuItem::submenu("new", "New", groups).leading_icon(pert_ui::Icon::Add)],
            )?,
        ))
    }

    pub fn element(self: Rc<Self>, ui: &Runtime) -> Result<Element, RuntimeError> {
        let picker = QuickPickController::new(ui);
        let open = picker.clone();
        let active = self.active.clone();
        let palette = self;
        for (key, instrument) in &palette.instruments {
            let owner = Rc::downgrade(&palette);
            let instrument_key = key.clone();
            instrument.memory.on_move(move |_| {
                let owner = owner.upgrade().ok_or(RuntimeError::Unmounted)?;
                match owner.save_positions(&instrument_key) {
                    Ok(()) => Ok(()),
                    Err(error) => owner
                        .action_status
                        .set(format!("Could not save module positions. {error}")),
                }
            });
            let owner = Rc::downgrade(&palette);
            let instrument_key = key.clone();
            instrument.memory.on_connect(move |ui, cable| {
                let owner = owner.upgrade().ok_or(RuntimeError::Unmounted)?;
                // A cable the patch does not take is made as a matrix route.
                let routed = match (&cable, owner.instruments.get(&instrument_key)) {
                    (Ok(cable), Some(editor)) => {
                        editor.song.borrow().check_connection(cable).is_err()
                    }
                    _ => false,
                };
                let result = cable.map_err(Error::from).and_then(|cable| {
                    owner.apply_action(ui, &instrument_key, "connect", None, Some(cable))
                });
                owner.action_status.set(match result {
                    Ok(()) if routed => "Added a Mod matrix route".to_owned(),
                    Ok(()) => "Connected".to_owned(),
                    Err(e) => e.to_string(),
                })
            });
        }
        let source = palette.clone();
        let button = Button::new("Add module", move |_| {
            if active.get()?.is_some() {
                open.open(catalogue(&source.maps.get()?))?;
            }
            Ok(())
        })
        .leading_icon(pert_ui::Icon::Add)
        .key("add-module");
        let open_edges = picker.clone();
        let state = palette.clone();
        let edges = Button::new("Connections", move |_| {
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
        .leading_icon(palette.icons.patch_cable.clone())
        .key("connections");
        let state = palette.clone();
        let open_reset = picker.clone();
        let icon = palette.icons.reset_default.clone();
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
        let reset =
            Tooltip::new(reset, "Reset a parameter on the selected module").key("reset-help");
        let buttons = Row::new([button, edges, reset]).key("actions");
        Ok(QuickPick::new(picker, buttons, move |cx, item| {
            if item.disabled {
                return Ok(PickChoice::Refused(
                    item.detail.clone().unwrap_or_else(|| item.label.clone()),
                ));
            }
            let Some(instrument) = palette
                .active
                .get()?
                .filter(|key| palette.instruments.contains_key(key))
            else {
                return Ok(PickChoice::Refused("Select an instrument first".to_owned()));
            };
            let owner = palette.clone();
            let kind = item.key.clone();
            let done = cx.signal(None::<Result<(), String>>);
            let pending = PickPending::new(done.read_only(), Clone::clone);
            cx.defer(move |ui| {
                done.set(Some(
                    owner
                        .apply_action(ui, &instrument, &kind, None, None)
                        .map_err(|e| e.to_string()),
                ))
            })?;
            Ok(PickChoice::Pending(pending))
        })
        .matcher(PickMatcher::new(|query, item| {
            let Some(info) = presentation::module(&item.key) else {
                return PickMatcher::fuzzy_score(query, &item.label);
            };
            if [info.name, info.short_name, info.variant]
                .iter()
                .any(|name| name.eq_ignore_ascii_case(query.trim()))
            {
                return Some(u32::MAX);
            }
            std::iter::once(info.name)
                .chain([info.short_name, info.category.name(), info.variant])
                .chain(info.tags.iter().copied())
                .filter_map(|word| PickMatcher::fuzzy_score(query, word))
                .max()
        }))
        .key("module-palette"))
    }
}
