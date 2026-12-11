//! Shared chrome for the experimental patch modules.
use super::ports::{self, Port};
use pert_ui::component::*;
use pert_ui::{
    Button, Icon, IntoElement, Label, ListSelection, Menu, MenuItem, Popover, Runtime, Tooltip,
    View,
};
use std::cell::Cell;
use synth_engine_v2::validate::PortDirection;
use synth_project_v2::authoring::{
    parameter_domains,
    presentation::{Category, ModulePresentation},
};

pub(crate) const TITLE_HEIGHT: f32 = 36.0;
pub(crate) const TITLE_ACTIONS_WIDTH: f32 = 64.0;
const ACTION_GAP: f32 = 4.0;
const ACTION_INSET: f32 = 4.0;
const FOOTER_HEIGHT: f32 = 28.0;

pub(crate) fn title_height(control_height: f32) -> f32 {
    TITLE_HEIGHT.max(control_height + 4.0)
}

pub(crate) fn title_actions_width(control_height: f32) -> f32 {
    TITLE_ACTIONS_WIDTH.max(2.0 * control_height + ACTION_GAP + ACTION_INSET)
}

/// What a card says about its module's type.
pub(crate) struct Chrome {
    title: String,
    category: Option<Category>,
    about: String,
    status: String,
}

impl Chrome {
    pub fn of(title: &str, module: Option<&ModulePresentation>, variant: &str) -> Self {
        // A type without any route cannot be heard whatever its settings.
        let mut fields = parameter_domains::fields(variant).peekable();
        let silent = fields.peek().is_some()
            && fields.all(|field| field.playback_route.starts_with("Unavailable"));
        let category = module.map_or("Module", |module| module.category.name());
        Self {
            title: title.to_owned(),
            category: module.map(|module| module.category),
            about: module.map_or_else(
                || variant.to_owned(),
                |module| format!("{} — {}", module.name, module.description),
            ),
            status: if silent {
                format!("{category} • No playback route yet")
            } else {
                category.to_owned()
            },
        }
    }
}

/// V1's category hues, in a tone for dark cards and one for light cards.
pub(crate) fn accent(category: Category, dark: bool) -> Color {
    let (on_dark, on_light) = match category {
        Category::Oscillator | Category::Sampler => ((255, 148, 72), (184, 80, 10)),
        Category::Filter | Category::Effect => ((64, 206, 206), (8, 116, 122)),
        Category::Envelope | Category::Output => ((104, 208, 124), (30, 118, 54)),
        Category::Modulator | Category::Analysis => ((198, 150, 255), (126, 66, 196)),
        Category::Mixer => ((236, 196, 74), (136, 98, 0)),
        Category::Spatial => ((255, 138, 138), (186, 50, 50)),
        _ => ((168, 178, 192), (92, 102, 116)),
    };
    let (red, green, blue) = if dark { on_dark } else { on_light };
    Color::from_srgb8(red, green, blue, 255)
}

/// Whether text is lighter than the card it is drawn on.
fn is_dark(surface: Color, text: Color) -> bool {
    let brightness = |color: Color| color.channels()[..3].iter().sum::<f32>();
    brightness(text) > brightness(surface)
}

const ACCENT_WIDTH: f32 = 4.0;
/// The prefix of a socket label's key. Sockets start with `in-` or `out-`
/// and the frame's own parts with neither, so no port name can collide.
const LABEL: &str = "name-";

/// A socket as its card shows it.
pub(crate) struct Socket {
    /// The element key, `in-cutoff_cv`.
    pub key: String,
    pub port: Port,
    pub label: String,
    pub help: String,
    pub connected: bool,
}

pub(crate) struct ModuleFrame {
    category: Option<Category>,
    selection: (ListSelection, String),
    ports: Vec<Port>,
    keys: Vec<(String, Port)>,
    connected: Vec<Port>,
    /// The keys of the outputs Mod Matrix routes read, and their last value.
    routed: Option<ReadSignal<Vec<String>>>,
    routed_now: Vec<String>,
    children: Vec<Element>,
    /// The input and output rail widths of the last arrangement.
    rails: Cell<(f32, f32)>,
}

