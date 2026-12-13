#![forbid(unsafe_code)]

mod app;
mod components;
mod document;
mod matrix;
mod mcp;
mod script;
#[cfg(test)]
mod script_tests;
mod song;
mod views;

use pert_ui::prelude::*;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [flag, file] if flag == "--conversion-report" => {
            let song = song::load().map_err(|e| e as Box<dyn std::error::Error>)?;
            std::fs::write(file, song.report().export_json())?;
        }
        [flag, file] if flag == "--capture" => app::capture(Path::new(file))?,
        _ => {
            let mut mcp = false;
            let mut path = None;
            let mut cables = false;
            let mut iter = args.iter();
            while let Some(arg) = iter.next() {
                if arg == "--project" && path.is_none() {
                    path = Some(PathBuf::from(
                        iter.next().ok_or("Missing native project path")?,
                    ));
                } else if arg == "--mcp" && !mcp {
                    mcp = true;
                } else if arg == "--connection-lab" && !cables {
                    cables = true;
                } else {
                    return Err("Usage: pertylizer-studio [--mcp] [--project FILE.ptz.zip | --connection-lab] | --capture PATH.png | --conversion-report PATH.json".into());
                }
            }
            if cables && path.is_some() {
                return Err("Select one project source.".into());
            }
            App::new("Pertylizer Studio", move |ui| {
                let song = if let Some(path) = &path {
                    song::Song::open_native(path)
                } else if cables {
                    song::Song::connection_lab()
                } else {
                    song::Song::open()
                }
                .map_err(pert_ui::ApplicationError::from)?;
                let endpoint = mcp.then(|| crate::mcp::Endpoint::start(ui)).transpose()?;
                app::mount_document(ui, song, path.clone(), endpoint, "studio".into())?;
                Ok(())
            })
            .size(Size::from([1280, 820]))?
            .run()?;
        }
    }
    Ok(())
}
