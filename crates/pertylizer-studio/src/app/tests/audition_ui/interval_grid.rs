//! Exercise the actual editor after navigating, including its project writes.
mod editor_panels;
mod tracker;
use super::*;
use crate::app::{
    arrangement,
    objects::Object,
    phrase::{BAR, Bar, STEP},
    preview::Workspace,
    roll,
    workspace::{Editor, Visit},
};
use synth_project_v2::timeline::Placement;

fn open(
    lab: &mut Lab,
    workspace: Workspace,
    key: &str,
) -> Result<pert_ui::Rect, Box<dyn std::error::Error>> {
    lab.session
        .nav
        .show(&mut lab.ui, Editor::Preview(workspace), Visit::Open)?;
    Driver::new(&mut lab.ui).settle()?;
    let id = lab.ui.find_descendant(&lab.root, key)?.ok_or("grid")?;
    Ok(lab.ui.bounds(&id)?.ok_or("bounds")?)
}

#[test]
fn zoom_draw_trim_and_undo_preserve_pitch_end_and_identity() -> TestResult {
    let mut lab = Lab::mount(Song::phrase_lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("new-bar")?;
    let Some(Object::Pattern(id)) = lab.session.nav.objects.current(Workspace::Patterns)? else {
        return Err("pattern".into());
    };
    let cell = |x: f32, row: f32| {
        Point::new(
            r.x() + roll::LEFT + x * (r.width() - roll::LEFT) / 16.,
            r.y() + roll::TOP + row * (r.height() - roll::TOP) / 13.,
        )
    };
    let before = lab.revision();
    pointer(
        &mut lab.ui,
        cell(8., 3.5)?,
        PointerKind::Pinch(pert_ui::Magnification::new(2.)?),
    )?;
    assert_eq!(before, lab.revision());
    // The visible range now spans steps 4..12. Draw backwards while drifting vertically.
    Driver::new(&mut lab.ui).drag(cell(9., 3.5)?, cell(3., 4.5)?)?;
    let drawn = Bar::read(&lab.snapshot(), id)?;
    let &(note, tone) = drawn.notes.first().ok_or("missing note")?;
    assert_eq!(tone.pitch.as_u8(), 69);
    assert_eq!(tone.start.as_u64(), 5 * STEP.as_u64());
    assert_eq!(tone.length.as_u64(), 4 * STEP.as_u64());
    Driver::new(&mut lab.ui).drag(cell(2., 3.5)?.offset(2., 0.)?, cell(5., 3.5)?)?;
    let trimmed = Bar::read(&lab.snapshot(), id)?;
    let &(same, shorter) = trimmed.notes.first().ok_or("trimmed note")?;
    assert_eq!(same, note);
    assert_eq!(shorter.start.as_u64(), 6 * STEP.as_u64());
    assert_eq!(shorter.end(), tone.end());
    lab.history(pert_ui::KeyChord::primary('z'))?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, drawn.notes);
    Driver::new(&mut lab.ui).click_at(cell(6., 3.5)?)?;
    Driver::new(&mut lab.ui).key(KeyCode::Delete)?;
    assert!(Bar::read(&lab.snapshot(), id)?.notes.is_empty());
    lab.history(pert_ui::KeyChord::primary('z'))?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, drawn.notes);
    Ok(())
}

#[test]
fn timeline_pan_cancel_and_home_choose_the_displayed_bars() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let cell = |x: f32| {
        Point::new(
            r.x() + arrangement::LEFT + x * (r.width() - arrangement::LEFT) / 4.,
            r.y() + arrangement::TOP + (r.height() - arrangement::TOP) / 4.,
        )
    };
    let before = lab.revision();
    pointer(
        &mut lab.ui,
        cell(2.)?,
        PointerKind::Pinch(pert_ui::Magnification::new(2.)?),
    )?;
    for cancel in [true, false] {
        pointer(
            &mut lab.ui,
            cell(3.)?,
            PointerKind::Press(PointerButton::Middle),
        )?;
        pointer(&mut lab.ui, cell(1.)?, PointerKind::Move)?;
        if cancel {
            Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
        }
        pointer(
            &mut lab.ui,
            cell(1.)?,
            PointerKind::Release(PointerButton::Middle),
        )?;
        if cancel {
            assert_eq!(lab.revision(), before);
        }
        Driver::new(&mut lab.ui).click_at(cell(0.5)?)?;
        let snapshot = lab.snapshot();
        let Placement::Pattern(placement) = snapshot
            .document()
            .data()
            .placements
            .last()
            .ok_or("placement")?
        else {
            return Err("unexpected automation".into());
        };
        assert_eq!(
            placement.start.as_u64(),
            if cancel {
                BAR.as_u64()
            } else {
                2 * BAR.as_u64()
            }
        );
    }
    Driver::new(&mut lab.ui).key(KeyCode::Home)?;
    Driver::new(&mut lab.ui).click_at(cell(0.5)?)?;
    let snapshot = lab.snapshot();
    let placements = &snapshot.document().data().placements;
    assert_eq!(placements.len(), 3);
    assert!(
        placements
            .iter()
            .any(|clip| matches!(clip, Placement::Pattern(p) if p.start.as_u64() == 0))
    );
    Ok(())
}

