//! Render native fields without a bespoke module card using the same descriptor
//! and field operation as the V2 protocol.
use super::*;
use serde_json::Value;
use synth_project_v2::authoring::revision::ExpectedRevision;
use synth_project_v2::{authoring::parameter_fields::ParameterOwner, identity::NodeId};

fn displayed(domain: &ParameterDomain, value: &Value) -> Result<String, Error> {
    if domain.minimum.is_some() && !domain.is_integer() {
        let native = serde_json::from_value::<f32>(value.clone())?;
        return Ok(domain.display_text(native));
    }
    Ok(value.to_string())
}

fn entered(domain: &ParameterDomain, text: &str) -> Result<String, Error> {
    if domain.minimum.is_some() {
        Ok(domain.display_token_to_native(text.trim())?)
    } else {
        Ok(text.trim().to_owned())
    }
}

/// Every field on a node shares its canonical readback for a document revision.
#[derive(Clone)]
struct NodeInputs {
    owner: Rc<RefCell<Song>>,
    id: NodeId,
    revision: Signal<ExpectedRevision>,
    status: Signal<String>,
    values: Rc<RefCell<NodeValues>>,
}
#[derive(Default)]
struct NodeValues {
    revision: Option<ExpectedRevision>,
    values: BTreeMap<String, String>,
}
impl NodeInputs {
    fn new(ui: &Runtime, owner: &Rc<RefCell<Song>>, id: NodeId, status: &Signal<String>) -> Self {
        Self {
            owner: owner.clone(),
            id,
            revision: owner.borrow().parameter_revision(ui),
            status: status.clone(),
            values: Default::default(),
        }
    }

