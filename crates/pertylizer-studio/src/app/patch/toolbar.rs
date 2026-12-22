//! Tools above the patch canvas.
use super::*;

pub(super) fn patch_toolbar(palette: &Rc<canvas::Palette>) -> Element {
    use crate::views::graph::PatchAction;
    use pert_ui::{ColorRole, Tooltip};
    let zoom = |action: PatchAction| {
        let palette = palette.clone();
        move |_: &mut pert_ui::EventContext| {
            if let Some(key) = palette.active.get()?
                && let Some(editor) = palette.instruments.get(&key)
            {
                editor.actions.set(Some(action.clone()))?;
            }
            Ok(())
        }
    };
    let icons = &palette.icons;
    let arrange = palette.clone();
    let controls = Row::new([
        Tooltip::new(
            Button::icon(
                icons.zoom_out.clone(),
                "Zoom out",
                zoom(PatchAction::ZoomOut),
            )
            .frameless()
            .key("patch-zoom-out"),
            "Zoom out",
        )
        .key("out-help"),
        Tooltip::new(
            Button::icon(icons.zoom_in.clone(), "Zoom in", zoom(PatchAction::ZoomIn))
                .frameless()
                .key("patch-zoom-in"),
            "Zoom in",
        )
        .key("in-help"),
        Tooltip::new(
            Button::icon(
                icons.zoom_actual_size.clone(),
                "Reset patch zoom (1:1)",
                zoom(PatchAction::ActualSize),
            )
            .frameless()
            .key("patch-zoom-reset"),
            "Reset patch zoom to 100%",
        )
        .key("reset-help"),
        Tooltip::new(
            Button::icon(icons.auto_arrange.clone(), "Auto arrange", move |_| {
                if let Some(key) = arrange.active.get()?
                    && let Some(editor) = arrange.instruments.get(&key)
                {
                    let result = arrange.arrange(editor);
                    arrange.action_status.set(match result {
                        Ok(()) => String::new(),
                        Err(error) => format!("Could not arrange modules. {error}"),
                    })?;
                }
                Ok(())
            })
            .frameless()
            .key("patch-auto-arrange"),
            "Auto arrange modules",
        )
        .key("arrange-help"),
    ])
    .gap(0)
    .key("controls");
    pert_ui::Container::new(controls)
        .background_role(ColorRole::SurfaceContainer)
        .border_role(ColorRole::Outline)
        .key("patch-tools")
}
