//! Cards and tree rows for a node, from its fields and their plan.
use super::{
    binding::{Control, Live, Target, control},
    cell::{Marks, NumberCell},
    editor,
    field::{self, Field, Readout},
    number::{NumberValue, Place},
    plan::{self, Plan, Section},
    routes::{self, Choices, Scope},
};
use crate::{
    components::ProgressiveKnob,
    document::{Error, app_error},
    song::Song,
    views::outline::{Outline, OutlineContent, PortLinks, RowStyle},
};
use pert_ui::{
    Collapsible, ColumnMinimum, Dynamic, Grid, TextSource, Toggle, Tooltip, Track,
    parameter::Parameter, prelude::*,
};
use pert_ui_extras::{ArcOrigin, Knob};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_project_v2::{
    authoring::{
        parameter_fields::{self, ParameterOwner},
        presentation,
    },
    graph::{GraphNode, NodeDefinition},
    identity::NodeId,
};

/// What modulates a card's fields, by field key, `cutoff`.
#[derive(Default)]
pub(in crate::views) struct Links {
    /// Incoming cables.
    pub cables: Vec<(String, PortLinks)>,
    /// The fields Mod Matrix routes target, as they change.
    pub routed: Option<pert_ui::ReadSignal<Vec<String>>>,
}

impl Links {
    fn of(&self, key: &str) -> Option<&PortLinks> {
        self.cables
            .iter()
            .find(|(field, _)| field == key)
            .map(|(_, links)| links)
    }
}

/// A field whose starting value can be restored.
pub(crate) struct Resettable {
    pub key: String,
    pub label: String,
    pub detail: String,
}

pub(crate) fn resettable(definition: &NodeDefinition) -> Result<Vec<Resettable>, Error> {
    let owner = match definition {
        NodeDefinition::Script(script) => ParameterOwner::Script {
            definition: script,
            hosted: false,
        },
        other => ParameterOwner::Native(other),
    };
    Ok(field::read(owner)?
        .into_iter()
        .filter(|field| field.reset != field.value)
        .map(|field| Resettable {
            key: field.key().to_owned(),
            detail: format!(
                "{} → {}",
                field.shown(&field.value),
                field.shown(&field.reset)
            ),
            label: field.label,
        })
        .collect())
}

pub(in crate::views) struct ModulePanel {
    pub content: Element,
    pub title: TextSource,
    pub fields: Vec<(String, OutlineContent)>,
}

/// One field with the controls that edit it.
pub(super) struct Part {
    pub target: Target,
    /// The address relative to the node, `segments/2/level`.
    pub name: String,
    key: String,
    label: String,
    caption: String,
    help: TextSource,
    hint: TextSource,
    readout: Readout,
    pub control: Control,
    travel: Option<field::Travel>,
    /// A whole number whose declared travel is short enough for a dial. Read
    /// from the register, not the bound value, so a typed value outside the
    /// travel does not change the control when the document is reopened.
    dialled: bool,
}

// A typed value can replace the parameter scale. Recompute the preferred
// arc and reset tick on the new scale, without rebuilding during previews.
fn dial(parameter: Parameter<f32>, travel: Option<field::Travel>) -> Element {
    let revision = match parameter.snapshot().map(|state| state.revision) {
        Ok(revision) => revision,
        Err(error) => return Label::new(error.to_string()).key("error"),
    };
    Dynamic::new(revision, move |_, _| {
        match dial_face(&parameter, travel.as_ref()) {
            Ok(knob) => knob.key("knob"),
            Err(error) => Label::new(error.to_string()).key("error"),
        }
    })
    .key("dial-scale")
}

