#![forbid(unsafe_code)]

mod app;
#[cfg(test)]
mod audition_tests;
mod components;
mod console;
mod document;
mod icons;
mod matrix;
mod mcp;
mod script;
#[cfg(test)]
mod script_tests;
mod song;
#[cfg(test)]
mod test_files;
mod views;

use pert_ui::prelude::*;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        #[cfg(target_os = "linux")]
        [flag, rest @ ..] if flag == "--mcp-v2" => {
            mcp::local::run(rest).map_err(|error| error as Box<dyn std::error::Error>)?;
        }
        [flag, file] if flag == "--conversion-report" => {
            let song = song::load().map_err(|e| e as Box<dyn std::error::Error>)?;
            song::write_conversion_report(Path::new(file), song.report())
                .map_err(|e| e as Box<dyn std::error::Error>)?;
        }
        [flag, project, instrument, key, output] if flag == "--audition" => {
            audition_file(
                Path::new(project),
                synth_project_v2::identity::InstrumentId::try_from(
                    instrument
                        .to_str()
                        .ok_or("Invalid instrument ID")?
                        .parse::<u64>()?,
                )?,
                synth_core_v2::MidiNote::new(key.to_str().ok_or("Invalid MIDI key")?.parse()?)?,
                Path::new(output),
            )
            .map_err(|error| error.to_string())?;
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
            let mut lab = None;
            let mut tracker = false;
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
                } else if let Some(create) = lab_source(arg) {
                    tracker = arg == "--tracker-lab";
                    if lab.replace(create).is_some() {
                        return Err("Select one project source.".into());
                    }
                } else {
                    return Err("Usage: pertylizer-studio [--mcp] [--project FILE.ptz.zip | --import-v1 FILE | --connection-lab | --phrase-lab | --tracker-lab | --arrangement-lab | --note-grid-lab | --note-fx-lab] | --audition PROJECT INSTRUMENT_ID MIDI_KEY OUTPUT.wav | --render-wav PROJECT OUTPUT HZ END_TICK | --capture PATH.png | --conversion-report PATH.json".into());
                }
            }
            if (lab.is_some() && (path.is_some() || import.is_some()))
                || (path.is_some() && import.is_some())
            {
                return Err("Select one project source.".into());
            }
            App::new("Pertylizer Studio", move |ui| {
                let song = if let Some(path) = &path {
                    song::Song::open_native(path)
                } else if let Some(path) = &import {
                    song::Song::import_v1(path)
                } else if let Some(create) = lab {
                    create()
                } else {
                    song::Song::open()
                }
                .map_err(pert_ui::ApplicationError::from)?;
                let endpoint = mcp.then(|| crate::mcp::Endpoint::start(ui)).transpose()?;
                let workspace = song.core.workspace.clone();
                let preferences = app::mount_native(ui, song, path.clone(), endpoint, tracker)?;
                Ok((workspace, preferences))
            })
            .on_close(|ui, (workspace, preferences), window| {
                if *window == ui.primary_window() {
                    if !workspace.can_quit().map_err(document::app_error)? {
                        return Ok(pert_ui::NativeCloseAction::KeepOpen);
                    }
                    preferences.save(ui)?;
                }
                Ok(pert_ui::NativeCloseAction::Close)
            })
            .size(Size::from([1280, 820]))?
            .run()?;
        }
    }
    Ok(())
}

fn lab_source(arg: &std::ffi::OsStr) -> Option<fn() -> Result<song::Song, document::Error>> {
    match arg.to_str() {
        Some("--connection-lab") => Some(song::Song::connection_lab),
        Some("--tracker-lab") => Some(app::tracker_lab),
        Some("--phrase-lab") => Some(song::Song::phrase_lab),
        Some("--arrangement-lab") => Some(app::arrangement_lab),
        Some("--note-grid-lab") => Some(song::Song::note_grid_lab),
        Some("--note-fx-lab") => Some(song::Song::note_fx_lab),
        _ => None,
    }
}

fn audition_file(
    project: &Path,
    instrument: synth_project_v2::identity::InstrumentId,
    key: synth_core_v2::MidiNote,
    output: &Path,
) -> Result<(), document::Error> {
    use synth_native_render::owned_patch::jobs::audition::{Audition, CutoffControls};
    let song = song::Song::open_native(project)?;
    let snapshot = song.core.snapshot();
    let preview = Audition::prepare(
        &snapshot,
        instrument,
        key,
        synth_core_v2::DeviceSampleRate::DVD_QUALITY,
        CutoffControls::Disabled,
    )?;
    let voices = preview.voices();
    let destination = std::path::absolute(output)?;
    let directory = destination.parent().ok_or("Invalid audition destination")?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    preview.write_note(std::io::BufWriter::new(temporary.as_file_mut()))?;
    temporary.as_file().sync_all()?;
    temporary.persist_noclobber(&destination)?;
    println!(
        "Instrument {} · MIDI {} · {} preview voices · no track mix · {}",
        instrument.as_u64(),
        key.as_u8(),
        voices.get(),
        destination.display()
    );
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

#[cfg(test)]
const TEST_MONO: &[u8] = include_bytes!("../tests/fonts/NotoSansMono.ttf");

#[cfg(test)]
fn test_runtime() -> Runtime {
    let fonts = pert_ui::FontSource::fixed(
        pert_ui::FontData::from_static(pert_ui_noto::SANS),
        pert_ui::FontData::from_static(TEST_MONO),
    )
    .expect("valid bundled test fonts");
    Runtime::with_fonts(fonts)
}
