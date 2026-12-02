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
use pert_ui::{Element, KeyCode, Runtime, SemanticValue, Viewport, prelude::*, testing::*};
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

#[path = "../../../../../crates/synth_project_v2/tests/support/native_configurations.rs"]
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
    } = panel(&mut ui, song, node, "Module", Links::default(), &mut live)?;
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
        self.ui
            .text_command(&value, pert_ui::TextCommand::BeginEdit)?;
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
        for field in described
            .iter()
            .filter(|f| f.cell().is_none() && !closed.contains(&f.place))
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
    // Unison's preferred travel is 1–7. Arrows stay inside it and typing may leave it.
    let mut configuration = configuration("oscillator")?;
    configuration["unison_voices"] = json!(7);
    let (song, node) = document("oscillator", &configuration)?;
    let mut mounted = mount(&song, &node)?;
    let value = mounted.part("content", "unison_voices", "value")?;
    mounted.ui.focus(&value)?;
    let mut driver = Driver::new(&mut mounted.ui);
    driver.key(KeyCode::ArrowUp).map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/unison_voices")?, 7);
    Driver::new(&mut mounted.ui)
        .key(KeyCode::ArrowDown)
        .map_err(|e| e.to_string())?;
    assert_eq!(read_back(&song, &node, "/unison_voices")?, 6);
    mounted.enter("content", "unison_voices", "12")?;
    assert_eq!(read_back(&song, &node, "/unison_voices")?, 12);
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
    mounted.enter("content", "input_levels-0", "-212.5")?;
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
        pert_ui::Knob::new(bound.parameter.clone()),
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

/// Cells share one width, and nothing on a card reaches past its edge.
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
    let mut widths = BTreeSet::new();
    for (variant, configuration) in cases() {
        if variant == "sampler" {
            continue;
        }
        let (song, node) = document(variant, &configuration)?;
        let Mounted { ui, root, _live } = mount(&song, &node)?;
        let content = ui.find_descendant(&root, "content")?.ok_or("content")?;
        let edge = ui.bounds(&content)?.ok_or("content bounds")?;
        visit(&ui, &content, edge.x() + edge.width(), &mut widths)?;
    }
    assert_eq!(widths.len(), 1, "{widths:?}");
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
fn long_tables_start_closed_and_short_ones_open() -> Result<(), Error> {
    for (variant, title, open) in [
        ("mixer", "table-inputs", true),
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
    let mut shown = BTreeSet::new();
    for _ in 0..2 {
        let mut driver = Driver::new(&mut mounted.ui);
        shown.insert(driver.semantics(&cycle).map_err(|e| e.to_string())?.name);
        driver.click(&toggle).map_err(|e| e.to_string())?;
        driver.settle().map_err(|e| e.to_string())?;
    }
    assert_eq!(shown.len(), 2);
    Ok(())
}

#[test]
fn dragging_a_dial_commits_and_escape_abandons_a_draft() -> Result<(), Error> {
    use pert_ui::{Point, PointerButton, PointerEvent, PointerKind};
    let (song, node) = document("filter", &configuration("filter")?)?;
    let mut mounted = mount(&song, &node)?;
    let before = read_back(&song, &node, "/cutoff")?;
    let knob = mounted.part("content", "cutoff", "knob")?;
    let bounds = mounted.ui.bounds(&knob)?.ok_or("knob bounds")?;
    let start = Point::new(
        bounds.x() + bounds.width() / 2.,
        bounds.y() + bounds.height() / 2.,
    )?;
    let end = Point::new(start.x(), start.y() - 12.)?;
    for (point, kind) in [
        (start, PointerKind::Press(PointerButton::Primary)),
        (end, PointerKind::Move),
        (end, PointerKind::Release(PointerButton::Primary)),
    ] {
        mounted.ui.pointer_input(PointerEvent::new(point, kind))?;
        Driver::new(&mut mounted.ui)
            .settle()
            .map_err(|e| e.to_string())?;
    }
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
            synth_core::PortDirection::Input => PortDirection::Input,
            synth_core::PortDirection::Output => PortDirection::Output,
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
        let shown = panel(&mut ui, &song, &node, variant, Links::default(), &mut live)?;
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