fn dial_face(
    parameter: &Parameter<f32>,
    travel: Option<&field::Travel>,
) -> Result<Knob<f32>, Error> {
    let spec = parameter.spec()?;
    let mut knob = Knob::new(parameter.clone()).show_effective(true);
    if spec.minimum() < 0. && spec.maximum() > 0. && spec.default_value() == 0. {
        knob = knob.arc_origin(ArcOrigin::Default);
    }
    if let Some(travel) = travel
        && (spec.minimum() < travel.minimum || spec.maximum() > travel.maximum)
    {
        let start = spec.normalize(&travel.minimum)?;
        let end = spec.normalize(&travel.maximum)?;
        // Extreme typed values can compress both ends into the same pixel.
        if start < end {
            knob = knob.working_range(start, end)?;
        }
        knob = knob.markers([spec.normalize(&spec.default_value())?]);
    }
    Ok(knob)
}

impl Part {
    fn new(ui: &mut Runtime, target: Target, field: Field, live: &mut Live) -> Result<Self, Error> {
        let dialled = matches!(
            field.kind,
            field::Kind::Step { minimum, maximum } if maximum - minimum < DIALLED_VALUES
        );
        let travel = match &field.kind {
            field::Kind::Dial(travel) => Some(travel.clone()),
            _ => None,
        };
        let control = control(ui, &target, &field, live)?;
        let tooltip = |text: String| -> Result<TextSource, Error> {
            let readout = field.readout.clone();
            Ok(match &control {
                Control::Dial(bound) => bound
                    .parameter
                    .snapshot()
                    .map(move |s| {
                        let value = readout.exact(s.preview.unwrap_or(s.base));
                        format!("{text}\nValue: {}", readout.with_unit(&value))
                    })?
                    .into(),
                Control::Step(bound) => bound
                    .parameter
                    .snapshot()
                    .map(move |s| {
                        let value = s.preview.unwrap_or(s.base).to_string();
                        format!("{text}\nValue: {}", readout.with_unit(&value))
                    })?
                    .into(),
                _ => text.into(),
            })
        };
        let name = field.key().to_owned();
        let key = name.replace('/', "-");
        let help = tooltip(field.help)?;
        let hint = tooltip(field.hint)?;
        Ok(Self {
            travel,
            dialled,
            control,
            name,
            key,
            label: field.label,
            caption: field.caption,
            help,
            hint,
            readout: field.readout,
            target,
        })
    }

    fn number(&self, place: Place) -> Option<Element> {
        self.number_of(&self.control, place)
    }

    fn number_of(&self, control: &Control, place: Place) -> Option<Element> {
        let (target, readout) = (self.target.clone(), self.readout.clone());
        Some(match control {
            Control::Dial(bound)
            | Control::Choice {
                exact: Some(bound), ..
            } => NumberValue::new(bound.clone(), target, readout, &self.label, place).key("value"),
            Control::Step(bound) => {
                NumberValue::new(bound.clone(), target, readout, &self.label, place).key("value")
            }
            _ => return None,
        })
    }

    /// The control as one cell of a card.
    pub(super) fn cell(&self, links: Option<&Links>) -> Element {
        let routed = links.and_then(|links| links.routed.clone());
        let links = links.and_then(|links| links.of(&self.key));
        let anchor = match &self.control {
            Control::Dial(bound) => {
                let knob = match self.travel.as_ref().and_then(|travel| travel.scale) {
                    Some(scale) => {
                        Element::new("knob", ProgressiveKnob::new(bound.parameter.clone(), scale))
                    }
                    None => dial(bound.parameter.clone(), self.travel.clone()),
                };
                self.number(Place::Cell).map(|value| {
                    NumberCell::new(
                        &self.caption,
                        Some(knob),
                        value,
                        links.map(PortLinks::element),
                        marks(links),
                    )
                    .routed(routed.clone(), &self.key)
                    .key("cell")
                })
            }
            // A short count turns on a dial, a detent per value; a register,
            // mask or seed keeps the stepper, whose text takes any value.
            Control::Step(bound) if self.dialled => {
                let centered = bound.parameter.spec().is_ok_and(|spec| {
                    spec.minimum() < 0 && spec.maximum() > 0 && spec.default_value() == 0
                });
                let knob = Knob::new(bound.parameter.clone()).arc_origin(if centered {
                    ArcOrigin::Default
                } else {
                    ArcOrigin::Minimum
                });
                self.number(Place::Cell).map(|value| {
                    NumberCell::new(
                        &self.caption,
                        Some(knob.key("knob")),
                        value,
                        links.map(PortLinks::element),
                        marks(links),
                    )
                    .routed(routed.clone(), &self.key)
                    .key("cell")
                })
            }
            Control::Step(_) => self.number(Place::Stepper).map(|value| {
                NumberCell::new(
                    &self.caption,
                    None,
                    value,
                    links.map(PortLinks::element),
                    marks(links),
                )
                .routed(routed.clone(), &self.key)
                .key("cell")
            }),
            _ => None,
        };
        let anchor = anchor.unwrap_or_else(|| self.compact(&self.caption));
        Tooltip::new(anchor, self.hint.clone()).key(self.key.clone())
    }

