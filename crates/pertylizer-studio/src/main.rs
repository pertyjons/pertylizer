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
            song::write_conversion_report(Path::new(file), song.report())
                .map_err(|e| e as Box<dyn std::error::Error>)?;
        }
        [flag, project, output, rate, end] if flag == "--render-wav" => {
            render_file(
                Path::new(project),
                Path::new(output),
                synth_core_v2::DeviceSampleRate::new(
                    rate.to_str().ok_or("Invalid sample rate")?.parse()?,
                )?,
                synth_project_v2::automation::SongTick::new(
                    end.to_str().ok_or("Invalid end tick")?.parse()?,
                ),
            )
            .map_err(|error| error as Box<dyn std::error::Error>)?;
        }
        [flag, file] if flag == "--capture" => app::capture(Path::new(file))?,
        _ => {
            let mut mcp = false;
            let mut path = None;
            let mut import = None;
            let mut cables = false;
            let mut iter = args.iter();
            while let Some(arg) = iter.next() {
                if arg == "--project" && path.is_none() {
                    path = Some(PathBuf::from(
                        iter.next().ok_or("Missing native project path")?,
                    ));
                } else if arg == "--import-v1" && import.is_none() {
                    import = Some(PathBuf::from(iter.next().ok_or("Missing V1 project path")?));
                } else if arg == "--mcp" && !mcp {
                    mcp = true;
                } else if arg == "--connection-lab" && !cables {
                    cables = true;
                } else {
                    return Err("Usage: pertylizer-studio [--mcp] [--project FILE.ptz.zip | --import-v1 FILE | --connection-lab] | --render-wav PROJECT OUTPUT HZ END_TICK | --capture PATH.png | --conversion-report PATH.json".into());
                }
            }
            if (cables && (path.is_some() || import.is_some()))
                || (path.is_some() && import.is_some())
            {
                return Err("Select one project source.".into());
            }
            App::new("Pertylizer Studio", move |ui| {
                let song = if let Some(path) = &path {
                    song::Song::open_native(path)
                } else if let Some(path) = &import {
                    song::Song::import_v1(path)
                } else if cables {
                    song::Song::connection_lab()
                } else {
                    song::Song::open()
                }
                .map_err(pert_ui::ApplicationError::from)?;
                let endpoint = mcp.then(|| crate::mcp::Endpoint::start(ui)).transpose()?;
                let workspace = song.core.workspace.clone();
                app::mount_document(ui, song, path.clone(), endpoint, "studio".into())?;
                Ok(workspace)
            })
            .on_close(|ui, workspace, window| {
                Ok(
                    if *window != ui.primary_window()
                        || workspace.can_quit().map_err(document::app_error)?
                    {
                        pert_ui::NativeCloseAction::Close
                    } else {
                        pert_ui::NativeCloseAction::KeepOpen
                    },
                )
            })
            .size(Size::from([1280, 820]))?
            .run()?;
        }
    }
    Ok(())
}

fn render_file(
    project: &Path,
    output: &Path,
    rate: synth_core_v2::DeviceSampleRate,
    end_tick: synth_project_v2::automation::SongTick,
) -> Result<(), document::Error> {
    use synth_project_v2::authoring::jobs::JobState;
    let song = song::Song::open_native(project)?;
    let _job = song.core.render_wav(
        output,
        song.core.snapshot().revision().expected(),
        rate,
        end_tick,
    )?;
    // Wait for worker retirement so a slow render cannot lose publication
    // or temporary-file diagnostics to an arbitrary wall-clock timeout.
    loop {
        let observed = song.core.workspace.render_status()?;
        if observed.joined {
            let message = song.core.workspace.render_report()?;
            if observed.state != JobState::Succeeded {
                return Err(message.into());
            }
            println!("{message}");
            song.core.workspace.forget_render()?;
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
