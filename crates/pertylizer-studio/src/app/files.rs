//! Native project open and save actions for the Studio document owner.
use super::*;
use crate::document::packages::Selection;
use crate::song::Song;
use pert_ui::{
    Capacity, DirectoryResponse, FileDialog, FileDialogController, FileDialogMode,
    FileDialogOutcome, FileDialogRequest, Mailbox, MenuItem, RegionLayout,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Action {
    #[default]
    Open,
    Import,
    Save,
    Report,
    Portable,
    Render,
    Package(Selection),
}

pub(super) struct Files {
    _autosave: Option<super::recovery::Autosave>,
    mcp_document: Option<Rc<crate::mcp::OpenDocument>>,
    owner: Rc<RefCell<Song>>,
    dialog: FileDialogController,
    _listings: Mailbox<DirectoryResponse>,
    action: Rc<Cell<Action>>,
    path: Rc<RefCell<Option<PathBuf>>>,
    status: crate::console::Status,
    replacing: Rc<Cell<Option<synth_project_v2::authoring::revision::ProjectRevision>>>,
}

impl Files {
    pub(super) fn new(
        ui: &Runtime,
        owner: Rc<RefCell<Song>>,
        path: Option<PathBuf>,
        status: crate::console::Status,
        recovery_status: crate::console::Status,
        mcp_document: Option<Rc<crate::mcp::OpenDocument>>,
    ) -> Result<Self, RuntimeError> {
        let directory = std::env::current_dir().map_err(pert_ui::ApplicationError::new)?;
        let root = directory
            .ancestors()
            .last()
            .unwrap_or(&directory)
            .to_path_buf();
        let controller: Rc<RefCell<Option<FileDialogController>>> = Rc::default();
        let receiver = controller.clone();
        let listings = ui.mailbox(Capacity::new(128)?, move |_, response| {
            let controller = receiver.borrow();
            let dialog = controller.as_ref().ok_or(RuntimeError::Unmounted)?;
            let _delivery = dialog.deliver(response)?;
            Ok(())
        })?;
        let sender = listings.sender();
        let (requests, incoming) = std::sync::mpsc::channel::<pert_ui::DirectoryRequest>();
        std::thread::Builder::new()
            .name("studio-file-browser".into())
            .spawn(move || {
                for request in incoming {
                    let listing = pert_ui::list_directory(request.directory());
                    let mut response = request.respond(listing);
                    loop {
                        match sender.send(response) {
                            Ok(()) => break,
                            Err(pert_ui::SendError::Closed(_)) => return,
                            Err(pert_ui::SendError::Full(pending)) => {
                                response = pending;
                                std::thread::sleep(std::time::Duration::from_millis(10));
                            }
                        }
                    }
                }
            })
            .map_err(pert_ui::ApplicationError::new)?;
        let feedback = status.clone();
        let dialog = FileDialogController::new(ui, [root], move |request| {
            if requests.send(request).is_err()
                && let Err(error) = feedback.set("File browser unavailable".to_owned())
            {
                eprintln!("Studio file browser: {error}");
            }
        })
        .map_err(pert_ui::ApplicationError::new)?;
        controller.replace(Some(dialog.clone()));
        let autosave = super::recovery::Autosave::start(ui, &owner, &recovery_status)?;
        Ok(Self {
            _autosave: autosave,
            mcp_document,
            replacing: Rc::default(),
            owner,
            dialog,
            _listings: listings,
            action: Rc::default(),
            path: Rc::new(RefCell::new(path.map(|p| directory.join(p)))),
            status,
        })
    }
    pub(super) fn menu(
        &self,
        instruments: &context::Instruments,
    ) -> Result<Vec<MenuItem>, RuntimeError> {
        let mut items = vec![
            ("open", "Open…", Action::Open),
            ("import-v1", "Import V1 project…", Action::Import),
            ("save", "Save…", Action::Save),
            (
                "render",
                "Export arrangement as WAV (48 kHz)…",
                Action::Render,
            ),
            (
                "portable",
                "Export copy without source provenance…",
                Action::Portable,
            ),
        ];
        if self.owner.borrow().import_report.is_some() {
            items.push(("report", "Export conversion report…", Action::Report));
        }
        let snapshot = self.owner.borrow().core.snapshot();
        let data = snapshot.document().data();
        let names = instruments.names();
        let mut packages = Vec::new();
        for instrument in &data.instruments {
            let id = instrument.id;
            let label = names.map(move |names| match names.get(&id) {
                Some(name) => format!("Export preset {name}…"),
                None => format!("Export preset {id}…"),
            })?;
            packages.push((
                format!("preset-{id}"),
                pert_ui::TextSource::from(label),
                Action::Package(Selection::Instrument(id)),
            ));
        }
        packages.extend(data.editor.layouts.iter().flat_map(|layout| {
            layout.groups.iter().map(move |group| {
                (
                    format!("template-{}", group.id),
                    format!("Export template {}…", group.name).into(),
                    Action::Package(Selection::Group(layout.id, group.id)),
                )
            })
        }));
        let basic = items.len();
        let mut menu: Vec<_> = items
            .into_iter()
            .map(|(key, label, action)| (key.to_owned(), pert_ui::TextSource::from(label), action))
            .chain(packages)
            .map(|(key, label, action)| {
                let (dialog, selected, path) =
                    (self.dialog.clone(), self.action.clone(), self.path.clone());
                let (owner, replacing) = (self.owner.clone(), self.replacing.clone());
                MenuItem::new(key, label, move |_| {
                    let save = matches!(
                        action,
                        Action::Save
                            | Action::Report
                            | Action::Portable
                            | Action::Render
                            | Action::Package(_)
                    );
                    let mode = if save {
                        FileDialogMode::SaveFile
                    } else {
                        FileDialogMode::OpenFile
                    };
                    let (title, filter) = match action {
                        Action::Open => (
                            "Open V2 project and replace the current document",
                            pert_ui::FileFilter::new(
                                "native-v2",
                                "Native V2 projects",
                                ["ptz.zip"],
                            ),
                        ),
                        Action::Import => (
                            "Import V1 project as an unsaved document",
                            pert_ui::FileFilter::new(
                                "legacy",
                                "V1 projects",
                                ["ptz", "ptz.zip", "json"],
                            ),
                        ),
                        Action::Package(_) => (
                            "Export a portable native package",
                            pert_ui::FileFilter::new("package", "Native package", ["zip"]),
                        ),
                        Action::Render => (
                            "Export arrangement to a new stereo WAV",
                            pert_ui::FileFilter::new("wav", "Stereo float WAV", ["wav"]),
                        ),
                        Action::Report => (
                            "Export V1 conversion report including source values",
                            pert_ui::FileFilter::new("report", "Conversion report", ["json"]),
                        ),
                        Action::Portable => (
                            "Export a copy without sample path hints or original source files",
                            pert_ui::FileFilter::new(
                                "native-v2",
                                "Native V2 projects",
                                ["ptz.zip"],
                            ),
                        ),
                        Action::Save => (
                            "Save native V2 project",
                            pert_ui::FileFilter::new(
                                "native-v2",
                                "Native V2 projects",
                                ["ptz.zip"],
                            ),
                        ),
                    };
                    let mut request = FileDialogRequest::new(mode)
                        .title(title)
                        .filters([filter.map_err(pert_ui::ApplicationError::new)?])
                        .map_err(pert_ui::ApplicationError::new)?;
                    if matches!(
                        action,
                        Action::Portable | Action::Render | Action::Package(_)
                    ) {
                        replacing.set(Some(owner.borrow().core.snapshot().revision()));
                    }
                    if !save {
                        let current = owner.borrow().core.snapshot().revision();
                        replacing.set(Some(current));
                        if owner
                            .borrow()
                            .has_unsaved_changes()
                            .map_err(pert_ui::ApplicationError::from)?
                        {
                            request = request.accept_label(if action == Action::Import {
                                "Discard edits and import"
                            } else {
                                "Discard edits and open"
                            });
                        }
                    }
                    let path = path.borrow();
                    if let Some(folder) = path
                        .as_deref()
                        .and_then(|p| p.parent())
                        .filter(|p| !p.as_os_str().is_empty())
                    {
                        request = request
                            .start_folder(folder)
                            .map_err(pert_ui::ApplicationError::new)?;
                    } else {
                        request = request
                            .start_folder(
                                std::env::current_dir().map_err(pert_ui::ApplicationError::new)?,
                            )
                            .map_err(pert_ui::ApplicationError::new)?;
                    }
                    if save {
                        request = request
                            .suggested_name(
                                if action == Action::Report {
                                    Some("Conversion report.json")
                                } else if action == Action::Render {
                                    Some("Render.wav")
                                } else if matches!(action, Action::Package(_)) {
                                    Some("Package.zip")
                                } else if action == Action::Portable {
                                    Some("Portable copy.ptz.zip")
                                } else {
                                    path.as_deref()
                                        .and_then(|p| p.file_name())
                                        .and_then(|p| p.to_str())
                                }
                                .unwrap_or("Project.ptz.zip"),
                            )
                            .map_err(pert_ui::ApplicationError::new)?;
                    }
                    selected.set(action);
                    dialog
                        .open(request)
                        .map_err(pert_ui::ApplicationError::new)?;
                    Ok(())
                })
            })
            .collect();
        let package_items = menu.split_off(basic);
        if !package_items.is_empty() {
            menu.push(MenuItem::submenu(
                "export-package",
                "Export preset or template",
                package_items,
            ));
        }
        for (key, label) in [
            ("render-status", "Show WAV job status"),
            ("render-cancel", "Cancel WAV job"),
            (
                "render-resolve",
                "Confirm removed WAV temporaries and acknowledge unknown publication",
            ),
            ("render-forget", "Acknowledge and release WAV job"),
        ] {
            let workspace = self.owner.borrow().core.workspace.clone();
            let status = self.status.clone();
            menu.push(MenuItem::new(key, label, move |_| {
                let result = match key {
                    "render-status" => workspace.render_report(),
                    "render-resolve" => workspace.resolve_render(),
                    "render-cancel" => workspace.cancel_render(),
                    _ => workspace.forget_render(),
                };
                status.set(result.unwrap_or_else(|error| error.to_string()))
            }));
        }
        Ok(menu)
    }
    pub(super) fn wrap(
        self,
        ui: &Runtime,
        content: Element,
        commands: super::commands::Commands,
        session: Rc<Session>,
        endpoint: Option<Rc<crate::mcp::Endpoint>>,
        key: String,
    ) -> Element {
        let dialog =
            FileDialog::in_window(ui, &self.dialog, content).on_outcome(move |cx, outcome| {
                // Both endpoints belong to the mounted document.
                let _services = (&self._listings, &self.mcp_document);
                let FileDialogOutcome::Accepted(selection) = outcome else {
                    if let FileDialogOutcome::Failed(failure) = outcome {
                        self.status.set(format!("File dialog: {failure:?}"))?;
                    }
                    return Ok(());
                };
                let Some(path) = selection.into_paths().into_iter().next() else {
                    return Err(
                        pert_ui::ApplicationError::from("File dialog returned no path").into(),
                    );
                };
                let action = self.action.get();
                if action == Action::Report {
                    let result = self.owner.borrow().write_report(&path);
                    self.status.set(match result {
                        Ok(()) => format!("Exported conversion report to {}", path.display()),
                        Err(error) => format!("Report export failed: {error}"),
                    })?;
                } else if action == Action::Portable {
                    let expected = self.replacing.take().ok_or(RuntimeError::Unmounted)?.expected();
                    let result = self.owner.borrow().export_portable(&path, expected, synth_project_v2::sampling::SourceProvenancePolicy::Redact);
                    self.status.set(match result {
                        Ok(report) => format!("Exported {} · {} provenance entries removed", path.display(), report.len()),
                        Err(error) => format!("Export failed: {error}"),
                    })?;
                } else if let Action::Package(selection) = action {
                    let expected = self.replacing.take().ok_or(RuntimeError::Unmounted)?.expected();
                    let result = self.owner.borrow().core.export_package(expected, selection, &path);
                    self.status.set(result.unwrap_or_else(|error| format!("Package export failed: {error}")))?;
                } else if action == Action::Render {
                    let expected = self.replacing.take().ok_or(RuntimeError::Unmounted)?.expected();
                    let song = self.owner.borrow();
                    let result = synth_native_render::owned_patch::jobs::arrangement_end(&song.core.snapshot()).map_err(crate::document::Error::from).and_then(|end| song.core.render_wav(&path, expected, synth_core_v2::DeviceSampleRate::DVD_QUALITY,end));
                    self.status.set(match result {
                        Ok(_) => "WAV job started. Inspect it in File → Show WAV job status.".into(),
                        Err(error) => format!("WAV export failed: {error}"),
                    })?;
                } else if action == Action::Save {
                    match self.owner.borrow().save_native(&path) {
                        Ok(publication) => {
                            let qualification = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
                                ""
                            } else {
                                " Save durability has not been verified on this platform."
                            };
                            let message = match publication {
                                crate::song::SaveOutcome::Durable => format!("Saved {}.{qualification}", path.display()),
                                crate::song::SaveOutcome::Cleanup(report) => format!("Saved {}.{qualification} Recovery cleanup: {report}", path.display()),
                                crate::song::SaveOutcome::Unconfirmed(error) => format!(
                                    "Replaced {}. Directory sync failed ({error}). Check the destination before retrying.", path.display()
                                ),
                            };
                            self.status.set(message)?;
                            self.path.replace(Some(path));
                        }
                        Err(error) => self.status.set(format!("Save failed: {error}"))?,
                    }
                } else {
                    let expected=self.replacing.take();
                    let owner=self.owner.clone();
                    let commands = commands.clone();
                    let previous = session.nav.root.borrow().clone().ok_or(RuntimeError::Unmounted)?;
                    let status = self.status.clone();
                    let endpoint = endpoint.clone();
                    cx.defer(move |ui| {
                        let result = (|| {
                            if Some(owner.borrow().core.snapshot().revision()) != expected {
                                return Err(pert_ui::ApplicationError::from("The document changed while Open was pending. Select the project again.").into());
                            }
                            let close = owner.borrow().core.close_intent().map_err(crate::document::app_error)?;
                            let workspace = owner.borrow().core.workspace.clone();
                            let (candidate, active_path) = if action == Action::Import {
                                (workspace.import(&path).map_err(crate::document::app_error)?, None)
                            } else {
                                (owner.borrow().core.stage_open(&path).map_err(crate::document::app_error)?, Some(path))
                            };
                            let id = candidate.id.clone();
                            workspace.with_candidate(&id, false, || {
                                let key = format!("studio-{}", candidate.snapshot().revision().instance());
                                let song = Song::from_document(candidate)?;
                                super::mount_with_commands(ui,Rc::new(RefCell::new(song)),active_path,endpoint,key,commands,Some((&previous,close)))?;
                                Ok(())
                            }).map_err(crate::document::app_error)?;
                            Ok::<_, RuntimeError>(())
                        })();
                        if let Err(error) = result {
                            status.set(format!("Open failed: {error}"))?;
                        }
                        Ok(())
                    })?;
                }
                Ok(())
            });
        Element::new(key, dialog)
    }
}