#[test]
fn shift_selection_moves_and_deletes_in_one_edit() -> TestResult {
    use pert_ui::{KeyAction, KeyChord};
    let mut lab = Lab::mount(Song::phrase_lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("new-bar")?;
    let Some(Object::Pattern(id)) = lab.session.nav.objects.current(Workspace::Patterns)? else {
        return Err("pattern".into());
    };
    let cell = |x: f32, row: f32| {
        Point::new(
            r.x() + roll::LEFT + x * (r.width() - roll::LEFT) / 16.,
            r.y() + roll::TOP + row * (r.height() - roll::TOP) / 13.,
        )
    };
    let a = cell(1.5, 4.5)?;
    let b = cell(3.5, 2.5)?;
    Driver::new(&mut lab.ui).click_at(a)?;
    Driver::new(&mut lab.ui).click_at(b)?;
    let before = Bar::read(&lab.snapshot(), id)?;
    lab.ui.key_input(KeyCode::ShiftLeft, KeyAction::Press)?;
    Driver::new(&mut lab.ui).click_at(a)?;
    lab.ui.key_input(KeyCode::ShiftLeft, KeyAction::Release)?;
    Driver::new(&mut lab.ui).drag(a, cell(3.5, 5.5)?)?;
    let after = Bar::read(&lab.snapshot(), id)?;
    assert_eq!(after.notes.len(), 2);
    for ((id1, first), (id2, last)) in before.notes.iter().zip(&after.notes) {
        assert_eq!(id1, id2);
        assert_eq!(
            first.start.as_u64() + 2 * STEP.as_u64(),
            last.start.as_u64()
        );
        assert_eq!(first.pitch.as_u8(), last.pitch.as_u8() + 1);
    }
    Driver::new(&mut lab.ui).key(KeyCode::Delete)?;
    assert!(Bar::read(&lab.snapshot(), id)?.notes.is_empty());
    lab.history(KeyChord::primary('z'))?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, after.notes);
    lab.history(KeyChord::primary('z'))?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, before.notes);
    Ok(())
}
#[test]
fn overview_navigates_without_editing_and_places_beyond_first_window() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let x = r.x() + arrangement::LEFT;
    let width = r.width() - arrangement::LEFT;
    let y = r.y() + arrangement::TOP;
    let before = lab.revision();
    Driver::new(&mut lab.ui).drag(
        Point::new(x + width / 8., r.y() + 12.)?,
        Point::new(x + width / 2., r.y() + 12.)?,
    )?;
    assert_eq!(before, lab.revision());
    Driver::new(&mut lab.ui).click_at(Point::new(x + width / 8., y + 12.)?)?;
    let snapshot = lab.snapshot();
    let Some(Placement::Pattern(clip)) = snapshot.document().data().placements.first() else {
        return Err("placement".into());
    };
    assert_eq!(clip.start.as_u64(), 6 * BAR.as_u64());
    Ok(())
}

