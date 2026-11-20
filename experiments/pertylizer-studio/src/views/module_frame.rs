//! Shared chrome for the experimental patch modules.
use super::ports::{self, Port};
use pert_ui::component::*;
use pert_ui::{Icon, Label, Menu, MenuItem, Runtime, Tooltip, View};
use synth_engine_v2::{ir::SignalDomain, validate::PortDirection};

pub(crate) const TITLE_HEIGHT: f32 = 36.0;
pub(crate) const TITLE_ACTIONS_WIDTH: f32 = 64.0;
const FOOTER_HEIGHT: f32 = 28.0;

pub(crate) struct ModuleFrame {
    ports: Vec<Port>,
    connected: Vec<Port>,
    children: Vec<Element>,
}

impl ModuleFrame {
    pub(crate) fn new(
        ui: &Runtime,
        title: &str,
        content: Element,
        ports: &[Port],
        is_connected: impl Fn(Port) -> bool,
    ) -> Result<Self, RuntimeError> {
        let show_status = ui.signal(true);
        let menu = Menu::icon(
            ui,
            Icon::MoreVertical,
            format!("{title} options"),
            vec![
                MenuItem::toggle("show-status", show_status.clone(), "Show status"),
                MenuItem::separator(),
                MenuItem::new("settings", "Module settings (not connected)", |_| Ok(())).disabled(),
            ],
        )?;
        let mut children = vec![
            Element::new("title", Label::new(title)),
            Element::new(
                "status-icon",
                Tooltip::new(
                    Element::new("icon", Label::new("").leading_icon(Icon::Info)),
                    "Example module — audio disconnected",
                ),
            ),
            Element::new("options", menu),
            content,
            Element::new(
                "footer",
                View::new(Element::new("status", Label::new("Preview • No audio")))
                    .visible_signal(show_status.read_only()),
            ),
        ];
        for (direction, key, caption) in [
            (PortDirection::Input, "in-heading", "IN"),
            (PortDirection::Output, "out-heading", "OUT"),
        ] {
            if ports.iter().any(|port| port.direction == direction) {
                children.push(Element::new(
                    key,
                    Label::new(caption)
                        .style(pert_ui::TextStyle::Caption)
                        .color_role(ColorRole::Muted),
                ));
            }
        }
        for port in ports {
            let caption = port.caption();
            children.push(Element::new(
                port.key(),
                Tooltip::new(
                    Element::new("label", Label::new("")),
                    format!("{title} {caption}"),
                ),
            ));
        }
        Ok(Self {
            children,
            connected: ports
                .iter()
                .copied()
                .filter(|port| is_connected(*port))
                .collect(),
            ports: ports.to_vec(),
        })
    }
}

