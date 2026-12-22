use super::*;

#[test]
fn refused_key_range_restores_the_slider_without_another_edit() -> Result<(), Error> {
    use pert_ui::{Viewport, testing::Driver};
    let mut ui = crate::test_runtime();
    ui.set_viewport(Viewport::new(360., 80., 1.)?)?;
    let held = KeyRange::new(key(48)?, key(72)?)?;
    let range = super::super::key_range::interval(held)?;
    let pair = ui.signal(range);
    let attempts = Rc::new(std::cell::Cell::new(0));
    let count = attempts.clone();
    let slider =
        super::super::key_range::slider(&ui, pair.clone(), Formats::new().key, move |proposed| {
            assert_ne!(proposed, held);
            count.set(count.get() + 1);
            Ok(Some(held))
        })?;
    let id = ui.mount_tree(slider)?;
    Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
    ui.focus(&id)?;
    Driver::new(&mut ui)
        .key(KeyCode::ArrowRight)
        .map_err(|e| e.to_string())?;
    assert_eq!(pair.get()?, range);
    assert_eq!(attempts.get(), 1);
    Ok(())
}

#[test]
fn shown_numbers_are_short_and_tags_are_clean() {
    assert_eq!(decimals(-0.001), "0");
    assert_eq!(decimals(100.0), "100");
    assert_eq!(decimals(12.5), "12.5");
    assert_eq!(tags(" bass, , warm "), ["bass", "warm"]);
}
