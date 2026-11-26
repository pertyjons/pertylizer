//! Shared V2 bindings for envelope, amplifier and stereo output panels.
use super::*;
use synth_project_v2::{
    graph::{GraphNode, NodeDefinition},
    identity::NodeId,
};

struct PanelBuilder<'a> {
    ui: &'a mut Runtime,
    editor: Editor,
    node: NodeId,
    definition: &'a NodeDefinition,
    variant: &'static str,
    deliveries: &'a mut Deliveries,
    fields: Vec<(&'static str, OutlineContent)>,
}

impl PanelBuilder<'_> {
    fn address(&self, key: &str) -> Result<ScriptParameterAddress, Error> {
        Ok(ScriptParameterAddress::Native {
            node: self.node,
            parameter: ParameterKey::try_from(key.to_owned())?,
        })
    }

    fn number(
        &mut self,
        key: &'static str,
        label: &'static str,
        initial: f32,
        reset: f32,
    ) -> Result<(Parameter<f32>, OutlineContent), Error> {
        let domain = native_domain(self.variant, &format!("/{key}"))?;
        let (control, mail, host) = self.editor.bind_with_host(
            self.ui,
            self.address(key)?,
            numeric_spec(domain, label, initial, reset)?,
            initial,
            move |value| {
                Ok(EditValue::RegisteredField {
                    path: domain.path.to_owned(),
                    encoded: serde_json::to_string(value)?,
                })
            },
        )?;
        self.deliveries.numbers.push(mail);
        let entry = OutlineContent::Expandable {
            key,
            label,
            unit: domain.display_unit,
            control: control.clone(),
            travel: super::super::numeric_value::Travel::registered(
                host,
                self.definition.clone(),
                domain,
            ),
            links: None,
        };
        self.fields.push((key, entry.clone()));
        Ok((control, entry))
    }

    fn slider(
        &mut self,
        key: &'static str,
        label: &'static str,
        initial: f32,
        reset: f32,
    ) -> Result<Element, Error> {
        let (p, entry) = self.number(key, label, initial, reset)?;
        Ok(Column::new([
            entry.element(),
            Slider::new(p).show_value(false).key("slider"),
        ])
        .gap(0)
        .key(key))
    }

    fn toggle(
        &mut self,
        key: &'static str,
        label: &'static str,
        initial: bool,
        default: bool,
    ) -> Result<Element, Error> {
        let address = self.address(key)?;
        let (p, mail) = self.editor.bind(
            self.ui,
            address,
            ParameterSpec::boolean(label, default)?,
            initial,
            |v| Ok(EditValue::Switch(*v)),
        )?;
        self.deliveries.switches.push(mail);
        self.fields
            .push((key, OutlineContent::Toggle(label, p.clone())));
        Ok(pert_ui::Toggle::for_parameter(p).label(label).key(key))
    }

    fn time_field(
        &mut self,
        key: &'static str,
        label: &'static str,
        value: synth_project_v2::native::AuthoredSeconds,
        default: synth_core::Seconds,
    ) -> Result<Element, Error> {
        let (control, delivery) = self.editor.bind(
            self.ui,
            self.address(key)?,
            ParameterSpec::new(label, 0.0, f32::MAX, default.as_f32())?,
            value.as_seconds().as_f32(),
            |seconds| {
                Ok(EditValue::EnvelopeTime(
                    synth_core::Seconds::new(*seconds).try_into()?,
                ))
            },
        )?;
        self.deliveries.numbers.push(delivery);
        let entry = OutlineContent::Exact(
            key,
            label,
            "s",
            super::super::numeric_value::NumericDomain::Seconds,
            native_domain(self.variant, &format!("/{key}"))?,
            control,
        );
        let field = entry.element();
        self.fields.push((key, entry));
        Ok(field)
    }
}

