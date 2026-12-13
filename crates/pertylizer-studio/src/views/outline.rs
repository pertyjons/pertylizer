//! Retained tree rows for the Studio instrument and module browsers.
use pert_ui::{Label, RowItem, TextSource, TreeItems, prelude::*};

/// The cables on one socket, linked from the field the socket modulates.
#[derive(Clone)]
pub(super) struct PortLinks {
    pub count: usize,
    pub from_envelope: bool,
    pub from_modulator: bool,
    /// Tree keys from a root branch down to the socket's row.
    pub path: Vec<String>,
    pub tree: std::rc::Weak<pert_ui::TreeController>,
    pub panels: pert_ui::ToolWindowController,
}
impl PortLinks {
    pub fn element(&self) -> Element {
        let links = self.clone();
        pert_ui::Link::new(self.count.to_string(), move |_| {
            reveal(&links.tree, &links.panels, &links.path)
        })
        .leading_icon(pert_ui::Icon::Link)
        .style(pert_ui::TextStyle::Caption)
        .key("port-links")
    }
}

/// Opens the module browser down a tree path and selects its last row, which
/// the canvas traces.
pub(super) fn reveal(
    tree: &std::rc::Weak<pert_ui::TreeController>,
    panels: &pert_ui::ToolWindowController,
    path: &[String],
) -> Result<(), RuntimeError> {
    let tree = tree.upgrade().ok_or(RuntimeError::Unmounted)?;
    let row = path.last().ok_or(RuntimeError::Unmounted)?;
    panels.expand("modules")?;
    for key in path {
        tree.set_expanded(key, true)?;
    }
    tree.selection().set_active(Some(row.clone()))?;
    // Scrolling is best effort. Selection and highlighting already took effect.
    let _ = tree.reveal(row.clone())?;
    Ok(())
}

#[derive(Clone)]
pub(super) enum OutlineContent {
    Text(TextSource),
    Control(std::rc::Rc<dyn Fn() -> Element>),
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
            Self::Control(make) => make(),
            Self::Text(label) => Label::new(label.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("label"),
        }
    }
}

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
