//! Structural edits are followed by a fresh projection of the selected instrument.
use super::*;
use crate::{example_project::Error, song::Song, views::patch::CanvasMemory};
use pert_ui::{
    PickChoice, PickItem, PickMatcher, PickPending, QuickPick, QuickPickController,
    ToolWindowController,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_project_v2::{
    authoring::{
        operations::{GraphEdit, GraphTarget, NativeNodeFactory, NodeDraft, ProjectOperation},
        presentation::{filter, lfo},
    },
    editor::NodeLayout,
    identity::InstrumentId,
};

pub(super) struct InstrumentEditor {
    pub song: Rc<RefCell<Song>>,
    pub id: InstrumentId,
    pub layouts: Vec<NodeLayout>,
    pub tree: Rc<RefCell<TreeSource>>,
    pub memory: CanvasMemory,
}

pub(crate) struct Palette {
    pub(super) instruments: BTreeMap<String, InstrumentEditor>,
    pub root: Rc<RefCell<Option<WidgetId>>>,
    pub active: ReadSignal<Option<String>>,
    pub selection: ListSelection,
    pub browser: Rc<TreeController>,
    pub panels: ToolWindowController,
}

pub(crate) fn restore_change(
    ui: &Runtime,
    song: &mut Song,
    revision: synth_project_v2::authoring::revision::ProjectRevision,
) -> Result<(), Error> {
    use synth_project_v2::authoring::operations::HistoryDirection;
    let prepared = song
        .core
        .prepare_history(revision.expected(), HistoryDirection::Undo)?;
    let signal = song.parameter_revision(ui);
    crate::example_project::publish_notifying(&mut song.core, prepared, Some(&signal))
}

impl Palette {
    fn apply_action(
        &self,
        ui: &mut Runtime,
        instrument: &str,
        kind: &str,
        proposal: Option<synth_project_v2::authoring::operations::GraphConnection>,
    ) -> Result<(), Error> {
        let editor = self
            .instruments
            .get(instrument)
            .ok_or("Select an instrument first")?;
        let root = self.root.borrow().clone().ok_or("Studio is closed")?;
        let host = ui
            .find_descendant(&root, &format!("slot-{instrument}"))?
            .ok_or("Canvas closed")?;
        let previous_selection = self.selection.active().get()?;
        let mut song = editor.song.borrow_mut();
        let initial = song.core.snapshot();
        let voice = &initial
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == editor.id)
            .ok_or("Instrument removed")?
            .patch
            .graph;
        if let Some(address) = kind.strip_prefix("reset/") {
            let (key, field_key) = address.split_once('/').ok_or("Unknown reset address")?;
            let node = voice
                .nodes
                .iter()
                .chain(
                    &initial
                        .document()
                        .data()
                        .instruments
                        .iter()
                        .find(|i| i.id == editor.id)
                        .ok_or("Missing instrument")?
                        .channel
                        .inserts
                        .nodes,
                )
                .find(|n| n.id.as_u64().to_string() == key)
                .ok_or("Module removed")?;
            let field = reset_fields(&node.definition)?
                .into_iter()
                .find(|f| f.key == field_key)
                .ok_or("Unknown reset field")?;
            song.write(
                &synth_project_v2::script_bindings::ScriptParameterAddress::Native {
                    node: node.id,
                    parameter: field.key.to_owned().try_into()?,
                },
                crate::example_project::EditValue::NativeField(crate::song::FieldEdit {
                    key: field.key,
                    encoded: field.value.to_string(),
                }),
            )?;
        } else if kind == "connect" || kind.starts_with("connect/") {
            let cable = match proposal {
                Some(cable) => cable,
                None => {
                    let (from, to) = kind
                        .strip_prefix("connect/")
                        .and_then(|k| k.split_once('/'))
                        .ok_or("Missing connection endpoints")?;
                    crate::song::audio_cable(
                        voice,
                        from.parse::<u64>()?.try_into()?,
                        to.parse::<u64>()?.try_into()?,
                    )?
                }
            };
            song.connect(cable)?;
        } else if let Some(edge) = kind.strip_prefix("disconnect-") {
            let id = voice
                .edges
                .iter()
                .find(|e| e.id.as_u64().to_string() == edge)
                .ok_or("Cable removed")?
                .id;
            song.apply(ProjectOperation::Graph(GraphEdit::Disconnect {
                graph: voice.id,
                edge: id,
            }))?;
        } else {
            let factory = match kind {
                "oscillator" => NativeNodeFactory::Oscillator(
                    synth_project_v2::authoring::presentation::oscillator_preset()?,
                ),
                "lfo" => NativeNodeFactory::Lfo(lfo::creation_preset()?),
                "filter" => NativeNodeFactory::Filter(filter::creation_preset()?),
                _ => return Err("Unknown module type".into()),
            };
            song.apply(ProjectOperation::AddNode {
                graph: GraphTarget::Existing(voice.id),
                draft: NodeDraft {
                    description: String::new(),
                    factory,
                },
            })?;
        }
        let updated = song.core.snapshot();
        drop(song);
        if updated.revision() == initial.revision() {
            return Ok(());
        }
        let projected = (|| -> Result<(), Error> {
            let instance = updated
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == editor.id)
                .ok_or("Instrument removed")?;
            let added = instance
                .patch
                .graph
                .nodes
                .iter()
                .find(|n| !voice.nodes.iter().any(|old| old.id == n.id))
                .map(|n| format!("module-node-{}", n.id.as_u64()));
            let selected = if let Some(address) = kind.strip_prefix("reset/") {
                address
                    .split_once('/')
                    .map(|(node, field)| format!("module-node-{node}/parameters/{field}"))
            } else {
                added
            };
            self.rebuild(
                ui,
                instrument,
                editor,
                instance,
                updated.revision().ordinal().as_u64(),
                &host,
            )?;
            self.selection.set_active(selected)?;
            Ok(())
        })();
        if let Err(error) = projected {
            // A structural edit has just committed. Reconciliation keeps the old
            // tree on failure. Restore that revision's content and browser.
            restore_change(ui, &mut editor.song.borrow_mut(), updated.revision())?;
            self.browser.set_source(editor.tree.borrow().clone())?;
            self.selection.set_active(previous_selection)?;
            return Err(error);
        }
        Ok(())
    }

    fn rebuild(
        &self,
        ui: &mut Runtime,
        key: &str,
        editor: &InstrumentEditor,
        instance: &synth_project_v2::document::InstrumentInstance,
        revision: u64,
        host: &WidgetId,
    ) -> Result<(), Error> {
        let mut canvas = PatchCanvas::instrument(
            ui,
            self.selection.clone(),
            editor.song.clone(),
            instance,
            &editor.layouts,
            &self.browser,
            &self.panels,
        )?;
        canvas.restore_session(editor.memory.clone())?;
        let tree = canvas.module_tree();
        let visible = self.active.get()?.as_deref() == Some(key);
        if visible {
            self.browser.set_source(tree.clone())?;
        }
        if let Err(error) = ui.reconcile_children(
            host,
            vec![Element::new(format!("patch-{revision}"), canvas)],
        ) {
            if visible {
                self.browser.set_source(editor.tree.borrow().clone())?;
            }
            return Err(error.into());
        }
        editor.tree.replace(tree);
        Ok(())
    }

    pub(crate) fn refresh_parameters(
        &self,
        ui: &mut Runtime,
        graph: synth_project_v2::identity::GraphId,
    ) -> Result<(), Error> {
        let root = self.root.borrow().clone().ok_or("Studio is closed")?;
        for (key, editor) in &self.instruments {
            let snapshot = editor.song.borrow().core.snapshot();
            let Some(instance) = snapshot.document().data().instruments.iter().find(|i| {
                i.id == editor.id && (i.patch.graph.id == graph || i.channel.inserts.id == graph)
            }) else {
                continue;
            };
            let host = ui
                .find_descendant(&root, &format!("slot-{key}"))?
                .ok_or("Canvas closed")?;
            self.rebuild(
                ui,
                key,
                editor,
                instance,
                snapshot.revision().ordinal().as_u64(),
                &host,
            )?;
            return Ok(());
        }
        // The project-parameter tree reads its values directly from the
        // document revision signal. Keeping it mounted preserves its expansion.
        Ok(())
    }

    pub fn element(self: Rc<Self>, ui: &Runtime) -> Element {
        let picker = QuickPickController::new(ui);
        let open = picker.clone();
        let active = self.active.clone();
        let palette = self;
        let status = ui.signal(String::new());
        for (key, instrument) in &palette.instruments {
            let owner = Rc::downgrade(&palette);
            let instrument_key = key.clone();
            let feedback = status.clone();
            instrument.memory.on_connect(move |ui, cable| {
                let owner = owner.upgrade().ok_or(RuntimeError::Unmounted)?;
                let result = cable.map_err(Error::from).and_then(|cable| {
                    owner.apply_action(ui, &instrument_key, "connect", Some(cable))
                });
                feedback.set(match result {
                    Ok(()) => "Connected".to_owned(),
                    Err(e) => e.to_string(),
                })
            });
        }
        let button = Button::new("Add module", move |_| {
            if active.get()?.is_some() {
                let mut items = Vec::from(
                    [("lfo", &lfo::MODULE), ("filter", &filter::MODULE)].map(|(key, module)| {
                        PickItem::new(key, module.name)
                            .detail(module.description)
                            .kind(module.category)
                    }),
                );
                items.push(
                    PickItem::new("oscillator", "Oscillator")
                        .detail("Generate a sine wave at 440 Hz.")
                        .kind("Generators"),
                );
                open.open(items)?;
            }
            Ok(())
        })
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
        .key("connections");
        let state = palette.clone();
        let open_reset = picker.clone();
        let reset = Button::new("Reset parameter", move |_| {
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
                .filter(|n| format!("module-node-{}", n.id.as_u64()) == key)
            {
                for field in
                    reset_fields(&node.definition).map_err(pert_ui::ApplicationError::from)?
                {
                    items.push(
                        PickItem::new(
                            format!("reset/{}/{}", node.id.as_u64(), field.key),
                            field.label,
                        )
                        .detail(field.description),
                    );
                }
            }
            open_reset.open(items)
        })
        .key("reset-parameter");
        let buttons = Row::new([
            button,
            edges,
            reset,
            Label::new(status.read_only()).key("cable-status"),
        ])
        .key("actions");
        QuickPick::new(picker, buttons, move |cx, item| {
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
                        .apply_action(ui, &instrument, &kind, None)
                        .map_err(|e| e.to_string()),
                ))
            })?;
            Ok(PickChoice::Pending(pending))
        })
        .matcher(PickMatcher::new(|query, item| {
            if !matches!(item.key.as_str(), "lfo" | "filter") {
                return PickMatcher::fuzzy_score(query, &item.label);
            }
            let info = if item.key == "lfo" {
                &lfo::MODULE
            } else {
                &filter::MODULE
            };
            std::iter::once(info.name)
                .chain([info.short_name])
                .chain(info.tags.iter().copied())
                .filter_map(|word| PickMatcher::fuzzy_score(query, word))
                .max()
        }))
        .key("module-palette")
    }
}

fn reset_fields(
    node: &synth_project_v2::graph::NodeDefinition,
) -> Result<Vec<synth_project_v2::authoring::presentation::EditorParameter>, Error> {
    use synth_project_v2::graph::NodeDefinition;
    Ok(match node {
        NodeDefinition::Filter(_) => filter::parameters(&filter::creation_preset()?)?,
        NodeDefinition::Lfo(_) => lfo::parameters(&lfo::creation_preset()?)?,
        _ => Vec::new(),
    })
}
