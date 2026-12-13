//! Native project open and save actions for the Studio document owner.
use super::*;
use crate::song::Song;
use pert_ui::{
    Capacity, DirectoryResponse, FileDialog, FileDialogController, FileDialogMode,
    FileDialogOutcome, FileDialogRequest, Mailbox,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
};

pub(super) struct Files {
    mcp_document: Option<Rc<crate::mcp::OpenDocument>>,
    owner: Rc<RefCell<Song>>,
    dialog: FileDialogController,
    _listings: Mailbox<DirectoryResponse>,
    saving: Rc<Cell<bool>>,
    path: Rc<RefCell<Option<PathBuf>>>,
    status: Signal<String>,
    saved: Rc<Cell<synth_project_v2::authoring::revision::ProjectRevision>>,
    replacing: Rc<Cell<Option<synth_project_v2::authoring::revision::ProjectRevision>>>,
}

impl Files {
    pub(super) fn new(
        ui: &Runtime,
        owner: Rc<RefCell<Song>>,
        path: Option<PathBuf>,
        status: Signal<String>,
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
        let revision = owner.borrow().core.snapshot().revision();
        Ok(Self {
            mcp_document,
            saved: Rc::new(Cell::new(revision)),
            replacing: Rc::default(),
            owner,
            dialog,
            _listings: listings,
            saving: Rc::default(),
            path: Rc::new(RefCell::new(path.map(|p| directory.join(p)))),
            status,
        })
    }
    pub(super) fn menu(&self) -> Vec<MenuItem> {
        [("open", "Open…", false), ("save", "Save…", true)]
            .map(|(key, label, save)| {
                let (dialog, saving, path) =
                    (self.dialog.clone(), self.saving.clone(), self.path.clone());
                let (owner, saved, replacing) = (
                    self.owner.clone(),
                    self.saved.clone(),
                    self.replacing.clone(),
                );
                MenuItem::new(key, label, move |_| {
                    let mode = if save {
                        FileDialogMode::SaveFile
                    } else {
                        FileDialogMode::OpenFile
                    };
                    let mut request = FileDialogRequest::new(mode).title(if save {
                        "Save native V2 project"
                    } else {
                        "Open V2 project and replace the current document"
                    });
                    let native =
                        pert_ui::FileFilter::new("native-v2", "Native V2 projects", ["ptz.zip"])
                            .map_err(pert_ui::ApplicationError::new)?;
                    request = request
                        .filters([native])
                        .map_err(pert_ui::ApplicationError::new)?;
                    if !save {
                        let current = owner.borrow().core.snapshot().revision();
                        replacing.set(Some(current));
                        if current != saved.get() {
                            request = request
                                .title("Open V2 project and discard unsaved edits")
                                .accept_label("Discard edits and open");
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
                                path.as_deref()
                                    .and_then(|p| p.file_name())
                                    .and_then(|p| p.to_str())
                                    .unwrap_or("Project.ptz.zip"),
                            )
                            .map_err(pert_ui::ApplicationError::new)?;
                    }
                    saving.set(save);
                    dialog
                        .open(request)
                        .map_err(pert_ui::ApplicationError::new)?;
                    Ok(())
                })
            })
            .into()
    }
    pub(super) fn wrap(
        self,
        ui: &Runtime,
        content: Element,
        commands: super::commands::Commands,
        root: Rc<RefCell<Option<WidgetId>>>,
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
                if self.saving.get() {
                    match self.owner.borrow().save_native(&path) {
                        Ok(()) => {
                            self.status.set(format!("Saved {}", path.display()))?;
                            self.path.replace(Some(path));
                            self.saved.set(self.owner.borrow().core.snapshot().revision());
                        }
                        Err(error) => self.status.set(format!("Save failed: {error}"))?,
                    }
                } else {
                    let expected=self.replacing.take();
                    let owner=self.owner.clone();
                    let commands = commands.clone();
                    let previous = root.borrow().clone().ok_or(RuntimeError::Unmounted)?;
                    let status = self.status.clone();
                    let endpoint = endpoint.clone();
                    cx.defer(move |ui| {
                        let result = (|| {
                            if Some(owner.borrow().core.snapshot().revision()) != expected {
                                return Err(pert_ui::ApplicationError::from("The document changed while Open was pending. Select the project again.").into());
                            }
                            let song = Song::open_native(&path)
                                .map_err(pert_ui::ApplicationError::from)?;
                            let key =
                                format!("studio-{}", song.core.snapshot().revision().instance());
                            super::mount_with_commands(ui, song, Some(path), endpoint, key,commands)?;
                            ui.unmount(&previous)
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