    /// The control alone, for a table cell or a row that has its own caption.
    pub(super) fn compact(&self, caption: &str) -> Element {
        match &self.control {
            Control::Dial(_) | Control::Step(_) => self
                .number(Place::Row)
                .unwrap_or_else(|| Label::new(String::new()).key("value")),
            Control::Switch(bound) => Toggle::for_parameter(bound.parameter.clone())
                .label(caption.to_owned())
                .key("toggle"),
            Control::Choice { choice, .. } => select(&choice.parameter, caption),
            Control::Reference(token) => reference(token, &self.target),
        }
    }

    fn outline(self: Rc<Self>, links: Option<Rc<Links>>, row_key: String) -> OutlineContent {
        OutlineContent::Control {
            label: self.label.clone(),
            build: Rc::new(move |style| self.row(links.as_deref(), &row_key, style)),
        }
    }

    fn decimal(&self, parameter: &Parameter<f32>) -> Element {
        match pert_ui::InlineDecimal::for_parameter(parameter.clone())
            .step(self.readout.inspector_step())
        {
            Ok(field) => field
                .format(self.readout.inspector_format())
                .unit(self.readout.unit.to_string())
                .key("value"),
            Err(error) => Label::new(error.to_string()).key("step-error"),
        }
    }

    fn property(&self) -> Element {
        match &self.control {
            Control::Dial(bound) => self.decimal(&bound.parameter),
            Control::Step(bound) => pert_ui::InlineInteger::for_parameter(bound.parameter.clone())
                .unit(self.readout.unit.to_string())
                .key("value"),
            Control::Choice { choice, exact } => {
                let shown = choice.parameter.clone();
                let select = Dynamic::new(shown.snapshot(), move |cx, _| {
                    pert_ui::Select::for_parameter(cx, shown.clone()).key("selector")
                })
                .key("choice");
                match exact {
                    Some(bound) => Column::new([select, self.decimal(&bound.parameter)])
                        .align(pert_ui::Align::Stretch)
                        .gap(4)
                        .key("options"),
                    None => select,
                }
            }
            Control::Switch(_) | Control::Reference(_) => self.compact(""),
        }
    }

    fn row(&self, links: Option<&Links>, row_key: &str, style: RowStyle) -> Element {
        if style == RowStyle::Property {
            return Tooltip::new(self.property(), self.help.clone()).key(row_key);
        }
        let mut items = Vec::new();
        match &self.control {
            Control::Switch(_) => items.push(self.compact(&self.label)),
            Control::Choice { .. } => {
                items.push(self.compact(&self.label));
                items.extend(self.number(Place::Row));
            }
            _ => {
                items.push(Label::new(self.label.clone()).key("caption"));
                items.push(self.compact(""));
            }
        }
        if !self.readout.unit.is_empty() && items.iter().any(|item| item.key() == "value") {
            items.push(Label::new(self.readout.unit.to_string()).key("unit"));
        }
        if let Some(links) = links.and_then(|links| links.of(&self.key)) {
            items.push(links.element());
        }
        Tooltip::new(
            Row::new(items).gap(4).key(row_key).slot("row"),
            self.help.clone(),
        )
        .key("parameter")
    }
}

