//! Structural edits and saved card positions.
use super::*;

/// The edits that save an instrument's module positions as the canvas shows
/// them. `added` is a module that an earlier operation of the same edit adds.
fn placement(
    memory: &CanvasMemory<synth_project_v2::authoring::operations::GraphConnection>,
    data: &ProjectCandidate,
    instance: &InstrumentInstance,
    added: Option<(GraphTarget, Point)>,
) -> Result<Vec<ProjectOperation>, Error> {
    let saved = crate::views::patch::saved_positions(data, instance);
    let mut edits = memory.position_edits(&saved, |node, position| {
        let graph = [&instance.patch.graph, &instance.channel.inserts]
            .into_iter()
            .find(|graph| graph.nodes.iter().any(|n| n.id == node))?;
        Some(ProjectOperation::Editor(EditorEdit::SetNodePosition {
            graph: GraphTarget::Existing(graph.id),
            node: NodeTarget::Existing(node),
            position,
        }))
    })?;
    if let Some((graph, point)) = added {
        edits.push(ProjectOperation::Editor(EditorEdit::SetNodePosition {
            graph,
            node: NodeTarget::AddedBy(OperationPosition::new(0)),
            position: memory.saved_at(point)?,
        }));
    }
    Ok(edits)
}

impl Palette {
    pub(in crate::app) fn arrange(&self, editor: &InstrumentEditor) -> Result<(), Error> {
        let snapshot = editor.song.borrow().core.snapshot();
        let data = snapshot.document().data();
        let instance = data
            .instruments
            .iter()
            .find(|item| item.id == editor.id)
            .ok_or("Instrument removed")?;
        let edges = instance
            .patch
            .graph
            .edges
            .iter()
            .chain(&instance.channel.inserts.edges)
            .map(|edge| (edge.from.node, edge.to.node));
        let inserts = instance
            .channel
            .insert_order
            .windows(2)
            .map(|pair| (pair[0], pair[1]));
        let positions = editor.memory.arranged(edges.chain(inserts))?;
        // Commit the entire proposal before moving any live card.
        let proposed = editor.memory.fork();
        for &(id, point) in &positions {
            proposed.place_at(id, point);
        }
        let edits = placement(&proposed, data, instance, None)?;
        if !edits.is_empty() {
            crate::document::apply_all(&mut editor.song.borrow_mut(), AtomicEdit::new(edits))?;
        }
        editor
            .actions
            .set(Some(crate::views::graph::PatchAction::Arrange(positions)))?;
        Ok(())
    }

    /// Saves where the canvas shows an instrument's modules.
    pub(super) fn save_positions(&self, instrument: &str) -> Result<(), Error> {
        let editor = self
            .instruments
            .get(instrument)
            .ok_or("Instrument closed")?;
        let snapshot = editor.song.borrow().core.snapshot();
        let data = snapshot.document().data();
        let instance = data
            .instruments
            .iter()
            .find(|i| i.id == editor.id)
            .ok_or("Instrument removed")?;
        let edits = placement(&editor.memory, data, instance, None)?;
        if edits.is_empty() {
            return Ok(());
        }
        crate::document::apply_all(&mut editor.song.borrow_mut(), AtomicEdit::new(edits))
    }

    pub(super) fn apply_action(
        &self,
        ui: &mut Runtime,
        instrument: &str,
        kind: &str,
        position: Option<Point>,
        proposal: Option<synth_project_v2::authoring::operations::GraphConnection>,
    ) -> Result<(), Error> {
        self.action_status.set(String::new())?;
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
        let data = initial.document().data();
        let mut spot = None;
        if let Some(address) = kind.strip_prefix("reset/") {
            let (root, address) = address.split_once('/').ok_or("Unknown reset address")?;
            let (node, path) = address.split_once('/').ok_or("Unknown field")?;
            let root = root.parse::<u64>()?.try_into()?;
            let node = node.parse::<u64>()?.try_into()?;
            let source = voice
                .nodes
                .iter()
                .chain(&instance.channel.inserts.nodes)
                .find(|n| n.id == root)
                .ok_or("Module removed")?;
            let reset = crate::views::module::ModuleSpec::read(source)?
                .resets()
                .into_iter()
                .find(|f| f.node == node && f.path.strip_prefix('/') == Some(path))
                .ok_or("Parameter no longer available for reset")?;
            song.write_module_field(
                initial.revision().expected(),
                node,
                &reset.path,
                &reset.token,
            )?;
            drop(song);
            crate::song::follow_field(&editor.song, node, &reset.path)?;
            self.selection
                .set_active(Some(crate::views::graph::selection_key(root)))?;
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
                (Err(_), Ok(plan)) => {
                    spot = position.or(editor.memory.free_spot()?);
                    let added = spot.map(|spot| (GraphTarget::Existing(voice.id), spot));
                    let edits = placement(&editor.memory, data, instance, added)?;
                    routed = Some(crate::scripting::matrix::apply(&mut song, plan, edits)?);
                }
                (Err(reason), Err(crate::scripting::matrix::NoRoute::Ineligible)) => {
                    return Err(reason.into());
                }
                (Err(_), Err(crate::scripting::matrix::NoRoute::Refused(why))) => {
                    return Err(why.into());
                }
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
            spot = position.or(editor.memory.free_spot()?);
            let mut edits = vec![ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph),
                draft: NodeDraft {
                    description: String::new(),
                    factory,
                },
            }];
            let added = spot.map(|spot| (GraphTarget::Existing(graph), spot));
            edits.extend(placement(&editor.memory, data, instance, added)?);
            crate::document::apply_all(&mut song, AtomicEdit::new(edits))?;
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
            .map(|n| n.id);
        if let (Some(node), Some(point)) = (added, spot) {
            editor.memory.place_at(node, point);
        }
        let added = added.or(routed);
        self.settle(ui, instrument, editor, &updated, added, &host)
    }

    /// Projects the instrument again after a structural edit committed, and
    /// selects the module it concerns. On failure the previous list and
    /// selection stay.
    pub(super) fn settle(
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
            self.rebuild(ui, instrument, editor, updated, host)?;
            self.selection
                .set_active(focus.map(crate::views::graph::selection_key))?;
            Ok(())
        })();
        if let Err(error) = projected {
            // A structural edit has just committed. Reconciliation keeps the old
            // list on failure. Restore that revision's content and browser.
            crate::song::restore(&mut editor.song.borrow_mut(), updated.revision())?;
            self.browser
                .set(pert_ui::ListSource::new(editor.modules.borrow().clone()))?;
            self.selection.set_active(previous_selection)?;
            return Err(error);
        }
        Ok(())
    }
}
