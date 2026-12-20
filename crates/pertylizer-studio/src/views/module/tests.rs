mod coverage;
mod gallery;
mod sweep;

#[path = "../../../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod canonical_fixture;
#[path = "../../../../synth_project_v2/tests/support/sample_map_fixture.rs"]
mod sample_map_fixture;
use super::{
    binding::{Live, Target, bind},
    build::{Links, ModulePanel, panel},
    field::{self, Field, Kind},
    plan,
};
use crate::{
    document::Error,
    song::{Song, follow_node},
};
use pert_ui::{
    Density, Element, KeyCode, Runtime, SemanticValue, Viewport, prelude::*, testing::*,
};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use synth_engine_v2::validate::PortDirection;
use synth_project_v2::{
    authoring::{
        parameter_domains::{self, REGISTER},
        parameter_fields::ParameterOwner,
    },
    document::ProjectCandidate,
    graph::{GraphNode, NodeDefinition},
};

#[path = "../../../../synth_project_v2/tests/support/native_configurations.rs"]
mod native_configurations;

/// Every native node type with a valid configuration.
fn cases() -> Vec<(&'static str, Value)> {
    let mut cases = native_configurations::cases();
    cases.extend([
        ("oscillator", serde_json::to_value(synth_project_v2::authoring::presentation::oscillator_preset().unwrap()).unwrap()),
        ("amplifier", json!({"level":0.5,"pan":0.0,"cv_bipolar":false})),
        ("sampler", json!({"map":"1","pitch_tracking":true,"level":1.0,"play_mode":"Sustain","direction":"Forward","velocity_sensitivity":0.5,"fine_tune":0.0,"start_offset":0.0})),
        ("mod_matrix", json!({"grid_size":"Grid1x1","slots":(0..16).map(|position| json!({"position":position,"source":null,"destination":null,"amount":0,"enabled":false,"script":null})).collect::<Vec<_>>()})),
    ]);
    cases
}

fn definition(variant: &str, configuration: &Value) -> Result<NodeDefinition, Error> {
    Ok(serde_json::from_str(
        &json!({variant: configuration}).to_string(),
    )?)
}

/// A document holding one node of a type, free of cables.
fn document(variant: &str, configuration: &Value) -> Result<(Rc<RefCell<Song>>, GraphNode), Error> {
    let mut project = Song::fixture()?;
    let graph = &mut project["instruments"][0]["patch"]["graph"];
    graph["edges"] = json!([]);
    graph["nodes"][0]["definition"] = json!({variant: configuration});
    // Through text, since the native decoders refuse binary64 numbers.
    let candidate: ProjectCandidate = serde_json::from_str(&project.to_string())?;
    let song = Song::of(candidate)?;
    let node = song.core.snapshot().document().data().instruments[0]
        .patch
        .graph
        .nodes[0]
        .clone();
    Ok((Rc::new(RefCell::new(song)), node))
}

fn read_back(song: &Rc<RefCell<Song>>, node: &GraphNode, path: &str) -> Result<Value, Error> {
    Ok(song.borrow().read_field(node.id, path)?["native_value"].clone())
}

struct Mounted {
    ui: Runtime,
    root: WidgetId,
    _live: Live,
}

/// Mounts a card with its tree rows, as a patch and its browser would.
fn mount(song: &Rc<RefCell<Song>>, node: &GraphNode) -> Result<Mounted, Error> {
    let mut ui = Runtime::new();
    ui.set_viewport(Viewport::new(1000., 4000., 1.)?)?;
    let mut live = Live::default();
    let ModulePanel {
        content, fields, ..
    } = panel(
        &mut ui,
        song,
        node,
        "Module",
        Links::default(),
        None,
        &mut live,
    )?;
    let rows = fields
        .iter()
        .map(|(key, entry)| Container::new(entry.element()).key(key.replace('/', "-")));
    let root = ui.mount_tree(
        Row::new([content, Column::new(rows.collect::<Vec<_>>()).key("tree")]).key("root"),
    )?;
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    Ok(Mounted {
        ui,
        root,
        _live: live,
    })
}

impl Mounted {
    /// The part of a field's control on one side, `content` or `tree`.
    fn part(&self, side: &str, field: &str, part: &str) -> Result<WidgetId, Error> {
        let side_id = self.ui.find_descendant(&self.root, side)?.ok_or("side")?;
        let row = self
            .ui
            .find_descendant(&side_id, field)?
            .ok_or_else(|| format!("{side} {field}"))?;
        self.ui
            .find_descendant(&row, part)?
            .ok_or_else(|| format!("{side} {field} {part}").into())
    }
    fn enter(&mut self, side: &str, field: &str, text: &str) -> Result<(), Error> {
        let value = self.part(side, field, "value")?;
        self.enter_value(&value, text)
    }
    fn enter_value(&mut self, value: &WidgetId, text: &str) -> Result<(), Error> {
        self.ui
            .text_command(value, pert_ui::TextCommand::BeginEdit)?;
        let mut driver = Driver::new(&mut self.ui);
        driver.settle().map_err(|e| e.to_string())?;
        driver.type_text(text).map_err(|e| e.to_string())?;
        driver.key(KeyCode::Enter).map_err(|e| e.to_string())?;
        driver.settle().map_err(|e| e.to_string())?;
        Ok(())
    }
    fn text(&mut self, side: &str, field: &str) -> Result<Option<SemanticValue>, Error> {
        let value = self.part(side, field, "value")?;
        Ok(Driver::new(&mut self.ui)
            .semantics(&value)
            .map_err(|e| e.to_string())?
            .value)
    }
}

fn fields(variant: &str, configuration: &Value) -> Result<Vec<Field>, Error> {
    field::read(ParameterOwner::Native(&definition(variant, configuration)?))
}

fn configuration(variant: &str) -> Result<Value, Error> {
    Ok(cases()
        .into_iter()
        .find(|(v, _)| *v == variant)
        .ok_or("type")?
        .1)
}

#[test]
fn every_registered_field_has_one_place_on_its_card() -> Result<(), Error> {
    let mut covered = 0;
    for (variant, configuration) in cases() {
        let fields = fields(variant, &configuration)?;
        let paths: BTreeSet<_> = fields.iter().map(|f| f.path.as_str()).collect();
        let expected: BTreeSet<_> = parameter_domains::fields(variant).map(|d| d.path).collect();
        assert_eq!(paths, expected, "{variant}");
        let plan = plan::plan(&fields);
        let tables = plan
            .sections
            .iter()
            .flat_map(|section| &section.tables)
            .flat_map(|t| t.rows.iter().flatten().flatten());
        let mut placed: Vec<usize> = plan
            .sections
            .iter()
            .flat_map(|s| [&s.choices, &s.numbers, &s.switches, &s.references])
            .flatten()
            .chain(tables)
            .copied()
            .collect();
        placed.sort_unstable();
        assert_eq!(placed, (0..fields.len()).collect::<Vec<_>>(), "{variant}");
        covered += fields.len();
    }
    assert_eq!(covered, REGISTER.len());
    Ok(())
}

/// The register decides the control. Only references are typed as tokens.
#[test]
fn controls_follow_the_registers_types_travel_and_defaults() -> Result<(), Error> {
    for (variant, configuration) in cases() {
        for field in fields(variant, &configuration)? {
            let domain = parameter_domains::field(variant, &field.path).ok_or("domain")?;
            let at = format!("{variant}{}", field.path);
            match &field.kind {
                Kind::Dial(travel) => {
                    let low = domain.to_native(domain.minimum.ok_or("low")? as f64) as f32;
                    assert_eq!(travel.minimum, low, "{at}");
                }
                Kind::Step { minimum, maximum } => assert_eq!(
                    (Some(*minimum), Some(*maximum)),
                    (domain.minimum, domain.maximum),
                    "{at}"
                ),
                Kind::Switch => assert_eq!(domain.authored_type, "bool", "{at}"),
                Kind::Choice { options, .. } => assert!(options.len() > 1, "{at}"),
                Kind::Reference => assert_eq!(domain.minimum, None, "{at}"),
            }
            match domain.default_value {
                Some(token) => {
                    assert_eq!(field.reset, serde_json::from_str::<Value>(token)?, "{at}")
                }
                None => assert_eq!(at, "sampler/map"),
            }
            for text in [&field.label, &field.caption] {
                assert!(!text.contains('_'), "{at}: {text}");
                assert!(text.starts_with(|c: char| c.is_uppercase()), "{at}: {text}");
            }
            assert!(!field.readout.unit.contains("native"), "{at}");
        }
    }
    Ok(())
}

#[test]
fn fields_keep_their_declared_or_authored_order() -> Result<(), Error> {
    for (variant, expected) in [
        (
            "envelope",
            &["/attack", "/decay", "/sustain", "/release"][..],
        ),
        ("filter", &["/model", "/mode", "/cutoff", "/resonance"][..]),
        (
            "mseg",
            &[
                "/segments/0/time",
                "/segments/0/level",
                "/segments/0/curve",
                "/segments/1/time",
            ][..],
        ),
    ] {
        let fields = fields(variant, &configuration(variant)?)?;
        let paths: Vec<_> = fields.iter().map(|f| f.path.as_str()).collect();
        let found: Vec<_> = paths
            .iter()
            .filter(|p| expected.contains(p))
            .copied()
            .collect();
        let mut sorted_expected = expected.to_vec();
        if variant == "mseg" {
            // Columns follow the register within a row; rows stay together.
            let row = |p: &str| p.split('/').nth(2).map(str::to_owned);
            assert!(found.windows(2).all(|w| row(w[0]) <= row(w[1])));
            continue;
        }
        sorted_expected.truncate(found.len());
        assert_eq!(found, sorted_expected, "{variant}");
    }
    Ok(())
}

/// Each kind of control writes the document, and its twin in the tree follows.
#[test]
fn cards_edit_the_document_and_the_tree_follows() -> Result<(), Error> {
    let mut edited = BTreeSet::new();
    for (variant, configuration) in cases() {
        if variant == "sampler" {
            continue;
        }
        let (song, node) = document(variant, &configuration)?;
        let described = field::read(ParameterOwner::Native(&node.definition))?;
        let mut mounted = mount(&song, &node)?;
        let before = song.borrow().parameters(node.id)?;
        let mut changed = Vec::new();
        let plan = plan::plan(&described);
        let closed: Vec<_> = plan
            .sections
            .iter()
            .filter(|section| !section.open())
            .map(|section| section.place)
            .collect();
        // A field an editor draws is edited there; its tree row still is a field.
        let editors = super::editor::registered(variant);
        let drawn = |key: &str| !editors.iter().any(|editor| (editor.hides)(key));
        for field in described
            .iter()
            .filter(|f| f.cell().is_none() && !closed.contains(&f.place) && drawn(f.key()))
        {
            let key = field.key();
            let kind = match &field.kind {
                Kind::Dial(travel) if !edited.contains(&(variant, 0)) => {
                    let end = if field.value.as_f64() == Some(f64::from(travel.minimum)) {
                        travel.maximum
                    } else {
                        travel.minimum
                    };
                    let text = field.readout.exact(end);
                    mounted.enter("content", key, &text)?;
                    assert_eq!(
                        mounted.text("tree", key)?,
                        Some(SemanticValue::Text(text)),
                        "{variant} {key}"
                    );
                    0
                }
                Kind::Step { minimum, maximum } if !edited.contains(&(variant, 1)) => {
                    let end = if field.value.as_i64() == Some(*minimum) {
                        maximum
                    } else {
                        minimum
                    };
                    mounted.enter("content", key, &end.to_string())?;
                    assert_eq!(
                        mounted.text("tree", key)?,
                        Some(SemanticValue::Text(end.to_string())),
                        "{variant} {key}"
                    );
                    1
                }
                Kind::Switch if !edited.contains(&(variant, 2)) => {
                    let toggle = mounted.part("content", key, "toggle")?;
                    Driver::new(&mut mounted.ui)
                        .click(&toggle)
                        .map_err(|e| e.to_string())?;
                    Driver::new(&mut mounted.ui)
                        .settle()
                        .map_err(|e| e.to_string())?;
                    2
                }
                _ => continue,
            };
            edited.insert((variant, kind));
            changed.push(field.path.clone());
            assert_ne!(
                read_back(&song, &node, &field.path)?,
                field.value,
                "{variant} {key}"
            );
        }
        // Every untouched sibling keeps its value.
        let after = song.borrow().parameters(node.id)?;
        for (old, new) in before
            .as_array()
            .into_iter()
            .flatten()
            .zip(after.as_array().into_iter().flatten())
        {
            if !changed.iter().any(|path| new["path"] == path.as_str()) {
                assert_eq!(
                    old["native_value"], new["native_value"],
                    "{variant} {}",
                    new["path"]
                );
            }
        }
    }
    let variants = |kind| edited.iter().filter(|(_, k)| *k == kind).count();
    assert!(
        variants(0) > 60 && variants(1) >= 8 && variants(2) >= 15,
        "{} {} {}",
        variants(0),
        variants(1),
        variants(2)
    );
    Ok(())
}