impl ModuleFrame {
    /// The socket a child belongs to, and whether the child is its label.
    fn port(&self, key: &str) -> Option<(Port, bool)> {
        let (key, label) = key
            .strip_prefix(LABEL)
            .map_or((key, false), |key| (key, true));
        self.keys
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, port)| (*port, label))
    }

    /// Each side's rail: wide enough for its sockets' labels, or nothing.
    fn rails(&self, labels: &[(Port, f32)]) -> (f32, f32) {
        let rail = |direction| {
            if !self.ports.iter().any(|port| port.direction == direction) {
                return 0.0;
            }
            let label = labels
                .iter()
                .filter(|(port, _)| port.direction == direction)
                .map(|(_, width)| *width)
                .fold(0.0_f32, f32::max);
            (ports::SOCKET_INSET + ports::LABEL_GAP + label + 6.0).max(ports::RAIL_WIDTH)
        };
        (rail(PortDirection::Input), rail(PortDirection::Output))
    }

    pub(super) fn new(
        ui: &Runtime,
        selection: (ListSelection, String),
        chrome: Chrome,
        content: Element,
        sockets: &[Socket],
    ) -> Result<Self, RuntimeError> {
        let title = chrome.title;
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
        let info_open = ui.signal(false);
        let info = Popover::new(
            info_open.clone(),
            Button::icon(Icon::Info, format!("About {title}"), move |_| {
                info_open.set(true)
            })
            .frameless()
            .key("show-info"),
            Element::new("description", Label::new(chrome.about)),
        );
        let mut children = vec![
            Element::new("title", Label::new(title.clone())),
            Element::new("info", info),
            Element::new("options", menu),
            content,
            Element::new(
                "footer",
                View::new(Element::new(
                    "status",
                    Label::new(chrome.status).style(pert_ui::TextStyle::Caption),
                ))
                .visible_signal(show_status.read_only()),
            ),
        ];
        for (direction, key, caption) in [
            (PortDirection::Input, "rail-in", "IN"),
            (PortDirection::Output, "rail-out", "OUT"),
        ] {
            if sockets
                .iter()
                .any(|socket| socket.port.direction == direction)
            {
                children.push(Element::new(
                    key,
                    Label::new(caption)
                        .style(pert_ui::TextStyle::Caption)
                        .color_role(ColorRole::Muted),
                ));
            }
        }
        for socket in sockets {
            let help = format!("{title} · {}", socket.help);
            // The socket and its label each show the help.
            children.push(Element::new(
                socket.key.clone(),
                Tooltip::new(Element::new("hit", Label::new(String::new())), help.clone()),
            ));
            children.push(Element::new(
                format!("{LABEL}{}", socket.key),
                Tooltip::new(
                    Element::new(
                        "label",
                        Label::new(socket.label.clone()).style(pert_ui::TextStyle::Caption),
                    ),
                    help,
                ),
            ));
        }
        Ok(Self {
            category: chrome.category,
            selection,
            children,
            connected: sockets
                .iter()
                .filter(|socket| socket.connected)
                .map(|socket| socket.port)
                .collect(),
            routed: None,
            routed_now: Vec::new(),
            ports: sockets.iter().map(|socket| socket.port).collect(),
            keys: sockets
                .iter()
                .map(|socket| (socket.key.clone(), socket.port))
                .collect(),
            rails: Cell::new((0.0, 0.0)),
        })
    }
}

impl ModuleFrame {
    /// Marks the outputs whose socket keys the signal lists as read by a Mod
    /// Matrix route.
    pub(crate) fn routed(mut self, keys: ReadSignal<Vec<String>>) -> Self {
        self.routed = Some(keys);
        self
    }
}

