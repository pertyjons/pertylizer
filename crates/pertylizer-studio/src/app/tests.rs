mod audition_ui;
mod cables;
mod canvas;
mod cards;
mod console_ui;
mod documents;
pub(crate) mod global_tools;
mod grids;
mod navigation;
mod sockets;
mod tool_windows;
mod ui_pilot;
mod wishlist;
use super::*;
use pert_ui::host::HostIntegration;
use pert_ui::{NativeWindowOptions, Point, PointerButton, PointerEvent, PointerKind};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A part of the control that edits one field.
fn within(
    ui: &Runtime,
    owner: &WidgetId,
    field: &str,
    part: &str,
) -> Result<Option<WidgetId>, RuntimeError> {
    match ui.find_descendant(owner, field)? {
        Some(control) => ui.find_descendant(&control, part),
        None => Ok(None),
    }
}

/// A small document with free room around its cards.
fn lab(ui: &mut Runtime) -> Result<WidgetId, Box<dyn std::error::Error>> {
    ui.set_viewport(Viewport::new(1800.0, 1100.0, 1.0)?)?;
    let song = crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
    let root = mount_workspace(ui, song)?;
    Driver::new(ui).settle()?;
    Ok(root)
}

fn pointer(ui: &mut Runtime, point: Point, kind: PointerKind) -> TestResult {
    Driver::new(ui).pointer(point, kind)?;
    Ok(())
}

// Saved cards may overlap. Expose both sockets before testing a cable gesture.
fn move_card(ui: &mut Runtime, root: &WidgetId, key: &str, dx: f32, dy: f32) -> TestResult {
    let card = ui.find_descendant(root, key)?.ok_or("card")?;
    let bounds = ui.bounds(&card)?.ok_or("card bounds")?;
    let title = Point::new(bounds.x() + 28., bounds.y() + 10.)?;
    Driver::new(ui).drag(title, title.offset(dx, dy)?)?;
    Ok(())
}

/// What the patch canvas reports: cables lit and the selected card.
fn canvas_trace(ui: &Runtime) -> Result<(String, String), Box<dyn std::error::Error>> {
    let info = ui
        .inspect()
        .components
        .into_iter()
        .find(|c| c.visible && c.details.properties.contains_key("highlighted_cables"))
        .ok_or("canvas details")?;
    let text = |key: &str| match info.details.properties.get(key) {
        Some(pert_ui::InspectValue::Text(text)) => Ok(text.clone()),
        _ => Err(format!("missing {key}")),
    };
    Ok((text("highlighted_cables")?, text("selected_module")?))
}