fn select(parameter: &Parameter<pert_ui::parameter::ChoiceId>, caption: &str) -> Element {
    let shown = parameter.clone();
    let caption = caption.to_owned();
    Dynamic::new(parameter.snapshot(), move |cx, _| {
        let select = pert_ui::InlineSelect::for_parameter(cx, shown.clone());
        if caption.is_empty() {
            select.key("selector")
        } else {
            select.label(caption.clone()).key("selector")
        }
    })
    .key("choice")
}

fn reference(token: &Signal<String>, target: &Target) -> Element {
    let (token, target) = (token.clone(), target.clone());
    Dynamic::new(token.read_only(), move |_, text| {
        let target = target.clone();
        pert_ui::InlineText::controlled(text.clone(), move |_, typed| {
            // A refusal is reported by the target, and the old token stays.
            if target.write(target.revision(), typed.trim()).is_ok() {
                crate::song::follow_field(&target.owner, target.node, &target.path)
                    .map_err(app_error)?;
            }
            Ok(())
        })
        .key("value")
    })
    .key("reference")
}

fn table(parts: &[Part], table: &plan::Table) -> Result<Element, Error> {
    let mut children = vec![Label::new(String::new()).key("corner")];
    for (index, caption) in table.columns.iter().enumerate() {
        children.push(
            Label::new(caption.clone())
                .style(pert_ui::TextStyle::Caption)
                .key(format!("column-{index}")),
        );
    }
    for (number, row) in table.rows.iter().enumerate() {
        children.push(
            Label::new((number + table.first).to_string())
                .style(pert_ui::TextStyle::Caption)
                .key(format!("row-{number}")),
        );
        for (column, index) in row.iter().enumerate() {
            let cell = index.and_then(|index| parts.get(index)).map(|part| {
                let unit = part.readout.unit.to_string();
                let mut items = vec![part.compact("")];
                if !unit.is_empty() {
                    items.push(
                        Label::new(unit)
                            .style(pert_ui::TextStyle::Caption)
                            .key("unit"),
                    );
                }
                Tooltip::new(Row::new(items).gap(2).key("cell"), part.hint.clone())
                    .key(part.key.clone())
            });
            children.push(cell.unwrap_or_else(|| {
                Label::new(String::new()).key(format!("empty-{number}-{column}"))
            }));
        }
    }
    let tracks = vec![Track::CONTENT; table.columns.len() + 1];
    Ok(Collapsible::new(
        format!("{} ({})", table.title, table.rows.len()),
        Grid::new(tracks, children)?.gap(6).key("rows"),
    )
    .expanded(table.rows.len() <= plan::OPEN_ROWS)
    .persist(false)
    .key(format!(
        "table-{}",
        table.title.to_lowercase().replace(' ', "-")
    )))
}

/// The most values a stepped field may have and still turn on a dial.
const DIALLED_VALUES: i64 = 128;

/// One group's controls. Every group shares the plan's columns.
fn group_content(
    parts: &[Part],
    section: &Section,
    columns: usize,
    cell: ColumnMinimum,
    links: Option<&Links>,
    shown: &Shown<'_>,
) -> Result<Vec<Element>, Error> {
    let visible = |index: &usize| {
        parts
            .get(*index)
            .is_some_and(|part| !shown.hides(&part.name))
    };
    let section = &Section {
        place: section.place,
        changed: section.changed,
        choices: section.choices.iter().copied().filter(visible).collect(),
        numbers: section.numbers.iter().copied().filter(visible).collect(),
        switches: section.switches.iter().copied().filter(visible).collect(),
        references: section.references.iter().copied().filter(visible).collect(),
        tables: Vec::new(),
    };
    let at = |indices: &[usize]| -> Vec<Element> {
        indices
            .iter()
            .filter_map(|index| parts.get(*index))
            .map(|part| part.cell(links))
            .collect()
    };
    let mut content = Vec::new();
    let wide = if columns >= 4 { 2 } else { columns };
    for (key, span, indices) in [
        ("choices", wide, &section.choices),
        ("numbers", 1, &section.numbers),
        ("switches", wide, &section.switches),
    ] {
        if !indices.is_empty() {
            let count = std::num::NonZeroU16::new(u16::try_from(columns)?).ok_or("no columns")?;
            let span = std::num::NonZeroU16::new(u16::try_from(span)?).ok_or("no span")?;
            let cells = at(indices)
                .into_iter()
                .map(|element| element.with_column_span(span));
            content.push(
                Grid::equal(count, cell, cells)?
                    .row_gap(super::cell::ROW_GAP)
                    .column_gap(0)
                    .key(key),
            );
        }
    }
    for index in &section.references {
        if let Some(part) = parts.get(*index) {
            content.push(
                Row::new([
                    Label::new(part.caption.clone())
                        .style(pert_ui::TextStyle::Caption)
                        .key("caption"),
                    part.cell(None),
                ])
                .gap(4)
                .key(format!("reference-{}", part.key)),
            );
        }
    }
    // A table stays while any of its fields is not shown by an editor.
    for rows in shown
        .section
        .tables
        .iter()
        .filter(|table| table.rows.iter().flatten().flatten().any(&visible))
    {
        content.push(table(parts, rows)?);
    }
    Ok(content)
}