impl Component for ModuleFrame {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }

    fn inspect(&self) -> ComponentDetails {
        ComponentDetails {
            properties: [(
                "routed_outputs".to_owned(),
                InspectValue::Text(self.routed_now.join(" ")),
            )]
            .into_iter()
            .collect(),
            ..ComponentDetails::default()
        }
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        if let Some(routed) = &self.routed {
            self.routed_now = cx.read_paint(routed)?;
        }
        Ok(())
    }

    fn focus_within_changed(
        &mut self,
        _: &mut EventContext,
        within: bool,
    ) -> Result<(), RuntimeError> {
        if within {
            let (selection, row) = &self.selection;
            selection.set_active(Some(row.clone()))?;
        }
        Ok(())
    }

    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let natural = Constraints::default();
        let control_height = cx.metric(MetricRole::ControlHeight);
        let title_height = title_height(control_height);
        let actions_width = title_actions_width(control_height);
        let mut labels = Vec::new();
        for index in 0..cx.len() {
            if let Some((port, true)) = self.port(cx.key(index)?) {
                labels.push((port, cx.measure(index, natural)?.width()));
            }
        }
        let (left, right) = self.rails(&labels);
        let mut width = 0.0_f32;
        let mut body = None;
        for index in 0..cx.len() {
            match cx.key(index)? {
                "title" => {
                    width = width.max(cx.measure(index, natural)?.width() + actions_width + 12.0)
                }
                "footer" => width = width.max(cx.measure(index, natural)?.width() + 20.0),
                "content" => {
                    width = width.max(cx.measure(index, natural)?.width() + left + right + 20.0);
                    body = Some(index);
                }
                _ => (),
            }
        }
        let content_width = width - left - right - 20.0;
        let body = body.ok_or(RuntimeError::Unmounted)?;
        let height = cx
            .measure(body, Constraints::new(Some(content_width), None)?)?
            .height()
            + 20.0;
        let mut rail_height = 0.0_f32;
        for port in &self.ports {
            let anchor = ports::socket(Size::new(width, 0.0)?, &self.ports, *port, title_height)?;
            rail_height = rail_height.max(anchor.y() - title_height + 12.0);
        }
        Ok(Size::new(
            width,
            title_height + height.max(rail_height) + FOOTER_HEIGHT,
        )?)
    }

    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let width = size.width();
        let height = size.height();
        let control_height = cx.metric(MetricRole::ControlHeight);
        let title_height = title_height(control_height);
        let actions_width = title_actions_width(control_height);
        let mut labels = Vec::new();
        for index in 0..cx.len() {
            if let Some((port, true)) = self.port(cx.measurement().key(index)?) {
                let label = cx.measure(index, Constraints::default())?;
                labels.push((port, label.width()));
            }
        }
        let (left, right) = self.rails(&labels);
        self.rails.set((left, right));
        for index in 0..cx.len() {
            let rect = match cx.measurement().key(index)? {
                "title" => {
                    let label = cx.measure(index, Constraints::default())?;
                    Rect::new(
                        12.0,
                        (title_height - label.height()) / 2.0,
                        (width - actions_width - 12.0).max(0.0),
                        label.height(),
                    )?
                }
                action @ ("info" | "options") => {
                    let mut x = width - ACTION_INSET - control_height;
                    if action == "info" {
                        x -= control_height + ACTION_GAP;
                    }
                    Rect::new(
                        x,
                        (title_height - control_height) / 2.0,
                        control_height,
                        control_height,
                    )?
                }
                "content" => Rect::new(
                    left + 10.0,
                    title_height + 10.0,
                    (width - left - right - 20.0).max(0.0),
                    (height - title_height - FOOTER_HEIGHT - 20.0).max(0.0),
                )?,
                heading @ ("rail-in" | "rail-out") => {
                    let label = cx.measure(index, Constraints::default())?;
                    let x = if heading == "rail-in" {
                        6.0
                    } else {
                        width - 6.0 - label.width()
                    };
                    Rect::new(x, title_height + 5.0, label.width(), label.height())?
                }
                "footer" => Rect::new(
                    10.0,
                    height - FOOTER_HEIGHT + 4.0,
                    (width - 20.0).max(0.0),
                    FOOTER_HEIGHT - 8.0,
                )?,
                key => {
                    let (port, label) = self.port(key).ok_or(RuntimeError::Unmounted)?;
                    let anchor = ports::socket(size, &self.ports, port, title_height)?;
                    if label {
                        let label = cx.measure(index, Constraints::default())?;
                        let x = match port.direction {
                            PortDirection::Input => anchor.x() + ports::LABEL_GAP,
                            PortDirection::Output => anchor.x() - ports::LABEL_GAP - label.width(),
                        };
                        Rect::new(
                            x,
                            anchor.y() - label.height() / 2.0,
                            label.width(),
                            label.height(),
                        )?
                    } else {
                        let reach = ports::SOCKET_RADIUS + 4.0;
                        Rect::new(
                            anchor.x() - reach,
                            anchor.y() - reach,
                            2.0 * reach,
                            2.0 * reach,
                        )?
                    }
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
        let radius = painter.metric(MetricRole::CornerRadius);
        let border_width = painter.metric(MetricRole::BorderWidth);
        let title_height = title_height(painter.metric(MetricRole::ControlHeight));
        let frame_rect = Rect::from_size(size);
        let frame_shape = Shape::rounded(Length::new(radius)?);
        let inner_radius = Length::new((radius - border_width).max(0.0))?;
        painter.draw_shape(
            frame_rect,
            frame_shape,
            ShapeStyle::fill(surface).with_border(Length::new(border_width)?, border),
        )?;
        let dark = is_dark(surface, painter.color(ColorRole::OnSurface));
        let accent = self.category.map(|category| accent(category, dark));
        let title = match accent {
            Some(accent) => chrome.mix(accent, 0.10)?,
            None => chrome,
        };
        let top_shape = Shape::RECTANGLE
            .with_corner(CornerPosition::TopLeft, Corner::round(inner_radius))
            .with_corner(CornerPosition::TopRight, Corner::round(inner_radius));
        painter.fill_shape(
            Rect::new(
                border_width,
                border_width,
                (size.width() - 2.0 * border_width).max(0.0),
                (title_height - border_width).max(0.0),
            )?,
            top_shape,
            title,
        )?;
        if let Some(accent) = accent {
            let accent_shape =
                Shape::RECTANGLE.with_corner(CornerPosition::TopLeft, Corner::round(inner_radius));
            painter.fill_shape(
                Rect::new(
                    border_width,
                    border_width,
                    ACCENT_WIDTH,
                    (title_height - border_width).max(0.0),
                )?,
                accent_shape,
                accent,
            )?;
        }
        let bottom_shape = Shape::RECTANGLE
            .with_corner(CornerPosition::BottomLeft, Corner::round(inner_radius))
            .with_corner(CornerPosition::BottomRight, Corner::round(inner_radius));
        painter.fill_shape(
            Rect::new(
                border_width,
                size.height() - FOOTER_HEIGHT,
                (size.width() - 2.0 * border_width).max(0.0),
                (FOOTER_HEIGHT - border_width).max(0.0),
            )?,
            bottom_shape,
            chrome,
        )?;
        for y in [title_height, size.height() - FOOTER_HEIGHT] {
            painter.fill_line(
                Rect::new(
                    border_width,
                    y,
                    (size.width() - 2.0 * border_width).max(0.0),
                    border_width,
                )?,
                border,
            );
        }
        let (left, right) = self.rails.get();
        for x in [left, size.width() - right - border_width] {
            if x > 0.0 && x < size.width() - border_width {
                painter.fill_line(
                    Rect::new(
                        x,
                        title_height + border_width,
                        border_width,
                        (size.height() - title_height - FOOTER_HEIGHT - border_width).max(0.0),
                    )?,
                    border,
                );
            }
        }
        for port in &self.ports {
            let center = ports::socket(size, &self.ports, *port, title_height)?;
            let r = ports::SOCKET_RADIUS;
            let color = painter.color(port.signal.role());
            if self.connected.contains(port) {
                let edge = match port.direction {
                    PortDirection::Input => 0.0,
                    PortDirection::Output => size.width(),
                };
                let thickness = port.signal.weight();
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
            // A connected socket is filled, a free one is a ring.
            let fill = if self.connected.contains(port) {
                color
            } else {
                surface
            };
            painter.draw_shape(
                Rect::new(center.x() - r, center.y() - r, 2.0 * r, 2.0 * r)?,
                Shape::rounded(Length::new(r)?),
                ShapeStyle::fill(fill).with_border(Length::new(1.75)?, color),
            )?;
            // A matrix route reads the output: a square at its center, in
            // the colour the fill leaves free.
            let key = self.keys.iter().find(|(_, p)| p == port).map(|(k, _)| k);
            if key.is_some_and(|key| self.routed_now.contains(key)) {
                let mark = if fill == color { surface } else { color };
                painter.fill_rect(
                    Rect::new(center.x() - 2.5, center.y() - 2.5, 5.0, 5.0)?,
                    mark,
                );
            }
        }
        painter.clip_children_shape(
            LayerClip::new(frame_rect, frame_shape).with_inset(Length::new(border_width)?),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::{OpaqueColor, Palette};

    #[test]
    fn category_accents_stand_out_in_both_modes() -> Result<(), Box<dyn std::error::Error>> {
        for (mode, palette) in [("dark", Palette::dark()), ("light", Palette::light())] {
            let text = palette.color(ColorRole::OnSurface);
            let dark = is_dark(palette.color(ColorRole::Surface), text);
            assert_eq!(dark, mode == "dark");
            for category in Category::ALL {
                let accent = accent(category, dark);
                for role in [ColorRole::Surface, ColorRole::SurfaceContainer] {
                    let ratio = contrast(accent, palette.color(role))?;
                    assert!(ratio >= 3.0, "{category:?} {mode} {role:?}: {ratio:.2}");
                }
                // The title stays readable on its tint.
                let tint = palette
                    .color(ColorRole::SurfaceContainer)
                    .mix(accent, 0.10)?;
                let ratio = contrast(text, tint)?;
                assert!(ratio >= 4.5, "{category:?} {mode} title: {ratio:.2}");
            }
        }
        Ok(())
    }

    fn contrast(a: Color, b: Color) -> Result<f32, Box<dyn std::error::Error>> {
        Ok(OpaqueColor::try_from(a)?.contrast_ratio(OpaqueColor::try_from(b)?))
    }
}
