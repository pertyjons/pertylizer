//! Editor registration and per-document navigation. A visit can also reveal a detached tab.
use super::preview::Workspace;
use pert_ui::prelude::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Editor {
    Start,
    Patch,
    Preview(Workspace),
    Parameters,
    Report,
}

impl Editor {
    // View lists the layout trials first. Tab order is independent of command order.
    pub(super) fn all() -> impl Iterator<Item = Self> {
        Workspace::ALL.into_iter().map(Self::Preview).chain([
            Self::Patch,
            Self::Parameters,
            Self::Start,
            Self::Report,
        ])
    }

    pub(super) fn destination(self) -> (&'static str, &'static str) {
        match self {
            Self::Report => ("conversion-report", "Conversion report"),
            Self::Start => ("start", "Start"),
            Self::Patch => ("patch", "Patch Editor"),
            Self::Preview(view) => view.destination(),
            Self::Parameters => ("parameters", "Project parameters"),
        }
    }

    fn tab(self, content: Element) -> Tab {
        let (key, title) = self.destination();
        let tab = Tab::new(key, title, content);
        match self {
            Self::Start => tab.detachable(false),
            Self::Patch | Self::Preview(_) => tab.fixed(),
            Self::Parameters | Self::Report => tab,
        }
    }
}

pub(super) fn tabs(
    ui: &Runtime,
    nav: &Navigation,
    patch: Element,
    parameters: Element,
    report: Option<Element>,
) -> Result<Tabs, RuntimeError> {
    let welcome=Label::new("Pertylizer Studio\n\nV2 development workspace.\nOpen Patch Editor to explore the example patch.\nDrag a view tab out to open its own window and close it to return.\n\nOpen and save native V2 projects from the File menu.").key("welcome");
    let mut tabs = vec![Editor::Start.tab(welcome), Editor::Patch.tab(patch)];
    for view in Workspace::ALL {
        tabs.push(Editor::Preview(view).tab(view.content(ui, nav)?));
    }
    tabs.push(Editor::Parameters.tab(parameters));
    if let Some(view) = report {
        tabs.push(Editor::Report.tab(view));
    }
    let nav = nav.clone();
    Ok(Tabs::new(tabs)
        .selected(Editor::Patch.destination().0)
        .detachable(true)
        .on_select(move |_, change| {
            if change.origin == pert_ui::ChangeOrigin::User
                && let Some(key) = &change.selected
                && let Some(editor) = Editor::all().find(|editor| editor.destination().0 == key)
            {
                nav.visit(editor)?;
            }
            Ok(())
        }))
}

#[derive(Clone)]
pub(super) struct Navigation {
    pub(super) root: Rc<RefCell<Option<WidgetId>>>,
    pub(super) status: Signal<String>,
    pub(super) history: NavigationHistory<Editor>,
    shown: Rc<std::cell::Cell<Option<pert_ui::HistoryEntryId>>>,
}

impl Navigation {
    pub(super) fn new(ui: &Runtime) -> Result<Self, RuntimeError> {
        let nav = Self {
            root: Default::default(),
            status: ui.signal(String::new()),
            history: NavigationHistory::new(ui)?,
            shown: Default::default(),
        };
        nav.visit(Editor::Patch)?;
        Ok(nav)
    }

    pub(super) fn visit(&self, editor: Editor) -> Result<(), RuntimeError> {
        self.history.visit(editor, editor.destination().1)?;
        self.remember()
    }

    fn remember(&self) -> Result<(), RuntimeError> {
        self.shown
            .set(self.history.current().get()?.map(|entry| entry.id()));
        Ok(())
    }

    pub(super) fn open(
        &self,
        editor: Editor,
    ) -> impl FnMut(&mut EventContext) -> Result<(), RuntimeError> + 'static {
        let nav = self.clone();
        move |cx| {
            let nav = nav.clone();
            cx.defer(move |ui| nav.show(ui, editor, true))?;
            Ok(())
        }
    }

    pub(super) fn show(
        &self,
        ui: &mut Runtime,
        editor: Editor,
        record: bool,
    ) -> Result<(), RuntimeError> {
        let (key, title) = editor.destination();
        let mut reveal = || -> Result<bool, RuntimeError> {
            let Some(root) = self.root.borrow().clone() else {
                return Ok(false);
            };
            let Some(tabs) = ui.find_descendant(&root, "views")? else {
                return Ok(false);
            };
            let Some(target) = ui.find(&tabs, &[key])? else {
                return Ok(false);
            };
            Ok(ui.reveal(&target)?.is_revealed())
        };
        let message = match reveal() {
            Ok(true) => {
                if record {
                    self.visit(editor)?;
                } else {
                    self.remember()?;
                }
                return self.status.set(String::new());
            }
            Ok(false) => format!("Could not show {title}. Check its window."),
            Err(error) => format!("Could not show {title}. {error}"),
        };
        // Both HistoryNavigator and the shortcuts move before revealing.
        if !record
            && let Some(id) = self.shown.get()
            && self.history.go_to(id)?.is_none()
        {
            return self
                .status
                .set(format!("{message} Previous visit expired."));
        }
        self.status.set(message)
    }

    pub(super) fn navigator(&self, ui: &Runtime) -> Result<Element, RuntimeError> {
        let nav = self.clone();
        Ok(
            HistoryNavigator::new(ui, self.history.clone(), move |cx, entry| {
                let (nav, entry) = (nav.clone(), entry.clone());
                cx.defer(move |ui| nav.show(ui, *entry.value(), false))?;
                Ok(())
            })?
            .key("navigator"),
        )
    }
}