#[test]
fn reset_restores_the_registered_default_whatever_the_card_opened_with() -> Result<(), Error> {
    let mut configuration = configuration("compressor")?;
    configuration["ratio"] = json!(17.5);
    let (song, node) = document("compressor", &configuration)?;
    let default = parameter_domains::field("compressor", "/ratio")
        .and_then(|d| d.default_value)
        .ok_or("default")?;
    let mut mounted = mount(&song, &node)?;
    let knob = mounted.part("content", "ratio", "knob")?;
    mounted.ui.focus(&knob)?;
    Driver::new(&mut mounted.ui)
        .key(KeyCode::Backspace)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        read_back(&song, &node, "/ratio")?,
        serde_json::from_str::<Value>(default)?
    );
    // The picker offers what differs from its default and names both values.
    let offered = super::build::resettable(&definition("compressor", &configuration)?)?;
    let ratio = offered.iter().find(|f| f.key == "ratio").ok_or("ratio")?;
    assert_eq!(ratio.detail, "17.5:1 → 4:1");
    Ok(())
}

#[test]
fn integers_keep_their_travel_and_every_digit() -> Result<(), Error> {
    let (song, node) = document("random_gates", &configuration("random_gates")?)?;
    let mut mounted = mount(&song, &node)?;
    for (side, token) in [
        ("content", "16777216"),
        ("tree", "16777217"),
        ("content", "4294967295"),
    ] {
        mounted.enter(side, "seed", token)?;
        assert_eq!(
            read_back(&song, &node, "/seed")?.as_u64(),
            Some(token.parse()?)
        );
    }
    // Unison's preferred travel is 1–7, a short count on a stepped dial.
    // Arrows stay inside it and typing may leave it.
    let mut configuration = configuration("oscillator")?;
    configuration["unison_voices"] = json!(7);
    let (song, node) = document("oscillator", &configuration)?;
    let mut mounted = mount(&song, &node)?;
    let knob = mounted.part("content", "unison_voices", "knob")?;
    mounted.ui.focus(&knob)?;
    let mut driver = Driver::new(&mut mounted.ui);
    driver.key(KeyCode::ArrowUp).map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/unison_voices")?, 7);
    Driver::new(&mut mounted.ui)
        .key(KeyCode::ArrowDown)
        .map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/unison_voices")?, 6);
    // A drag visits whole values only, and Backspace restores the default.
    let bounds = mounted.ui.bounds(&knob)?.ok_or("knob bounds")?;
    let centre = bounds.center();
    pointer(
        &mut mounted.ui,
        centre,
        PointerKind::Press(PointerButton::Primary),
    )?;
    let mut seen = BTreeSet::new();
    for step in 1..=12 {
        let at = centre.offset(0., 6.0 * step as f32)?;
        pointer(&mut mounted.ui, at, PointerKind::Move)?;
        let Some(SemanticValue::Text(shown)) = mounted.text("content", "unison_voices")? else {
            return Err("unison readout".into());
        };
        seen.insert(shown.parse::<i64>()?);
    }
    let end = centre.offset(0., 72.0)?;
    pointer(
        &mut mounted.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert!(
        seen.len() > 1 && seen.iter().all(|v| (1..=7).contains(v)),
        "{seen:?}"
    );
    let dragged = read_back(&song, &node, "/unison_voices")?;
    assert!(dragged.is_i64() && dragged.as_i64() < Some(6), "{dragged}");
    mounted.ui.focus(&knob)?;
    let mut driver = Driver::new(&mut mounted.ui);
    driver.key(KeyCode::ArrowUp).map_err(|e| e.to_string())?;
    driver.key(KeyCode::ArrowUp).map_err(|e| e.to_string())?;
    let moved = read_back(&song, &node, "/unison_voices")?;
    Driver::new(&mut mounted.ui)
        .key(KeyCode::Backspace)
        .map_err(|e| e.to_string())?;
    let default = super::field::read(ParameterOwner::Native(&definition(
        "oscillator",
        &configuration,
    )?))?
    .into_iter()
    .find(|field| field.path == "/unison_voices")
    .ok_or("unison field")?
    .reset;
    assert_ne!(moved, default);
    assert_eq!(read_back(&song, &node, "/unison_voices")?, default);
    mounted.enter("content", "unison_voices", "12")?;
    assert_eq!(read_back(&song, &node, "/unison_voices")?, 12);
    // Reopened with a value beyond the declared travel, it is still a dial.
    let mut configuration = configuration.clone();
    configuration["unison_voices"] = json!(200);
    let (song, node) = document("oscillator", &configuration)?;
    let mounted = mount(&song, &node)?;
    mounted.part("content", "unison_voices", "knob")?;
    Ok(())
}

#[test]
fn typed_numbers_are_kept_exactly_and_invalid_ones_refused() -> Result<(), Error> {
    let (song, node) = document("envelope", &configuration("envelope")?)?;
    let mut mounted = mount(&song, &node)?;
    mounted.enter("tree", "attack", "1.2345678e30")?;
    for side in ["content", "tree"] {
        assert_eq!(
            mounted.text(side, "attack")?,
            Some(SemanticValue::Text("1.2345678e30".into()))
        );
    }
    let kept = read_back(&song, &node, "/attack")?;
    for invalid in ["-1", "1e100", "abc"] {
        mounted.enter("content", "attack", invalid)?;
        let value = mounted.part("content", "attack", "value")?;
        let mut driver = Driver::new(&mut mounted.ui);
        assert!(
            driver.semantics(&value).map_err(|e| e.to_string())?.invalid,
            "{invalid:?}"
        );
        driver.key(KeyCode::Escape).map_err(|e| e.to_string())?;
        assert_eq!(read_back(&song, &node, "/attack")?, kept);
    }
    let (song, node) = document("mixer", &configuration("mixer")?)?;
    let mut mounted = mount(&song, &node)?;
    mounted.enter("tree", "input_levels-0", "-212.5")?;
    mounted.enter("tree", "input_levels-7", "375")?;
    assert_eq!(read_back(&song, &node, "/input_levels/0")?, -2.125);
    assert_eq!(read_back(&song, &node, "/input_levels/7")?, 3.75);
    Ok(())
}

/// A normalized selector has a list of settings and exact entry on one field.
#[test]
fn two_controls_on_one_field_stay_together() -> Result<(), Error> {
    let (song, node) = document("vocoder", &configuration("vocoder")?)?;
    let mut mounted = mount(&song, &node)?;
    mounted.enter("tree", "order", "100")?;
    assert_eq!(read_back(&song, &node, "/order")?, 1.0);
    let anchor = mounted.part("content", "order", "select")?;
    let shown = Driver::new(&mut mounted.ui)
        .semantics(&anchor)
        .map_err(|e| e.to_string())?
        .value;
    assert!(
        matches!(&shown, Some(SemanticValue::Choice { label: Some(label), .. }) if label == "32"),
        "{shown:?}"
    );
    // A value between the settings is shown as itself.
    mounted.enter("tree", "order", "51.25")?;
    assert_eq!(read_back(&song, &node, "/order")?, 0.5125);
    let shown = Driver::new(&mut mounted.ui)
        .semantics(&anchor)
        .map_err(|e| e.to_string())?
        .value;
    assert!(
        matches!(&shown, Some(SemanticValue::Choice { label: Some(label), .. }) if label == "0.5125"),
        "{shown:?}"
    );
    // Values the field has left do not pile up. A switch holds the value
    // shown and the one arriving, so one left value may linger.
    let offered = |mounted: &mut Mounted| -> Result<usize, Error> {
        match Driver::new(&mut mounted.ui)
            .semantics(&anchor)
            .map_err(|e| e.to_string())?
            .value
        {
            Some(SemanticValue::Choice { count, .. }) => Ok(count),
            other => Err(format!("{other:?}").into()),
        }
    };
    let count = offered(&mut mounted)?;
    for typed in ["60.5", "70.25", "80.75"] {
        mounted.enter("tree", "order", typed)?;
        assert!(offered(&mut mounted)? <= count + 1, "{typed}");
    }
    Ok(())
}

#[test]
fn controls_follow_edits_made_elsewhere_without_being_rebuilt() -> Result<(), Error> {
    let (song, node) = document("lfo", &configuration("lfo")?)?;
    let mut mounted = mount(&song, &node)?;
    let value = mounted.part("content", "rate", "value")?;
    let expected = song.borrow().core.snapshot().revision().expected();
    song.borrow_mut()
        .write_field_json(expected, node.id, "/rate", "128.0")?;
    follow_node(&song, node.id)?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.part("content", "rate", "value")?, value);
    for side in ["content", "tree"] {
        assert_eq!(
            mounted.text(side, "rate")?,
            Some(SemanticValue::Text("128".into()))
        );
    }
    Ok(())
}

#[test]
fn a_refused_proposal_keeps_the_value_and_reports_why() -> Result<(), Error> {
    let (song, node) = document("filter", &configuration("filter")?)?;
    let mut ui = Runtime::new();
    ui.set_viewport(Viewport::new(200., 60., 1.)?)?;
    let status = ui.signal(String::new());
    let target = Target {
        owner: song.clone(),
        node: node.id,
        path: "/cutoff".into(),
        status: status.clone(),
    };
    let initial: f32 = serde_json::from_value(read_back(&song, &node, "/cutoff")?)?;
    // A deliberately wider control reaches the document's own refusal.
    let spec = pert_ui::parameter::ParameterSpec::new("Cutoff", -10.0, 20000.0, 1000.0)?;
    let mut live = Live::default();
    let bound = bind(&mut ui, &target, "", spec, initial, &mut live)?;
    let field = ui.mount_tree(Element::new(
        "knob",
        pert_ui_extras::Knob::new(bound.parameter.clone()),
    ))?;
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    for (proposal, expected, refused) in [(-1.0, initial, true), (505.0, 505.0, false)] {
        let revision = bound.parameter.snapshot().get()?.revision;
        let edit = ui.try_event(&field, |cx| bound.parameter.begin_edit(cx, revision))??;
        let _submission = edit.commit(proposal)?;
        drop(edit);
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        assert_eq!(bound.parameter.snapshot().get()?.base, expected);
        assert_eq!(
            read_back(&song, &node, "/cutoff")?.as_f64(),
            Some(f64::from(expected))
        );
        assert_eq!(!status.get()?.is_empty(), refused);
    }
    Ok(())
}

/// A card's cells share one width, never narrower than the cell, and nothing
/// on a card reaches past its edge. A card that other content widens shares
/// the width between its columns.
#[test]
fn cards_line_up_and_contain_their_controls() -> Result<(), Error> {
    fn visit(
        ui: &Runtime,
        id: &WidgetId,
        right: f32,
        widths: &mut BTreeSet<i32>,
    ) -> Result<(), Error> {
        for child in ui.children(id)? {
            let Some(bounds) = ui.bounds(&child)? else {
                continue;
            };
            let key = ui.key(&child)?;
            assert!(bounds.x() + bounds.width() <= right + 0.01, "{key}");
            if ui.key(id)? == "numbers" {
                widths.insert(bounds.width().round() as i32);
            }
            if ["fields", "numbers", "choices", "switches"].contains(&key)
                || key.starts_with("group-")
            {
                visit(ui, &child, right, widths)?;
            }
        }
        Ok(())
    }
    let mut narrowest = BTreeSet::new();
    for (variant, configuration) in cases() {
        if variant == "sampler" {
            continue;
        }
        let (song, node) = document(variant, &configuration)?;
        let Mounted { ui, root, _live } = mount(&song, &node)?;
        let content = ui.find_descendant(&root, "content")?.ok_or("content")?;
        let edge = ui.bounds(&content)?.ok_or("content bounds")?;
        let mut widths = BTreeSet::new();
        visit(&ui, &content, edge.x() + edge.width(), &mut widths)?;
        assert!(widths.len() <= 1, "{variant} {widths:?}");
        narrowest.extend(widths);
    }
    // Every card's cells are the theme's cell width, or wider.
    let ui = Runtime::new();
    let theme = ui.theme();
    let diameter = theme
        .metrics(theme.density()?)?
        .metric(MetricRole::ControlHeight)
        + 8.0;
    assert!(diameter >= crate::components::dial_diameter(theme.density()?));
    let cell = (diameter + 46.0).round() as i32;
    assert!(
        narrowest.iter().all(|width| *width >= cell),
        "{narrowest:?}"
    );
    assert!(narrowest.contains(&cell), "{narrowest:?}");
    Ok(())
}