pub(in crate::views) fn mix_panel(
    ui: &mut Runtime,
    owner: Rc<RefCell<crate::song::Song>>,
    node: &GraphNode,
    name: &str,
    deliveries: &mut Deliveries,
) -> Result<Option<ModulePanel>, Error> {
    if !matches!(
        node.definition,
        NodeDefinition::Envelope(_)
            | NodeDefinition::Amplifier(_)
            | NodeDefinition::StereoOutput(_)
    ) {
        return Ok(None);
    }
    let status = ui.signal(String::new());
    let editor = Editor {
        project: Owner::Song(owner),
        status: status.clone(),
        bound: ui.signal(None),
    };
    let mut b = PanelBuilder {
        ui,
        editor,
        node: node.id,
        definition: &node.definition,
        variant: match node.definition {
            NodeDefinition::Amplifier(_) => "amplifier",
            NodeDefinition::Envelope(_) => "envelope",
            _ => "stereo_output",
        },
        deliveries,
        fields: Vec::new(),
    };
    let mut rows = match &node.definition {
        NodeDefinition::Envelope(e) => {
            let times = [
                b.time_field("attack", "Attack", e.attack, synth_core::Seconds::new(0.01))?,
                b.time_field("decay", "Decay", e.decay, synth_core::Seconds::new(0.1))?,
                b.time_field(
                    "release",
                    "Release",
                    e.release,
                    synth_core::Seconds::new(0.3),
                )?,
            ];
            let sustain = b.slider(
                "sustain",
                "Sustain",
                e.sustain.as_normalized().as_f32(),
                0.7,
            )?;
            vec![Column::new(times).key("times"), sustain]
        }
        NodeDefinition::Amplifier(a) => vec![
            b.slider("level", "Level", a.level.as_gain().as_f32(), 1.)?,
            b.slider("pan", "Pan", a.pan.as_f32(), 0.)?,
            b.toggle("cv_bipolar", "Bipolar CV", a.cv_bipolar, false)?,
        ],
        NodeDefinition::StereoOutput(o) => vec![
            b.slider("level", "Level", o.level.as_gain().as_f32(), 0.8)?,
            b.slider("pan", "Pan", o.pan.as_f32(), 0.)?,
            b.toggle("mute", "Mute", o.mute, false)?,
            b.toggle("limiter_enabled", "Limiter", o.limiter_enabled, true)?,
            b.toggle("dither", "Dither", o.dither, false)?,
        ],
        _ => return Ok(None),
    };
    rows.push(Label::new(status.read_only()).key("diagnostic"));
    Ok(Some(ModulePanel {
        content: Column::new(rows).gap(1).key("content"),
        title: name.to_owned().into(),
        fields: b
            .fields
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::testing::Driver;

    #[test]
    fn envelope_times_round_trip_and_mix_controls_edit_the_selected_project_nodes()
    -> Result<(), Box<dyn std::error::Error>> {
        let owner = Rc::new(RefCell::new(crate::song::Song::open().map_err(app_error)?));
        let initial = owner.borrow().core.snapshot();
        let graph = &initial
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.name == "Carpenter Pulse Bass")
            .ok_or("missing bass")?
            .patch
            .graph;
        for n in &graph.nodes {
            let mut ui = Runtime::new();
            ui.set_viewport(pert_ui::Viewport::new(360.0, 320.0, 1.0)?)?;
            let mut deliveries = Deliveries::default();
            let Some(panel) =
                mix_panel(&mut ui, owner.clone(), n, "test", &mut deliveries).map_err(app_error)?
            else {
                continue;
            };
            let tree_rows = panel
                .fields
                .iter()
                .filter(|(key, _)| *key == "attack")
                .map(|(_, entry)| entry.element());
            let root = ui.mount_tree(
                Column::new([panel.content, Column::new(tree_rows).key("tree")]).key("root"),
            )?;
            Driver::new(&mut ui).settle()?;
            match &n.definition {
                NodeDefinition::Envelope(_) => {
                    let tree = ui
                        .find(&root, &["tree", "attack-row"])?
                        .ok_or("tree attack row")?;
                    let tree_field = ui.find(&tree, &["attack"])?.ok_or("tree time")?;
                    let card = ui
                        .find(&root, &["content", "times", "attack-row"])?
                        .ok_or("card time row")?;
                    let card_field = ui.find(&card, &["attack"])?.ok_or("card time")?;
                    let minimum_width = ui.bounds(&card_field)?.ok_or("time bounds")?.width();
                    let mut driver = Driver::new(&mut ui);
                    driver.click(&tree_field)?;
                    driver.type_text("1.2345678e30")?;
                    driver.key(pert_ui::KeyCode::Enter)?;
                    driver.settle()?;
                    for (row, field) in [(&tree, &tree_field), (&card, &card_field)] {
                        let text = Driver::new(&mut ui).semantics(field)?.value;
                        assert_eq!(
                            text,
                            Some(pert_ui::SemanticValue::Text("1.2345678e30".into()))
                        );
                        let bounds = ui.bounds(field)?.ok_or("time bounds")?;
                        assert!(bounds.width() > minimum_width);
                        let unit = ui.find(row, &["unit"])?.ok_or("seconds label")?;
                        assert!(
                            bounds.x() + bounds.width()
                                <= ui.bounds(&unit)?.ok_or("unit bounds")?.x()
                        );
                    }
                    for invalid in ["-1", "1e-100", "1e100"] {
                        let mut driver = Driver::new(&mut ui);
                        driver.click(&tree_field)?;
                        driver.type_text(invalid)?;
                        driver.key(pert_ui::KeyCode::Enter)?;
                        assert!(driver.semantics(&tree_field)?.invalid);
                        driver.key(pert_ui::KeyCode::Escape)?;
                    }
                    for (key, input) in [("attack", "12"), ("decay", "13.25"), ("release", "14.5")]
                    {
                        let field = ui
                            .find(&root, &["content", "times", &format!("{key}-row"), key])?
                            .ok_or("time field")?;
                        let mut driver = Driver::new(&mut ui);
                        driver.click(&field)?;
                        driver.type_text(input)?;
                        driver.key(pert_ui::KeyCode::Enter)?;
                    }
                }
                NodeDefinition::Amplifier(_) => {
                    let pan = ui
                        .find(&root, &["content", "pan", "slider"])?
                        .ok_or("pan slider")?;
                    ui.focus(&pan)?;
                    Driver::new(&mut ui).key(pert_ui::KeyCode::Home)?;
                }
                NodeDefinition::StereoOutput(_) => {
                    let mute = ui.find(&root, &["content", "mute"])?.ok_or("mute")?;
                    Driver::new(&mut ui).click(&mute)?;
                }
                _ => return Err("Unexpected test panel".into()),
            }
            let snapshot = owner.borrow().core.snapshot();
            let updated = &snapshot
                .document()
                .dsp_graph(graph.id)
                .ok_or("missing graph")?
                .nodes
                .iter()
                .find(|node| node.id == n.id)
                .ok_or("missing node")?
                .definition;
            match (&n.definition, updated) {
                (NodeDefinition::Envelope(old), NodeDefinition::Envelope(new)) => {
                    assert_eq!(new.attack.as_seconds().as_f32(), 12.0);
                    use synth_project_v2::format::{
                        DecodedEnvelope, FormatReadLimits, PublicationId, encode_envelope,
                    };
                    let limits = FormatReadLimits::DEFAULT;
                    let json = encode_envelope(
                        snapshot.document(),
                        snapshot.assets(),
                        PublicationId::from([1; 32]),
                        limits,
                    )?;
                    let reopened =
                        DecodedEnvelope::decode(&json, limits)?.validate(snapshot.assets())?;
                    let reloaded = reopened
                        .dsp_graph(graph.id)
                        .ok_or("missing reopened graph")?
                        .nodes
                        .iter()
                        .find(|node| node.id == n.id)
                        .ok_or("missing reopened envelope")?;
                    assert_eq!(&reloaded.definition, updated);
                    assert_eq!(new.decay.as_seconds().as_f32(), 13.25);
                    assert_eq!(new.release.as_seconds().as_f32(), 14.5);
                    assert_eq!(old.sustain, new.sustain);
                }
                (NodeDefinition::Amplifier(old), NodeDefinition::Amplifier(new)) => {
                    assert_eq!(new.pan.as_f32(), -1.0);
                    assert_eq!(old.level, new.level);
                }
                (NodeDefinition::StereoOutput(old), NodeDefinition::StereoOutput(new)) => {
                    assert_ne!(old.mute, new.mute);
                    assert_eq!(old.limiter_enabled, new.limiter_enabled);
                }
                _ => return Err("Unexpected node after edit".into()),
            }
        }
        Ok(())
    }
}
