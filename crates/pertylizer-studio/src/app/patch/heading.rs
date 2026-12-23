//! The row above the canvas, with the instrument, feedback and patch actions.
use super::*;

const PANELS: &str = "Hide or restore Instruments and Modules";

pub(super) fn heading(
    icons: &crate::icons::Icons,
    panels: pert_ui::ToolWindowController,
    status: ReadSignal<String>,
    heading: ReadSignal<String>,
    help: ReadSignal<String>,
    actions: Option<Element>,
) -> Result<Element, RuntimeError> {
    let share = pert_ui::Track::weighted(1.)?;
    Ok(pert_ui::Grid::new(
        [pert_ui::Track::CONTENT, share, pert_ui::Track::CONTENT],
        [
            pert_ui::Tooltip::new(toggle_panels(icons.sidebar_left.clone(), panels), PANELS)
                .key("panel-help"),
            Container::new(
                Column::new([summary(status, heading, help)?])
                    .justify(pert_ui::Justify::Center)
                    .align(pert_ui::Align::Stretch)
                    .key("title-row"),
            )
            .padding(5)
            .key("inset"),
            Row::new(actions).key("patch-actions"),
        ],
    )?
    .key("patch-heading"))
}

/// The instrument's name, and the last action's result beside it.
fn summary(
    status: ReadSignal<String>,
    heading: ReadSignal<String>,
    help: ReadSignal<String>,
) -> Result<Element, RuntimeError> {
    let share = pert_ui::Track::weighted(1.)?;
    Ok(pert_ui::Dynamic::new(status, move |_, message| {
        let title = pert_ui::Tooltip::new(
            Label::new(heading.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("instrument"),
            help.clone(),
        )
        .key("patch-help");
        if message.is_empty() {
            return title;
        }
        let status = pert_ui::Tooltip::new(
            Label::new(message.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("cable-status"),
            message.clone(),
        )
        .key("cable-help");
        match pert_ui::Grid::new([share, share], [title, status]) {
            Ok(grid) => grid.key("feedback"),
            Err(error) => Label::new(error.to_string()).key("layout-error"),
        }
    })
    .key("summary"))
}

fn toggle_panels(icon: pert_ui::IconGlyph, panels: pert_ui::ToolWindowController) -> Element {
    Button::icon(icon, PANELS, move |_| {
        let pair = [
            ("instruments", pert_ui::StripeGroup::Start),
            ("modules", pert_ui::StripeGroup::End),
        ];
        // Preserve the recovery path for moved, floating and detached panels.
        let mut hide = true;
        for (key, group) in pair {
            let (edge, current, _) = panels.placement(key)?;
            hide &= (edge, current) == (ToolEdge::Left, group)
                && panels.mode(key)? == pert_ui::ToolWindowMode::Docked
                && !panels.is_overlay(key)?
                && panels.is_expanded(key)?;
        }
        for (key, group) in pair {
            if hide {
                panels.collapse(key)?;
                continue;
            }
            panels.move_to(key, ToolEdge::Left, group)?;
            panels.set_mode(key, pert_ui::ToolWindowMode::Docked)?;
            panels.set_overlay(key, false)?;
            panels.expand(key)?;
        }
        Ok(())
    })
    .frameless()
    .key("toggle-patch-panels")
}