/// Which of a card's fields an editor draws instead, and the editors each
/// group opens with.
struct Shown<'a> {
    section: &'a Section,
    hidden: &'a [fn(&str) -> bool],
}

impl Shown<'_> {
    fn hides(&self, name: &str) -> bool {
        self.hidden.iter().any(|hides| hides(name))
    }
}

/// A card's groups. A titled group has a heading, and an advanced one folds.
fn sections(
    parts: &[Part],
    plan: &Plan,
    links: Option<&Links>,
    prefix: &str,
    hidden: &[fn(&str) -> bool],
    mut editors: Vec<(usize, Element)>,
    cell: ColumnMinimum,
) -> Result<Vec<Element>, Error> {
    let mut shown = Vec::new();
    for (index, section) in plan.sections.iter().enumerate() {
        let key = format!("{prefix}group-{}", section.place.group);
        let mut content: Vec<Element> = Vec::new();
        while let Some(at) = editors.iter().position(|(group, _)| *group == index) {
            content.push(editors.remove(at).1);
        }
        let fields = Shown { section, hidden };
        content.extend(group_content(
            parts,
            section,
            plan.columns,
            cell,
            links,
            &fields,
        )?);
        if section.place.advanced {
            shown.push(
                Collapsible::new(
                    section.place.title,
                    Column::new(content).gap(6).key("fields"),
                )
                .expanded(section.open())
                .persist(false)
                .key(key),
            );
            continue;
        }
        let mut items = Vec::new();
        if !section.place.title.is_empty() {
            items.push(
                Label::new(section.place.title)
                    .style(pert_ui::TextStyle::Caption)
                    .color_role(pert_ui::ColorRole::Muted)
                    .key("heading"),
            );
        }
        items.push(Column::new(content).gap(6).key("fields"));
        shown.push(Column::new(items).gap(2).key(key));
    }
    Ok(shown)
}

/// Keep the same authored ordering and hosted Script identities as the card.
pub(crate) fn field_details(node: &GraphNode) -> Vec<Element> {
    let mut details = Vec::new();
    for group in groups(node.id, &node.definition) {
        let fields = match field::read(group.owner) {
            Ok(fields) => fields,
            Err(error) => {
                details.push(
                    Label::new(format!("Field metadata unavailable. {error}"))
                        .key(format!("error-{}", group.node.as_u64())),
                );
                continue;
            }
        };
        for field in fields {
            let name = format!("{}{}", group.prefix, field.label);
            let item = |key: &str, label: &str, value: String| {
                Property::new(key, label.to_owned(), Label::new(value).key("value"))
            };
            let descriptor = PropertyGrid::new([
                item("base", "Base", field.shown(&field.value)),
                item("reset", "Reset", field.shown(&field.reset)),
                item("native", "Native", field.value.to_string()),
                item("node", "Node ID", group.node.as_u64().to_string()),
                item("path", "Path", field.path.clone()),
            ]);
            let key = format!("field-{}{}", group.node.as_u64(), field.path);
            let changed = if field.value == field.reset {
                ""
            } else {
                " •"
            };
            details.push(
                Collapsible::new(
                    format!("{name}{changed}"),
                    Column::new([
                        descriptor.key("descriptor"),
                        Label::new(field.help)
                            .style(pert_ui::TextStyle::Caption)
                            .key("help"),
                    ])
                    .gap(6)
                    .align(pert_ui::Align::Stretch)
                    .key("detail"),
                )
                .expanded(false)
                .key(key),
            );
        }
    }
    details
}

