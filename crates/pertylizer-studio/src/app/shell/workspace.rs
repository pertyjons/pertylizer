//! Editor registration and per-document navigation. A visit can also reveal a detached tab.
use crate::app::{
    SongOwner,
    objects::{Browser, Object},
    preview::Workspace,
};
use pert_ui::prelude::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Editor {
    Start,
    Patch,
    Preview(Workspace),
    Object(Object),
    Parameters,
    Report,
}

impl Editor {
    // View lists the layout trials first. Tab order is independent of command order.
    pub(in crate::app) fn all() -> impl Iterator<Item = Self> {
        Workspace::ALL.into_iter().map(Self::Preview).chain([
            Self::Patch,
            Self::Parameters,
            Self::Start,
            Self::Report,
        ])
    }

    pub(in crate::app) fn destination(self) -> (&'static str, &'static str) {
        match self {
            Self::Report => ("conversion-report", "Conversion report"),
            Self::Start => ("start", "Start"),
            Self::Patch => ("patch", "Patch Editor"),
            Self::Preview(view) => view.destination(),
            Self::Object(object) => object.workspace().destination(),
            Self::Parameters => ("parameters", "Project parameters"),
        }
    }

    fn tab(self, icons: &crate::icons::Icons, content: Element) -> Tab {
        let (key, title) = self.destination();
        let icon = match self {
            Self::Start => &icons.home,
            Self::Patch => &icons.patch_cable,
            Self::Report => &icons.file,
            Self::Parameters => &icons.project,
            Self::Preview(view) => match view {
                Workspace::Arrangement => &icons.arrangement,
                Workspace::Patterns => &icons.piano_roll,
                Workspace::Mixer => &icons.mixer,
                Workspace::Notes => &icons.note_fx,
                Workspace::Modulation => &icons.mod_graph,
                Workspace::Samples => &icons.sampler,
                Workspace::Analyze => &icons.audio_analyze,
            },
            Self::Object(object) => return Self::Preview(object.workspace()).tab(icons, content),
        };
        let tab = Tab::new(key, title, content).leading_icon(icon.clone());
        match self {
            Self::Start => tab.detachable(false),
            Self::Patch | Self::Preview(_) | Self::Object(_) => tab.fixed(),
            Self::Parameters | Self::Report => tab,
        }
    }
}

