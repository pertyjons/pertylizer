//! Shared editor panel defaults. Each view retains its controller and workspace keys.
pub(crate) mod inspector;
use pert_ui::{
    EdgeMode, Icon, ToolEdge, ToolWindow, ToolWindowController, ToolWindowLayout, prelude::*,
};

const INSET: u16 = 6;

pub(crate) fn editor(center: Element, controller: &ToolWindowController) -> ToolWindowLayout {
    ToolWindowLayout::new(center)
        .controller(controller)
        .edge(ToolEdge::Left, EdgeMode::Stripe)
        .edge(ToolEdge::Right, EdgeMode::Stripe)
}

#[derive(Clone, Copy)]
pub(crate) enum Browser {
    Graph,
    Timeline,
}

impl Browser {
    pub(crate) fn window(
        self,
        key: &str,
        title: &str,
        body: Element,
        icon: impl Into<pert_ui::IconSource>,
    ) -> ToolWindow {
        let width = match self {
            Self::Graph => 224,
            Self::Timeline => 200,
        };
        ToolWindow::new(key, title.to_owned(), body)
            .icon(icon)
            .extent(width.into())
    }
}

/// Match the adjacent panel menu and hide actions.
pub(crate) fn header_action(
    key: &'static str,
    icon: Icon,
    name: &'static str,
    action: impl FnMut(&mut pert_ui::EventContext) -> Result<(), RuntimeError> + 'static,
) -> Element {
    let button = Button::icon(icon, name, action).frameless().key(key);
    pert_ui::Tooltip::new(button, name).key(format!("{key}-help"))
}