#[test]
fn clip_move_resize_repeat_and_copy_are_undoable() -> TestResult {
    use pert_ui::{KeyAction, KeyChord};
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let cell = |x: f32, y: f32| {
        Point::new(
            r.x() + arrangement::LEFT + x * (r.width() - arrangement::LEFT) / 4.,
            r.y() + arrangement::TOP + y * (r.height() - arrangement::TOP) / 2.,
        )
    };
    let first = |lab: &Lab| {
        lab.snapshot()
            .document()
            .data()
            .placements
            .iter()
            .find_map(|p| match p {
                Placement::Pattern(p) => Some(p.clone()),
                _ => None,
            })
            .unwrap()
    };
    Driver::new(&mut lab.ui).click_at(cell(0.5, 0.5)?)?;
    let old = first(&lab);
    Driver::new(&mut lab.ui).drag(cell(0.5, 0.5)?, cell(1.5, 1.5)?)?;
    let moved = first(&lab);
    assert_eq!(moved.id, old.id);
    assert_ne!(moved.track, old.track);
    assert_eq!(moved.start.as_u64(), BAR.as_u64());
    Driver::new(&mut lab.ui).drag(cell(2., 1.5)?.offset(-2., 0.)?, cell(2.8, 1.5)?)?;
    assert_eq!(
        first(&lab).length_override.map(|n| n.as_u64()),
        Some(2 * BAR.as_u64())
    );
    lab.click("clip-repeat")?;
    assert_eq!(
        first(&lab).loop_mode,
        synth_project_v2::timeline::LoopMode::Repeat
    );
    lab.ui.key_input(KeyCode::ControlLeft, KeyAction::Press)?;
    lab.ui.key_input(KeyCode::ShiftLeft, KeyAction::Press)?;
    Driver::new(&mut lab.ui).drag(cell(1.5, 1.5)?, cell(0.5, 0.5)?)?;
    lab.ui.key_input(KeyCode::ShiftLeft, KeyAction::Release)?;
    lab.ui.key_input(KeyCode::ControlLeft, KeyAction::Release)?;
    assert_eq!(lab.snapshot().document().data().placements.len(), 2);
    assert_eq!(lab.snapshot().document().data().patterns.len(), 3);
    let after = lab.snapshot();
    let copy = after
        .document()
        .data()
        .placements
        .iter()
        .find_map(|p| match p {
            Placement::Pattern(p) if p.id != old.id => Some(p),
            _ => None,
        })
        .ok_or("copied clip")?;
    assert_ne!(copy.pattern, old.pattern);
    assert_eq!(lab.session.nav.objects.placement()?.get()?, Some(copy.id));
    assert_eq!(
        lab.session.nav.objects.pattern()?.get()?,
        Some(copy.pattern)
    );
    lab.history(KeyChord::primary('z'))?;
    assert_eq!(lab.snapshot().document().data().patterns.len(), 2);
    for _ in 0..3 {
        lab.history(KeyChord::primary('z'))?;
    }
    assert_eq!(first(&lab), old);
    Ok(())
}

#[test]
fn poly_velocity_and_pattern_length_round_trip() -> TestResult {
    let mut lab = Lab::mount(Song::phrase_lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("new-bar")?;
    let Some(Object::Pattern(id)) = lab.session.nav.objects.current(Workspace::Patterns)? else {
        return Err("pattern".into());
    };
    lab.click("note-editor-extend")?;
    let x = r.x() + roll::LEFT + (r.width() - roll::LEFT) * 1.5 / 16.;
    let point = |row: f32| Point::new(x, r.y() + roll::TOP + (r.height() - roll::TOP) * row / 13.);
    Driver::new(&mut lab.ui).click_at(point(3.5)?)?;
    lab.click("note-editor-poly")?;
    let revision = lab.revision();
    Driver::new(&mut lab.ui).click_at(point(6.5)?)?;
    assert_eq!(lab.revision(), revision);
    lab.click("note-editor-poly")?;
    Driver::new(&mut lab.ui).click_at(point(6.5)?)?;
    let before = Bar::read(&lab.snapshot(), id)?;
    assert_eq!(before.notes.len(), 2);
    assert_eq!(before.length.as_u64(), 2 * BAR.as_u64());
    lab.click("note-editor-velocities")?;
    Driver::new(&mut lab.ui).drag(
        Point::new(x, r.y() + r.height() - 48.)?,
        Point::new(x, r.y() + r.height() - 27.)?,
    )?;
    let after = Bar::read(&lab.snapshot(), id)?;
    assert_eq!(
        after
            .notes
            .iter()
            .filter(|(_, n)| n.velocity.as_unit().as_normalized().as_f32() == 0.5)
            .count(),
        1
    );
    lab.history(pert_ui::KeyChord::primary('z'))?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, before.notes);
    Ok(())
}