/// A node's own fields, and those of the Scripts it hosts.
struct Group<'a> {
    node: NodeId,
    owner: ParameterOwner<'a>,
    prefix: String,
}

fn groups(node: NodeId, definition: &NodeDefinition) -> Vec<Group<'_>> {
    match definition {
        NodeDefinition::Script(script) => vec![Group {
            node,
            owner: ParameterOwner::Script {
                definition: script,
                hosted: false,
            },
            prefix: String::new(),
        }],
        _ => {
            let mut groups = vec![Group {
                node,
                owner: ParameterOwner::Native(definition),
                prefix: String::new(),
            }];
            if let NodeDefinition::ModMatrix(matrix) = definition {
                groups.extend(matrix.slots().iter().filter_map(|slot| {
                    let script = slot.script.as_ref()?;
                    Some(Group {
                        node: script.id(),
                        owner: ParameterOwner::Script {
                            definition: script.definition(),
                            hosted: true,
                        },
                        prefix: format!("slot-{}/", slot.position.as_u8() + 1),
                    })
                }));
            }
            groups
        }
    }
}

pub(in crate::views) fn panel(
    ui: &mut Runtime,
    owner: &Rc<RefCell<Song>>,
    node: &GraphNode,
    name: &str,
    links: Links,
    scope: Option<&Scope<'_>>,
    live: &mut Live,
) -> Result<ModulePanel, Error> {
    let status = ui.signal(String::new());
    // A history rebuild supplies new parameter bindings. Remount the inner
    // controls even when the tree retains its keyed rows. The "row" slot
    // keeps the workspace path independent of this local mount key.
    let revision = owner.borrow().core.snapshot().revision().ordinal();
    let links = Rc::new(links);
    let mut content = Vec::new();
    let mut tree = Vec::new();
    let mut title = TextSource::from(name.to_owned());
    for group in groups(node.id, &node.definition) {
        // A root Script's source and bindings are edited in the Script editor.
        if let (ParameterOwner::Script { hosted: false, .. }, Some(edit)) =
            (&group.owner, scope.and_then(|scope| scope.edit.clone()))
        {
            let id = group.node;
            content.push(pert_ui::Button::new("Edit source", move |_| edit(id)).key("edit-script"));
        }
        let registered = match group.owner {
            ParameterOwner::Native(definition) => {
                editor::registered(&ParameterOwner::Native(definition).variant()?)
            }
            ParameterOwner::Script { .. } => Vec::new(),
        };
        // A matrix routes within its graph: its references become choices.
        let matrix = match (group.owner, scope) {
            (ParameterOwner::Native(NodeDefinition::ModMatrix(matrix)), Some(scope)) => {
                Some((matrix, Rc::new(Choices::new(scope, group.node)?), scope))
            }
            _ => None,
        };
        let fields = match field::read(group.owner) {
            Ok(mut fields) => {
                if let Some((_, choices, scope)) = &matrix {
                    choices.apply(&mut fields, scope);
                }
                fields
            }
            // A Script that does not compile has no fields until it does.
            Err(error) => {
                let text = format!("Script parameters: {error}");
                content.push(
                    Label::new(text.clone()).key(format!("declaration-{}", group.node.as_u64())),
                );
                tree.push((
                    format!("{}declaration", group.prefix),
                    OutlineContent::Text(text.into()),
                ));
                continue;
            }
        };
        let plan = plan::plan(&fields);
        let mut parts = Vec::new();
        let keys: Vec<_> = fields.iter().map(|f| f.key().to_owned()).collect();
        for field in fields {
            let target = Target {
                owner: owner.clone(),
                node: group.node,
                path: field.path.clone(),
                status: status.clone(),
            };
            parts.push(Part::new(ui, target, field, live)?);
        }
        if let Some(shape) = parts.iter().find(|part| part.key == "waveform")
            && let Control::Choice { choice, .. } = &shape.control
        {
            title = titled(name, &choice.parameter)?;
        }
        let mut editors = Vec::new();
        let mut hidden = Vec::new();
        for registered in registered {
            let Some(anchor) = parts.iter().position(|part| part.name == registered.anchor) else {
                continue;
            };
            let Some(section) = plan.sections.iter().position(|s| holds(s, anchor)) else {
                continue;
            };
            let fields = editor::Fields(
                parts
                    .iter()
                    .map(|part| (part.name.as_str(), &part.control, &part.target))
                    .collect(),
            );
            if let Some(shown) = editor::build(ui, registered.kind, &fields, plan.columns, live)? {
                editors.push((section, shown));
                hidden.push(registered.hides);
            }
        }
        if let Some((definition, choices, _)) = matrix
            && let Some(anchor) = parts.iter().position(|part| part.name == "grid_size")
            && let Some(section) = plan.sections.iter().position(|s| holds(s, anchor))
        {
            let commit = editor::Commit::new(ui, &parts[anchor].target, live)?;
            if let Some(list) = routes::list(
                ui,
                &parts,
                choices,
                definition,
                commit,
                scope.and_then(|scope| scope.show.clone()),
            )? {
                editors.push((section, list));
                hidden.push(routes::hides);
            }
        }
        let prefix = group.prefix.replace('/', "-");
        if !prefix.is_empty() && !parts.is_empty() {
            content.push(
                Label::new(format!(
                    "Slot {}",
                    prefix.trim_matches(|c: char| !c.is_ascii_digit())
                ))
                .style(pert_ui::TextStyle::Caption)
                .key(format!("{prefix}heading")),
            );
        }
        content.extend(sections(
            &parts,
            &plan,
            Some(&links),
            &prefix,
            &hidden,
            editors,
            super::cell::minimum(),
        )?);
        // An LFO keeps both its rate and its division. Sync says which applies.
        if matches!(node.definition, NodeDefinition::Lfo(_))
            && let Some(sync) = parts.iter().find(|part| part.key == "tempo_sync")
            && let Control::Switch(bound) = &sync.control
        {
            let source = bound.parameter.snapshot().map(|state| {
                let field = if state.base { "Div" } else { "Rate" };
                format!("Authored cycle: {field}")
            })?;
            content.push(
                Label::new(source)
                    .style(pert_ui::TextStyle::Caption)
                    .key("cycle-source"),
            );
        }
        for (key, part) in keys.into_iter().zip(parts) {
            let row_key = format!("row-{}", revision.as_u64());
            let links = links.clone();
            let part = Rc::new(part);
            tree.push((
                format!("{}{key}", group.prefix),
                part.outline(Some(links), row_key),
            ));
        }
    }
    let refused = status.map(|text| !text.is_empty())?;
    content.push(
        pert_ui::View::new(Label::new(status.read_only()).key("text"))
            .visible_signal(refused)
            .key("field-diagnostic"),
    );
    Ok(ModulePanel {
        content: Column::new(content).gap(8).key("content"),
        title,
        fields: tree,
    })
}