/// Every grid of a card keeps the card's columns one cell wide, whether or not
/// it shows a dial, and the floor follows a density change without a rebuild.
#[test]
fn every_grid_keeps_dial_wide_columns_through_a_density_change() -> Result<(), Error> {
    fn grids(ui: &Runtime, id: &WidgetId, found: &mut Vec<(String, f32)>) -> Result<(), Error> {
        for child in ui.children(id)? {
            let key = ui.key(&child)?;
            if ["choices", "numbers", "switches"].contains(&key) {
                // A grid in a closed section is hidden and has no bounds.
                if let Some(bounds) = ui.bounds(&child)? {
                    found.push((key.to_owned(), bounds.width()));
                }
            } else {
                grids(ui, &child, found)?;
            }
        }
        Ok(())
    }
    let cell = |ui: &Runtime| -> Result<f32, Error> {
        let theme = ui.theme();
        let width = theme
            .metrics(theme.density()?)?
            .metric(MetricRole::ControlHeight)
            + 8.0
            + 46.0;
        assert!(width >= crate::components::dial_diameter(theme.density()?) + 46.);
        Ok(width)
    };
    let mut dial_free = Vec::new();
    for (variant, configuration) in cases() {
        if variant == "sampler" {
            continue;
        }
        let (song, node) = document(variant, &configuration)?;
        let plan = plan::plan(&field::read(ParameterOwner::Native(&node.definition))?);
        let columns = plan.columns;
        let has_grid = plan.sections.iter().any(|section| {
            !(section.choices.is_empty()
                && section.numbers.is_empty()
                && section.switches.is_empty())
        });
        let Mounted {
            mut ui,
            root,
            _live,
        } = mount(&song, &node)?;
        let content = ui.find_descendant(&root, "content")?.ok_or("content")?;
        // Per density: the floor and the narrowest grid observed.
        let mut seen = Vec::new();
        let mut dials = false;
        for density in [Density::Standard, Density::Comfortable, Density::Compact] {
            ui.theme().set_density(density)?;
            Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
            let floor = columns as f32 * cell(&ui)?;
            let mut found = Vec::new();
            grids(&ui, &content, &mut found)?;
            // A closed section takes no width, so the floor must come from a
            // grid that stays visible.
            assert!(!found.is_empty() || !has_grid, "{variant} shows no grid");
            let Some(narrowest) = found.iter().map(|(_, width)| *width).reduce(f32::min) else {
                break;
            };
            assert!(
                narrowest >= floor - 0.01,
                "{variant} {density:?} {narrowest} < {floor}"
            );
            dials |= found.iter().any(|(key, _)| key == "numbers");
            seen.push((floor, narrowest));
        }
        // A card at its floor follows the density both ways, observed. A card
        // that other content widens may stay wider than its floor.
        if seen.len() == 3 && (seen[0].1 - seen[0].0).abs() < 0.5 {
            assert!(
                seen[1].0 > seen[0].0 && seen[2].0 < seen[0].0,
                "{variant} {seen:?}"
            );
            for (floor, narrowest) in &seen {
                assert!((narrowest - floor).abs() < 0.5, "{variant} {seen:?}");
            }
            if !dials {
                dial_free.push(variant);
            }
        }
    }
    // Cards that show no dial hold the floor by themselves.
    assert!(dial_free.contains(&"mod_matrix"), "{dial_free:?}");
    Ok(())
}

/// A caption that does not fit is cut, so every authored one must fit its cell.
#[test]
fn captions_fit_their_cells() -> Result<(), Error> {
    let mut cut = Vec::new();
    let mut measured = 0;
    for (variant, configuration) in cases() {
        if variant == "sampler" {
            continue;
        }
        let (song, node) = document(variant, &configuration)?;
        let described = field::read(ParameterOwner::Native(&node.definition))?;
        let mut mounted = mount(&song, &node)?;
        let content = mounted
            .ui
            .find_descendant(&mounted.root, "content")?
            .ok_or("content")?;
        for section in mounted.ui.children(&content)? {
            // Only a folding group reports semantics of its own.
            let folded = Driver::new(&mut mounted.ui)
                .semantics(&section)
                .is_ok_and(|semantics| semantics.expanded == Some(false));
            if folded {
                mounted.ui.focus(&section)?;
                let mut driver = Driver::new(&mut mounted.ui);
                driver.key(KeyCode::Enter).map_err(|e| e.to_string())?;
                driver.settle().map_err(|e| e.to_string())?;
            }
        }
        for field in described {
            let key = field.key().replace('/', "-");
            let Some(cell) = mounted.ui.find_descendant(&content, &key)? else {
                continue;
            };
            let Some(caption) = mounted.ui.find_descendant(&cell, "caption")? else {
                continue;
            };
            let (Some(cell), Some(shown)) =
                (mounted.ui.bounds(&cell)?, mounted.ui.bounds(&caption)?)
            else {
                continue;
            };
            measured += 1;
            // A caption given the whole cell is one that wanted more.
            if shown.width() >= cell.width() - 2.01 {
                cut.push(format!("{variant} {}", field.caption));
            }
        }
    }
    assert!(cut.is_empty(), "{cut:?}");
    // Every dial and stepper outside the tables was looked at.
    assert!(measured > 290, "{measured}");
    Ok(())
}

/// Advanced groups fold away until they hold something other than defaults.
#[test]
fn advanced_groups_open_when_they_hold_a_change() -> Result<(), Error> {
    let defaults = configuration("oscillator")?;
    let mut detuned = defaults.clone();
    detuned["unison_voices"] = json!(3);
    for (configuration, open) in [(defaults, false), (detuned, true)] {
        let (song, node) = document("oscillator", &configuration)?;
        let mut mounted = mount(&song, &node)?;
        let content = mounted
            .ui
            .find_descendant(&mounted.root, "content")?
            .ok_or("content")?;
        for (group, expected) in [("group-1", open), ("group-2", false)] {
            let section = mounted.ui.find(&content, &[group])?.ok_or(group)?;
            let shown = Driver::new(&mut mounted.ui)
                .semantics(&section)
                .map_err(|e| e.to_string())?;
            assert_eq!(shown.expanded, Some(expected), "{group}");
        }
    }
    Ok(())
}

#[test]
fn long_tables_start_closed() -> Result<(), Error> {
    for (variant, title, open) in [
        ("mseg", "table-segments", false),
        ("sid_oscillator", "table-steps", false),
        ("mod_matrix", "table-slots", false),
    ] {
        let (song, node) = document(variant, &configuration(variant)?)?;
        let mounted = mount(&song, &node)?;
        let table = mounted
            .ui
            .find_descendant(&mounted.root, title)?
            .ok_or(title)?;
        let shown = Driver::new(&mut { mounted.ui })
            .semantics(&table)
            .map_err(|e| e.to_string())?;
        assert_eq!(shown.expanded, Some(open), "{variant}");
    }
    Ok(())
}

#[test]
fn readouts_are_short_and_typed_text_keeps_its_unit() -> Result<(), Error> {
    for (variant, path, native, shown, typed, token) in [
        ("envelope", "/time_scale", 1.0, "1 ×", "2.5", 2.5),
        ("eq", "/mid_q", 2.5, "2.5 Q", "0.7", 0.7),
        ("chaotic_osc", "/rate", 1.0, "1 Hz", "0.25", 0.25),
        ("amplifier", "/level", 0.8, "80%", "50", 0.5),
        ("filter", "/cutoff", 224.07744, "224.1 Hz", "1000", 1000.0),
    ] {
        let fields = fields(variant, &configuration(variant)?)?;
        let field = fields.iter().find(|f| f.path == path).ok_or(path)?;
        let readout = &field.readout;
        assert_eq!(
            readout.with_unit(&readout.compact(native)),
            shown,
            "{variant}{path}"
        );
        let encoded = readout.native_token(typed).ok_or("token")?;
        assert_eq!(
            serde_json::from_str::<f32>(&encoded)?,
            token,
            "{variant}{path}"
        );
    }
    Ok(())
}

#[test]
fn authored_text_reaches_the_card_the_tree_and_the_dropdown() -> Result<(), Error> {
    use synth_project_v2::authoring::presentation;
    for (variant, configuration) in cases() {
        let module = presentation::module(variant).ok_or("presentation")?;
        for field in fields(variant, &configuration)? {
            let placed = module.field(&field.path).ok_or("text")?;
            assert!(
                field.label.starts_with(placed.text.label),
                "{variant}{}",
                field.path
            );
            assert_eq!(field.caption, placed.text.caption);
            assert!(
                field.help.contains(placed.text.description),
                "{variant}{}",
                field.path
            );
            assert_eq!(field.place.title, module.groups[placed.group].title);
        }
    }
    let (song, node) = document("lfo", &configuration("lfo")?)?;
    let mut mounted = mount(&song, &node)?;
    let cycle = mounted
        .ui
        .find_descendant(&mounted.root, "cycle-source")?
        .ok_or("cycle")?;
    let toggle = mounted.part("content", "tempo_sync", "toggle")?;
    let rate = read_back(&song, &node, "/rate")?;
    let division = read_back(&song, &node, "/sync_division")?;
    for _ in 0..2 {
        let synced = read_back(&song, &node, "/tempo_sync")?
            .as_bool()
            .ok_or("tempo sync")?;
        let expected = if synced {
            "Authored cycle: Div"
        } else {
            "Authored cycle: Rate"
        };
        let mut driver = Driver::new(&mut mounted.ui);
        assert_eq!(
            driver
                .semantics(&cycle)
                .map_err(|e| e.to_string())?
                .name
                .as_deref(),
            Some(expected)
        );
        driver.click(&toggle).map_err(|e| e.to_string())?;
        driver.settle().map_err(|e| e.to_string())?;
        assert_eq!(read_back(&song, &node, "/tempo_sync")?, !synced);
        assert_eq!(read_back(&song, &node, "/rate")?, rate);
        assert_eq!(read_back(&song, &node, "/sync_division")?, division);
    }
    Ok(())
}

#[test]
fn dragging_a_dial_commits_and_escape_abandons_a_draft() -> Result<(), Error> {
    let (song, node) = document("filter", &configuration("filter")?)?;
    let mut mounted = mount(&song, &node)?;
    let before = read_back(&song, &node, "/cutoff")?;
    let knob = mounted.part("content", "cutoff", "knob")?;
    let bounds = mounted.ui.bounds(&knob)?.ok_or("knob bounds")?;
    let start = bounds.center();
    let end = start.offset(0., -12.)?;
    Driver::new(&mut mounted.ui)
        .drag(start, end)
        .map_err(|e| e.to_string())?;
    let dragged = read_back(&song, &node, "/cutoff")?;
    assert!(dragged.as_f64() > before.as_f64(), "{before} {dragged}");
    let value = mounted.part("tree", "cutoff", "value")?;
    mounted
        .ui
        .text_command(&value, pert_ui::TextCommand::BeginEdit)?;
    let mut driver = Driver::new(&mut mounted.ui);
    driver.settle().map_err(|e| e.to_string())?;
    driver.type_text("1777").map_err(|e| e.to_string())?;
    driver.key(KeyCode::Escape).map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/cutoff")?, dragged);
    // Beyond the dial's travel the typed value is kept, not clamped.
    mounted.enter("tree", "cutoff", "10")?;
    assert_eq!(read_back(&song, &node, "/cutoff")?, 10.0);
    assert_eq!(
        mounted.text("content", "cutoff")?,
        Some(SemanticValue::Text("10".into()))
    );
    mounted.enter("content", "cutoff", "-1")?;
    Driver::new(&mut mounted.ui)
        .key(KeyCode::Escape)
        .map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/cutoff")?, 10.0);
    mounted.enter("tree", "cutoff", "50000")?;
    assert_eq!(read_back(&song, &node, "/cutoff")?, 50000.0);
    Ok(())
}

