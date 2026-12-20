use super::*;
use pert_ui::KeyChord;

fn enter(lab: &mut Lab, key: &str, text: &str) -> TestResult {
    let id = lab
        .ui
        .find_descendant(&lab.root, key)?
        .ok_or_else(|| format!("Missing {key}"))?;
    lab.ui.reveal(&id)?;
    lab.ui.focus(&id)?;
    // These are ordinary text fields. Focusing them starts editing.
    let mut driver = Driver::new(&mut lab.ui);
    driver.settle()?;
    driver.chord(KeyChord::primary('a'), KeyCode::KeyA)?;
    driver.type_text(text)?;
    driver.key(KeyCode::Enter)?;
    driver.settle()?;
    Ok(())
}

fn tab(lab: &mut Lab, key: &str) -> TestResult {
    let tabs = lab
        .ui
        .find_descendant(&lab.root, "music-tabs")?
        .ok_or("music tabs")?;
    lab.ui.reveal_child(&tabs, key)?;
    Driver::new(&mut lab.ui).settle()?;
    Ok(())
}

fn mode(lab: &mut Lab, index: usize) -> TestResult {
    let menu = lab
        .ui
        .find_descendant(&lab.root, "inspector-mode")?
        .ok_or("mode")?;
    let mut driver = Driver::new(&mut lab.ui);
    let trigger = driver.exposed_part(&menu, "trigger")?;
    let items = driver.exposed_part(&menu, "items")?;
    driver.click(&trigger)?;
    driver.click_item(&items, index)?;
    driver.settle()?;
    Ok(())
}

#[test]
fn inspector_follows_pins_and_edits_tracks_and_clips() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let layout = "arrangement-panels";
    open(&mut lab, Workspace::Arrangement, "timeline")?;
    stripe(&mut lab, layout, "stripe-right")?;
    enter(&mut lab, "music-pattern-name", "Pulse")?;
    assert_eq!(lab.snapshot().document().data().patterns[0].name, "Pulse");
    let r = panel_bounds(&lab, layout, "timeline")?;
    let header = Point::new(r.x() + 22., r.y() + arrangement::TOP + 10.)?;
    Driver::new(&mut lab.ui).click_at(header)?;
    enter(&mut lab, "music-track-name", "Lead")?;
    tab(&mut lab, "mix")?;
    enter(&mut lab, "music-pan", "0.25")?;
    let snapshot = lab.snapshot();
    let synth_project_v2::document::Track::Instrument(t) = &snapshot.document().data().tracks[0]
    else {
        return Err("track".into());
    };
    assert_eq!(t.metadata.name, "Lead");
    assert_eq!(t.mix.pan.as_f32(), 0.25);
    mode(&mut lab, 2)?;
    Driver::new(&mut lab.ui).click_at(header.offset(arrangement::LEFT, 0.)?)?;
    Driver::new(&mut lab.ui).settle()?;
    assert!(
        lab.ui
            .find_descendant(&lab.root, "music-track-name")?
            .is_some()
    );
    mode(&mut lab, 0)?;
    let revision = lab.revision();
    enter(&mut lab, "music-clip-length", "0")?;
    assert_eq!(lab.revision(), revision);
    enter(&mut lab, "music-clip-start", "120")?;
    tab(&mut lab, "playback")?;
    enter(&mut lab, "music-gain", "0.75")?;
    let snapshot = lab.snapshot();
    let Placement::Pattern(p) = &snapshot.document().data().placements[0] else {
        return Err("clip".into());
    };
    assert_eq!(p.gain.as_gain().as_f32(), 0.75);
    assert_eq!(p.start.as_u64(), 120);
    enter(&mut lab, "music-gain", "-1")?;
    assert_eq!(lab.revision(), snapshot.revision());
    mode(&mut lab, 1)?;
    stripe(&mut lab, layout, "stripe-right")?;
    Driver::new(&mut lab.ui).click_at(header)?;
    Driver::new(&mut lab.ui).settle()?;
    reveal(&mut lab, "music-track-name")?;
    Ok(())
}