pub(super) fn report_view(
    ui: &Runtime,
    owner: &Rc<RefCell<Song>>,
    report: &synth_v1_import::conversion::report::ConversionReport,
) -> Element {
    use synth_v1_import::conversion::report::{ConversionReport, ReportAction};
    const PAGE_SIZE: usize = 12;
    fn page_text(report: &ConversionReport, page: usize, total: usize) -> String {
        let mut text = format!("Page {} of {}", page + 1, total);
        for entry in report.entries().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
            let action = match entry.action() {
                ReportAction::Captured { .. } => "Captured".into(),
                ReportAction::SamplerResource { .. } => "Sampler resource".into(),
                ReportAction::DecodedSample { .. } => "Decoded sample".into(),
                ReportAction::ValueChange { reason, .. } => format!("Changed ({reason:?})"),
                ReportAction::Exact { .. } => "Exact".into(),
                ReportAction::Normalized { reason, .. } => format!("Normalized ({reason:?})"),
                ReportAction::Omitted { reason } => format!("Omitted ({reason:?})"),
                ReportAction::Unqualified { capability, .. } => {
                    format!("Unqualified ({})", capability.as_str())
                }
            };
            let path: String = entry.path().as_str().chars().take(180).collect();
            text.push_str(&format!("\n{action}  {path}"));
        }
        text
    }
    let total = report.entries().count().div_ceil(PAGE_SIZE).max(1);
    let current = Rc::new(Cell::new(0usize));
    let text = ui.signal(page_text(report, 0, total));
    let buttons = [
        ("previous", "Previous page", false),
        ("next", "Next page", true),
    ]
    .map(|(key, label, next)| {
        let owner = owner.clone();
        let current = current.clone();
        let text = text.clone();
        Button::new(label, move |_| {
            let page = if next {
                (current.get() + 1).min(total - 1)
            } else {
                current.get().saturating_sub(1)
            };
            if let Some(report) = &owner.borrow().import_report {
                text.set(page_text(report, page, total))?;
                current.set(page);
            }
            Ok(())
        })
        .key(key)
    });
    RegionLayout::new()
        .top(Row::new(buttons).key("pages"))
        .center(Label::new(text.read_only()).key("entries"))
        .key("report")
}
