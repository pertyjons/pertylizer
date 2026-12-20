//! Bridge the slider's single interval publication to one instrument edit.
use super::bindings::Setting;
use crate::document::app_error;
use pert_ui::{NumberFormat, StateOwner, component::*, prelude::*};
use pert_ui_extras::{RangeSlider, SliderRange};
use synth_project_v2::sampling::KeyRange;

pub(super) fn interval(keys: KeyRange) -> Result<SliderRange, RuntimeError> {
    Ok(SliderRange::stepped(
        0,
        127,
        i32::from(keys.low().as_u8()),
        i32::from(keys.high().as_u8()),
        std::num::NonZeroU32::MIN,
    )?)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "The private slider scale contains only whole MIDI notes 0 through 127"
)]
fn endpoints(pair: SliderRange) -> (i64, i64) {
    (pair.start() as i64, pair.end() as i64)
}

pub(super) fn slider(
    ui: &impl StateOwner,
    held: Setting<KeyRange>,
    pair: Signal<SliderRange>,
    format: NumberFormat<i64>,
) -> Result<Element, crate::document::Error> {
    let control = RangeSlider::new(ui, pair.clone(), "Key range")?.format(move |value| {
        let (low, high) = endpoints(*value);
        format!(
            "{} – {}",
            format.display_text(low),
            format.display_text(high)
        )
    });
    Ok(Element::new(
        "key-range",
        Keys {
            held,
            pair,
            children: vec![control.key("value")],
        },
    ))
}

struct Keys {
    held: Setting<KeyRange>,
    pair: Signal<SliderRange>,
    children: Vec<Element>,
}

impl Component for Keys {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }
    fn measure(&self, cx: &MeasureContext<'_>, space: Constraints) -> Result<Size, RuntimeError> {
        cx.measure(0, space)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        cx.place(0, Rect::from_size(size))
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        if cx.read(&self.pair.read_only())? != interval(cx.read(&self.held.value.read_only())?)? {
            cx.notifier().request();
        }
        Ok(())
    }
    fn deliver_notifications(&mut self, _: &mut EventContext) -> Result<(), RuntimeError> {
        let pair = self.pair.get()?;
        if pair != interval(self.held.value.get()?)? {
            let (low, high) = endpoints(pair);
            let keys = KeyRange::new(
                super::instrument::key(low).map_err(app_error)?,
                super::instrument::key(high).map_err(app_error)?,
            )
            .map_err(pert_ui::ApplicationError::new)?;
            self.held.save(keys)?;
            self.pair.set(interval(self.held.value.get()?)?)?;
        }
        Ok(())
    }
}
