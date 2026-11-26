//! Studio presentations for the remaining authored fields in the Stockholm patch.
use super::*;
#[path = "registered_controls.rs"]
pub(crate) mod registered_controls;
use crate::song::{FieldEdit, FieldSetter, Song};
use synth_project_v2::{
    authoring::operations::NativeNodeFactory,
    graph::{GraphNode, NodeDefinition},
};

#[cfg(test)]
use WidgetHint::Dial as PilotDial;
use WidgetHint::{Choice, Count, Dial as Numeric, Toggle};
use synth_project_v2::authoring::presentation::{
    DialLayout, EditorChoice, ParameterEditError, WidgetHint, editor_presentation,
};

struct Field {
    key: &'static str,
    label: &'static str,
    short_label: &'static str,
    value: serde_json::Value,
    description: Option<&'static str>,
    control: WidgetHint,
    set: FieldSetter,
}

// Both the initial read and subsequent write refer to the same typed member.
// Decode only the edited scalar; the current node supplies all sibling values.
macro_rules! field {
    ($variant:ident, $config:ident, $field:ident, $label:literal, $kind:expr) => {
        field!(@member $variant, $config, $field, stringify!($field), $label, $kind)
    };
    (@member $variant:ident, $config:ident, $field:ident $([$index:literal])?, $key:expr, $label:literal, $kind:expr) => {
        Field {
            key: $key, label: $label, short_label: $label, value: serde_json::to_value(&$config.$field $([$index])?)?,
            description: None, control: $kind,
            set: |definition, encoded| {
                let NodeDefinition::$variant(config) = definition else {return Err(ParameterEditError::WrongModule)};
                let mut updated = config.clone();
                updated.$field $([$index])? = serde_json::from_str(encoded)?;
                Ok(NativeNodeFactory::$variant(updated))
            },
        }
    };
}

