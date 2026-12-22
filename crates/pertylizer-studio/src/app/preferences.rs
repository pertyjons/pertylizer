//! Per-user appearance. Only the native app reads or writes the configuration.
mod fonts;
use crate::console::{Console, Source};
use pert_ui::{Density, FontFamilyId, FontRole, ThemeMode, UiZoom, prelude::*};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Family {
    #[default]
    System,
    Installed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    interface: Family,
    monospace: Family,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Spacing {
    Compact,
    Standard,
    Comfortable,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "version", deny_unknown_fields)]
enum Settings {
    #[serde(rename = "1")]
    V1 {
        zoom: f64,
        dark: bool,
        density: Spacing,
        fonts: Selection,
    },
}

impl Settings {
    fn capture(ui: &Runtime, fonts: Selection) -> Result<Self, RuntimeError> {
        Ok(Self::V1 {
            zoom: ui.ui_settings().zoom()?.get(),
            dark: ui.theme().mode()? == ThemeMode::Dark,
            density: match ui.theme().density()? {
                Density::Compact => Spacing::Compact,
                Density::Standard => Spacing::Standard,
                Density::Comfortable => Spacing::Comfortable,
            },
            fonts,
        })
    }

    fn write(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let parent = path.parent().ok_or("Missing configuration directory")?;
        std::fs::create_dir_all(parent)?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

fn config_path() -> Option<PathBuf> {
    let dir = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let base = if cfg!(windows) {
        dir("APPDATA")
    } else if cfg!(target_os = "macos") {
        dir("HOME").map(|p| p.join("Library/Application Support"))
    } else {
        dir("XDG_CONFIG_HOME").or_else(|| dir("HOME").map(|p| p.join(".config")))
    };
    base.map(|path| path.join("pertylizer-studio/appearance.json"))
}

pub(crate) struct Preferences {
    catalog: RefCell<fonts::Catalog>,
    selected: RefCell<Selection>,
    system_body: FontFamilyId,
    system_mono: FontFamilyId,
    file: RefCell<Option<(PathBuf, Settings)>>,
    console: Console,
}

impl Preferences {
    pub(super) fn new(ui: &Runtime, console: Console) -> Result<Rc<Self>, RuntimeError> {
        Ok(Rc::new(Self {
            catalog: RefCell::default(),
            selected: RefCell::default(),
            system_body: ui.fonts().default_font(FontRole::Body)?,
            system_mono: ui.fonts().default_font(FontRole::Monospace)?,
            file: RefCell::default(),
            console,
        }))
    }

    fn warning(&self, message: &str) {
        self.console.print(Source::Settings, message);
        eprintln!("[studio] {message}");
    }

    pub(super) fn load(&self, ui: &Runtime) {
        let Some(path) = config_path() else {
            self.warning(
                "No configuration directory. Appearance changes will last for this session.",
            );
            return;
        };
        if let Err(error) = self.restore(ui, &path) {
            self.warning(&format!(
                "Cannot load {}. Leaving it unchanged. Appearance changes will last for this session. {error}",
                path.display()
            ));
        }
    }

    fn restore(&self, ui: &Runtime, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        match std::fs::read(path) {
            Ok(bytes) => {
                let Settings::V1 {
                    zoom,
                    dark,
                    density,
                    fonts,
                } = serde_json::from_slice(&bytes)?;
                let zoom = UiZoom::new(zoom)?;
                for family in [&fonts.interface, &fonts.monospace] {
                    if matches!(family, Family::Installed(name) if name.trim().is_empty()) {
                        return Err("Empty font family".into());
                    }
                }
                let settings = ui.ui_settings();
                let theme = ui.theme();
                let old_zoom = settings.zoom()?;
                let old_mode = theme.mode()?;
                let old_density = theme.density()?;
                let apply = || {
                    settings.set_zoom(zoom)?;
                    theme.set_mode(if dark {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    })?;
                    theme.set_density(match density {
                        Spacing::Compact => Density::Compact,
                        Spacing::Standard => Density::Standard,
                        Spacing::Comfortable => Density::Comfortable,
                    })?;
                    self.restore_fonts(&ui.fonts(), fonts)
                };
                if let Err(error) = apply() {
                    for result in [
                        settings.set_zoom(old_zoom),
                        theme.set_mode(old_mode),
                        theme.set_density(old_density),
                    ] {
                        if let Err(rollback) = result {
                            self.warning(&format!("Could not restore appearance. {rollback}"));
                        }
                    }
                    return Err(error.into());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        self.file.replace(Some((
            path.to_owned(),
            Settings::capture(ui, self.selected.borrow().clone())?,
        )));
        Ok(())
    }

    pub(crate) fn save(&self, ui: &Runtime) -> Result<(), RuntimeError> {
        if let Some((path, previous)) = self.file.borrow_mut().as_mut() {
            let current = Settings::capture(ui, self.selected.borrow().clone())?;
            if *previous != current {
                match current.write(path) {
                    Ok(()) => *previous = current,
                    Err(error) => self.warning(&format!("Cannot save {}. {error}", path.display())),
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type Result = std::result::Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn appearance_file_restores_settings_and_fonts_in_a_fresh_runtime() -> Result {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("settings/appearance.json");
        let ui = crate::test_runtime();
        let prefs = Preferences::new(&ui, Console::new(&ui))?;
        prefs.restore(&ui, &path)?;
        prefs.save(&ui)?;
        assert!(!path.exists());
        ui.theme().set_mode(ThemeMode::Light)?;
        ui.theme().set_density(Density::Comfortable)?;
        ui.ui_settings().set_zoom(UiZoom::new(1.25)?)?;
        prefs.selected.replace(Selection {
            interface: Family::Installed("Noto Sans".into()),
            monospace: Family::Installed("Noto Sans Mono".into()),
        });
        prefs.save(&ui)?;
        let other = crate::test_runtime();
        let next = Preferences::new(&other, Console::new(&other))?;
        next.fixture_fonts();
        next.restore(&other, &path)?;
        assert_eq!(
            Settings::capture(&ui, prefs.selected.borrow().clone())?,
            Settings::capture(&other, next.selected.borrow().clone())?
        );
        assert_ne!(
            other.fonts().default_font(FontRole::Body)?,
            next.system_body
        );
        assert_ne!(
            other.fonts().default_font(FontRole::Monospace)?,
            next.system_mono
        );
        Ok(())
    }

    #[test]
    fn appearance_file_keeps_unavailable_fonts_across_zoom_changes() -> Result {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("appearance.json");
        let ui = crate::test_runtime();
        let prefs = Preferences::new(&ui, Console::new(&ui))?;
        prefs.fixture_fonts();
        let choices = Selection {
            interface: Family::Installed("Missing family".into()),
            monospace: Family::Installed("Noto Sans Mono".into()),
        };
        Settings::capture(&ui, choices.clone())?.write(&path)?;
        prefs.restore(&ui, &path)?;
        assert_eq!(ui.fonts().default_font(FontRole::Body)?, prefs.system_body);
        assert_ne!(
            ui.fonts().default_font(FontRole::Monospace)?,
            prefs.system_mono
        );
        ui.ui_settings().set_zoom(UiZoom::new(1.25)?)?;
        prefs.save(&ui)?;
        let saved: Settings = serde_json::from_slice(&std::fs::read(path)?)?;
        assert_eq!(saved, Settings::capture(&ui, choices)?);
        Ok(())
    }

    #[test]
    fn appearance_file_rejects_unknown_missing_and_invalid_values_without_overwriting() -> Result {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("appearance.json");
        let ui = crate::test_runtime();
        let settings = Settings::capture(&ui, Selection::default())?;
        let valid = serde_json::to_value(&settings)?;
        let mut extra = valid.clone();
        extra["fonts"]["extra"] = serde_json::json!(true);
        let mut invalid = vec![extra];
        for field in ["version", "zoom", "dark", "density", "fonts"] {
            let mut missing = valid.clone();
            missing.as_object_mut().ok_or("settings")?.remove(field);
            invalid.push(missing);
        }
        for field in ["interface", "monospace"] {
            let mut missing = valid.clone();
            missing["fonts"]
                .as_object_mut()
                .ok_or("selection")?
                .remove(field);
            invalid.push(missing);
        }
        for (field, value) in [
            ("version", serde_json::json!("2")),
            ("extra", serde_json::json!(true)),
            ("zoom", serde_json::json!(8.0)),
            ("density", serde_json::json!("Tiny")),
        ] {
            let mut bad = valid.clone();
            bad[field] = value;
            invalid.push(bad);
        }
        for bad in invalid {
            let bytes = serde_json::to_vec(&bad)?;
            std::fs::write(&path, &bytes)?;
            let prefs = Preferences::new(&ui, Console::new(&ui))?;
            assert!(prefs.restore(&ui, &path).is_err());
            prefs.save(&ui)?;
            assert_eq!(std::fs::read(&path)?, bytes);
            assert_eq!(Settings::capture(&ui, Selection::default())?, settings);
        }
        Ok(())
    }
}