#[test]
fn inspector_preserves_advanced_notes_in_both_editors() -> TestResult {
    use synth_project_v2::notes::{GlideFrom, GlideInterpolation, NoteExpression, NoteGlide};
    for (view, layout, key) in [
        (Workspace::Patterns, "patterns-panels", "note-editor"),
        (
            Workspace::Arrangement,
            "arrangement-panels",
            "embedded-roll",
        ),
    ] {
        let mut data = arrangement::lab()
            .map_err(app_error)?
            .core
            .snapshot()
            .document()
            .candidate();
        let n = &mut data.patterns[0].notes[0];
        n.legato = true;
        n.glide = Some(NoteGlide {
            from: GlideFrom::Pitch(synth_core_v2::MidiNote::C4),
            time: synth_core_v2::Milliseconds::new(25.)?.try_into()?,
            interpolation: GlideInterpolation::Continuous,
        });
        n.expression = Some(NoteExpression {
            ghost: true,
            gate: None,
            probability: None,
            vibrato: None,
            accent: None,
        });
        let mut lab = Lab::mount(Song::of(data).map_err(app_error)?)?;
        open(&mut lab, view, key)?;
        stripe(&mut lab, layout, "stripe-right")?;
        let r = panel_bounds(&lab, layout, key)?;
        Driver::new(&mut lab.ui).click_at(Point::new(
            r.x() + roll::LEFT + (r.width() - roll::LEFT) * 0.5 / 16.,
            r.y() + roll::TOP + (r.height() - roll::TOP) * 12.5 / 13.,
        )?)?;
        Driver::new(&mut lab.ui).settle()?;
        let before = lab.snapshot();
        assert!(Bar::read(&before, before.document().data().patterns[0].id).is_err());
        let mut expected = before.document().candidate();
        enter(&mut lab, "music-note-name", "D4")?;
        expected.patterns[0].notes[0].pitch = synth_core_v2::MidiNote::new(62)?;
        assert_eq!(lab.snapshot().document().data(), &expected);
        let roll = lab.ui.find_descendant(&lab.root, key)?.ok_or("roll")?;
        lab.ui.focus(&roll)?;
        lab.history(KeyChord::primary('z'))?;
        assert_eq!(lab.snapshot().document(), before.document());
        tab(&mut lab, "expression")?;
        reveal(&mut lab, "glide")?;
        tab(&mut lab, "ornament")?;
        compact(&mut lab)?;
        reveal(&mut lab, "spacing")?;
    }
    Ok(())
}

#[test]
fn inspector_multi_edit_is_atomic_and_undoable() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let layout = "patterns-panels";
    open(&mut lab, Workspace::Patterns, "note-editor")?;
    stripe(&mut lab, layout, "stripe-right")?;
    let r = panel_bounds(&lab, layout, "note-editor")?;
    let point = |x: f32, y: f32| {
        Point::new(
            r.x() + roll::LEFT + (r.width() - roll::LEFT) * x / 16.,
            r.y() + roll::TOP + (r.height() - roll::TOP) * y / 13.,
        )
    };
    Driver::new(&mut lab.ui).click_at(point(0.5, 12.5)?)?;
    lab.ui
        .key_input(KeyCode::ShiftLeft, pert_ui::KeyAction::Press)?;
    Driver::new(&mut lab.ui).click_at(point(4.5, 8.5)?)?;
    lab.ui
        .key_input(KeyCode::ShiftLeft, pert_ui::KeyAction::Release)?;
    Driver::new(&mut lab.ui).settle()?;
    let before = lab.snapshot();
    enter(&mut lab, "music-duration", "2/1")?;
    assert_eq!(lab.revision(), before.revision());
    enter(&mut lab, "music-duration", "1/4")?;
    let mut expected = before.document().candidate();
    for note in &mut expected.patterns[0].notes[..2] {
        note.duration = Some(synth_project_v2::notes::TickSpan::new(960));
    }
    assert_eq!(lab.snapshot().document().data(), &expected);
    let roll = lab
        .ui
        .find_descendant(&lab.root, "note-editor")?
        .ok_or("roll")?;
    lab.ui.focus(&roll)?;
    lab.history(KeyChord::primary('z'))?;
    assert_eq!(lab.snapshot().document(), before.document());
    Ok(())
}