    fn token(&self, path: &str, expected: ExpectedRevision) -> Result<String, Error> {
        let mut cache = self.values.borrow_mut();
        if cache.revision != Some(expected) {
            let snapshot = self.owner.borrow().core.snapshot();
            if snapshot.revision().expected() != expected {
                return Err("Document changed while reading the field".into());
            }
            let owner = synth_project_v2::authoring::parameter_fields::nodes(snapshot.document())
                .find(|(_, node, _)| *node == self.id)
                .ok_or("Missing native parameter owner")?
                .2;
            let values = owner
                .descriptors()?
                .into_iter()
                .map(|f| {
                    Ok((
                        f["path"]
                            .as_str()
                            .ok_or("Missing parameter path")?
                            .to_owned(),
                        f["native_value"].to_string(),
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, Error>>()?;
            *cache = NodeValues {
                revision: Some(expected),
                values,
            };
        }
        cache
            .values
            .get(path)
            .cloned()
            .ok_or_else(|| format!("Unknown field {path}").into())
    }
}

#[derive(Clone)]
struct FieldInput {
    node: NodeInputs,
    path: String,
    domain: Option<&'static ParameterDomain>,
}
impl FieldInput {
    fn submit(&self, expected: ExpectedRevision, encoded: &str) -> Result<(), RuntimeError> {
        match self.node.owner.borrow_mut().write_field_json(
            expected,
            self.node.id,
            &self.path,
            encoded,
        ) {
            Ok(_) => self.node.status.set(String::new()),
            Err(error) => self.node.status.set(error.to_string()),
        }
    }
    fn view(&self, label: &str, unit: &str, choices: Vec<(Value, String)>) -> OutlineContent {
        let input = self.clone();
        let label = label.to_owned();
        let unit = unit.to_owned();
        OutlineContent::Custom(Rc::new(move || {
            let input = input.clone();
            let label = label.clone();
            let unit = unit.clone();
            let choices = choices.clone();
            Dynamic::new(input.node.revision.read_only(), move |cx, expected| {
                let expected = *expected;
                let token = match input.node.token(&input.path, expected) {
                    Ok(value) => value,
                    Err(e) => return Label::new(e.to_string()).key("read-error"),
                };
                let mut items = vec![Label::new(label.clone()).key("caption")];
                let mut options: Vec<_> = choices
                    .iter()
                    .map(|(v, n)| pert_ui::Choice::new(v.to_string(), n))
                    .collect();
                if !options.is_empty() {
                    let current = serde_json::from_str::<Value>(&token).ok();
                    if !choices.iter().any(|(v, _)| Some(v) == current.as_ref()) {
                        options.push(pert_ui::Choice::new(token.clone(), &token));
                    }
                    let input = input.clone();
                    let selected = cx.signal(token.clone());
                    match pert_ui::InlineSelect::new(cx, selected.clone(), options) {
                        Ok(menu) => items.push(
                            menu.on_change(move |_, v| {
                                input.submit(expected, v)?;
                                let revision = input.node.revision.get()?;
                                selected.set(
                                    input.node.token(&input.path, revision).map_err(app_error)?,
                                )
                            })
                            .key("choice"),
                        ),
                        Err(e) => items.push(Label::new(e.to_string()).key("choice-error")),
                    }
                }
                if choices.is_empty()
                    || input
                        .domain
                        .is_some_and(|d| d.minimum.is_some() && !d.is_integer())
                {
                    let input = input.clone();
                    let value = serde_json::from_str::<Value>(&token);
                    let percent = input.domain.is_none() && unit == "%";
                    let text = match (input.domain, value) {
                        (Some(domain), Ok(value)) => {
                            displayed(domain, &value).unwrap_or_else(|_| token.clone())
                        }
                        (None, Ok(value)) if percent => serde_json::from_value(value)
                            .map(parameter_domains::display_percent)
                            .unwrap_or_else(|_| token.clone()),
                        _ => token.clone(),
                    };
                    items.push(
                        pert_ui::InlineText::controlled(text, move |_, text| {
                            let parsed = match input.domain {
                                Some(d) => entered(d, text),
                                None if percent => parameter_domains::parse_percent(text.trim())
                                    .map_err(|e| -> Error { e.into() }),
                                None => Ok(text.trim().to_owned()),
                            };
                            match parsed {
                                Ok(token) => input.submit(expected, &token),
                                Err(error) => input.node.status.set(error.to_string()),
                            }
                        })
                        .key("value"),
                    );
                }
                if !unit.is_empty() {
                    items.push(Label::new(unit.clone()).key("unit"));
                }
                let row = Row::new(items).gap(2).key(format!("field-{expected}"));
                if let Some(domain) = input.domain {
                    pert_ui::Tooltip::new(row, crate::filter_controls::help(domain))
                        .key("field-help")
                } else {
                    row
                }
            })
            .key("editor")
        }))
    }
}

fn add(
    rows: &mut Vec<Element>,
    tree: &mut Vec<(String, OutlineContent)>,
    key: &str,
    entry: OutlineContent,
) {
    rows.push(pert_ui::Container::new(entry.element()).key(key.replace('/', "-")));
    tree.push((key.to_owned(), entry));
}

pub(super) fn append_missing(
    ui: &mut Runtime,
    owner: &Rc<RefCell<Song>>,
    node: &GraphNode,
    variant: &str,
    rows: &mut Vec<Element>,
    tree: &mut Vec<(String, OutlineContent)>,
    editor: &Editor,
) -> Result<(), Error> {
    let node_inputs = NodeInputs::new(ui, owner, node.id, &editor.status);
    for domain in parameter_domains::fields(variant) {
        let key = domain.path.trim_start_matches('/');
        let label = if let Some(index) = key.strip_prefix("input_levels/") {
            format!("input_{}", index.parse::<usize>()? + 1)
        } else {
            key.to_owned()
        };
        if tree.iter().any(|(k, _)| k == &label) {
            continue;
        }
        let input = FieldInput {
            node: node_inputs.clone(),
            path: domain.path.to_owned(),
            domain: Some(domain),
        };
        let entry = input.view(
            &label.replace('_', " "),
            domain.display_unit,
            domain.choices()?,
        );
        add(rows, tree, &label, entry);
    }
    let mut script = |id: NodeId,
                      def: &synth_project_v2::scripts::ScriptDefinition,
                      hosted: bool,
                      prefix: String|
     -> Result<(), Error> {
        let descriptors = match (ParameterOwner::Script {
            definition: def,
            hosted,
        })
        .descriptors()
        {
            Ok(fields) => fields,
            Err(error) => {
                let message = format!("Script parameters: {error}");
                add(
                    rows,
                    tree,
                    &format!("{prefix}declaration"),
                    OutlineContent::Text(message.into()),
                );
                return Ok(());
            }
        };
        let inputs = NodeInputs::new(ui, owner, id, &editor.status);
        for field in descriptors {
            let path = field["path"]
                .as_str()
                .ok_or("Missing Script parameter address")?;
            let label = field["label"]
                .as_str()
                .or_else(|| field["name"].as_str())
                .ok_or("Missing Script parameter name")?;
            let input = FieldInput {
                node: inputs.clone(),
                path: path.to_owned(),
                domain: None,
            };
            let key = format!("{prefix}{}", path.trim_start_matches('/'));
            let label = if prefix.is_empty() {
                label.to_owned()
            } else {
                format!("{prefix}{label}")
            };
            add(
                rows,
                tree,
                &key,
                input.view(
                    &label,
                    field["display_unit"].as_str().unwrap_or(""),
                    Vec::new(),
                ),
            );
        }
        Ok(())
    };
    match &node.definition {
        NodeDefinition::Script(def) => script(node.id, def, false, String::new())?,
        NodeDefinition::ModMatrix(matrix) => {
            for slot in matrix.slots() {
                if let Some(hosted) = &slot.script {
                    script(
                        hosted.id(),
                        hosted.definition(),
                        true,
                        format!("slot-{}/", slot.position.as_u8() + 1),
                    )?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Project-owned graphs outside the instrument patch and channel canvases.
pub(crate) fn other_graphs(
    ui: &mut Runtime,
    owner: Rc<RefCell<Song>>,
) -> Result<Element, RuntimeError> {
    let snapshot = owner.borrow().core.snapshot();
    let document = snapshot.document();
    let project = document.data();
    let mut graphs = BTreeMap::from([(project.master.effects.id, "Master effects".to_owned())]);
    for bus in &project.returns {
        graphs.insert(
            bus.effects.id,
            format!("{} · return effects", bus.metadata.name),
        );
    }
    for grid in &project.mod_grids {
        graphs.insert(
            grid.data().id,
            format!("{} · modulation grid", grid.data().name),
        );
    }
    let mut tree = crate::views::outline::Outline::default();
    let status = ui.signal(String::new());
    for (graph, name) in &graphs {
        tree.add("", &format!("graph-{}", graph.as_u64()), name.clone());
    }
    for (graph, id, parameter_owner) in
        synth_project_v2::authoring::parameter_fields::nodes(document)
    {
        if !graphs.contains_key(&graph) {
            continue;
        }
        let variant = parameter_owner.variant().map_err(|e| app_error(e.into()))?;
        let node_key = format!("node-{}", id.as_u64());
        tree.add(
            &format!("graph-{}", graph.as_u64()),
            &node_key,
            format!("{} · {}", variant.replace('_', " "), id.as_u64()),
        );
        let descriptors = match parameter_owner.descriptors() {
            Ok(v) => v,
            Err(e) => {
                tree.add(&node_key, &format!("{node_key}/error"), e.to_string());
                continue;
            }
        };
        let inputs = NodeInputs::new(ui, &owner, id, &status);
        for field in descriptors {
            let path = field["path"]
                .as_str()
                .ok_or_else(|| app_error("Missing field path".into()))?;
            let domain = parameter_domains::field(&variant, path);
            let label = field["label"]
                .as_str()
                .or_else(|| field["name"].as_str())
                .unwrap_or(path.trim_start_matches('/'))
                .replace('_', " ");
            let unit = field["display_unit"].as_str().unwrap_or("");
            let input = FieldInput {
                node: inputs.clone(),
                path: path.to_owned(),
                domain,
            };
            let choices = domain
                .map(|d| d.choices())
                .transpose()
                .map_err(|e| app_error(e.into()))?
                .unwrap_or_default();
            tree.add_content(
                &node_key,
                &format!("{node_key}{path}"),
                input.view(&label, unit, choices),
            );
        }
    }
    let selection = pert_ui::ListSelection::new(ui, pert_ui::SelectionMode::Single);
    let controller = pert_ui::TreeController::new(ui, selection, pert_ui::TreeSource::new(tree))?;
    for graph in graphs.keys() {
        controller.set_expanded(&format!("graph-{}", graph.as_u64()), true)?;
    }
    Ok(Column::new([
        pert_ui::Tree::new(&controller, 32.)?.key("project-parameters-tree"),
        Label::new(status.read_only()).key("field-status"),
    ])
    .key("project-parameters"))
}

#[cfg(test)]
#[path = "../../../../../crates/synth_project_v2/tests/support/native_configurations.rs"]
mod native_configurations;
#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::testing::Driver;
    use synth_project_v2::authoring::operations::{GraphTarget, NodeDraft, ProjectOperation};

    #[test]
    fn every_static_field_has_a_card_and_tree_binding() -> Result<(), Error> {
        use serde_json::json;
        use std::collections::BTreeSet;
        let mut cases = native_configurations::cases();
        cases.extend([
            ("oscillator",serde_json::to_value(synth_project_v2::authoring::presentation::oscillator_preset()?)?),
            ("amplifier",json!({"level":0.5,"pan":0.0,"cv_bipolar":false})),
            ("sampler",json!({"map":"1","pitch_tracking":true,"level":1.0,"play_mode":"Sustain","direction":"Forward","velocity_sensitivity":0.5,"fine_tune":0.0,"start_offset":0.0})),
            ("mod_matrix",json!({"grid_size":"Grid1x1","slots":(0..16).map(|position|json!({"position":position,"source":null,"destination":null,"amount":0,"enabled":false,"script":null})).collect::<Vec<_>>() })),
        ]);
        let song = Song::open()?;
        let owner = Rc::new(RefCell::new(song));
        let snapshot = owner.borrow().core.snapshot();
        let id = snapshot.document().data().instruments[0].patch.graph.nodes[0].id;
        let mut covered = 0;
        let mut ui = Runtime::new();
        for (variant, configuration) in cases {
            let definition = serde_json::from_str::<NodeDefinition>(
                &json!({variant:configuration}).to_string(),
            )?;
            let node = GraphNode {
                id,
                description: String::new(),
                definition,
            };
            let mut deliveries = Deliveries::default();
            let panel = complete_panel(
                &mut ui,
                owner.clone(),
                &node,
                variant,
                None,
                &mut deliveries,
            )?
            .ok_or("Missing parameter panel")?;
            let actual = panel
                .fields
                .iter()
                .map(|(k, _)| {
                    if k.starts_with("input_") {
                        native_path(k)
                    } else {
                        format!("/{k}")
                    }
                })
                .collect::<BTreeSet<_>>();
            let expected = parameter_domains::fields(variant)
                .map(|d| d.path.to_owned())
                .collect::<BTreeSet<_>>();
            assert_eq!(actual, expected, "{variant}");
            assert_eq!(actual.len(), panel.fields.len(), "{variant}");
            covered += actual.len();
        }
        assert_eq!(covered, parameter_domains::REGISTER.len());
        Ok(())
    }

    #[test]
    fn seed_entry_on_card_and_tree_preserves_adjacent_integers_above_binary32_precision()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut song = Song::open().map_err(app_error)?;
        let graph = song.core.snapshot().document().data().instruments[0]
            .patch
            .graph
            .id;
        crate::example_project::apply(
            &mut song.core,
            ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph),
                draft: NodeDraft {
                    description: "Exact seed".into(),
                    factory: NativeNodeFactory::RandomGates(serde_json::from_value(
                        serde_json::json!({"density":0.5,"seed":1,"burst":0.0,"gate_len":0.5}),
                    )?),
                },
            },
        )
        .map_err(app_error)?;
        let snapshot = song.core.snapshot();
        let node = snapshot
            .document()
            .dsp_graph(graph)
            .ok_or("graph")?
            .nodes
            .iter()
            .find(|n| n.description == "Exact seed")
            .ok_or("node")?;
        let mut ui = Runtime::new();
        ui.set_viewport(pert_ui::Viewport::new(900., 1000., 1.)?)?;
        let owner = Rc::new(RefCell::new(song));
        let panel = complete_panel(
            &mut ui,
            owner.clone(),
            node,
            "Random gates",
            None,
            &mut Deliveries::default(),
        )
        .map_err(app_error)?
        .ok_or("panel")?;
        let entry = panel
            .fields
            .iter()
            .find(|(k, _)| k == "seed")
            .ok_or("tree seed")?
            .1
            .element();
        let root = ui.mount_tree(
            Column::new([panel.content, pert_ui::Container::new(entry).key("tree")]).key("test"),
        )?;
        Driver::new(&mut ui).settle()?;
        for (on_card, token) in [
            (true, "16777216"),
            (false, "16777217"),
            (true, "4294967295"),
        ] {
            let path = if on_card {
                vec!["content", "seed"]
            } else {
                vec!["tree"]
            };
            let row = ui.find(&root, &path)?.ok_or("seed row")?;
            let field = ui.find_descendant(&row, "value")?.ok_or("seed field")?;
            ui.text_command(&field, pert_ui::TextCommand::BeginEdit)?;
            let mut driver = Driver::new(&mut ui);
            driver.type_text(token)?;
            driver.key(pert_ui::KeyCode::Enter)?;
            driver.settle()?;
            let snapshot = owner.borrow().core.snapshot();
            let updated = snapshot
                .document()
                .dsp_graph(graph)
                .ok_or("graph")?
                .nodes
                .iter()
                .find(|n| n.id == node.id)
                .ok_or("node")?;
            assert_eq!(
                serde_json::to_value(&updated.definition)?["random_gates"]["seed"].as_u64(),
                Some(token.parse()?)
            );
        }
        Ok(())
    }
}