#[test]
fn rulers_seek_playback_without_project_edits() -> TestResult {
    let mut lab = Lab::mount(Song::phrase_lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("new-bar")?;
    Driver::new(&mut lab.ui).click_at(Point::new(
        r.x() + roll::LEFT + 8.,
        r.y() + roll::TOP + 12.,
    )?)?;
    let rev = lab.revision();
    lab.click("loop-bar")?;
    lab.wait("Rendering Pattern")?;
    let position = lab.session.audition.loop_position();
    Driver::new(&mut lab.ui).click_at(Point::new(
        r.x() + roll::LEFT + (r.width() - roll::LEFT) * 0.75,
        r.y() + crate::components::interval::MAP_HEIGHT + 5.,
    )?)?;
    let until = Instant::now() + Duration::from_secs(1);
    while !position.get()?.is_some_and(|(_, at)| at.as_u64() >= 2800) {
        assert!(Instant::now() < until, "pattern seek");
        Driver::new(&mut lab.ui).settle()?;
        std::thread::sleep(Duration::from_millis(5));
    }
    lab.click("stop-bar")?;
    assert_eq!(position.get()?, None);
    assert_eq!(lab.revision(), rev);
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let x = r.x() + arrangement::LEFT;
    let width = (r.width() - arrangement::LEFT) / 4.;
    Driver::new(&mut lab.ui)
        .click_at(Point::new(x + width * 0.5, r.y() + arrangement::TOP + 15.)?)?;
    let first = lab.session.nav.objects.current(Workspace::Arrangement)?;
    lab.click("cycle-pattern")?;
    Driver::new(&mut lab.ui)
        .click_at(Point::new(x + width * 2.5, r.y() + arrangement::TOP + 15.)?)?;
    let last = lab.session.nav.objects.current(Workspace::Arrangement)?;
    assert_ne!(first, last);
    let rev = lab.revision();
    lab.click("follow-clips")?;
    lab.click("play")?;
    lab.wait("Playing arrangement")?;
    let until = Instant::now() + Duration::from_secs(1);
    while lab.session.nav.objects.current(Workspace::Arrangement)? != first {
        assert!(Instant::now() < until, "follow first clip");
        Driver::new(&mut lab.ui).settle()?;
        std::thread::sleep(Duration::from_millis(5));
    }
    Driver::new(&mut lab.ui).click_at(Point::new(
        x + width * 2.1,
        r.y() + crate::components::interval::MAP_HEIGHT + 5.,
    )?)?;
    let until = Instant::now() + Duration::from_secs(1);
    while !lab
        .session
        .audition
        .position()
        .get()?
        .is_some_and(|at| at.as_u64() >= 2 * BAR.as_u64())
    {
        assert!(Instant::now() < until, "arrangement seek");
        Driver::new(&mut lab.ui).settle()?;
        std::thread::sleep(Duration::from_millis(5));
    }
    Driver::new(&mut lab.ui).settle()?;
    assert_eq!(
        lab.session.nav.objects.current(Workspace::Arrangement)?,
        last
    );
    lab.session.audition.stop()?;
    assert_eq!(lab.revision(), rev);
    Ok(())
}

#[test]
fn note_properties_drag_in_both_editors() -> TestResult {
    for (workspace, key) in [
        (Workspace::Patterns, "note-editor"),
        (Workspace::Arrangement, "embedded-roll"),
    ] {
        let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
        let r = open(&mut lab, workspace, key)?;
        Driver::new(&mut lab.ui).click_at(Point::new(
            r.x() + roll::LEFT + (r.width() - roll::LEFT) * 0.5 / 16.,
            r.y() + roll::TOP + (r.height() - roll::TOP) * 12.5 / 13.,
        )?)?;
        lab.click(&format!("{key}-inspect"))?;
        let id = lab
            .ui
            .find_descendant(&lab.root, &format!("{key}-note-pitch"))?
            .ok_or("note fields")?;
        let bounds = lab.ui.bounds(&id)?.ok_or("field bounds")?;
        let start = Point::new(
            bounds.x() + bounds.width() - 12.,
            bounds.y() + bounds.height() / 2.,
        )?;
        let before = lab.snapshot();
        Driver::new(&mut lab.ui).drag(start, start.offset(24., 0.)?)?;
        let changed = lab.snapshot();
        assert_ne!(before.revision(), changed.revision());
        lab.history(pert_ui::KeyChord::primary('z'))?;
        assert_eq!(before.document(), lab.snapshot().document());
    }
    Ok(())
}

#[test]
fn track_header_changes_only_its_mix() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let before = lab.snapshot();
    let top = r.y() + arrangement::TOP;
    Driver::new(&mut lab.ui).click_at(Point::new(r.x() + arrangement::LEFT - 18., top + 10.)?)?;
    Driver::new(&mut lab.ui).click_at(Point::new(
        r.x() + 40.,
        top + (r.height() - arrangement::TOP) / 2. - 9.,
    )?)?;
    let after = lab.snapshot();
    let mut expected = before.document().candidate();
    let synth_project_v2::document::Track::Instrument(first) = &mut expected.tracks[0] else {
        return Err("track".into());
    };
    first.mix.mute = !first.mix.mute;
    let synth_project_v2::document::Track::Instrument(changed) = &after.document().data().tracks[0]
    else {
        return Err("track".into());
    };
    assert_ne!(changed.mix.volume, first.mix.volume);
    first.mix.volume = changed.mix.volume;
    assert_eq!(after.document().data(), &expected);
    Ok(())
}