#[test]
fn a_table_opens_and_edits_its_rows() -> Result<(), Error> {
    let (song, node) = document("mseg", &configuration("mseg")?)?;
    let mut mounted = mount(&song, &node)?;
    let table = mounted
        .ui
        .find_descendant(&mounted.root, "table-segments")?
        .ok_or("table")?;
    mounted.ui.focus(&table)?;
    let mut driver = Driver::new(&mut mounted.ui);
    driver.key(KeyCode::Enter).map_err(|e| e.to_string())?;
    driver.settle().map_err(|e| e.to_string())?;
    mounted.enter("content", "segments-3-level", "41.5")?;
    assert_eq!(read_back(&song, &node, "/segments/3/level")?, 0.415);
    assert_eq!(
        mounted.text("tree", "segments-3-level")?,
        Some(SemanticValue::Text("41.5".into()))
    );
    // The first row is segment 0, as the loop and sustain fields count.
    let first = mounted
        .ui
        .find_descendant(&table, "row-0")?
        .ok_or("row number")?;
    assert_eq!(
        Driver::new(&mut mounted.ui)
            .semantics(&first)
            .map_err(|e| e.to_string())?
            .name
            .as_deref(),
        Some("0")
    );
    Ok(())
}

/// A Script declaration may fix its value with an empty range and leave its
/// label blank. Each parameter is its own control: the number in its address
/// is an identity, not a row.
#[test]
fn unusual_script_declarations_mount_as_separate_controls() -> Result<(), Error> {
    use crate::script_tests::{DEPTH, OFFSET, Project, key};
    let text = format!(
        "{DEPTH}\n{OFFSET}\nparam fixed = 1 [1, 1] \"  \"\nsrc cut = flt-1.cutoff\nout1 = cut * depth + offset + fixed"
    );
    let project = Project::with(text)?;
    let script = project.script(project.script)?;
    let id = |name: &str| -> Result<u16, Error> {
        Ok(script
            .parameters()
            .get(&key(name)?)
            .ok_or("parameter")?
            .as_u16())
    };
    let node = GraphNode {
        id: project.script,
        description: "YAMS Script".into(),
        definition: project.definition(project.script)?,
    };
    let fields: Vec<_> = field::read(ParameterOwner::Script {
        definition: &script,
        hosted: false,
    })?;
    assert!(fields.iter().all(|field| field.cell().is_none()));
    // A dial's tooltip gives the travel the program declares; a fixed value has none.
    let hint = |label: &str| -> Result<String, Error> {
        Ok(fields
            .iter()
            .find(|field| field.label == label)
            .ok_or(label.to_owned())?
            .hint
            .clone())
    };
    assert!(
        hint("Depth")?.ends_with("\nTravel: 0–1"),
        "{}",
        hint("Depth")?
    );
    assert!(
        hint("Offset")?.ends_with("\nTravel: -1–1"),
        "{}",
        hint("Offset")?
    );
    assert!(!hint("Fixed")?.contains("Travel"));
    assert!(
        plan::plan(&fields)
            .sections
            .iter()
            .all(|s| s.tables.is_empty())
    );
    let song = Rc::new(RefCell::new(project.song));
    let mut mounted = mount(&song, &node)?;
    for name in ["depth", "offset"] {
        let cell = format!("parameters-{}", id(name)?);
        mounted.part("content", &cell, "value")?;
    }
    let fixed = format!("reference-parameters-{}", id("fixed")?);
    let caption = mounted.part("content", &fixed, "caption")?;
    assert_eq!(
        Driver::new(&mut mounted.ui)
            .semantics(&caption)
            .map_err(|e| e.to_string())?
            .name
            .as_deref(),
        Some("Fixed")
    );
    Ok(())
}

/// A type's sockets as a card draws them, every third one connected.
fn sockets(variant: &str) -> Result<Vec<crate::views::module_frame::Socket>, Error> {
    use crate::views::ports::{Port, Signal};
    let mut shown = Vec::new();
    for (index, text) in synth_project_v2::authoring::presentation::ports(variant)
        .iter()
        .enumerate()
    {
        let direction = match text.direction {
            synth_project_v2::authoring::presentation::PortDirection::Input => PortDirection::Input,
            synth_project_v2::authoring::presentation::PortDirection::Output => {
                PortDirection::Output
            }
        };
        shown.push(crate::views::module_frame::Socket {
            key: crate::views::ports::socket_key(direction, text.key),
            port: Port {
                direction,
                id: synth_engine_v2::ir::PortId::new(u16::try_from(index)?),
                signal: Signal::of(text.signal),
            },
            label: text.short_name.to_owned(),
            help: text.name.to_owned(),
            connected: index % 3 == 0,
        });
    }
    Ok(shown)
}

fn mount_frame(
    ui: &mut Runtime,
    variant: &str,
    title: &str,
    content: Element,
) -> Result<WidgetId, Error> {
    let module = synth_project_v2::authoring::presentation::module(variant);
    let selection = pert_ui::ListSelection::new(ui, pert_ui::SelectionMode::Single);
    let frame = crate::views::module_frame::ModuleFrame::new(
        ui,
        (selection, "card".into()),
        crate::views::module_frame::Chrome::of(title, module, variant),
        content,
        &sockets(variant)?,
    )?;
    let row = Row::new([Element::new("card", frame)]).align(pert_ui::Align::Start);
    let root = ui.mount_tree(Column::new([row.key("row")]).key("root"))?;
    Ok(root)
}

/// Writes every type's card to the directory named by STUDIO_SHEET.
#[test]
#[ignore = "writes images; run with STUDIO_SHEET set"]
fn contact_sheet() -> Result<(), Error> {
    let directory = std::env::var("STUDIO_SHEET")?;
    let mut sizes = String::new();
    for (variant, configuration) in cases() {
        if variant == "sampler" {
            continue;
        }
        let (song, node) = document(variant, &configuration)?;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(700., 1400., 1.)?)?;
        if std::env::var_os("STUDIO_LIGHT").is_some() {
            ui.theme().set_mode(pert_ui::ThemeMode::Light)?;
        }
        let mut live = Live::default();
        let module = synth_project_v2::authoring::presentation::module(variant);
        let shown = panel(
            &mut ui,
            &song,
            &node,
            variant,
            Links::default(),
            None,
            &mut live,
        )?;
        let title = module.map_or(variant, |module| module.short_name);
        let root = mount_frame(&mut ui, variant, title, shown.content)?;
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        let card = ui.find_descendant(&root, "card")?.ok_or("card")?;
        let bounds = ui.bounds(&card)?.ok_or("bounds")?;
        sizes += &format!("{variant} {:.0}x{:.0}\n", bounds.width(), bounds.height());
        ui.set_capture_support(true);
        let pending = ui.request_capture(CaptureRequest::new(CaptureTarget::window(
            &ui.primary_window(),
        )));
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        CpuRenderer::new().serve_captures(&mut ui);
        let capture = pending
            .try_reply()
            .map_err(|e| e.to_string())?
            .value
            .map_err(|e| e.to_string())?;
        std::fs::write(
            format!("{directory}/{variant}.png"),
            capture.image.encode_png(),
        )?;
    }
    std::fs::write(format!("{directory}/sizes.txt"), sizes)?;
    Ok(())
}

/// A cable into an input that modulates a stepped field links from the
/// stepper, as it does from a dial.
#[test]
fn a_connected_register_input_links_from_its_stepper() -> Result<(), Error> {
    let (_, sid) = cases()
        .into_iter()
        .find(|(variant, _)| *variant == "sid_oscillator")
        .ok_or("sid case")?;
    let mut project = Song::fixture()?;
    let graph = &mut project["instruments"][0]["patch"]["graph"];
    let node = graph["nodes"][0]["id"].clone();
    graph["nodes"][0]["definition"] = json!({ "sid_oscillator": sid });
    let envelope = graph["nodes"]
        .as_array()
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|n| n["definition"].get("envelope").is_some())
        })
        .ok_or("envelope")?["id"]
        .clone();
    graph["edges"]
        .as_array_mut()
        .ok_or("edges")?
        .push(json!({"id": "90", "from": {"node": envelope, "port": "out"}, "to": {"node": node, "port": "fm"}}));
    project["allocation"]["high_water"] = json!("100");
    let candidate: ProjectCandidate = serde_json::from_str(&project.to_string())?;
    let mut ui = Runtime::new();
    ui.set_viewport(Viewport::new(1800., 1100., 1.)?)?;
    let root = crate::app::mount_workspace(&mut ui, Song::of(candidate)?)?;
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    let card = ui
        .find_descendant(&root, &format!("node-{}", node.as_str().ok_or("id")?))?
        .ok_or("sid card")?;
    let linked = |ui: &Runtime, field: &str| -> Result<bool, Error> {
        let field = ui.find_descendant(&card, field)?.ok_or("field")?;
        Ok(ui.find_descendant(&field, "port-links")?.is_some())
    };
    assert!(linked(&ui, "freq_reg")?);
    assert!(!linked(&ui, "pw_reg")?);
    Ok(())
}

/// The editor a card shows under `key`, and where it is on screen.
fn editor(mounted: &Mounted, key: &str) -> Result<(WidgetId, pert_ui::Rect), Error> {
    let content = mounted
        .ui
        .find_descendant(&mounted.root, "content")?
        .ok_or("content")?;
    let shown = mounted
        .ui
        .find_descendant(&content, key)?
        .ok_or(key.to_owned())?;
    let editor = mounted
        .ui
        .find_descendant(&shown, "editor")?
        .ok_or("editor")?;
    let bounds = mounted.ui.bounds(&editor)?.ok_or("editor bounds")?;
    Ok((editor, bounds))
}

/// A property the editor reports, by name.
fn reported(mounted: &Mounted, property: &str) -> Result<String, Error> {
    mounted
        .ui
        .inspect()
        .components
        .into_iter()
        .filter(|c| c.key == "editor")
        .find_map(|c| match c.details.properties.get(property) {
            Some(pert_ui::InspectValue::Text(text)) => Some(text.clone()),
            _ => None,
        })
        .ok_or_else(|| format!("no {property}").into())
}

/// Reported `x,y` points, moved onto the screen.
fn on_screen(text: &str, bounds: pert_ui::Rect) -> Result<Vec<pert_ui::Point>, Error> {
    text.split_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',').ok_or("point")?;
            Ok(pert_ui::Point::new(
                bounds.x() + x.parse::<f32>()?,
                bounds.y() + y.parse::<f32>()?,
            )?)
        })
        .collect()
}

fn pointer(ui: &mut Runtime, at: pert_ui::Point, kind: PointerKind) -> Result<(), Error> {
    Driver::new(ui)
        .pointer(at, kind)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn revision(song: &Rc<RefCell<Song>>) -> u64 {
    song.borrow().core.snapshot().revision().ordinal().as_u64()
}

fn number(song: &Rc<RefCell<Song>>, node: &GraphNode, path: &str) -> Result<f64, Error> {
    read_back(song, node, path)?
        .as_f64()
        .ok_or_else(|| format!("{path} is not a number").into())
}

#[test]
fn curve_drag_updates_a_fixed_tooltip_until_escape() -> Result<(), Error> {
    for (variant, key, points) in [
        ("envelope", "envelope-editor", "handles"),
        ("mseg", "mseg-editor", "nodes"),
    ] {
        let (song, node) = document(variant, &configuration(variant)?)?;
        let mut mounted = mount(&song, &node)?;
        let (graph, bounds) = editor(&mounted, key)?;
        let at = on_screen(&reported(&mounted, points)?, bounds)?[1];
        let before = revision(&song);
        let tip = mounted
            .ui
            .find_descendant(&graph, "drag-tip")?
            .ok_or("tip")?;
        let label = mounted.ui.find_descendant(&tip, "text")?.ok_or("text")?;
        let visible = |ui: &Runtime| -> Result<bool, Error> {
            let id = ui.inspection_id(&tip)?;
            Ok(ui
                .inspect()
                .components
                .iter()
                .find(|c| c.id == id)
                .ok_or("tip")?
                .visible)
        };
        let read = |ui: &mut Runtime| -> Result<_, Error> {
            let name = Driver::new(ui)
                .semantics(&label)
                .map_err(|e| e.to_string())?
                .name
                .ok_or("readout")?;
            Ok((ui.bounds(&tip)?.ok_or("tip bounds")?, name))
        };
        pointer(
            &mut mounted.ui,
            at,
            PointerKind::Press(PointerButton::Primary),
        )?;
        let (start, initial) = read(&mut mounted.ui)?;
        pointer(&mut mounted.ui, at.offset(16., -10.)?, PointerKind::Move)?;
        let (end, changed) = read(&mut mounted.ui)?;
        assert!(visible(&mounted.ui)?);
        assert_ne!(initial, changed);
        assert_eq!(start.y(), end.y());
        Driver::new(&mut mounted.ui)
            .key(KeyCode::Escape)
            .map_err(|e| e.to_string())?;
        assert!(!visible(&mounted.ui)?);
        assert_eq!(before, revision(&song));
    }
    Ok(())
}

/// Dragging the decay handle sets decay and sustain in one edit, and the
/// handle stays under the pointer while the curve would rescale.
#[test]
fn an_envelope_drag_is_one_edit_and_follows_the_pointer() -> Result<(), Error> {
    let (song, node) = document("envelope", &configuration("envelope")?)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "envelope-editor")?;
    let handles = on_screen(&reported(&mounted, "handles")?, bounds)?;
    let decay = handles[1];
    let before = revision(&song);
    let to = decay.offset(24.0, 20.0)?;
    pointer(
        &mut mounted.ui,
        decay,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, to, PointerKind::Move)?;
    let moved = on_screen(&reported(&mounted, "handles")?, bounds)?[1];
    assert!((moved.x() - to.x()).abs() < 0.5 && (moved.y() - to.y()).abs() < 0.5);
    assert_eq!(revision(&song), before, "nothing is written while dragging");
    pointer(
        &mut mounted.ui,
        to,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before + 1);
    let (decay, sustain) = (
        number(&song, &node, "/decay")?,
        number(&song, &node, "/sustain")?,
    );
    assert!(decay > 0.125 && sustain < 0.625, "{decay} {sustain}");
    assert_eq!(number(&song, &node, "/attack")?, 0.0);
    // The dials and the tree follow the one edit.
    for side in ["content", "tree"] {
        let Some(SemanticValue::Text(shown)) = mounted.text(side, "sustain")? else {
            return Err("sustain readout".into());
        };
        assert!(
            (shown.parse::<f64>()? - sustain * 100.0).abs() < 1e-3,
            "{side} {shown}"
        );
    }
    Ok(())
}

