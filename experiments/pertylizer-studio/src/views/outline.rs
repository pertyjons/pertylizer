//! Retained tree rows for the Studio instrument and module browsers.
use pert_ui::{Label, Row, RowItem, TextSource, TreeItems, parameter::Parameter, prelude::*};

#[derive(Clone)]
pub(super) struct CutoffLinks {
    pub count: usize,
    pub has_envelope: bool,
    pub has_lfo: bool,
    pub module: String,
    pub tree: std::rc::Weak<pert_ui::TreeController>,
    pub panels: pert_ui::ToolWindowController,
}
impl CutoffLinks {
    pub fn element(&self) -> Element {
        let links = self.clone();
        pert_ui::Link::new(self.count.to_string(), move |_| {
            let tree = links.tree.upgrade().ok_or(RuntimeError::Unmounted)?;
            links.panels.expand("modules")?;
            let connections = format!("{}/connections", links.module);
            let cutoff = format!("{connections}/cutoff_cv");
            for key in ["Processors", &links.module, &connections, &cutoff] {
                tree.set_expanded(key, true)?;
            }
            tree.selection().set_active(Some(cutoff.clone()))?;
            // Scrolling is best effort. Selection and highlighting already took effect.
            let _ = tree.reveal(cutoff)?;
            Ok(())
        })
        .leading_icon(pert_ui::Icon::Link)
        .style(pert_ui::TextStyle::Caption)
        .key("cutoff-links")
    }
}

#[derive(Clone)]
pub(super) enum OutlineContent {
    Described(String, Box<Self>),
    Custom(std::rc::Rc<dyn Fn() -> Element>),
    Text(TextSource),
    Exact(
        &'static str,
        &'static str,
        &'static str,
        super::numeric_value::NumericDomain,
        &'static synth_project_v2::authoring::parameter_domains::ParameterDomain,
        Parameter<f32>,
    ),
    Expandable {
        label: &'static str,
        key: &'static str,
        unit: &'static str,
        control: Parameter<f32>,
        travel: super::numeric_value::Travel,
        links: Option<CutoffLinks>,
    },
    Count(&'static str, Parameter<i64>),
    Toggle(&'static str, Parameter<bool>),
    Choice(&'static str, Parameter<pert_ui::ChoiceId>),
}

#[derive(Default)]
pub(crate) struct Outline {
    rows: Vec<(String, String, OutlineContent)>,
}

impl Outline {
    pub(super) fn add(&mut self, parent: &str, key: &str, label: impl Into<TextSource>) {
        self.add_content(parent, key, OutlineContent::Text(label.into()));
    }

    pub(super) fn add_content(&mut self, parent: &str, key: &str, content: OutlineContent) {
        self.rows.push((parent.to_owned(), key.to_owned(), content));
    }
}

impl TreeItems for Outline {
    fn roots(&self) -> Vec<String> {
        self.children("")
    }

    fn children(&self, key: &str) -> Vec<String> {
        self.rows
            .iter()
            .filter(|(parent, _, _)| parent == key)
            .map(|(_, key, _)| key.clone())
            .collect()
    }

    fn build(&self, key: &str) -> Option<RowItem> {
        let (_, _, label) = self.rows.iter().find(|(_, id, _)| id == key)?;
        Some(label.element().into())
    }
}
impl OutlineContent {
    pub(super) fn element(&self) -> Element {
        match self {
            Self::Custom(make) => make(),
            Self::Described(text, entry) => {
                pert_ui::Tooltip::new(entry.element(), text.clone()).key("parameter-help")
            }
            Self::Text(label) => Label::new(label.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("label"),
            Self::Exact(key, label, unit, domain, descriptor, control) => Row::new([
                pert_ui::Tooltip::new(
                    Label::new(*label).key("caption"),
                    crate::filter_controls::help(descriptor),
                )
                .key("field-help"),
                Element::new(
                    *key,
                    super::numeric_value::NumericValue::exact(control.clone(), label, *domain),
                ),
                Label::new(*unit).key("unit"),
            ])
            .gap(2)
            .key(format!("{key}-row")),
            Self::Expandable {
                label,
                key,
                unit,
                control,
                travel,
                links,
            } => {
                let mut items = vec![
                    travel.caption(label),
                    Element::new(
                        *key,
                        super::numeric_value::NumericValue::with_travel(
                            control.clone(),
                            label,
                            travel.clone(),
                        ),
                    ),
                    Label::new(*unit).key("unit"),
                ];
                if let Some(links) = links {
                    items.push(links.element());
                }
                Row::new(items).gap(2).key(format!("{key}-row"))
            }
            Self::Count(label, p) => pert_ui::InlineInteger::for_parameter(p.clone())
                .label(*label)
                .key("count"),
            Self::Toggle(label, control) => pert_ui::Toggle::for_parameter(control.clone())
                .label(*label)
                .key("toggle"),
            Self::Choice(label, control) => {
                let label = *label;
                let control = control.clone();
                pert_ui::Dynamic::new(control.snapshot(), move |cx, _| {
                    pert_ui::InlineSelect::for_parameter(cx, control.clone())
                        .label(label)
                        .key(format!("{}-selector", label.to_ascii_lowercase()))
                })
                .key(label.to_ascii_lowercase())
            }
        }
    }
}

pub(crate) const WARM_PAD: &str = "warm-pad";
pub(crate) struct BrowserInstrument {
    pub key: String,
    pub name: String,
    pub category: synth_project_v2::document::InstrumentCategory,
    pub modules: std::rc::Rc<std::cell::RefCell<pert_ui::TreeSource>>,
}

pub(crate) fn instruments(items: &[BrowserInstrument]) -> Outline {
    use synth_project_v2::document::InstrumentCategory::*;
    let mut tree = Outline::default();
    for (category, name) in [
        (Bass, "Bass"),
        (Lead, "Lead"),
        (Pad, "Pad"),
        (Drums, "Drums"),
        (Keys, "Keys"),
        (Arp, "Arp"),
        (Fx, "FX"),
        (Uncategorized, "Uncategorized"),
    ] {
        let group = format!("category-{name}");
        let mut members = items.iter().filter(|i| i.category == category).peekable();
        if members.peek().is_some() {
            tree.add("", &group, name);
            for instrument in members {
                tree.add(&group, &instrument.key, instrument.name.clone());
            }
        }
    }
    tree
}