/// A heading that follows the module's selected shape.
fn titled(
    name: &str,
    choice: &Parameter<pert_ui::parameter::ChoiceId>,
) -> Result<TextSource, Error> {
    let labels: BTreeMap<_, _> = choice
        .spec()?
        .options()
        .iter()
        .map(|option| (option.id().clone(), option.label().to_owned()))
        .collect();
    let name = name.to_owned();
    Ok(choice
        .snapshot()
        .map(move |state| {
            labels
                .get(&state.base)
                .map_or_else(|| name.clone(), |label| format!("{name} · {label}"))
        })?
        .into())
}

/// Project-owned graphs outside the instrument patch and channel canvases.
pub(crate) fn project_parameters(
    ui: &mut Runtime,
    owner: &Rc<RefCell<Song>>,
    live: &mut Live,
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
    let mut tree = Outline::default();
    let status = ui.signal(String::new());
    for (graph, name) in &graphs {
        tree.add("", &format!("graph-{}", graph.as_u64()), name.clone());
    }
    for (graph, id, parameters) in parameter_fields::nodes(document) {
        if !graphs.contains_key(&graph) {
            continue;
        }
        let variant = parameters.variant().map_err(|e| app_error(e.into()))?;
        let node = format!("node-{}", id.as_u64());
        tree.add(
            &format!("graph-{}", graph.as_u64()),
            &node,
            format!(
                "{} · {}",
                presentation::module(&variant).map_or(variant.as_str(), |m| m.name),
                id.as_u64()
            ),
        );
        let fields = match field::read(parameters) {
            Ok(fields) => fields,
            Err(error) => {
                tree.add(&node, &format!("{node}/error"), error.to_string());
                continue;
            }
        };
        for field in fields {
            let target = Target {
                owner: owner.clone(),
                node: id,
                path: field.path.clone(),
                status: status.clone(),
            };
            let key = format!("{node}{}", field.path);
            let part = Rc::new(Part::new(ui, target, field, live).map_err(app_error)?);
            tree.add_content(&node, &key, part.outline(None, "row".to_owned()));
        }
    }
    let selection = pert_ui::ListSelection::new(ui, pert_ui::SelectionMode::Single);
    let controller = pert_ui::TreeController::new(ui, selection, pert_ui::TreeSource::new(tree))?;
    for graph in graphs.keys() {
        controller.set_expanded(&format!("graph-{}", graph.as_u64()), true)?;
    }
    Ok(Column::new([
        pert_ui::Tree::new(&controller, MetricRole::ControlHeight)?.key("project-parameters-tree"),
        Label::new(status.read_only()).key("field-status"),
    ])
    .key("project-parameters"))
}