/// Hollow bend handles on the ADSR graph shape Attack, Decay and Release using
/// the ADR-0105 power-curve law: dragging Attack down raises `attack_curve`
/// (convex slow-start rise), and dragging Decay down lowers `decay_curve`
/// (fast-start fall).
#[test]
fn an_envelope_bend_handle_shapes_its_curve() -> Result<(), Error> {
    let mut cfg = configuration("envelope")?;
    cfg["attack"] = json!(0.3);
    cfg["decay"] = json!(0.3);
    cfg["sustain"] = json!(0.5);
    cfg["release"] = json!(0.3);
    cfg["attack_curve"] = json!(0.0);
    cfg["decay_curve"] = json!(0.0);
    cfg["release_curve"] = json!(0.0);
    let (song, node) = document("envelope", &cfg)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "envelope-editor")?;
    let bends = on_screen(&reported(&mounted, "bends")?, bounds)?;
    assert_eq!(bends.len(), 3);

    // Drag Attack's bend handle down -> convex rise (positive curve > 0).
    let before = revision(&song);
    let down = bends[0].offset(0., 18.0)?;
    pointer(
        &mut mounted.ui,
        bends[0],
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, down, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        down,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before + 1);
    let attack_curve = number(&song, &node, "/attack_curve")?;
    assert!(attack_curve > 0.1, "{attack_curve}");

    // Drag Decay's bend handle down -> fast-start fall (negative curve < 0).
    let bends = on_screen(&reported(&mounted, "bends")?, bounds)?;
    let decay_down = bends[1].offset(0., 18.0)?;
    pointer(
        &mut mounted.ui,
        bends[1],
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, decay_down, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        decay_down,
        PointerKind::Release(PointerButton::Primary),
    )?;
    let decay_curve = number(&song, &node, "/decay_curve")?;
    assert!(decay_curve < -0.1, "{decay_curve}");

    // The Attack bend handle now sits below the linear midpoint on screen.
    let updated_bends = on_screen(&reported(&mounted, "bends")?, bounds)?;
    let handles = on_screen(&reported(&mounted, "handles")?, bounds)?;
    let linear_attack_mid_y = (handles[0].y() + (bounds.y() + bounds.height() - 10.0)) / 2.0;
    assert!(updated_bends[0].y() > linear_attack_mid_y);
    Ok(())
}

/// A node moves the boundary between its segment and the next: later nodes
/// stay, and the three fields change in one edit. A hollow handle bends.
#[test]
fn an_mseg_node_moves_its_boundary_in_one_edit() -> Result<(), Error> {
    let mut configuration = configuration("mseg")?;
    configuration["active_count"] = json!(4);
    let (song, node) = document("mseg", &configuration)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "mseg-editor")?;
    let nodes = on_screen(&reported(&mounted, "nodes")?, bounds)?;
    assert_eq!(nodes.len(), 4);
    let before = revision(&song);
    let to = nodes[1].offset(15.0, -10.0)?;
    pointer(
        &mut mounted.ui,
        nodes[1],
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, to, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        to,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before + 1);
    let (own, next) = (
        number(&song, &node, "/segments/1/time")?,
        number(&song, &node, "/segments/2/time")?,
    );
    assert!(own > 0.125, "{own}");
    assert!((own + next - 0.375).abs() < 1e-6, "{own} + {next}");
    assert!(number(&song, &node, "/segments/1/level")? > 1.0 / 16.0);
    let after = on_screen(&reported(&mounted, "nodes")?, bounds)?;
    assert!(
        (after[2].x() - nodes[2].x()).abs() < 0.5,
        "a later node moved"
    );

    let bend = on_screen(&reported(&mounted, "bends")?, bounds)?[3];
    let curve = number(&song, &node, "/segments/3/curve")?;
    let up = bend.offset(0., -20.0)?;
    pointer(
        &mut mounted.ui,
        bend,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, up, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        up,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before + 2);
    // Segment 3 rises, so bending it upwards lowers its curve.
    assert!(number(&song, &node, "/segments/3/curve")? < curve);
    Ok(())
}

fn mixer_handles(mounted: &Mounted) -> Result<Vec<pert_ui::Point>, Error> {
    let (bank, _) = editor(mounted, "faders")?;
    (0..9)
        .map(|i| {
            let control = mounted
                .ui
                .find(&bank, &[&format!("strip-{i}"), "scale", "level"])?
                .ok_or("missing fader")?;
            let rect = mounted.ui.bounds(&control)?.ok_or("fader bounds")?;
            Ok(rect.center())
        })
        .collect()
}

/// Faders replace the mixer's level table on the card; the tree keeps a row
/// for every level.
#[test]
fn a_fader_sets_its_level_and_the_tree_keeps_every_row() -> Result<(), Error> {
    let (song, node) = document("mixer", &configuration("mixer")?)?;
    let mut mounted = mount(&song, &node)?;
    let content = mounted
        .ui
        .find_descendant(&mounted.root, "content")?
        .ok_or("content")?;
    assert!(
        mounted
            .ui
            .find_descendant(&content, "table-inputs")?
            .is_none()
    );
    let tree = mounted
        .ui
        .find_descendant(&mounted.root, "tree")?
        .ok_or("tree")?;
    for index in 0..8 {
        let row = format!("input_levels-{index}");
        assert!(mounted.ui.find_descendant(&tree, &row)?.is_some(), "{row}");
    }
    assert!(mounted.ui.find_descendant(&tree, "master")?.is_some());
    let thumbs = mixer_handles(&mounted)?;
    assert_eq!(thumbs.len(), 9);
    let before = revision(&song);
    let level = number(&song, &node, "/input_levels/2")?;
    let up = thumbs[2].offset(0., -30.0)?;
    pointer(
        &mut mounted.ui,
        thumbs[2],
        PointerKind::Press(PointerButton::Primary),
    )?;
    for offset in [4., 9., 16., 21.] {
        let next = thumbs[2].offset(0., -offset)?;
        pointer(&mut mounted.ui, next, PointerKind::Move)?;
        assert_eq!(revision(&song), before);
    }
    pointer(&mut mounted.ui, up, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        up,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before + 1);
    assert!(number(&song, &node, "/input_levels/2")? > level);
    assert_eq!(number(&song, &node, "/input_levels/1")?, -0.25);
    Ok(())
}