#[test]
fn independent_copy_retains_performance_details_and_undo_restores_source() -> TestResult {
    use synth_project_v2::notes::{
        Ornament, OrnamentDynamics, OrnamentHitCount, OrnamentPlacement, OrnamentSpacing, TickSpan,
    };
    let mut data = arrangement::lab()
        .map_err(app_error)?
        .core
        .snapshot()
        .document()
        .candidate();
    let n = &mut data.patterns[0].notes[0];
    n.legato = true;
    n.ornament = Some(Ornament {
        count: OrnamentHitCount::new(3),
        spacing: TickSpan::new(0),
        spacing_curve: OrnamentSpacing::Accelerate,
        dynamics: OrnamentDynamics::Crescendo,
        placement: OrnamentPlacement::OnBeat,
        pitch_offset: synth_core_v2::Semitones::new(1.)?.try_into()?,
        grace_gate: synth_project_v2::sampling::UnitValue::MAX,
    });
    let mut lab = Lab::mount(Song::of(data).map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let before = lab.snapshot();
    lab.click("independent")?;
    Driver::new(&mut lab.ui).click_at(Point::new(
        r.x() + arrangement::LEFT + 12.,
        r.y() + arrangement::TOP + 12.,
    )?)?;
    Driver::new(&mut lab.ui).settle()?;
    let after = lab.snapshot();
    let [Placement::Pattern(clip)] = after.document().data().placements.as_slice() else {
        return Err("copy".into());
    };
    let copy = after
        .document()
        .data()
        .patterns
        .iter()
        .find(|p| p.id == clip.pattern)
        .ok_or("pattern")?;
    let source = &before.document().data().patterns[0];
    assert_ne!(source.id, copy.id);
    for (old, new) in source.note_order.iter().zip(&copy.note_order) {
        let mut expected = source
            .notes
            .iter()
            .find(|n| n.id == *old)
            .ok_or("source")?
            .clone();
        assert_ne!(*old, *new);
        expected.id = *new;
        assert_eq!(copy.notes.iter().find(|n| n.id == *new), Some(&expected));
    }
    assert_eq!(source.note_order.len(), copy.note_order.len());
    lab.history(KeyChord::primary('z'))?;
    // Undo removes the copy without recycling the newly allocated identities.
    let mut restored = before.document().candidate();
    restored.allocation = after.document().data().allocation.clone();
    assert_eq!(lab.snapshot().document().data(), &restored);
    Ok(())
}

#[test]
fn auto_open_waits_for_velocity_release_and_ignores_deselection() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let layout = "patterns-panels";
    open(&mut lab, Workspace::Patterns, "note-editor")?;
    lab.click("note-editor-velocities")?;
    stripe(&mut lab, layout, "stripe-right")?;
    mode(&mut lab, 1)?;
    stripe(&mut lab, layout, "stripe-right")?;
    let r = panel_bounds(&lab, layout, "note-editor")?;
    let start = Point::new(r.x() + roll::LEFT + 6., r.y() + r.height() - 48.)?;
    let end = start.offset(0., 21.)?;
    let button = PointerButton::Primary;
    let before = lab.revision();
    pointer(&mut lab.ui, start, PointerKind::Press(button))?;
    pointer(&mut lab.ui, end, PointerKind::Move)?;
    Driver::new(&mut lab.ui).settle()?;
    assert_eq!(r, panel_bounds(&lab, layout, "note-editor")?);
    assert_eq!(before, lab.revision());
    pointer(&mut lab.ui, end, PointerKind::Release(button))?;
    Driver::new(&mut lab.ui).settle()?;
    assert_eq!(
        lab.snapshot().document().data().patterns[0].notes[0]
            .velocity
            .as_unit()
            .as_normalized()
            .as_f32(),
        0.5
    );
    reveal(&mut lab, "music-velocity")?;
    stripe(&mut lab, layout, "stripe-right")?;
    let roll = lab
        .ui
        .find_descendant(&lab.root, "note-editor")?
        .ok_or("roll")?;
    lab.ui.focus(&roll)?;
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    Driver::new(&mut lab.ui).settle()?;
    assert_eq!(r, panel_bounds(&lab, layout, "note-editor")?);
    let id = lab.snapshot().document().data().patterns[1].id;
    let key = format!("patterns-pattern-{}", id.as_u64());
    let name = panel_bounds(&lab, &key, "name")?;
    Driver::new(&mut lab.ui).click_at(name.center())?;
    Driver::new(&mut lab.ui).settle()?;
    reveal(&mut lab, "music-pattern-name")?;
    Ok(())
}

#[test]
fn independent_copy_refuses_shared_note_graph_but_link_is_available() -> TestResult {
    let mut data = arrangement::lab()
        .map_err(app_error)?
        .core
        .snapshot()
        .document()
        .candidate();
    data.patterns[0].notes[0].note_graph = Some(data.note_graphs[0].id);
    let mut lab = Lab::mount(Song::of(data).map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let at = Point::new(
        r.x() + arrangement::LEFT + 12.,
        r.y() + arrangement::TOP + 12.,
    )?;
    let before = lab.snapshot();
    lab.click("independent")?;
    Driver::new(&mut lab.ui).click_at(at)?;
    Driver::new(&mut lab.ui).settle()?;
    assert_eq!(lab.revision(), before.revision());
    let status = lab
        .ui
        .find_descendant(&lab.root, "placement-status")?
        .ok_or("message")?;
    assert!(
        Driver::new(&mut lab.ui)
            .semantics(&status)?
            .name
            .is_some_and(|s| s.contains("note graphs"))
    );
    lab.click("independent")?;
    Driver::new(&mut lab.ui).click_at(at)?;
    let after = lab.snapshot();
    let [Placement::Pattern(clip)] = after.document().data().placements.as_slice() else {
        return Err("link".into());
    };
    assert_eq!(clip.pattern, before.document().data().patterns[0].id);
    Ok(())
}

#[test]
fn inspector_cannot_move_a_clip_onto_an_existing_zero_length_start() -> TestResult {
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    let at = Point::new(
        r.x() + arrangement::LEFT + 12.,
        r.y() + arrangement::TOP + 12.,
    )?;
    Driver::new(&mut lab.ui).click_at(at)?;
    let mut data = lab.snapshot().document().candidate();
    let Placement::Pattern(p) = &mut data.placements[0] else {
        return Err("clip".into());
    };
    p.length_override = Some(synth_project_v2::notes::TickSpan::new(0));
    let mut lab = Lab::mount(Song::of(data).map_err(app_error)?)?;
    let r = open(&mut lab, Workspace::Arrangement, "timeline")?;
    Driver::new(&mut lab.ui).click_at(at.offset((r.width() - arrangement::LEFT) / 4., 0.)?)?;
    stripe(&mut lab, "arrangement-panels", "stripe-right")?;
    let before = lab.snapshot();
    assert_eq!(before.document().data().placements.len(), 2);
    enter(&mut lab, "music-clip-start", "0")?;
    assert_eq!(before.revision(), lab.revision());
    Ok(())
}