pub(in crate::app) fn tabs(
    ui: &mut Runtime,
    session: &crate::app::Session,
    patch: Element,
    parameters: Element,
    report: Option<Element>,
) -> Result<Tabs, RuntimeError> {
    let nav = &session.nav;
    let welcome=Label::new("Pertylizer Studio\n\nV2 development workspace.\nOpen Patch Editor to explore the example patch.\nDrag a view tab out to open its own window and close it to return.\n\nOpen and save native V2 projects from the File menu.").key("welcome");
    let mut tabs = vec![
        Editor::Start.tab(&nav.icons, welcome),
        Editor::Patch.tab(&nav.icons, patch),
    ];
    for view in Workspace::ALL {
        tabs.push(Editor::Preview(view).tab(&nav.icons, view.content(ui, session)?));
    }
    tabs.push(Editor::Parameters.tab(&nav.icons, parameters));
    if let Some(view) = report {
        tabs.push(Editor::Report.tab(&nav.icons, view));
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

pub(in crate::app) enum Visit {
    Open,
    Follow(Object),
    Previous,
    Next,
    Replay,
}

#[derive(Clone)]
pub(in crate::app) struct Navigation {
    pub(in crate::app) icons: Rc<crate::icons::Icons>,
    pub(in crate::app) defaults: crate::app::shell::layout::Defaults,
    pub(in crate::app) requests: crate::app::shell::layout::Requests,
    pub(in crate::app) objects: Browser,
    pub(in crate::app) grids: Rc<crate::app::grids::Editors>,
    pub(in crate::app) root: Rc<RefCell<Option<WidgetId>>>,
    pub(in crate::app) status: Signal<String>,
    pub(in crate::app) window_status: Signal<String>,
    pub(in crate::app) history: NavigationHistory<Editor>,
    shown: Rc<std::cell::Cell<Option<pert_ui::HistoryEntryId>>>,
}

impl Navigation {
    pub(in crate::app) fn new(
        ui: &Runtime,
        owner: &SongOwner,
        icons: Rc<crate::icons::Icons>,
    ) -> Result<Self, RuntimeError> {
        let objects = Browser::new(ui, owner);
        let root = Rc::new(RefCell::new(None));
        let nav = Self {
            grids: crate::app::grids::Editors::new(
                owner.clone(),
                objects.clone(),
                root.clone(),
                icons.clone(),
            ),
            icons,
            defaults: crate::app::shell::layout::Defaults::new(),
            requests: ui.signal(Vec::new()),
            objects,
            root,
            status: ui.signal(String::new()),
            window_status: ui.signal(String::new()),
            history: NavigationHistory::new(ui)?,
            shown: Default::default(),
        };
        nav.visit(Editor::Patch)?;
        Ok(nav)
    }

    pub(in crate::app) fn visit(&self, editor: Editor) -> Result<(), RuntimeError> {
        let editor = self.location(editor)?;
        let label = if let Editor::Object(object) = editor {
            format!("{} · {}", editor.destination().1, object.label())
        } else {
            editor.destination().1.to_owned()
        };
        self.history.visit(editor, label)?;
        self.remember()
    }

    fn location(&self, editor: Editor) -> Result<Editor, RuntimeError> {
        if let Editor::Preview(view) = editor
            && let Some(object) = self.objects.current(view)?
        {
            return Ok(Editor::Object(object));
        }
        Ok(editor)
    }
    fn remember(&self) -> Result<(), RuntimeError> {
        self.shown
            .set(self.history.current().get()?.map(|entry| entry.id()));
        Ok(())
    }

    pub(in crate::app) fn open(
        &self,
        editor: Editor,
    ) -> impl FnMut(&mut EventContext) -> Result<(), RuntimeError> + 'static {
        let nav = self.clone();
        move |cx| {
            let nav = nav.clone();
            cx.defer(move |ui| nav.show(ui, editor, Visit::Open))?;
            Ok(())
        }
    }

    pub(in crate::app) fn show(
        &self,
        ui: &mut Runtime,
        editor: Editor,
        visit: Visit,
    ) -> Result<(), RuntimeError> {
        let editor = self.location(editor)?;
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
            if ui.window_of(&target)? != pert_ui::host::HostIntegration::current_window(ui)
                && self.requests.get()?.len() >= Runtime::MAX_WINDOW_REQUESTS
            {
                return Err(pert_ui::ApplicationError::from(
                    "Studio is waiting for earlier window requests.".to_owned(),
                )
                .into());
            }
            let focus_key = match visit {
                Visit::Previous => Some("previous-object"),
                Visit::Open => None,
                Visit::Next | Visit::Follow(_) | Visit::Replay => Some("next-object"),
            };
            let outcome = if matches!(editor, Editor::Object(_))
                && let Some(key) = focus_key
                && let Some(button) = ui.find_descendant(&target, key)?
            {
                ui.reveal_and_focus(&button)?
            } else {
                ui.reveal(&target)?
            };
            if let Some(receipt) = outcome.activation() {
                self.requests
                    .update(|requests| requests.push((Some(title), receipt.clone())))?;
            }
            Ok(outcome.is_revealed())
        };
        let message = match reveal() {
            Ok(true) => {
                // Visiting a source can truncate forward history. Commit both
                // ends of a link only after its destination is visible.
                if let Visit::Follow(source) = visit {
                    self.visit(Editor::Object(source))?;
                }
                if matches!(visit, Visit::Replay) {
                    self.remember()?;
                } else {
                    self.visit(editor)?;
                }
                self.window_status.set(String::new())?;
                if let Editor::Object(object) = editor
                    && self.objects.select(object)?.is_none()
                {
                    return self.status.set(format!(
                        "{title} · The project object no longer exists. Choose another object."
                    ));
                }
                if let Editor::Object(object) = editor
                    && matches!(object.workspace(), Workspace::Notes | Workspace::Modulation)
                {
                    self.grids
                        .refresh(ui, object.workspace())
                        .map_err(crate::document::app_error)?;
                }
                return self.status.set(String::new());
            }
            Ok(false) => format!("Could not show {title}. Check its window."),
            Err(error) => format!("Could not show {title}. {error}"),
        };
        // Both HistoryNavigator and the shortcuts move before revealing.
        if matches!(visit, Visit::Replay)
            && let Some(id) = self.shown.get()
            && self.history.go_to(id)?.is_none()
        {
            return self
                .status
                .set(format!("{message} Previous visit expired."));
        }
        self.status.set(message)
    }

    pub(in crate::app) fn navigator(&self, ui: &Runtime) -> Result<Element, RuntimeError> {
        let nav = self.clone();
        Ok(
            HistoryNavigator::new(ui, self.history.clone(), move |cx, entry| {
                let (nav, entry) = (nav.clone(), entry.clone());
                cx.defer(move |ui| nav.show(ui, *entry.value(), Visit::Replay))?;
                Ok(())
            })?
            .key("navigator"),
        )
    }
}