/// The source marks beside a modulated number.
fn marks(links: Option<&PortLinks>) -> Marks {
    links.map_or_else(Marks::default, |links| Marks {
        lfo: links.from_modulator,
        envelope: links.from_envelope,
    })
}

/// Whether a field is one of a section's.
fn holds(section: &Section, index: usize) -> bool {
    [
        &section.choices,
        &section.numbers,
        &section.switches,
        &section.references,
    ]
    .iter()
    .any(|indices| indices.contains(&index))
        || section
            .tables
            .iter()
            .any(|table| table.rows.iter().flatten().flatten().any(|i| *i == index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::{
        Viewport,
        parameter::{ParameterId, ParameterSpec},
        testing::Driver,
    };

    #[test]
    fn extended_dial_adds_a_reset_tick_and_only_a_resolvable_arc() -> Result<(), Error> {
        fn commands(min: f32, guided: bool) -> Result<usize, Error> {
            let mut ui = Runtime::new();
            ui.set_viewport(Viewport::new(60., 60., 1.)?)?;
            let spec = ParameterSpec::new("Cutoff", min, 20000., 1000.)?;
            let (parameter, _host) = ui.parameter(ParameterId::new(1, 1, "cutoff")?, spec)?;
            let travel = field::Travel {
                minimum: 20.,
                maximum: 20000.,
                curve: field::Curve::Linear,
                scale: None,
            };
            let knob = dial_face(&parameter, guided.then_some(&travel))?;
            ui.mount_tree(knob.key("knob"))?;
            Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
            Ok(ui.paint()?.commands().len())
        }
        // Compare with the same dial and mapping without guides. Each adds
        // one stroke. A very broad linear scale maps both limits to 1.
        for (min, strokes) in [(20., 0), (10., 2), (-f32::MAX, 1)] {
            assert_eq!(commands(min, true)?, commands(min, false)? + strokes);
        }
        Ok(())
    }
}