impl Component for ModuleFrame {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }

    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }

    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(180.0, 220.0)?)
    }

    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let width = size.width();
        let height = size.height();
        let rail = |direction| {
            if self.ports.iter().any(|port| port.direction == direction) {
                ports::RAIL_WIDTH
            } else {
                0.0
            }
        };
        let left = rail(PortDirection::Input);
        let right = rail(PortDirection::Output);
        for index in 0..cx.len() {
            let rect = match cx.measurement().key(index)? {
                "title" => Rect::new(
                    10.0,
                    8.0,
                    (width - TITLE_ACTIONS_WIDTH - 10.0).max(0.0),
                    24.0,
                )?,
                "status-icon" => Rect::new(width - TITLE_ACTIONS_WIDTH, 8.0, 24.0, 24.0)?,
                "options" => Rect::new(width - 36.0, 2.0, 32.0, 32.0)?,
                "content" => Rect::new(
                    left + 10.0,
                    TITLE_HEIGHT + 10.0,
                    (width - left - right - 20.0).max(0.0),
                    (height - TITLE_HEIGHT - FOOTER_HEIGHT - 20.0).max(0.0),
                )?,
                heading @ ("in-heading" | "out-heading") => {
                    let label = cx.measure(index, Constraints::default())?;
                    let rail_x = if heading == "in-heading" {
                        0.0
                    } else {
                        width - right
                    };
                    Rect::new(
                        rail_x + (ports::RAIL_WIDTH - label.width()) / 2.0,
                        TITLE_HEIGHT + 5.0,
                        label.width(),
                        label.height(),
                    )?
                }
                "footer" => Rect::new(
                    10.0,
                    height - FOOTER_HEIGHT + 4.0,
                    (width - 20.0).max(0.0),
                    FOOTER_HEIGHT - 8.0,
                )?,
                key => {
                    let port = self
                        .ports
                        .iter()
                        .find(|p| p.key() == key)
                        .ok_or(RuntimeError::Unmounted)?;
                    let anchor = ports::socket(size, &self.ports, *port)?;
                    Rect::new(
                        anchor.x() - ports::RAIL_WIDTH / 2.0,
                        anchor.y() - 11.0,
                        ports::RAIL_WIDTH,
                        22.0,
                    )?
                }
            };
            cx.place(index, rect)?;
        }
        Ok(())
    }

    fn paint(&self, painter: &mut Painter) -> Result<(), DrawError> {
        let size = painter.size();
        let surface = painter.color(ColorRole::Surface);
        let chrome = painter.color(ColorRole::SurfaceContainer);
        let border = painter.color(ColorRole::Outline);
        painter.draw_shape(
            Rect::from_size(size),
            Shape::rounded(Length::new(4.0)?),
            ShapeStyle::fill(surface).with_border(Length::new(1.0)?, border),
        )?;
        painter.fill_rect(
            Rect::new(1.0, 1.0, size.width() - 2.0, TITLE_HEIGHT - 1.0)?,
            chrome,
        );
        painter.fill_rect(
            Rect::new(
                1.0,
                size.height() - FOOTER_HEIGHT,
                size.width() - 2.0,
                FOOTER_HEIGHT - 1.0,
            )?,
            chrome,
        );
        for y in [TITLE_HEIGHT, size.height() - FOOTER_HEIGHT] {
            painter.fill_rect(Rect::new(1.0, y, size.width() - 2.0, 1.0)?, border);
        }
        for (direction, x) in [
            (PortDirection::Input, ports::RAIL_WIDTH),
            (
                PortDirection::Output,
                size.width() - ports::RAIL_WIDTH - 1.0,
            ),
        ] {
            if self.ports.iter().any(|port| port.direction == direction) {
                painter.fill_rect(
                    Rect::new(
                        x,
                        TITLE_HEIGHT + 1.0,
                        1.0,
                        size.height() - TITLE_HEIGHT - FOOTER_HEIGHT - 1.0,
                    )?,
                    border,
                );
            }
        }
        for port in &self.ports {
            let center = ports::socket(size, &self.ports, *port)?;
            let r = ports::SOCKET_RADIUS;
            let color = painter.color(if port.domain == SignalDomain::Audio {
                ColorRole::Primary
            } else {
                ColorRole::Secondary
            });
            if self.connected.contains(port) {
                let edge = match port.direction {
                    PortDirection::Input => 0.0,
                    PortDirection::Output => size.width(),
                };
                let thickness = if port.domain == SignalDomain::Audio {
                    2.5
                } else {
                    1.0
                };
                painter.fill_rect(
                    Rect::new(
                        edge.min(center.x()),
                        center.y() - thickness / 2.0,
                        (edge - center.x()).abs(),
                        thickness,
                    )?,
                    color,
                );
            }
            painter.draw_shape(
                Rect::new(center.x() - r, center.y() - r, 2.0 * r, 2.0 * r)?,
                Shape::rounded(Length::new(r)?),
                ShapeStyle::fill(surface).with_border(Length::new(1.75)?, color),
            )?;
        }
        Ok(())
    }
}