#[test]
fn pattern_map_keeps_grab_offset_restores_on_escape_and_fits() -> TestResult {
    let mut lab = Lab::mount(Song::phrase_lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("new-bar")?;
    lab.click("note-editor-extend")?;
    let Some(Object::Pattern(id)) = lab.session.nav.objects.current(Workspace::Patterns)? else {
        return Err("pattern".into());
    };
    let x = r.x() + roll::LEFT;
    let width = r.width() - roll::LEFT;
    let at = |f: f32| Point::new(x + width * f, r.y() + 14.);
    let body = |f: f32| Point::new(x + width * f, r.y() + roll::TOP + 10.);
    let before = lab.revision();
    let button = PointerButton::Primary;
    pointer(&mut lab.ui, at(0.125)?, PointerKind::Press(button))?;
    pointer(&mut lab.ui, at(0.5)?, PointerKind::Move)?;
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    pointer(&mut lab.ui, at(0.5)?, PointerKind::Release(button))?;
    assert_eq!(lab.revision(), before);
    Driver::new(&mut lab.ui).click_at(body(0.03)?)?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes[0].1.start.as_u64(), 0);
    Driver::new(&mut lab.ui).drag(at(0.125)?, at(0.375)?)?;
    Driver::new(&mut lab.ui).click_at(body(0.03)?)?;
    assert_eq!(
        Bar::read(&lab.snapshot(), id)?.notes[1].1.start.as_u64(),
        8 * STEP.as_u64()
    );
    Driver::new(&mut lab.ui).click_at(at(0.95)?)?;
    Driver::new(&mut lab.ui).click_at(body(0.03)?)?;
    assert_eq!(
        Bar::read(&lab.snapshot(), id)?.notes[2].1.start.as_u64(),
        BAR.as_u64()
    );
    Driver::new(&mut lab.ui).click_at(Point::new(r.x() + 14., r.y() + roll::TOP - 10.)?)?;
    Driver::new(&mut lab.ui).click_at(body(0.98)?)?;
    assert_eq!(
        Bar::read(&lab.snapshot(), id)?.notes[3].1.start.as_u64(),
        31 * STEP.as_u64()
    );
    Ok(())
}