/// A shape button and the arrow keys select a waveform, and the tree follows.
#[test]
fn a_waveform_button_selects_its_shape() -> Result<(), Error> {
    let (song, node) = document("lfo", &configuration("lfo")?)?;
    let mut mounted = mount(&song, &node)?;
    let content = mounted
        .ui
        .find_descendant(&mounted.root, "content")?
        .ok_or("content")?;
    assert!(mounted.ui.find_descendant(&content, "selector")?.is_none());
    let (shapes, bounds) = editor(&mounted, "waveform-editor")?;
    // The third button: 40 points wide with 6 between.
    let third = pert_ui::Point::new(bounds.x() + 2.0 * 46.0 + 20.0, bounds.y() + 15.0)?;
    pointer(
        &mut mounted.ui,
        third,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(
        &mut mounted.ui,
        third,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(read_back(&song, &node, "/waveform")?, json!("Sawtooth"));
    let mut driver = Driver::new(&mut mounted.ui);
    assert_eq!(
        driver.semantics(&shapes).map_err(|e| e.to_string())?.value,
        Some(SemanticValue::Text("Sawtooth".into()))
    );
    driver.key(KeyCode::ArrowRight).map_err(|e| e.to_string())?;
    driver.settle().map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/waveform")?, json!("Square"));
    let tree = mounted
        .ui
        .find_descendant(&mounted.root, "tree")?
        .ok_or("tree")?;
    let row = mounted
        .ui
        .find_descendant(&tree, "waveform")?
        .ok_or("tree row")?;
    let select = mounted
        .ui
        .find_descendant(&row, "select")?
        .ok_or("tree list")?;
    assert!(matches!(
        Driver::new(&mut mounted.ui).semantics(&select).map_err(|e| e.to_string())?.value,
        Some(SemanticValue::Choice { label: Some(label), .. }) if label == "Square"
    ));
    Ok(())
}

/// An edit made elsewhere during a drag wins: the gesture is refused at
/// release instead of overwriting it, and the card says why.
#[test]
fn a_drag_does_not_overwrite_an_edit_made_meanwhile() -> Result<(), Error> {
    let (song, node) = document("envelope", &configuration("envelope")?)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "envelope-editor")?;
    let decay = on_screen(&reported(&mounted, "handles")?, bounds)?[1];
    let to = decay.offset(24.0, 20.0)?;
    pointer(
        &mut mounted.ui,
        decay,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, to, PointerKind::Move)?;
    let expected = song.borrow().core.snapshot().revision().expected();
    song.borrow_mut()
        .write_field_json(expected, node.id, "/decay", "0.5")?;
    follow_node(&song, node.id)?;
    let before = revision(&song);
    pointer(
        &mut mounted.ui,
        to,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before, "the stale gesture was applied");
    assert_eq!(number(&song, &node, "/decay")?, 0.5);
    assert_eq!(number(&song, &node, "/sustain")?, 0.625);
    assert!(diagnostic(&mut mounted)?.contains("Stale"));
    Ok(())
}

/// The card's diagnostic line, empty when nothing was refused.
fn diagnostic(mounted: &mut Mounted) -> Result<String, Error> {
    let content = mounted
        .ui
        .find_descendant(&mounted.root, "content")?
        .ok_or("content")?;
    let line = mounted
        .ui
        .find_descendant(&content, "field-diagnostic")?
        .ok_or("field-diagnostic")?;
    let text = mounted.ui.find_descendant(&line, "text")?.ok_or("text")?;
    Ok(Driver::new(&mut mounted.ui)
        .semantics(&text)
        .map_err(|e| e.to_string())?
        .name
        .unwrap_or_default())
}

/// A fader pressed and released in place writes nothing, even when its
/// field changed elsewhere meanwhile.
#[test]
fn an_unmoved_fader_writes_nothing() -> Result<(), Error> {
    let (song, node) = document("mixer", &configuration("mixer")?)?;
    let mut mounted = mount(&song, &node)?;
    let thumb = mixer_handles(&mounted)?[2];
    pointer(
        &mut mounted.ui,
        thumb,
        PointerKind::Press(PointerButton::Primary),
    )?;
    let expected = song.borrow().core.snapshot().revision().expected();
    song.borrow_mut()
        .write_field_json(expected, node.id, "/input_levels/2", "0.75")?;
    follow_node(&song, node.id)?;
    let before = revision(&song);
    pointer(
        &mut mounted.ui,
        thumb,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(revision(&song), before);
    assert_eq!(number(&song, &node, "/input_levels/2")?, 0.75);
    assert_eq!(diagnostic(&mut mounted)?, "");
    Ok(())
}

/// A handle dragged out of the graph and released there is no longer
/// highlighted afterwards.
#[test]
fn a_drag_released_outside_leaves_no_hover() -> Result<(), Error> {
    let (song, node) = document("envelope", &configuration("envelope")?)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "envelope-editor")?;
    let release = on_screen(&reported(&mounted, "handles")?, bounds)?[3];
    pointer(&mut mounted.ui, release, PointerKind::Move)?;
    assert_eq!(reported(&mounted, "hovered")?, "Release");
    let outside = pert_ui::Point::new(bounds.x() + bounds.width() + 30.0, release.y())?;
    pointer(
        &mut mounted.ui,
        release,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, outside, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        outside,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(reported(&mounted, "hovered")?, "");
    assert!(number(&song, &node, "/release")? > 0.25);
    Ok(())
}

/// A press beside a handle moves it by the pointer's travel, not to the
/// pointer: dragging decay sideways leaves sustain as it was.
#[test]
fn an_off_centre_grab_moves_only_what_the_pointer_moves() -> Result<(), Error> {
    let (song, node) = document("envelope", &configuration("envelope")?)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "envelope-editor")?;
    let decay = on_screen(&reported(&mounted, "handles")?, bounds)?[1];
    let grab = decay.offset(0., 8.0)?;
    let to = grab.offset(20.0, 0.)?;
    pointer(
        &mut mounted.ui,
        grab,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut mounted.ui, to, PointerKind::Move)?;
    pointer(
        &mut mounted.ui,
        to,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert!(number(&song, &node, "/decay")? > 0.125);
    assert_eq!(number(&song, &node, "/sustain")?, 0.625);
    Ok(())
}

/// Each segment keeps its own time range. Segments 1 and 2 are widened
/// beyond segment 0's 60 s by typed values, then hold 50 s and 70 s.
#[test]
fn an_mseg_node_keeps_its_own_time_range() -> Result<(), Error> {
    let mut configuration = configuration("mseg")?;
    configuration["active_count"] = json!(4);
    let (song, node) = document("mseg", &configuration)?;
    let mut mounted = mount(&song, &node)?;
    let first = number(&song, &node, "/segments/0/time")?;
    for fields in [
        [("/segments/1/time", "90.0"), ("/segments/2/time", "90.0")],
        [("/segments/1/time", "50.0"), ("/segments/2/time", "70.0")],
    ] {
        let expected = song.borrow().core.snapshot().revision().expected();
        let fields: Vec<(String, String)> = fields
            .into_iter()
            .map(|(path, value)| (path.to_owned(), value.to_owned()))
            .collect();
        song.borrow_mut()
            .write_fields_json(expected, node.id, &fields)?;
        follow_node(&song, node.id)?;
        Driver::new(&mut mounted.ui)
            .settle()
            .map_err(|e| e.to_string())?;
    }
    let (_, bounds) = editor(&mounted, "mseg-editor")?;
    let times = |song: &Rc<RefCell<Song>>| -> Result<(f64, f64), Error> {
        Ok((
            number(song, &node, "/segments/1/time")?,
            number(song, &node, "/segments/2/time")?,
        ))
    };
    // Drags node 1 by `seconds`, pressing `below` points under its centre.
    // Segment 2 lasts `next` seconds, which gives the scale.
    let drag = |mounted: &mut Mounted, next: f64, seconds: f32, rise: f32, below: f32| {
        let nodes = on_screen(&reported(mounted, "nodes")?, bounds)?;
        let per_second = (nodes[2].x() - nodes[1].x()) / next as f32;
        let grab = nodes[1].offset(0., below)?;
        let to = grab.offset(seconds * per_second, -rise)?;
        pointer(
            &mut mounted.ui,
            grab,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut mounted.ui, to, PointerKind::Move)?;
        pointer(
            &mut mounted.ui,
            to,
            PointerKind::Release(PointerButton::Primary),
        )?;
        Ok::<_, Error>(())
    };
    // Straight up keeps both times as authored.
    drag(&mut mounted, 70.0, 0.0, 10.0, 0.0)?;
    assert_eq!(times(&song)?, (50.0, 70.0));
    let level = number(&song, &node, "/segments/1/level")?;
    assert!(level > 1.0 / 16.0);
    // 20 s right, grabbed beside the node: 70 s is past segment 0's range,
    // and the level stays.
    drag(&mut mounted, 70.0, 20.0, 0.0, 6.0)?;
    let (own, next) = times(&song)?;
    assert!(
        own > 65.0 && (own + next - 120.0).abs() < 1e-3,
        "{own} {next}"
    );
    assert_eq!(number(&song, &node, "/segments/1/level")?, level);
    // 25 s left: the successor grows past segment 0's range.
    drag(&mut mounted, next, -25.0, 0.0, 0.0)?;
    let (own, next) = times(&song)?;
    assert!(
        next > 65.0 && (own + next - 120.0).abs() < 1e-3,
        "{own} {next}"
    );
    assert_eq!(number(&song, &node, "/segments/0/time")?, first);
    Ok(())
}

/// A loop whose end is not an active segment does not run, so none is drawn.
#[test]
fn an_mseg_loop_with_an_inactive_end_is_not_drawn() -> Result<(), Error> {
    let mut configuration = configuration("mseg")?;
    configuration["active_count"] = json!(4);
    configuration["loop_enabled"] = json!(true);
    configuration["loop_start"] = json!(1);
    configuration["loop_end"] = json!(7);
    let (song, node) = document("mseg", &configuration)?;
    let mut mounted = mount(&song, &node)?;
    assert_eq!(reported(&mounted, "loop")?, "");
    let expected = song.borrow().core.snapshot().revision().expected();
    song.borrow_mut()
        .write_field_json(expected, node.id, "/loop_end", "3")?;
    follow_node(&song, node.id)?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(reported(&mounted, "loop")?, "1-3");
    Ok(())
}

/// Leaving the buttons returns the caption to the selected waveform.
#[test]
fn a_waveform_caption_forgets_a_button_the_pointer_left() -> Result<(), Error> {
    let (song, node) = document("lfo", &configuration("lfo")?)?;
    let mut mounted = mount(&song, &node)?;
    let selected = reported(&mounted, "selected")?;
    let (_, bounds) = editor(&mounted, "waveform-editor")?;
    let other = if selected == "Sawtooth" { 3.0 } else { 2.0 };
    let over = pert_ui::Point::new(bounds.x() + other * 46.0 + 20.0, bounds.y() + 15.0)?;
    pointer(&mut mounted.ui, over, PointerKind::Move)?;
    assert_ne!(reported(&mounted, "caption")?, selected);
    let away = pert_ui::Point::new(bounds.x() + 2.0, bounds.y() + bounds.height() + 200.0)?;
    pointer(&mut mounted.ui, away, PointerKind::Move)?;
    assert_eq!(reported(&mounted, "caption")?, selected);
    Ok(())
}

/// Each envelope stage keeps its own time range: widening attack's range by
/// a typed value does not let release be dragged past release's own.
#[test]
fn an_envelope_stage_keeps_its_own_time_range() -> Result<(), Error> {
    let (song, node) = document("envelope", &configuration("envelope")?)?;
    let mut mounted = mount(&song, &node)?;
    let (_, bounds) = editor(&mounted, "envelope-editor")?;
    let fling = |mounted: &mut Mounted| -> Result<(), Error> {
        let release = on_screen(&reported(mounted, "handles")?, bounds)?[3];
        let far = release.offset(4000.0, 0.)?;
        pointer(
            &mut mounted.ui,
            release,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut mounted.ui, far, PointerKind::Move)?;
        pointer(
            &mut mounted.ui,
            far,
            PointerKind::Release(PointerButton::Primary),
        )
    };
    // The pointer stops at the window's edge; drag again until release stops.
    let fling = |mounted: &mut Mounted| -> Result<(), Error> {
        for _ in 0..8 {
            fling(mounted)?;
        }
        Ok(())
    };
    fling(&mut mounted)?;
    let longest = number(&song, &node, "/release")?;
    assert!(longest > 0.25, "{longest}");
    let expected = song.borrow().core.snapshot().revision().expected();
    let wider = format!("{:.1}", longest + 5.0);
    song.borrow_mut().write_fields_json(
        expected,
        node.id,
        &[
            ("/attack".to_owned(), wider),
            ("/release".to_owned(), "0.25".to_owned()),
        ],
    )?;
    follow_node(&song, node.id)?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    fling(&mut mounted)?;
    assert_eq!(number(&song, &node, "/release")?, longest);
    Ok(())
}

/// Writes cards with help shown over chosen anchors, to STUDIO_SHEET.
#[test]
#[ignore = "writes images; run with STUDIO_SHEET set"]
fn tooltip_sheet() -> Result<(), Error> {
    let directory = std::env::var("STUDIO_SHEET")?;
    let cases = cases();
    for (variant, anchors) in [
        ("filter", &["cutoff", "show-info", "name-in-in"][..]),
        ("envelope", &["envelope-editor", "attack"][..]),
        ("mixer", &["faders"][..]),
        ("lfo", &["waveform-editor", "rate"][..]),
    ] {
        let (_, configuration) = cases.iter().find(|(v, _)| *v == variant).ok_or("case")?;
        for anchor in anchors {
            let (song, node) = document(variant, configuration)?;
            let mut ui = Runtime::new();
            ui.set_viewport(Viewport::new(900., 900., 1.)?)?;
            let mut live = Live::default();
            let module = synth_project_v2::authoring::presentation::module(variant);
            let shown = panel(
                &mut ui,
                &song,
                &node,
                variant,
                Links::default(),
                None,
                &mut live,
            )?;
            let selection = pert_ui::ListSelection::new(&ui, pert_ui::SelectionMode::Single);
            let frame = crate::views::module_frame::ModuleFrame::new(
                &ui,
                (selection, "card".into()),
                crate::views::module_frame::Chrome::of(
                    module.map_or(variant, |module| module.short_name),
                    module,
                    variant,
                ),
                shown.content,
                &sockets(variant)?,
            )?;
            let row = Row::new([Element::new("card", frame)]).align(pert_ui::Align::Start);
            let root = ui.mount_tree(Column::new([row.key("row")]).key("root"))?;
            Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
            let card = ui.find_descendant(&root, "card")?.ok_or("card")?;
            let target = ui
                .find_descendant(&card, anchor)?
                .ok_or_else(|| format!("{variant} {anchor}"))?;
            let bounds = ui.bounds(&target)?.ok_or("bounds")?;
            let at = bounds.center();
            ui.pointer_input(PointerEvent::new(at, PointerKind::Move))?;
            let mut driver = Driver::new(&mut ui);
            if *anchor == "show-info" {
                driver.click(&target).map_err(|e| e.to_string())?;
            }
            driver.settle().map_err(|e| e.to_string())?;
            driver
                .advance(std::time::Duration::from_millis(700))
                .map_err(|e| e.to_string())?;
            driver.settle().map_err(|e| e.to_string())?;
            ui.set_capture_support(true);
            let pending = ui.request_capture(CaptureRequest::new(CaptureTarget::window(
                &ui.primary_window(),
            )));
            Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
            CpuRenderer::new().serve_captures(&mut ui);
            let capture = pending
                .try_reply()
                .map_err(|e| e.to_string())?
                .value
                .map_err(|e| e.to_string())?;
            std::fs::write(
                format!("{directory}/{variant}-{anchor}.png"),
                capture.image.encode_png(),
            )?;
        }
    }
    Ok(())
}

/// A card's small tooltip names the field, describes it and gives its travel;
/// the tree row keeps the native range and the playback evidence too.
#[test]
fn a_card_tooltip_is_short_and_the_tree_keeps_the_detail() -> Result<(), Error> {
    let (song, node) = document("filter", &configuration("filter")?)?;
    let mut mounted = mount(&song, &node)?;
    let help = |mounted: &mut Mounted, side: &str| -> Result<String, Error> {
        let side = mounted
            .ui
            .find_descendant(&mounted.root, side)?
            .ok_or("side")?;
        let mut anchor = mounted
            .ui
            .find_descendant(&side, "cutoff")?
            .ok_or("cutoff")?;
        // A tree row's tooltip wraps the row's parameter.
        if let Some(row) = mounted.ui.find_descendant(&anchor, "parameter")? {
            anchor = row;
        }
        // The anchor's own help, not that of a tooltip inside it.
        let child = |ui: &Runtime, parent: &WidgetId, key: &str| -> Result<WidgetId, Error> {
            for child in ui.children(parent)? {
                if ui.key(&child)? == key {
                    return Ok(child);
                }
            }
            Err(format!("no {key}").into())
        };
        let popup = child(&mounted.ui, &anchor, "popup")?;
        // pert-ui may wrap the help in panels inside the popup.
        let text = mounted.ui.find_descendant(&popup, "help")?.ok_or("help")?;
        Ok(Driver::new(&mut mounted.ui)
            .semantics(&text)
            .map_err(|e| e.to_string())?
            .name
            .unwrap_or_default())
    };
    let knob = mounted.part("content", "cutoff", "knob")?;
    let at = mounted.ui.bounds(&knob)?.ok_or("knob")?.center();
    pointer(&mut mounted.ui, at, PointerKind::Move)?;
    Driver::new(&mut mounted.ui)
        .advance(std::time::Duration::from_secs(2))
        .map_err(|e| e.to_string())?;
    let popup = mounted.part("content", "cutoff", "popup")?;
    let shown = |ui: &Runtime| -> Result<bool, Error> {
        let id = ui.inspection_id(&popup)?;
        Ok(ui
            .inspect()
            .components
            .iter()
            .find(|c| c.id == id)
            .ok_or("popup")?
            .visible)
    };
    assert!(shown(&mounted.ui)?);
    let initial = help(&mut mounted, "content")?;
    let expected = song.borrow().core.snapshot().revision().expected();
    song.borrow_mut()
        .write_field_json(expected, node.id, "/cutoff", "1777.0")?;
    follow_node(&song, node.id)?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert!(shown(&mounted.ui)?);
    let card = help(&mut mounted, "content")?;
    assert_ne!(card, initial);
    assert!(card.contains("Value: 1777 Hz"), "{card}");
    let row = mounted.part("tree", "cutoff", "value")?;
    let at = mounted.ui.bounds(&row)?.ok_or("row")?.center();
    pointer(&mut mounted.ui, at, PointerKind::Move)?;
    Driver::new(&mut mounted.ui)
        .advance(std::time::Duration::from_secs(2))
        .map_err(|e| e.to_string())?;
    let tree = help(&mut mounted, "tree")?;
    assert!(
        card.starts_with("Cutoff — ") && card.contains("Preferred travel"),
        "{card}"
    );
    for detail in ["Native range", "Playback"] {
        assert!(!card.contains(detail), "{card}");
        assert!(tree.contains(detail), "{tree}");
    }
    assert!(
        card.lines()
            .all(|line| tree.lines().any(|full| full == line))
    );
    Ok(())
}

/// LFO Rate's progressive dial keeps one scale. A typed rate keeps its place
/// on it, touching the dial keeps that rate, and the same drag from 1 Hz moves
/// the rate by the same amount before and after it.
#[test]
fn lfo_rate_keeps_one_scale_through_a_typed_rate() -> Result<(), Error> {
    let mut configuration = configuration("lfo")?;
    configuration["rate"] = json!(1.0);
    let (song, node) = document("lfo", &configuration)?;
    let mut mounted = mount(&song, &node)?;
    let knob = mounted.part("content", "rate", "knob")?;
    let bounds = mounted.ui.bounds(&knob)?.ok_or("knob bounds")?;
    let centre = bounds.center();
    let rate = |song: &Rc<RefCell<Song>>| -> Result<f64, Error> {
        read_back(song, &node, "/rate")?
            .as_f64()
            .ok_or_else(|| "rate".into())
    };
    // Twelve points upward from below the centre, then release. Starting away
    // from the centre keeps a drag right after a click from being its second
    // click, which would restore the default.
    let drag = |mounted: &mut Mounted| -> Result<(), Error> {
        let from = centre.offset(0., 8.0)?;
        let up = centre.offset(0., -4.0)?;
        pointer(
            &mut mounted.ui,
            from,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut mounted.ui, up, PointerKind::Move)?;
        pointer(
            &mut mounted.ui,
            up,
            PointerKind::Release(PointerButton::Primary),
        )?;
        Ok(())
    };
    // The progressive dial is the only one on the card to report its position.
    let position = |mounted: &mut Mounted| -> Result<f64, Error> {
        mounted
            .ui
            .inspect()
            .components
            .into_iter()
            .filter(|component| component.key == "knob")
            .find_map(
                |component| match component.details.properties.get("position") {
                    Some(InspectValue::Number(position)) => Some(*position),
                    _ => None,
                },
            )
            .ok_or_else(|| "knob position".into())
    };

    assert_eq!(rate(&song)?, 1.0);
    let start = position(&mut mounted)?;
    drag(&mut mounted)?;
    let before = rate(&song)? - 1.0;
    assert!(before > 0.0);

    mounted.enter("content", "rate", "128")?;
    assert_eq!(rate(&song)?, 128.0);
    // 128 Hz lies in the top decade of 0.01 Hz to 1 kHz.
    let typed = position(&mut mounted)?;
    assert!(typed > 0.8 && typed < 1.0, "{typed}");
    // A press and release without movement keeps the typed rate.
    pointer(
        &mut mounted.ui,
        centre,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(
        &mut mounted.ui,
        centre,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(rate(&song)?, 128.0);
    // The first deliberate drag from 128 Hz moves on from its place.
    drag(&mut mounted)?;
    assert!(rate(&song)? > 128.0);

    mounted.enter("content", "rate", "1")?;
    assert_eq!(position(&mut mounted)?, start);
    drag(&mut mounted)?;
    let after = rate(&song)? - 1.0;
    assert!((after - before).abs() < 1e-6, "{before} {after}");
    // Backspace restores the exact default.
    mounted.ui.focus(&knob)?;
    Driver::new(&mut mounted.ui)
        .key(KeyCode::Backspace)
        .map_err(|e| e.to_string())?;
    assert_eq!(rate(&song)?, 1.0);
    Ok(())
}

/// The fixture's voice with an LFO and an empty matrix beside it.
fn matrix_document() -> Result<(Rc<RefCell<Song>>, GraphNode), Error> {
    matrix_document_with(|_| Ok(()))
}

/// The matrix fixture after `edit` changes the instrument's graph.
fn matrix_document_with(
    edit: impl FnOnce(&mut Value) -> Result<(), Error>,
) -> Result<(Rc<RefCell<Song>>, GraphNode), Error> {
    let mut project = Song::fixture()?;
    let graph = &mut project["instruments"][0]["patch"]["graph"];
    let nodes = graph["nodes"].as_array_mut().ok_or("nodes")?;
    nodes
        .push(json!({"id": "60", "description": "", "definition": {"lfo": configuration("lfo")?}}));
    nodes.push(
        json!({"id": "61", "description": "", "definition": {"mod_matrix": {
            "grid_size": "Grid2x2",
            "slots": (0..16).map(|position| json!({"position": position, "source": null,
                "destination": null, "amount": 0, "enabled": true, "script": null}))
                .collect::<Vec<_>>()
        }}}),
    );
    edit(graph)?;
    project["allocation"]["high_water"] = json!("100");
    let candidate: ProjectCandidate = serde_json::from_str(&project.to_string())?;
    let song = Song::of(candidate)?;
    let node = song.core.snapshot().document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::ModMatrix(_)))
        .ok_or("matrix")?
        .clone();
    Ok((Rc::new(RefCell::new(song)), node))
}

/// Mounts a matrix's card within its graph, as the instrument canvas does.
fn mount_in_graph(song: &Rc<RefCell<Song>>, node: &GraphNode) -> Result<Mounted, Error> {
    let mut ui = Runtime::new();
    ui.set_viewport(Viewport::new(1000., 4000., 1.)?)?;
    let mut live = Live::default();
    let graph = song.borrow().core.snapshot().document().data().instruments[0]
        .patch
        .graph
        .clone();
    let names = crate::views::patch::PatchNames::new(&graph.nodes)?;
    let scope = super::Scope {
        graph: &graph,
        names: &names,
        show: None,
        edit: None,
    };
    let ModulePanel {
        content, fields, ..
    } = panel(
        &mut ui,
        song,
        node,
        "Mod matrix 1",
        Links::default(),
        Some(&scope),
        &mut live,
    )?;
    let rows = fields
        .iter()
        .map(|(key, entry)| Container::new(entry.element()).key(key.replace('/', "-")));
    let root = ui.mount_tree(
        Row::new([content, Column::new(rows.collect::<Vec<_>>()).key("tree")]).key("root"),
    )?;
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    Ok(Mounted {
        ui,
        root,
        _live: live,
    })
}

impl Mounted {
    /// The routes the card shows, by slot.
    fn routes(&self) -> Vec<usize> {
        // A view stays and hides its content: the route's frame says.
        let shown = |slot: usize| -> Option<bool> {
            let route = self
                .ui
                .find_descendant(&self.root, &format!("route-{slot}"))
                .ok()??;
            let frame = self.ui.find_descendant(&route, "frame").ok()??;
            let id = self.ui.inspection_id(&frame).ok()?;
            let found = self.ui.query(&pert_ui::InspectionQuery::components(
                pert_ui::Selector::id(id),
            ));
            found.components.first().map(|c| c.visible)
        };
        (0..16).filter(|slot| shown(*slot) == Some(true)).collect()
    }
    /// The text of a label inside a route.
    fn route_text(&mut self, slot: usize, part: &str) -> Result<String, Error> {
        let route = self
            .ui
            .find_descendant(&self.root, &format!("route-{slot}"))?
            .ok_or("route")?;
        let part = self.ui.find_descendant(&route, part)?.ok_or("part")?;
        let text = self.ui.find_descendant(&part, "text")?.ok_or("text")?;
        Ok(Driver::new(&mut self.ui)
            .semantics(&text)
            .map_err(|e| e.to_string())?
            .name
            .unwrap_or_default())
    }
}

fn route_write(
    song: &Rc<RefCell<Song>>,
    node: &GraphNode,
    fields: &[(&str, &str)],
) -> Result<(), Error> {
    let expected = song.borrow().core.snapshot().revision().expected();
    let fields: Vec<_> = fields
        .iter()
        .map(|(path, token)| ((*path).to_owned(), (*token).to_owned()))
        .collect();
    song.borrow_mut()
        .write_fields_json(expected, node.id, &fields)?;
    follow_node(song, node.id)
}

/// A slot reads any output of its graph or a voice macro and modulates any
/// continuous field of another node there; the owned-patch path plays only
/// a cable-free LFO into a filter's cutoff or an oscillator's pitch.
#[test]
fn a_matrix_offers_its_graphs_outputs_and_continuous_fields() -> Result<(), Error> {
    let (song, node) = matrix_document()?;
    let mounted = mount_in_graph(&song, &node)?;
    let snapshot = song.borrow().core.snapshot();
    let graph = &snapshot.document().data().instruments[0].patch.graph;
    let names = crate::views::patch::PatchNames::new(&graph.nodes)?;
    let scope = super::Scope {
        graph,
        names: &names,
        show: None,
        edit: None,
    };
    let mut fields = fields("mod_matrix", &configuration("mod_matrix")?)?;
    super::routes::Choices::new(&scope, node.id)?.apply(&mut fields, &scope);
    let options = |key: &str| -> Result<Vec<String>, Error> {
        let field = fields.iter().find(|f| f.key() == key).ok_or("field")?;
        match &field.kind {
            Kind::Choice { options, .. } => {
                Ok(options.iter().map(|o| field.shown(&o.value)).collect())
            }
            _ => Err("not a choice".into()),
        }
    };
    let sources = options("slots/0/source")?;
    for wanted in [
        "None",
        "Macros › Velocity",
        "Macros › Mod wheel",
        "LFO 1 › Out",
        "Envelope 1 › Out",
    ] {
        assert!(sources.iter().any(|s| s == wanted), "{wanted}: {sources:?}");
    }
    assert!(!sources.iter().any(|s| s.starts_with("Mod matrix")));
    let destinations = options("slots/0/destination")?;
    for wanted in [
        "Filter 1 › Cutoff",
        "Oscillator 1 › Pitch",
        "Oscillator 1 › Detune",
        "LFO 1 › Modulation rate",
    ] {
        assert!(
            destinations.iter().any(|s| s == wanted),
            "{wanted}: {destinations:?}"
        );
    }
    // Choices, switches and nested fields are not modulation targets.
    for absent in ["Filter 1 › Mode", "Oscillator 1 › Waveform"] {
        assert!(!destinations.iter().any(|s| s == absent), "{absent}");
    }
    drop(mounted);
    Ok(())
}

/// A closed dropdown's choice as its value names it: "Group › Label" for a
/// grouped one, as the dropdown shows it.
fn chosen(d: &mut Driver<'_>, select: &pert_ui::WidgetId) -> Result<String, Error> {
    let semantics = d.semantics(select).map_err(|e| e.to_string())?;
    let Some(SemanticValue::Choice {
        label: Some(label),
        group,
        ..
    }) = semantics.value
    else {
        return Err("no choice".into());
    };
    Ok(group.map_or_else(|| label.clone(), |group| format!("{group} › {label}")))
}

/// A route's From dropdown lists None, then the macros and every module of
/// the graph under their own headings, each option named within its group.
/// Choosing one writes the field, and the closed dropdown names its group.
#[test]
fn a_route_picker_groups_choices_by_module() -> Result<(), Error> {
    let (song, node) = matrix_document()?;
    let mut mounted = mount_in_graph(&song, &node)?;
    let route = mounted
        .ui
        .find_descendant(&mounted.root, "route-0")?
        .ok_or("route")?;
    let source = mounted
        .ui
        .find_descendant(&route, "source")?
        .ok_or("source")?;
    let select = mounted
        .ui
        .find_descendant(&source, "selector")?
        .ok_or("selector")?;
    let mut d = Driver::new(&mut mounted.ui);
    let control = d
        .exposed_part(&select, "control")
        .map_err(|e| e.to_string())?;
    let options = d
        .exposed_part(&select, "options")
        .map_err(|e| e.to_string())?;
    assert_eq!(chosen(&mut d, &control)?, "None");
    d.click(&control).map_err(|e| e.to_string())?;
    let items = d.semantics(&options).map_err(|e| e.to_string())?.items;
    let named = |index: usize| {
        items.get(index).map(|item| {
            (
                item.group.clone().unwrap_or_default(),
                item.name.clone().unwrap_or_default(),
            )
        })
    };
    assert_eq!(named(0), Some((String::new(), "None".into())));
    assert_eq!(named(1), Some(("Macros".into(), "Velocity".into())));
    assert!(
        !items
            .iter()
            .any(|item| item.name.as_deref().is_some_and(|n| n.contains(" · ")))
    );
    let out = items
        .iter()
        .position(|item| {
            item.group.as_deref() == Some("LFO 1") && item.name.as_deref() == Some("Out")
        })
        .ok_or("LFO 1 › Out")?;
    // The keyboard passes over the headings, one option per step.
    for _ in 0..out {
        d.key(KeyCode::ArrowDown).map_err(|e| e.to_string())?;
    }
    d.key(KeyCode::Enter).map_err(|e| e.to_string())?;
    d.settle().map_err(|e| e.to_string())?;
    let written = song.borrow().core.snapshot().document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| n.id == node.id)
        .map(|n| serde_json::to_value(&n.definition))
        .transpose()?
        .ok_or("matrix")?;
    assert_eq!(
        written["mod_matrix"]["slots"][0]["source"],
        json!({"signal": {"node": "60", "port": "out"}})
    );
    let mut d = Driver::new(&mut mounted.ui);
    assert_eq!(chosen(&mut d, &control)?, "LFO 1 › Out");
    Ok(())
}

/// A new matrix shows one route to fill. Choosing both ends shows the next,
/// the status follows the owned-patch limits, and Remove clears the slot in
/// one edit, which hides the extra route again.
#[test]
fn routes_appear_as_they_are_filled_and_remove_in_one_edit() -> Result<(), Error> {
    let (song, node) = matrix_document()?;
    let mut mounted = mount_in_graph(&song, &node)?;
    assert_eq!(mounted.routes(), [0]);
    assert_eq!(mounted.route_text(0, "heading")?, "New route");
    assert_eq!(mounted.route_text(0, "status")?, "");

    let lfo = r#"{"signal":{"node":"60","port":"out"}}"#;
    let envelope = r#"{"signal":{"node":"44","port":"out"}}"#;
    let oscillator = r#"{"signal":{"node":"42","port":"out"}}"#;
    let cutoff = r#"{"node":"43","parameter":{"native":"cutoff"}}"#;
    route_write(&song, &node, &[("/slots/0/source", lfo)])?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.routes(), [0, 1]);
    assert_eq!(mounted.route_text(0, "heading")?, "Route 1");
    assert_eq!(mounted.route_text(0, "status")?, "Choose a destination");

    route_write(&song, &node, &[("/slots/0/destination", cutoff)])?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.route_text(0, "status")?, "Zero amount");
    route_write(&song, &node, &[("/slots/0/amount", "-0.25")])?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.route_text(0, "status")?, "Playable");
    // Under Stage 8, an audio oscillator output is still not a control
    // modulation source, whereas an envelope control output is playable.
    route_write(&song, &node, &[("/slots/0/source", oscillator)])?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.route_text(0, "status")?, "Source not played");
    route_write(&song, &node, &[("/slots/0/source", envelope)])?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.route_text(0, "status")?, "Playable");
    route_write(&song, &node, &[("/slots/0/enabled", "false")])?;
    Driver::new(&mut mounted.ui)
        .settle()
        .map_err(|e| e.to_string())?;
    assert_eq!(mounted.route_text(0, "status")?, "Off");

    // The tree's rows edit the same fields: their lists name the choices.
    let tree = mounted
        .ui
        .find_descendant(&mounted.root, "tree")?
        .ok_or("tree")?;
    let row = mounted
        .ui
        .find_descendant(&tree, "slots-0-source")?
        .ok_or("tree row")?;
    let select = mounted.ui.find_descendant(&row, "select")?.ok_or("list")?;
    assert_eq!(
        chosen(&mut Driver::new(&mut mounted.ui), &select)?,
        "Envelope 1 › Out"
    );

    let before = revision(&song);
    let route = mounted
        .ui
        .find_descendant(&mounted.root, "route-0")?
        .ok_or("route")?;
    let remove = mounted
        .ui
        .find_descendant(&route, "button")?
        .ok_or("remove")?;
    let mut driver = Driver::new(&mut mounted.ui);
    driver.click(&remove).map_err(|e| e.to_string())?;
    driver.settle().map_err(|e| e.to_string())?;
    assert_eq!(revision(&song), before + 1);
    for (path, value) in [
        ("/slots/0/source", Value::Null),
        ("/slots/0/destination", Value::Null),
        ("/slots/0/amount", json!(0.0)),
        ("/slots/0/enabled", json!(true)),
    ] {
        assert_eq!(read_back(&song, &node, path)?, value, "{path}");
    }
    assert_eq!(mounted.routes(), [0]);
    assert_eq!(mounted.route_text(0, "heading")?, "New route");
    Ok(())
}

