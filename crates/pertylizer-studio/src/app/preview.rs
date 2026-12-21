//! Navigable layout examples for trying local panels alongside the global keyboard.
use pert_ui::{
    Icon, RegionLayout, ToolEdge, ToolWindow, ToolWindowLayout, component::*, prelude::*,
};

use super::workspace::Editor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Workspace {
    Arrangement,
    Patterns,
    Mixer,
    Notes,
    Modulation,
    Samples,
    Analyze,
}

impl Workspace {
    pub(super) const ALL: [Self; 7] = [
        Self::Arrangement,
        Self::Patterns,
        Self::Mixer,
        Self::Notes,
        Self::Modulation,
        Self::Samples,
        Self::Analyze,
    ];
    pub(super) fn destination(self) -> (&'static str, &'static str) {
        match self {
            Self::Arrangement => ("arrangement", "Arrangement"),
            Self::Patterns => ("piano-roll", "Patterns"),
            Self::Mixer => ("mixer", "Mixer"),
            Self::Notes => ("note-grid", "Note Grid"),
            Self::Modulation => ("mod-grid", "Mod Grid"),
            Self::Samples => ("samples", "Samples"),
            Self::Analyze => ("analyze", "Analyze"),
        }
    }

    pub(super) fn content(
        self,
        ui: &mut Runtime,
        session: &super::Session,
    ) -> Result<Element, RuntimeError> {
        let nav = &session.nav;
        let (heading, left, items, right, details, links): (_, _, _, _, _, &[Self]) = match self {
            Self::Arrangement => return super::arrangement::view(ui, session),
            Self::Patterns => return super::roll::view(ui, session),
            Self::Mixer => return super::mixer::view(session),
            Self::Notes | Self::Modulation => return nav.grids.view(ui, nav, self),
            Self::Samples => (
                "Strings   /   C4",
                "Samples",
                "Strings C4\n\nStrings G4\n\nKick",
                "Properties",
                "Root    C4\nLoop    On\n\nUsed by\nStrings",
                &[Self::Analyze],
            ),
            Self::Analyze => (
                "Strings   /   C4",
                "Reference",
                "A    Original\n\nB    Filter edit",
                "Render settings",
                "Velocity    96\nDuration    1 s\nTail    2 s",
                &[Self::Samples, Self::Mixer],
            ),
        };
        let mut buttons = vec![Label::new(format!("Preview    ·    {heading}")).key("heading")];
        for &dest in links {
            let (key, name) = dest.destination();
            buttons
                .push(Link::new(name, nav.open(Editor::Preview(dest))).key(format!("open-{key}")));
        }
        let center = match self {
            Self::Analyze => {
                let compare = ui.signal(true);
                buttons.push(
                    pert_ui::InlineToggle::new(compare.clone(), "Compare with A")
                        .glyph("A")
                        .key("compare"),
                );
                Element::new(
                    "comparison",
                    Comparison {
                        show: compare.read_only(),
                        enabled: true,
                    },
                )
            }
            _ => Element::new("example", self),
        };
        let layout = ToolWindowLayout::new(center)
            .detachable(false)
            .window(
                ToolWindow::new("browser", left, Label::new(items).key("items"))
                    .icon(Icon::Folder)
                    .extent(Length::new(190.)?)
                    .expanded(true),
            )
            .window(
                ToolWindow::new("inspector", right, Label::new(details).key("details"))
                    .icon(Icon::Tune)
                    .edge(ToolEdge::Right)
                    .extent(Length::new(208.)?)
                    .expanded(false),
            );
        let header = Row::new(buttons).key("preview-tools");
        let header = if let Some(strip) = nav.objects.strip(nav, self)? {
            Column::new([header, strip]).key("preview-header")
        } else {
            header
        };
        let view = RegionLayout::new()
            .fixed()
            .top(header)
            .center(layout.key("local-tools"));
        Ok(view.key("preview"))
    }
}

impl Component for Workspace {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(400., 280.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let size = p.size();
        if size.width() < 100. || size.height() < 90. {
            return Ok(());
        }
        match self {
            Self::Notes | Self::Modulation => Ok(()),
            Self::Samples => wave(p, false),
            Self::Arrangement | Self::Patterns | Self::Analyze | Self::Mixer => Ok(()),
        }
    }
}

struct Comparison {
    show: ReadSignal<bool>,
    enabled: bool,
}
impl Component for Comparison {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        self.enabled = cx.read(&self.show)?;
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(400., 280.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        wave(p, self.enabled)
    }
}

// Illustrative curves only. No project samples or rendered audio are read.
fn wave(p: &mut Painter, compare: bool) -> Result<(), DrawError> {
    let (w, h) = (p.size().width(), p.size().height());
    if w < 80. || h < 60. {
        return Ok(());
    }
    let line = p.color(ColorRole::Outline);
    let ink = p.color(ColorRole::OnSurface);
    let label = p.text(
        if compare {
            "Example waveform    ·    B with reference A"
        } else {
            "Example waveform"
        },
        Some(w - 20.),
        pert_ui::TextStyle::Caption,
    )?;
    label.paint(p, Point::new(10., 6.)?, ink)?;
    let center = h / 2. + 12.;
    p.fill_line(Rect::new(0., center, w, 1.)?, line);
    for reference in [true, false] {
        if reference && !compare {
            continue;
        }
        let mut points = Vec::new();
        for index in 0..=512_u16 {
            let t = f32::from(index) / 512.;
            let phase = t * std::f32::consts::TAU * 12.;
            let signal = phase.sin()
                + if reference {
                    0.45 * (phase * 3.).sin()
                } else {
                    0.
                };
            let envelope = (12. * t).min(1.) * (1. - t);
            points.push(Point::new(
                w * t,
                center + signal * envelope * (h - 35.) * 0.32,
            )?);
        }
        let color = p.color(if reference {
            ColorRole::Secondary
        } else {
            ColorRole::Primary
        });
        p.stroke_polyline(&points, StrokeStyle::new(Length::new(1.5)?), color)?;
    }
    Ok(())
}
