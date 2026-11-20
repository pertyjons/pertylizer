mod app;
mod example_project;
mod filter_controls;
mod views;

use pert_ui::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            App::new("Pertylizer Studio — UI experiment", |ui| {
                app::mount(ui)?;
                Ok(())
            })
            .size(Size::from([1280, 820]))?
            .run()?;
        }
        [flag, file] if flag == "--capture" => app::capture(std::path::Path::new(file))?,
        _ => return Err("Usage: pertylizer-studio [--capture PATH.png]".into()),
    }
    Ok(())
}