/// A source the graph does not offer, such as another node's parameter, is
/// kept and named instead of being replaced.
#[test]
fn a_source_the_graph_does_not_offer_is_kept_and_named() -> Result<(), Error> {
    let (song, node) = matrix_document()?;
    let kept = r#"{"parameter":{"address":{"node":"43","parameter":{"native":"resonance"}},"layer":"base"}}"#;
    route_write(&song, &node, &[("/slots/2/source", kept)])?;
    // A card is built from the document as it is when the card is made.
    let node = song.borrow().core.snapshot().document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| n.id == node.id)
        .ok_or("matrix")?
        .clone();
    let mut mounted = mount_in_graph(&song, &node)?;
    // The first free slot is the new route; the slot between stays hidden.
    assert_eq!(mounted.routes(), [0, 2]);
    assert_eq!(mounted.route_text(2, "status")?, "Choose a destination");
    let tree = mounted
        .ui
        .find_descendant(&mounted.root, "tree")?
        .ok_or("tree")?;
    let row = mounted
        .ui
        .find_descendant(&tree, "slots-2-source")?
        .ok_or("tree row")?;
    let select = mounted.ui.find_descendant(&row, "select")?.ok_or("list")?;
    assert_eq!(
        chosen(&mut Driver::new(&mut mounted.ui), &select)?,
        "Filter 1 · resonance (Base value)"
    );
    assert!(read_back(&song, &node, "/slots/2/source")?.is_object());
    Ok(())
}

