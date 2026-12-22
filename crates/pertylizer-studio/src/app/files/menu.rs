//! File menu actions and their dialogs.
use super::*;

impl Files {
    pub(in crate::app) fn menu(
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
}