macro_rules! options {
    ($enum:ident) => {
        Choice(
            $enum::ALL
                .into_iter()
                .map(|v| {
                    Ok(EditorChoice {
                        encoded: serde_json::to_string(&v)?,
                        label: v.name(),
                        help: Some(v.description()),
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?,
        )
    };
}

fn fields(definition: &NodeDefinition) -> Result<(DialLayout, Vec<Field>), Error> {
    use synth_core::params::*;
    if let Some(module) = editor_presentation(definition)? {
        return Ok((
            module.dial_layout,
            module
                .parameters
                .into_iter()
                .map(|p| Field {
                    key: p.key,
                    label: p.label,
                    short_label: p.short_label,
                    description: Some(p.description),
                    value: p.value,
                    control: p.hint,
                    set: p.set,
                })
                .collect(),
        ));
    }
    Ok((
        DialLayout::TwoPerRow,
        match definition {
            NodeDefinition::Oscillator(v) => vec![
                field!(Oscillator, v, detune, "Detune", Numeric),
                field!(Oscillator, v, octave, "Transpose", Numeric),
                field!(Oscillator, v, level, "Level", Numeric),
                field!(Oscillator, v, phase, "Phase", Numeric),
                field!(Oscillator, v, fm_mode, "FM mode", options!(FmMode)),
                field!(Oscillator, v, fm_amount, "FM amount", Numeric),
                field!(Oscillator, v, unison_voices, "Unison voices", Count),
                field!(Oscillator, v, unison_detune, "Unison detune", Numeric),
                field!(Oscillator, v, unison_spread, "Unison spread", Numeric),
                field!(
                    Oscillator,
                    v,
                    unison_phase_random,
                    "Unison phase random",
                    Numeric
                ),
                field!(Oscillator, v, cross_mod_amount, "Cross mod amount", Numeric),
                field!(
                    Oscillator,
                    v,
                    anti_alias,
                    "Anti alias",
                    options!(AntiAliasMode)
                ),
                field!(Oscillator, v, glide_time, "Glide time", Numeric),
            ],
            NodeDefinition::Envelope(v) => vec![
                field!(Envelope, v, time_scale, "Time scale", Numeric),
                field!(Envelope, v, attack_curve, "Attack curve", Numeric),
                field!(Envelope, v, decay_curve, "Decay curve", Numeric),
                field!(Envelope, v, release_curve, "Release curve", Numeric),
                field!(
                    Envelope,
                    v,
                    velocity_sensitivity,
                    "Velocity sensitivity",
                    Numeric
                ),
            ],
            NodeDefinition::Noise(v) => vec![
                field!(Noise, v, noise_type, "Noise type", options!(NoiseType)),
                field!(Noise, v, level, "Level", Numeric),
            ],
            NodeDefinition::MathOscillator(v) => vec![
                field!(
                    MathOscillator,
                    v,
                    algorithm,
                    "Algorithm",
                    options!(MathAlgo)
                ),
                field!(MathOscillator, v, frequency, "Frequency", Numeric),
                field!(MathOscillator, v, param_a, "A", Numeric),
                field!(MathOscillator, v, param_b, "B", Numeric),
                field!(MathOscillator, v, param_c, "C", Numeric),
                field!(MathOscillator, v, level, "Level", Numeric),
                field!(MathOscillator, v, glide_time, "Glide time", Numeric),
            ],
            NodeDefinition::DriftGenerator(v) => vec![
                field!(DriftGenerator, v, rate, "Rate", Numeric),
                field!(DriftGenerator, v, depth, "Depth", Numeric),
                field!(DriftGenerator, v, smoothness, "Smoothness", Numeric),
            ],
            NodeDefinition::Delay(v) => vec![
                field!(Delay, v, mode, "Mode", options!(DelayMode)),
                field!(Delay, v, time_left, "Time left", Numeric),
                field!(Delay, v, time_right, "Time right", Numeric),
                field!(Delay, v, feedback, "Feedback", Numeric),
                field!(Delay, v, mix, "Mix", Numeric),
                field!(Delay, v, high_cut_position, "High cut position", Numeric),
                field!(Delay, v, tempo_sync, "Tempo sync", Toggle),
                field!(Delay, v, sync_division, "Sync division", Numeric),
            ],
            NodeDefinition::Distortion(v) => vec![
                field!(Distortion, v, mode, "Mode", options!(DistortionMode)),
                field!(Distortion, v, drive, "Drive", Numeric),
                field!(Distortion, v, tone, "Tone", Numeric),
                field!(Distortion, v, mix, "Mix", Numeric),
                field!(Distortion, v, bit_depth, "Bit depth", Numeric),
            ],
            NodeDefinition::Chorus(v) => vec![
                field!(Chorus, v, rate, "Rate", Numeric),
                field!(Chorus, v, depth, "Depth", Numeric),
                field!(Chorus, v, mix, "Mix", Numeric),
                field!(Chorus, v, voices, "Voices", Count),
            ],
            NodeDefinition::Univibe(v) => vec![
                field!(Univibe, v, rate, "Rate", Numeric),
                field!(Univibe, v, depth, "Depth", Numeric),
                field!(Univibe, v, feedback, "Feedback", Numeric),
                field!(Univibe, v, mix, "Mix", Numeric),
            ],
            NodeDefinition::Reverb(v) => vec![
                field!(Reverb, v, room_size, "Room size", Numeric),
                field!(Reverb, v, damping, "Damping", Numeric),
                field!(Reverb, v, mix, "Mix", Numeric),
                field!(Reverb, v, width, "Width", Numeric),
                field!(Reverb, v, decay, "Decay", Numeric),
                field!(Reverb, v, diffusion, "Diffusion", Numeric),
                field!(Reverb, v, pre_delay, "Pre delay", Numeric),
                field!(Reverb, v, low_cut, "Low cut", Numeric),
            ],
            NodeDefinition::ReverseGateReverb(v) => vec![
                field!(
                    ReverseGateReverb,
                    v,
                    mode,
                    "Mode",
                    options!(ReverseGateMode)
                ),
                field!(ReverseGateReverb, v, window, "Window", Numeric),
                field!(
                    ReverseGateReverb,
                    v,
                    trigger,
                    "Trigger",
                    options!(ReverseGateTrigger)
                ),
                field!(ReverseGateReverb, v, threshold, "Threshold", Numeric),
                field!(ReverseGateReverb, v, gate_time, "Gate time", Numeric),
                field!(ReverseGateReverb, v, mix, "Mix", Numeric),
            ],
            NodeDefinition::Mixer(v) => vec![
                field!(Mixer, v, master, "Master", Numeric),
                field!(Mixer, v, mute, "Mute", Toggle),
                field!(Mixer, v, limiter_enabled, "Limiter enabled", Toggle),
                field!(@member Mixer, v, input_levels[0], "input_1", "Input 1", Numeric),
                field!(@member Mixer, v, input_levels[1], "input_2", "Input 2", Numeric),
                field!(@member Mixer, v, input_levels[2], "input_3", "Input 3", Numeric),
                field!(@member Mixer, v, input_levels[3], "input_4", "Input 4", Numeric),
                field!(@member Mixer, v, input_levels[4], "input_5", "Input 5", Numeric),
                field!(@member Mixer, v, input_levels[5], "input_6", "Input 6", Numeric),
                field!(@member Mixer, v, input_levels[6], "input_7", "Input 7", Numeric),
                field!(@member Mixer, v, input_levels[7], "input_8", "Input 8", Numeric),
            ],
            _ => Vec::new(),
        },
    ))
}

fn native_path(key: &str) -> String {
    key.strip_prefix("input_")
        .and_then(|s| s.parse::<u8>().ok())
        .and_then(|n| n.checked_sub(1))
        .map_or_else(|| format!("/{key}"), |n| format!("/input_levels/{n}"))
}

pub(in crate::views) fn complete_panel(
    ui: &mut Runtime,
    owner: Rc<RefCell<Song>>,
    node: &GraphNode,
    name: &str,
    base: Option<ModulePanel>,
    deliveries: &mut Deliveries,
) -> Result<Option<ModulePanel>, Error> {
    let (layout, extra) = fields(&node.definition)?;
    let encoded: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&node.definition)?)?;
    let (variant, _) = encoded
        .as_object()
        .and_then(|obj| obj.iter().next())
        .ok_or("Missing native variant")?;
    let status = ui.signal(String::new());
    let editor = Editor {
        project: Owner::Song(owner.clone()),
        status: status.clone(),
        bound: ui.signal(None),
    };
    let mut rows = Vec::new();
    let mut tree = Vec::new();
    let mut title = name.to_owned().into();
    if let Some(panel) = base {
        rows.push(panel.content);
        tree = panel.fields;
        title = panel.title;
    }
    let lfo_defaults = if matches!(node.definition, NodeDefinition::Lfo(_)) {
        use synth_project_v2::authoring::presentation::lfo;
        lfo::parameters(&lfo::creation_preset()?)?
            .into_iter()
            .map(|p| (p.key, p.value))
            .collect::<BTreeMap<_, _>>()
    } else {
        BTreeMap::new()
    };
    let mut dials = Vec::new();
    let mut dial_row_start = 0;
    for Field {
        key,
        short_label,
        label,
        value,
        control,
        description,
        set,
    } in extra
    {
        let address = ScriptParameterAddress::Native {
            node: node.id,
            parameter: ParameterKey::try_from(key.to_owned())?,
        };
        let domain = native_domain(variant, &native_path(key))?;
        let edit = move |encoded| EditValue::NativeField(FieldEdit { key, encoded });
        let help = |item: Element| match &description {
            Some(text) => pert_ui::Tooltip::new(
                item,
                format!("{label} — {text}\n{}", crate::filter_controls::help(domain)),
            )
            .key(format!("{key}-help")),
            None => pert_ui::Tooltip::new(item, crate::filter_controls::help(domain))
                .key(format!("{key}-help")),
        };
        let tree_entry = |entry| match &description {
            Some(text) => OutlineContent::Described(
                format!("{label} — {text}\n{}", crate::filter_controls::help(domain)),
                Box::new(entry),
            ),
            None => {
                OutlineContent::Described(crate::filter_controls::help(domain), Box::new(entry))
            }
        };
        let (item, entry) = match control {
            Numeric => {
                let unit = domain.display_unit;
                let initial: f32 = serde_json::from_value(value.clone())?;
                let reset =
                    serde_json::from_value(lfo_defaults.get(key).unwrap_or(&value).clone())?;
                let spec = numeric_spec(domain, label, initial, reset)?;
                let bipolar = spec.minimum() < 0. && spec.minimum() == -spec.maximum();
                let (p, mail, host) =
                    editor.bind_with_host(ui, address, spec, initial, move |v| {
                        Ok(edit(serde_json::to_string(v)?))
                    })?;
                deliveries.numbers.push(mail);
                let travel =
                    super::super::numeric_value::Travel::new(host, node.definition.clone(), set)
                        .with_domain(domain);
                let entry = OutlineContent::Expandable {
                    label,
                    key,
                    unit,
                    control: p.clone(),
                    travel: travel.clone(),
                    links: None,
                };
                if key.starts_with("input_") {
                    rows.push(entry.element());
                    tree.push((key.to_owned(), entry));
                    continue;
                }
                if dials.is_empty() {
                    dial_row_start = rows.len();
                }
                let value = Element::new(
                    "value",
                    super::super::numeric_value::NumericValue::with_travel(
                        p.clone(),
                        label,
                        travel,
                    )
                    .with_unit(unit),
                );
                let item = super::super::knob_cell::KnobCell::new(
                    Label::new(short_label).key("caption"),
                    p,
                    "knob",
                    value,
                    bipolar,
                    move |v| format!("{} {unit}", domain.display_text(v)),
                )
                .key(key);
                dials.push(help(item));
                tree.push((key.to_owned(), tree_entry(entry)));
                match (layout, dials.len()) {
                    (DialLayout::FourPerRow, 4) => rows.insert(
                        dial_row_start,
                        KnobRow::<4>::new(std::mem::take(&mut dials)).key(format!("dials-{key}")),
                    ),
                    (DialLayout::TwoPerRow, 2) => rows.push(
                        KnobRow::<2>::new(std::mem::take(&mut dials)).key(format!("dials-{key}")),
                    ),
                    _ => (),
                }
                continue;
            }
            Toggle => {
                let initial = value.as_bool().ok_or("Expected native switch")?;
                let (p, mail) = editor.bind(
                    ui,
                    address,
                    ParameterSpec::boolean(
                        label,
                        serde_json::from_value(lfo_defaults.get(key).unwrap_or(&value).clone())?,
                    )?,
                    initial,
                    move |v| Ok(edit(v.to_string())),
                )?;
                deliveries.switches.push(mail);
                if key == "tempo_sync" && !lfo_defaults.is_empty() {
                    let source = p.snapshot().map(|state| {
                        if state.base {
                            "Authored cycle: Div (1/64 beat)."
                        } else {
                            "Authored cycle: Rate (Hz)."
                        }
                        .to_owned()
                    })?;
                    rows.push(Label::new(source).key("cycle-source"));
                }
                let entry = OutlineContent::Toggle(label, p.clone());
                (
                    pert_ui::Toggle::for_parameter(p)
                        .label(short_label)
                        .key(key),
                    entry,
                )
            }
            Count => {
                let initial = value.as_i64().ok_or("Expected native integer")?;
                let spec = ParameterSpec::stepped(label, 1, i64::from(u32::MAX), initial)?;
                let (p, mail) =
                    editor.bind(ui, address, spec, initial, move |v| Ok(edit(v.to_string())))?;
                deliveries.counts.push(mail);
                let item = OutlineContent::Count(short_label, p.clone()).element();
                let entry = OutlineContent::Count(label, p);
                (Element::new(key, pert_ui::Container::new(item)), entry)
            }
            Choice(items) => {
                let initial = ChoiceId::new(value.to_string())?;
                let options = items
                    .into_iter()
                    .map(choice_option)
                    .collect::<Result<Vec<_>, _>>()?;
                let (p, mail) = editor.bind(
                    ui,
                    address,
                    ParameterSpec::choices(
                        label,
                        options,
                        ChoiceId::new(lfo_defaults.get(key).unwrap_or(&value).to_string())?,
                    )?,
                    initial,
                    move |v| Ok(edit(v.as_str().to_owned())),
                )?;
                deliveries.choices.push(mail);
                let item = OutlineContent::Choice(short_label, p.clone()).element();
                let entry = OutlineContent::Choice(label, p);
                (Element::new(key, pert_ui::Container::new(item)), entry)
            }
        };
        if layout == DialLayout::TwoPerRow && !dials.is_empty() {
            rows.push(KnobRow::<2>::new(std::mem::take(&mut dials)).key(format!("before-{key}")));
        }
        rows.push(help(item));
        tree.push((key.to_owned(), tree_entry(entry)));
    }
    if !dials.is_empty() {
        let row = match layout {
            DialLayout::TwoPerRow => KnobRow::<2>::new(dials).key("last-dials"),
            DialLayout::FourPerRow => KnobRow::<4>::new(dials).key("last-dials"),
        };
        rows.insert(dial_row_start, row);
    }
    registered_controls::append_missing(ui, &owner, node, variant, &mut rows, &mut tree, &editor)?;
    rows.push(Label::new(status.read_only()).key("field-diagnostic"));
    Ok(Some(ModulePanel {
        title,
        fields: tree,
        content: Column::new(rows).gap(2).key("content"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn mixer_card_and_tree_accept_exact_signed_input_gains()
    -> Result<(), Box<dyn std::error::Error>> {
        use synth_project_v2::authoring::operations::{GraphTarget, NodeDraft, ProjectOperation};
        let mut song = Song::open().map_err(app_error)?;
        let initial = song.core.snapshot();
        let graph = initial.document().data().instruments[0].patch.graph.id;
        let factory = NativeNodeFactory::Mixer(serde_json::from_value(serde_json::json!({
            "input_levels": [1.,1.,1.,1.,1.,1.,1.,1.], "master": 1.0, "mute": false, "limiter_enabled": false
        }))?);
        crate::example_project::apply(
            &mut song.core,
            ProjectOperation::AddNode {
                graph: GraphTarget::Existing(graph),
                draft: NodeDraft {
                    description: "Signed gain test".into(),
                    factory,
                },
            },
        )
        .map_err(app_error)?;
        let snapshot = song.core.snapshot();
        let node = snapshot
            .document()
            .dsp_graph(graph)
            .ok_or("missing graph")?
            .nodes
            .iter()
            .find(|n| n.description == "Signed gain test")
            .ok_or("missing mixer")?;
        let owner = Rc::new(RefCell::new(song));
        let mut ui = Runtime::new();
        ui.set_viewport(pert_ui::Viewport::new(640.0, 1000.0, 1.0)?)?;
        let mut deliveries = Deliveries::default();
        let panel = complete_panel(&mut ui, owner.clone(), node, "Mixer", None, &mut deliveries)
            .map_err(app_error)?
            .ok_or("missing panel")?;
        let tree = panel
            .fields
            .iter()
            .filter(|(key, _)| key.starts_with("input_"))
            .map(|(_, entry)| entry.element());
        let root =
            ui.mount_tree(Column::new([panel.content, Column::new(tree).key("tree")]).key("root"))?;
        pert_ui::testing::Driver::new(&mut ui).settle()?;
        for (parent, key, text) in [("content", "input_1", "-212.5"), ("tree", "input_8", "375")] {
            let field = ui
                .find(&root, &[parent, &format!("{key}-row"), key])?
                .ok_or("missing gain field")?;
            let mut driver = pert_ui::testing::Driver::new(&mut ui);
            driver.click(&field)?;
            driver.type_text(text)?;
            driver.key(pert_ui::KeyCode::Enter)?;
            driver.settle()?;
        }
        let edited = owner.borrow().core.snapshot();
        let mixer = edited
            .document()
            .dsp_graph(graph)
            .ok_or("missing graph")?
            .nodes
            .iter()
            .find(|n| n.id == node.id)
            .ok_or("missing edited mixer")?;
        let NodeDefinition::Mixer(config) = &mixer.definition else {
            return Err("wrong node type".into());
        };
        assert_eq!(
            config.input_levels.map(|g| g.as_gain().as_f32()),
            [-2.125, 1., 1., 1., 1., 1., 1., 3.75]
        );
        Ok(())
    }

    #[test]
    fn lfo_card_and_tree_follow_native_descriptions() -> Result<(), Box<dyn std::error::Error>> {
        let owner = Rc::new(RefCell::new(Song::open().map_err(app_error)?));
        let snapshot = owner.borrow().core.snapshot();
        let node = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .flat_map(|i| &i.patch.graph.nodes)
            .find(|n| matches!(n.definition, NodeDefinition::Lfo(_)))
            .ok_or("missing LFO")?;
        let parameters = editor_presentation(&node.definition)?
            .ok_or("missing LFO descriptions")?
            .parameters;
        let mut ui = Runtime::new();
        let mut deliveries = Deliveries::default();
        let panel = complete_panel(&mut ui, owner, node, "LFO", None, &mut deliveries)
            .map_err(app_error)?
            .ok_or("missing LFO panel")?;
        let card = ui.mount_tree(panel.content)?;
        let row = ui
            .find_descendant(&card, "dials-sync_division")?
            .ok_or("missing four-dial row")?;
        assert_eq!(ui.children(&row)?.len(), 4);
        for (key, caption) in [
            ("rate", "Rate"),
            ("depth", "Depth"),
            ("phase", "Phase"),
            ("sync_division", "Div"),
        ] {
            let help = ui
                .find_descendant(&row, &format!("{key}-help"))?
                .ok_or("missing dial")?;
            let label = ui
                .find_descendant(&help, "caption")?
                .ok_or("missing caption")?;
            assert_eq!(
                pert_ui::testing::Driver::new(&mut ui)
                    .semantics(&label)?
                    .name
                    .as_deref(),
                Some(caption)
            );
        }
        assert_eq!(parameters.len(), panel.fields.len());
        for (parameter, (key, entry)) in parameters.iter().zip(panel.fields) {
            assert_eq!(key, parameter.key);
            assert!(!parameter.description.trim().is_empty());
            let help = ui
                .find_descendant(&card, &format!("{key}-help"))?
                .ok_or("missing card help")?;
            assert!(ui.find(&help, &[&key])?.is_some());
            let OutlineContent::Described(description, entry) = entry else {
                return Err("missing tree help".into());
            };
            assert_eq!(
                description,
                format!(
                    "{} — {}\n{}",
                    parameter.label,
                    parameter.description,
                    crate::filter_controls::help(
                        native_domain("lfo", &native_path(key.as_str())).map_err(app_error)?
                    )
                )
            );
            if key == "rate" {
                assert!(description.contains("finite >0 Hz"));
                assert!(description.contains("Native range: [0, "));
            }
            assert!(matches!(
                (&parameter.hint, *entry),
                (PilotDial, OutlineContent::Expandable { .. })
                    | (Toggle, OutlineContent::Toggle(..))
                    | (Choice(_), OutlineContent::Choice(..))
                    | (Count, OutlineContent::Count(..))
            ));
        }
        Ok(())
    }

    #[test]
    fn stockholm_parameter_edits_preserve_sibling_fields() -> Result<(), Error> {
        let mut song = Song::open()?;
        let initial = song.core.snapshot();
        let mut kinds = BTreeSet::new();
        let mut count = 0;
        for instrument in &initial.document().data().instruments {
            for graph in [&instrument.patch.graph, &instrument.channel.inserts] {
                for node in &graph.nodes {
                    count += 1;
                    let original = serde_json::to_value(&node.definition)?;
                    let kind = original
                        .as_object()
                        .ok_or("missing node")?
                        .keys()
                        .next()
                        .ok_or("missing kind")?;
                    if !kinds.insert(kind.clone()) {
                        continue;
                    }
                    let mut expected = original.clone();
                    let mut covered = BTreeSet::new();
                    for field in fields(&node.definition)?.1 {
                        let key = field.key;
                        let current = field.value.to_string();
                        let encoded = match field.control {
                            Numeric => {
                                let domain = native_domain(kind, &native_path(key))?;
                                let spec = numeric_spec(
                                    domain,
                                    field.label,
                                    serde_json::from_value(field.value.clone())?,
                                    serde_json::from_value(field.value.clone())?,
                                )?;
                                serde_json::to_string(&if field.value.as_f64()
                                    == Some(f64::from(spec.minimum()))
                                {
                                    spec.maximum()
                                } else {
                                    spec.minimum()
                                })?
                            }
                            Toggle => {
                                (!field.value.as_bool().ok_or("missing boolean")?).to_string()
                            }
                            Count => if field.value.as_u64() == Some(1) {
                                "2"
                            } else {
                                "1"
                            }
                            .to_owned(),
                            Choice(items) => {
                                items
                                    .into_iter()
                                    .find(|o| o.encoded != current)
                                    .ok_or("missing second option")?
                                    .encoded
                            }
                        };
                        song.write(
                            &ScriptParameterAddress::Native {
                                node: node.id,
                                parameter: ParameterKey::try_from(key.to_owned())?,
                            },
                            EditValue::NativeField(FieldEdit {
                                key,
                                encoded: encoded.clone(),
                            }),
                        )?;
                        let value: serde_json::Value = serde_json::from_str(&encoded)?;
                        if let Some(input) = key.strip_prefix("input_") {
                            expected[kind]["input_levels"][input.parse::<usize>()? - 1] = value;
                            covered.insert("input_levels");
                        } else {
                            expected[kind][key] = value;
                            covered.insert(key);
                        }
                        let snapshot = song.core.snapshot();
                        let updated = &snapshot
                            .document()
                            .dsp_graph(graph.id)
                            .ok_or("missing graph")?
                            .nodes
                            .iter()
                            .find(|n| n.id == node.id)
                            .ok_or("missing node")?
                            .definition;
                        // Verify typed decoding and all siblings after every edit.
                        assert_eq!(
                            updated,
                            &serde_json::from_str::<NodeDefinition>(&expected.to_string())?,
                            "{kind}.{key}"
                        );
                    }
                    let specialized: &[&str] = match &node.definition {
                        NodeDefinition::Oscillator(_) => &["waveform", "frequency", "pulse_width"],
                        NodeDefinition::Envelope(_) => &["attack", "decay", "sustain", "release"],
                        NodeDefinition::Amplifier(_) => &["level", "pan", "cv_bipolar"],
                        NodeDefinition::StereoOutput(_) => {
                            &["level", "pan", "mute", "limiter_enabled", "dither"]
                        }
                        _ => &[],
                    };
                    covered.extend(specialized);
                    assert_eq!(
                        covered,
                        original[kind]
                            .as_object()
                            .ok_or("missing fields")?
                            .keys()
                            .map(String::as_str)
                            .collect(),
                        "{kind}"
                    );
                }
            }
        }
        assert_eq!((count, kinds.len()), (70, 16));
        Ok(())
    }
}
