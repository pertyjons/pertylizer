//! The tools above the timeline.
use super::*;
use crate::components::interval::Geometry;
use std::{cell::Cell, rc::Rc};

pub(super) fn header(
    session: &Session,
    shared: &Shared,
    observed: Rc<Cell<Option<Geometry>>>,
) -> Result<Element, RuntimeError> {
    let nav = &session.nav;
    let mut tools = vec![
        pert_ui::Toggle::new(shared.follow.clone(), "Follow").key("follow-song"),
        pert_ui::Toggle::new(shared.patterns.clone(), "Follow clips").key("follow-clips"),
    ];
    tools.extend(scroll(shared));
    tools.extend([
        more_tracks(session, shared),
        add_track(session, shared)?,
        remove_placement(session, shared, observed),
    ]);
    for dest in [Workspace::Patterns, Workspace::Mixer] {
        let (key, title) = dest.destination();
        tools.push(Link::new(title, nav.open(Editor::Preview(dest))).key(format!("open-{key}")));
    }
    Ok(Column::new([
        roll::panels::toolbar(
            Row::new(tools).key("arrangement-tools"),
            "arrangement-actions",
        ),
        nav.objects
            .strip(nav, Workspace::Arrangement)?
            .ok_or(RuntimeError::Unmounted)?,
    ])
    .key("arrangement-header"))
}

fn scroll(shared: &Shared) -> [Element; 2] {
    [(false, "Earlier", "earlier"), (true, "Later", "later")].map(|(forward, label, key)| {
        let at = shared.start.clone();
        let tracking = shared.follow.clone();
        let feedback = shared.message.clone();
        Button::new(label, move |_| {
            tracking.set(false)?;
            let delta = if forward { 1 } else { -1 };
            at.set(at.get()?.saturating_add(delta))?;
            feedback.set(String::new())
        })
        .key(key)
    })
}

fn more_tracks(session: &Session, shared: &Shared) -> Element {
    let owner = session.owner.clone();
    let page = shared.offset.clone();
    Button::new("More tracks", move |_| {
        let next = page.get()? + usize::from(ROWS);
        page.set(
            if next < edit::tracks(&owner.borrow().core.snapshot()).count() {
                next
            } else {
                0
            },
        )
    })
    .key("more-tracks")
}

fn add_track(session: &Session, shared: &Shared) -> Result<Element, RuntimeError> {
    let owner = session.owner.clone();
    let target = session.instruments.target()?;
    let feedback = shared.message.clone();
    let page = shared.offset.clone();
    Ok(Button::new("Add track", move |_| {
        let Some(id) = target.get()? else {
            return feedback.set("Choose a keyboard instrument".into());
        };
        let snapshot = owner.borrow().core.snapshot();
        if let Err(e) = edit::add_track(&snapshot, id).and_then(|op| owner.borrow_mut().apply(op)) {
            return feedback.set(e.to_string());
        }
        let count = edit::tracks(&snapshot).count();
        page.set(count / usize::from(ROWS) * usize::from(ROWS))?;
        feedback.set(format!("Added track for instrument {}", id.as_u64()))
    })
    .key("add-track"))
}

fn remove_placement(
    session: &Session,
    shared: &Shared,
    observed: Rc<Cell<Option<Geometry>>>,
) -> Element {
    let owner = session.owner.clone();
    let browser = session.nav.objects.clone();
    let feedback = shared.message.clone();
    Button::new("Remove placement", move |_| {
        let Some(Object::Placement(id)) = browser.current(Workspace::Arrangement)? else {
            return feedback.set("Select a placement first".into());
        };
        let snapshot = owner.borrow().core.snapshot();
        let visible = edit::regular_meter(&snapshot)
            && observed.get().is_some_and(|g| shows(g, &snapshot, id));
        if !visible {
            return feedback.set("Choose a visible placement to remove".into());
        }
        let result = owner
            .borrow_mut()
            .apply(Op::Delete(DeleteEntity::Placement(id)));
        feedback.set(match result {
            Ok(()) => "Placement removed. Pattern retained".into(),
            Err(e) => e.to_string(),
        })
    })
    .key("remove-placement")
}

/// Whether some part of a placement lies inside the timeline's columns and rows.
fn shows(g: Geometry, snapshot: &ProjectSnapshot, id: PlacementId) -> bool {
    let data = snapshot.document().data();
    data.placements.iter().any(|entry| {
        let Placement::Pattern(p) = entry else {
            return false;
        };
        if p.id != id {
            return false;
        }
        let length = p
            .length_override
            .map(TickSpan::as_u64)
            .or_else(|| {
                data.patterns
                    .iter()
                    .find(|item| item.id == p.pattern)
                    .map(|p| p.length.as_u64())
            })
            .unwrap_or(0);
        g.x(bars(p.start.as_u64())) < LEFT + g.body.width()
            && g.x(bars(p.start.as_u64().saturating_add(length))) > LEFT
            && edit::tracks(snapshot).enumerate().any(|(i, t)| {
                t.id == p.track && u32::try_from(i).is_ok_and(|r| g.visible_rows().contains(&r))
            })
    })
}