/// Under Stage 8, a route plays from control signals (including cabled LFOs),
/// macros, or physical parameter layers into any supported parameter on an
/// active node, and refuses audio sources or destinations outside the active
/// component.
#[test]
fn route_status_follows_cables_at_both_ends() -> Result<(), Error> {
    let lfo = r#"{"signal":{"node":"60","port":"out"}}"#;
    let mod_wheel = r#"{"macro":"mod_wheel"}"#;
    let cutoff = r#"{"node":"43","parameter":{"native":"cutoff"}}"#;
    let resonance = r#"{"node":"43","parameter":{"native":"resonance"}}"#;
    let status = |song: Rc<RefCell<Song>>,
                  node: GraphNode,
                  source: &str,
                  destination: &str|
     -> Result<String, Error> {
        let mut mounted = mount_in_graph(&song, &node)?;
        route_write(
            &song,
            &node,
            &[
                ("/slots/0/source", source),
                ("/slots/0/destination", destination),
                ("/slots/0/amount", "0.5"),
            ],
        )?;
        Driver::new(&mut mounted.ui)
            .settle()
            .map_err(|e| e.to_string())?;
        mounted.route_text(0, "status")
    };
    let (song, node) = matrix_document()?;
    assert_eq!(status(song, node, lfo, cutoff)?, "Playable");

    // Stage 8 executes cabled LFOs (including Envelope -> LFO rate_cv) and
    // macros into Filter resonance.
    let (song, node) = matrix_document_with(|graph| {
        graph["edges"]
            .as_array_mut()
            .ok_or("edges")?
            .push(json!({"id": "90",
            "from": {"node": "44", "port": "out"}, "to": {"node": "60", "port": "rate_cv"}}));
        Ok(())
    })?;
    assert_eq!(status(song, node, lfo, cutoff)?, "Playable");

    let (song, node) = matrix_document()?;
    assert_eq!(status(song, node, mod_wheel, resonance)?, "Playable");

    let (song, node) = matrix_document_with(|graph| {
        let edges = graph["edges"].as_array_mut().ok_or("edges")?;
        edges.retain(|e| e["from"]["node"] != "43" && e["to"]["node"] != "43");
        Ok(())
    })?;
    assert_eq!(status(song, node, lfo, cutoff)?, "Destination not played");
    Ok(())
}

/// Two routes with distinct playback outcomes. Read the updated node after both edits.
fn routed_matrix() -> Result<(Rc<RefCell<Song>>, GraphNode), Error> {
    let (song, node) = matrix_document()?;
    route_write(
        &song,
        &node,
        &[
            (
                "/slots/0/source",
                r#"{"signal":{"node":"60","port":"out"}}"#,
            ),
            (
                "/slots/0/destination",
                r#"{"node":"43","parameter":{"native":"cutoff"}}"#,
            ),
            ("/slots/0/amount", "0.4"),
        ],
    )?;
    route_write(
        &song,
        &node,
        &[
            ("/slots/1/source", r#"{"macro":"mod_wheel"}"#),
            (
                "/slots/1/destination",
                r#"{"node":"43","parameter":{"native":"resonance"}}"#,
            ),
            ("/slots/1/amount", "-0.25"),
        ],
    )?;
    let snapshot = song.borrow().core.snapshot();
    let current = snapshot.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|candidate| candidate.id == node.id)
        .ok_or("matrix")?
        .clone();
    Ok((song, current))
}

/// The matrix card with two routes and the next free slot.
#[test]
#[ignore = "writes an image to STUDIO_SHEET"]
fn contact_sheet_matrix() -> Result<(), Error> {
    let directory = std::env::var("STUDIO_SHEET")?;
    let (song, node) = routed_matrix()?;
    let graph = song.borrow().core.snapshot().document().data().instruments[0]
        .patch
        .graph
        .clone();
    let names = crate::views::patch::PatchNames::new(&graph.nodes)?;
    let scope = super::Scope {
        graph: &graph,
        names: &names,
        show: None,
        edit: None,
    };
    let mut ui = Runtime::new();
    ui.set_viewport(Viewport::new(700., 1400., 1.)?)?;
    if std::env::var_os("STUDIO_LIGHT").is_some() {
        ui.theme().set_mode(pert_ui::ThemeMode::Light)?;
    }
    let mut live = Live::default();
    let shown = panel(
        &mut ui,
        &song,
        &node,
        "Mod matrix 1",
        Links::default(),
        Some(&scope),
        &mut live,
    )?;
    mount_frame(&mut ui, "mod_matrix", "Mod matrix 1", shown.content)?;
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    ui.set_capture_support(true);
    let pending = ui.request_capture(CaptureRequest::new(CaptureTarget::window(
        &ui.primary_window(),
    )));
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    CpuRenderer::new().serve_captures(&mut ui);
    let capture = pending
        .try_reply()
        .map_err(|e| e.to_string())?
        .value
        .map_err(|e| e.to_string())?;
    std::fs::write(
        format!("{directory}/mod_matrix-routes.png"),
        capture.image.encode_png(),
    )?;
    Ok(())
}
