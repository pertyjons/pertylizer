//! Structural edits are followed by a fresh projection of the selected instrument.
use super::*;
use crate::views::patch::PatchCanvas;
use crate::{
    document::Error,
    song::Song,
    views::{module::script_editor, patch::CanvasMemory},
};
use pert_ui::{ListSelection, MenuItem, TreeController, TreeSource};
use pert_ui::{
    PickChoice, PickItem, PickMatcher, PickPending, QuickPick, QuickPickController,
    ToolWindowController,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_project_v2::{
    authoring::{operations::AtomicEdit, revision::ProjectSnapshot},
    authoring::{
        operations::{GraphEdit, GraphTarget, NodeDraft, ProjectOperation},
        presentation,
    },
    editor::NodeLayout,
    graph::NodeDefinition,
    identity::{InstrumentId, NodeId},
};

pub(super) struct InstrumentEditor {
    pub song: Rc<RefCell<Song>>,
    pub id: InstrumentId,
    pub layouts: Vec<NodeLayout>,
    pub tree: Rc<RefCell<TreeSource>>,
    pub memory: CanvasMemory,
    /// Opens one of the instrument's Scripts in the Script editor.
    pub edit: crate::views::module::EditScript,
}

pub(crate) struct Palette {
    pub(super) catalogue: Vec<PickItem>,
    pub(super) instruments: BTreeMap<String, InstrumentEditor>,
    pub root: Rc<RefCell<Option<WidgetId>>>,
    pub active: ReadSignal<Option<String>>,
    pub selection: ListSelection,
    pub browser: Rc<TreeController>,
    pub panels: ToolWindowController,
    pub(super) editing: Signal<Option<Editing>>,
    pub(super) feedback: Signal<Feedback>,
}

/// The Script the Script editor shows. Each reload from the document counts
/// a new generation, so the editor reads the Script again.
#[derive(Clone, PartialEq)]
pub(crate) struct Editing {
    pub instrument: String,
    pub node: NodeId,
    pub generation: u64,
}

impl Editing {
    /// Whether both name the same Script, whatever their generation.
    fn same_script(&self, other: &Self) -> bool {
        self.instrument == other.instrument && self.node == other.node
    }
}

/// Apply's outcome, with the Script it was for.
type Feedback = Option<(Editing, String)>;

mod creation;

pub(super) fn catalogue(maps: &[synth_project_v2::sampling::SampleMap]) -> Vec<PickItem> {
    let mut items = Vec::new();
    for module in presentation::modules() {
        let item = PickItem::new(module.variant, module.name)
            .detail(module.description)
            .kind(module.category.name());
        if module.variant != "sampler" {
            items.push(item);
        } else if maps.is_empty() {
            items.push(
                PickItem::new(module.variant, "Sampler (requires a sample map)")
                    .detail("This project has no sample maps")
                    .kind(module.category.name())
                    .disabled(true),
            );
        } else {
            for map in maps {
                items.push(
                    PickItem::new(
                        format!("sampler/{}", map.id().as_u64()),
                        format!("Sampler · {}", map.name()),
                    )
                    .detail(module.description)
                    .kind(module.category.name()),
                );
            }
        }
    }
    items.sort_by(|a, b| a.label.cmp(&b.label));
    items
}

impl Palette {
    fn apply_action(
        &self,
        ui: &mut Runtime,
        instrument: &str,
        kind: &str,
        position: Option<Point>,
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
        let mut song = editor.song.borrow_mut();
        // The matrix that took a route made from a cable.
        let mut routed = None;
        let initial = song.core.snapshot();
        let instance = initial
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == editor.id)
            .ok_or("Instrument removed")?;
        let voice = &instance.patch.graph;
        if let Some(address) = kind.strip_prefix("reset/") {
            let (key, path) = address.split_once('/').ok_or("Unknown reset address")?;
            let node = key.parse::<u64>()?.try_into()?;
            let field = song.read_field(node, &format!("/{path}"))?;
            let expected = initial.revision().expected();
            song.write_field_json(
                expected,
                node,
                &format!("/{path}"),
                &field["default_value"].to_string(),
            )?;
            drop(song);
            crate::song::follow_node(&editor.song, node)?;
            self.selection
                .set_active(Some(format!("module-node-{key}/parameters/{path}")))?;
            return Ok(());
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
            // A cable the patch does not take may be a matrix route instead.
            match (song.check_connection(&cable), song.route_plan(&cable)) {
                (Err(_), Ok(plan)) => routed = Some(crate::matrix::apply(&mut song, plan)?),
                (Err(reason), Err(crate::matrix::NoRoute::Ineligible)) => {
                    return Err(reason.into());
                }
                (Err(_), Err(crate::matrix::NoRoute::Refused(why))) => return Err(why.into()),
                (Ok(()), _) => song.connect(cable)?,
            }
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
            let (kind, map) = match kind.strip_prefix("sampler/") {
                Some(id) => ("sampler", Some(id.parse::<u64>()?.try_into()?)),
                None => (kind, None),
            };
            let module = presentation::module(kind).ok_or("Unknown module type")?;
            let factory = creation::factory(kind, map)?;
            let graph = if module.category == presentation::Category::Effect {
                instance.channel.inserts.id
            } else {
                voice.id
            };
            song.apply(ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph),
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
        let added = updated
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == editor.id)
            .and_then(|updated_instance| {
                updated_instance
                    .patch
                    .graph
                    .nodes
                    .iter()
                    .chain(&updated_instance.channel.inserts.nodes)
                    .find(|n| {
                        !voice
                            .nodes
                            .iter()
                            .chain(&instance.channel.inserts.nodes)
                            .any(|old| old.id == n.id)
                    })
            })
            .map(|n| n.id)
            .or(routed);
        if let (Some(node), Some(point)) = (added, position) {
            editor.memory.place_at(node, point);
        }
        self.settle(ui, instrument, editor, &updated, added, &host)
    }

    /// Projects the instrument again after a structural edit committed, and
    /// selects the module it concerns. On failure the previous tree and
    /// selection stay.
    fn settle(
        &self,
        ui: &mut Runtime,
        instrument: &str,
        editor: &InstrumentEditor,
        updated: &ProjectSnapshot,
        focus: Option<NodeId>,
        host: &WidgetId,
    ) -> Result<(), Error> {
        // An edit leaves the selection as it was; only projecting moves it.
        let previous_selection = self.selection.active().get()?;
        let projected = (|| -> Result<(), Error> {
            let instance = updated
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == editor.id)
                .ok_or("Instrument removed")?;
            self.rebuild(
                ui,
                instrument,
                editor,
                instance,
                updated.revision().ordinal(),
                host,
            )?;
            self.selection
                .set_active(focus.map(|id| format!("module-node-{}", id.as_u64())))?;
            Ok(())
        })();
        if let Err(error) = projected {
            // A structural edit has just committed. Reconciliation keeps the old
            // tree on failure. Restore that revision's content and browser.
            crate::song::restore(&mut editor.song.borrow_mut(), updated.revision())?;
            self.browser.set_source(editor.tree.borrow().clone())?;
            self.selection.set_active(previous_selection)?;
            return Err(error);
        }
        Ok(())
    }

    /// Writes a Script's draft and bindings as one edit, and says what the
    /// Script holds now.
    fn apply_script(
        &self,
        ui: &mut Runtime,
        instrument: &str,
        node: NodeId,
        draft: &str,
        bindings: &script_editor::Bindings,
    ) -> Result<&'static str, Error> {
        let editor = self
            .instruments
            .get(instrument)
            .ok_or("The Script's instrument is closed")?;
        let root = self.root.borrow().clone().ok_or("Studio is closed")?;
        let host = ui
            .find_descendant(&root, &format!("slot-{instrument}"))?
            .ok_or("Canvas closed")?;
        let mut song = editor.song.borrow_mut();
        let initial = song.core.snapshot();
        let instance = initial
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == editor.id)
            .ok_or("Instrument removed")?;
        let graph = [&instance.patch.graph, &instance.channel.inserts]
            .into_iter()
            .find(|g| g.nodes.iter().any(|n| n.id == node))
            .ok_or("The Script was removed")?;
        let NodeDefinition::Script(definition) = &graph
            .nodes
            .iter()
            .find(|n| n.id == node)
            .ok_or("The Script was removed")?
            .definition
        else {
            return Err("The module is not a Script".into());
        };
        let operations = crate::script::operations(graph, node, definition, draft, bindings)?;
        if operations.is_empty() {
            return Ok("Nothing to apply.");
        }
        let check = crate::script::check(definition.domain(), draft);
        crate::document::apply_all(&mut song, AtomicEdit::new(operations))?;
        let updated = song.core.snapshot();
        drop(song);
        self.settle(ui, instrument, editor, &updated, Some(node), &host)?;
        Ok(if !check.compiled {
            "Applied. The source does not compile: the Script has no parameters and does not \
             run until it does."
        } else if check.references.iter().any(|r| !bindings.contains_key(r)) {
            "Applied. A reference is unbound: the Script does not run until it is bound."
        } else {
            "Applied."
        })
    }

    /// The Script editor's content: the Script the canvas last opened, or how
    /// to open one. Apply's outcome stays below it.
    pub fn script_editor(self: Rc<Self>) -> Element {
        let editing = &self.editing;
        let feedback = self.feedback.clone();
        let palette = Rc::downgrade(&self);
        let (shown, said) = (editing.clone(), feedback.clone());
        let content = Dynamic::new(editing.read_only(), move |cx, target| {
            let Some(target) = target.clone() else {
                return Label::new("Choose Edit source on a Script card.")
                    .style(pert_ui::TextStyle::Caption)
                    .key("hint");
            };
            let Some(palette) = palette.upgrade() else {
                return Label::new("Studio is closed").key("error");
            };
            match palette.open_script(cx, &target, &shown, &said) {
                Ok(element) => element,
                Err(error) => Label::new(error.to_string()).key("error"),
            }
        });
        // An outcome is shown only beside the Script it was for.
        let said = match ReadSignal::combine(
            (&editing.read_only(), &feedback.read_only()),
            |(shown, feedback)| match (shown, feedback) {
                (Some(shown), Some((target, text))) if shown.same_script(target) => text.clone(),
                _ => String::new(),
            },
        ) {
            Ok(said) => said,
            Err(error) => return Label::new(error.to_string()).key("script"),
        };
        Column::new([
            content.key("session"),
            Label::new(said)
                .style(pert_ui::TextStyle::Caption)
                .key("feedback"),
        ])
        .gap(8)
        .key("script")
    }

    fn open_script(
        self: &Rc<Self>,
        cx: &pert_ui::DescribeContext<'_>,
        target: &Editing,
        editing: &Signal<Option<Editing>>,
        feedback: &Signal<Feedback>,
    ) -> Result<Element, Error> {
        let editor = self
            .instruments
            .get(&target.instrument)
            .ok_or("The Script's instrument is closed")?;
        let snapshot = editor.song.borrow().core.snapshot();
        let instance = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.id == editor.id)
            .ok_or("Instrument removed")?;
        let graph = [&instance.patch.graph, &instance.channel.inserts]
            .into_iter()
            .find(|g| g.nodes.iter().any(|n| n.id == target.node))
            .ok_or("The Script was removed")?;
        // Cards are named over the voice and then the inserts in their order.
        let inserts = &instance.channel.inserts;
        let ordered = instance
            .channel
            .insert_order
            .iter()
            .filter_map(|id| inserts.nodes.iter().find(|n| n.id == *id));
        let names =
            crate::views::patch::PatchNames::new(instance.patch.graph.nodes.iter().chain(ordered))?;
        let reload = {
            let (editing, target) = (editing.clone(), target.clone());
            move || {
                editing.set(Some(Editing {
                    generation: target.generation + 1,
                    ..target.clone()
                }))
            }
        };
        let apply: script_editor::Apply = {
            let palette = Rc::downgrade(self);
            let (target, feedback, reload) = (target.clone(), feedback.clone(), reload.clone());
            Rc::new(move |cx, draft, bindings| {
                let (palette, target, feedback, reload) = (
                    palette.clone(),
                    target.clone(),
                    feedback.clone(),
                    reload.clone(),
                );
                cx.defer(move |ui| {
                    let palette = palette.upgrade().ok_or(RuntimeError::Unmounted)?;
                    let applied = palette.apply_script(
                        ui,
                        &target.instrument,
                        target.node,
                        &draft,
                        &bindings,
                    );
                    match applied {
                        Ok(said) => {
                            feedback.set(Some((target.clone(), said.to_owned())))?;
                            reload()
                        }
                        Err(error) => feedback.set(Some((target.clone(), error.to_string()))),
                    }
                })
                .map(|_| ())
            })
        };
        let revert: script_editor::Revert = {
            let feedback = feedback.clone();
            Rc::new(move |_| {
                feedback.set(None)?;
                reload()
            })
        };
        script_editor::editor(
            cx,
            graph,
            target.node,
            &names,
            script_editor::Actions { apply, revert },
        )
    }

    /// Keep a private draft intact and flag changed source or bindings only
    /// after every affected view has followed the history operation.
    pub(super) fn warn_script(&self, old: &ProjectSnapshot) -> Result<(), RuntimeError> {
        let Some(target) = self.editing.get()? else {
            return Ok(());
        };
        let Some(editor) = self.instruments.get(&target.instrument) else {
            return Ok(());
        };
        let script = |snapshot: &ProjectSnapshot| {
            let instance = snapshot
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == editor.id)?;
            instance
                .patch
                .graph
                .nodes
                .iter()
                .chain(&instance.channel.inserts.nodes)
                .find(|n| n.id == target.node)
                .map(|n| n.definition.clone())
        };
        let current = script(&editor.song.borrow().core.snapshot());
        if script(old) == current {
            return Ok(());
        }
        let message = if current.is_some() {
            "Script changed. Draft retained. Revert to load the current source."
        } else {
            "Script removed by history. Draft retained. Restore the Script before applying."
        };
        self.feedback.set(Some((target, message.to_owned())))
    }

    /// Rebuild changed instruments, including those hidden by another tab.
    pub(super) fn project_history(
        &self,
        ui: &mut Runtime,
        owner: &Rc<RefCell<Song>>,
        old: &ProjectSnapshot,
    ) -> Result<(), Error> {
        let new = owner.borrow().core.snapshot();
        let root = self.root.borrow().clone().ok_or("Studio is closed")?;
        for (key, editor) in &self.instruments {
            let current = new
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == editor.id)
                .ok_or("Missing instrument")?;
            if old
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == editor.id)
                == Some(current)
            {
                continue;
            }
            let host = ui
                .find_descendant(&root, &format!("slot-{key}"))?
                .ok_or("Missing canvas")?;
            self.rebuild(ui, key, editor, current, new.revision().ordinal(), &host)?;
            if self.active.get()?.as_ref() == Some(key) {
                self.selection.clear()?;
            }
        }
        // Parameters outside instrument graphs have no PatchCanvas.
        let data = new.document().data();
        let prior = old.document().data();
        if data.master != prior.master
            || data.returns != prior.returns
            || data.mod_grids != prior.mod_grids
        {
            let host = ui
                .find_descendant(&root, "parameter-host")?
                .ok_or("Missing project parameters")?;
            let mut live = crate::views::module::Live::default();
            let view = crate::views::module::project_parameters(ui, owner, &mut live)?;
            ui.reconcile_children(
                &host,
                vec![
                    Retained::new(view, live)
                        .key(format!("graphs-{}", new.revision().ordinal().as_u64())),
                ],
            )?;
        }
        Ok(())
    }

    fn rebuild(
        &self,
        ui: &mut Runtime,
        key: &str,
        editor: &InstrumentEditor,
        instance: &synth_project_v2::document::InstrumentInstance,
        revision: synth_project_v2::authoring::revision::RevisionOrdinal,
        host: &WidgetId,
    ) -> Result<(), Error> {
        let mut canvas = PatchCanvas::instrument(
            ui,
            self.selection.clone(),
            editor.song.clone(),
            instance,
            &editor.layouts,
            crate::views::patch::Surroundings {
                browser: &self.browser,
                panels: &self.panels,
                edit: Some(editor.edit.clone()),
            },
        )?;
        canvas.restore_session(editor.memory.clone())?;
        let tree = canvas.module_tree();
        let visible = self.active.get()?.as_deref() == Some(key);
        if visible {
            self.browser.set_source(tree.clone())?;
        }
        if let Err(error) = ui.reconcile_children(
            host,
            vec![Element::new(format!("patch-{}", revision.as_u64()), canvas)],
        ) {
            if visible {
                self.browser.set_source(editor.tree.borrow().clone())?;
            }
            return Err(error.into());
        }
        editor.tree.replace(tree);
        Ok(())
    }

    pub fn context_menu(
        self: &Rc<Self>,
        ui: &Runtime,
        canvas: Element,
        status: Signal<String>,
    ) -> Result<Element, RuntimeError> {
        let mut groups = Vec::new();
        for category in presentation::Category::ALL {
            let mut items = Vec::new();
            for entry in self
                .catalogue
                .iter()
                .filter(|e| e.kind.as_deref() == Some(category.name()))
            {
                let owner = self.clone();
                let status = status.clone();
                let kind = entry.key.clone();
                let label = entry.label.clone();
                let item = MenuItem::new(entry.key.clone(), entry.label.clone(), move |cx| {
                    let kind = kind.clone();
                    let label = label.clone();
                    let Some(key) = owner.active.get()? else {
                        return Ok(());
                    };
                    let owner = owner.clone();
                    let status = status.clone();
                    cx.defer(move |ui| {
                        let position = owner
                            .instruments
                            .get(&key)
                            .and_then(|e| e.memory.menu_position.take());
                        let result = owner.apply_action(ui, &key, &kind, position, None);
                        status.set(match result {
                            Ok(()) => format!("Added {label}"),
                            Err(error) => error.to_string(),
                        })
                    })?;
                    Ok(())
                });
                items.push(if entry.disabled {
                    item.disabled()
                } else {
                    item
                });
            }
            groups.push(MenuItem::submenu(category.name(), category.name(), items));
        }
        Ok(Element::new(
            "module-context",
            pert_ui::ContextMenu::new(ui, canvas, groups)?,
        ))
    }

    pub fn element(self: Rc<Self>, ui: &Runtime, status: Signal<String>) -> Element {
        let picker = QuickPickController::new(ui);
        let open = picker.clone();
        let active = self.active.clone();
        let palette = self;
        for (key, instrument) in &palette.instruments {
            let owner = Rc::downgrade(&palette);
            let instrument_key = key.clone();
            let feedback = status.clone();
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
                feedback.set(match result {
                    Ok(()) if routed => "Added a Mod matrix route".to_owned(),
                    Ok(()) => "Connected".to_owned(),
                    Err(e) => e.to_string(),
                })
            });
        }
        let source = palette.clone();
        let button = Button::new("Add module", move |_| {
            if active.get()?.is_some() {
                open.open(source.catalogue.clone())?;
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
                for field in crate::views::module::resettable(&node.definition)
                    .map_err(pert_ui::ApplicationError::from)?
                {
                    items.push(
                        PickItem::new(
                            format!("reset/{}/{}", node.id.as_u64(), field.key),
                            field.label,
                        )
                        .detail(field.detail),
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
        .key("module-palette")
    }
}