#[test]
fn live_readout_moves_with_drag_and_disappears_on_escape() -> TestResult {
    fn bubble(
        lab: &mut Lab,
        key: &str,
    ) -> Result<Option<pert_ui::Rect>, Box<dyn std::error::Error>> {
        let grid = lab.ui.find_descendant(&lab.root, key)?.ok_or("grid")?;
        let tip = lab
            .ui
            .find_descendant(&grid, "drag-tip")?
            .ok_or("drag tooltip")?;
        if !crate::app::tests::ui_pilot::inspect(&lab.ui, &tip)?.visible {
            return Ok(None);
        }
        Ok(lab.ui.bounds(&tip)?)
    }
    for (workspace, key, left, top) in [
        (Workspace::Patterns, "note-editor", roll::LEFT, roll::TOP),
        (
            Workspace::Arrangement,
            "timeline",
            arrangement::LEFT,
            arrangement::TOP,
        ),
    ] {
        let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
        let r = open(&mut lab, workspace, key)?;
        let at = |f: f32| Point::new(r.x() + left + (r.width() - left) * f, r.y() + top + 12.);
        if workspace == Workspace::Arrangement {
            Driver::new(&mut lab.ui).click_at(at(0.12)?)?;
        }
        let before = lab.revision();
        assert_eq!(bubble(&mut lab, key)?, None);
        pointer(
            &mut lab.ui,
            at(0.12)?,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut lab.ui, at(0.35)?, PointerKind::Move)?;
        let first = bubble(&mut lab, key)?.ok_or("missing readout")?;
        pointer(&mut lab.ui, at(0.99)?, PointerKind::Move)?;
        let last = bubble(&mut lab, key)?.ok_or("missing readout at edge")?;
        assert_ne!(first.x(), last.x());
        Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
        assert_eq!(bubble(&mut lab, key)?, None);
        assert_eq!(before, lab.revision());

        pointer(
            &mut lab.ui,
            at(0.12)?,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut lab.ui, at(0.35)?, PointerKind::Move)?;
        assert!(bubble(&mut lab, key)?.is_some());
        lab.set(
            synth_project_v2::authoring::operations::InstrumentProperty::Transpose(
                synth_project_v2::values::Transpose::try_from(synth_core_v2::Semitones::new(1.)?)?,
            ),
        )?;
        let changed = lab.revision();
        assert_ne!(before, changed);
        assert_eq!(bubble(&mut lab, key)?, None);
        pointer(&mut lab.ui, at(0.45)?, PointerKind::Move)?;
        pointer(
            &mut lab.ui,
            at(0.45)?,
            PointerKind::Release(PointerButton::Primary),
        )?;
        assert_eq!(bubble(&mut lab, key)?, None);
        assert_eq!(changed, lab.revision());
    }
    Ok(())
}

#[test]
fn piano_corner_map_navigates_time_and_pitch_without_editing() -> TestResult {
    let mut lab = Lab::mount(crate::app::tracker_lab().map_err(app_error)?)?;
    open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("note-editor-extend")?;
    lab.click("note-editor-wide")?;
    let pattern = lab.session.nav.objects.pattern()?.get()?.ok_or("pattern")?;
    let node = lab
        .ui
        .find_descendant(&lab.root, "note-editor")?
        .ok_or("editor")?;
    let rect = lab.ui.bounds(&node)?.ok_or("bounds")?;
    let right = rect.x() + rect.width() - 8.;
    let bottom = rect.y() + rect.height() - 8.;
    let before = lab.revision();
    let corner = Point::new(right - 3., bottom - 3.)?;
    Driver::new(&mut lab.ui).click_at(corner)?;
    assert_eq!(before, lab.revision());
    let cell = Point::new(rect.x() + roll::LEFT + 6., rect.y() + roll::TOP + 6.)?;
    Driver::new(&mut lab.ui).click_at(cell)?;
    let bar = Bar::grid(&lab.snapshot(), pattern)?;
    let (_, low) = bar.notes.last().ok_or("low note")?;
    assert_eq!(low.start.as_u64(), BAR.as_u64());
    assert!(low.pitch.as_u8() < 32);
    let after = lab.revision();
    pointer(
        &mut lab.ui,
        corner,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(
        &mut lab.ui,
        Point::new(right - 230., bottom - 155.)?,
        PointerKind::Move,
    )?;
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    pointer(
        &mut lab.ui,
        corner,
        PointerKind::Release(PointerButton::Primary),
    )?;
    Driver::new(&mut lab.ui).drag(corner, Point::new(right - 230., bottom - 155.)?)?;
    assert_eq!(lab.revision(), after);
    Driver::new(&mut lab.ui).click_at(cell)?;
    let bar = Bar::grid(&lab.snapshot(), pattern)?;
    let (_, high) = bar.notes.first().ok_or("high note")?;
    assert_eq!(high.start.as_u64(), 0);
    assert_eq!(high.pitch.as_u8(), 127);
    Ok(())
}
