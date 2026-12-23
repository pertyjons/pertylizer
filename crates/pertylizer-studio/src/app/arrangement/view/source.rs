//! The source pattern and the selected clip's values.
use super::*;

pub(super) fn controls(
    session: &Session,
    shared: &Shared,
    source: &ReadSignal<Option<PatternId>>,
    inspector: &roll::inspector::Inspector,
) -> Result<Element, RuntimeError> {
    let nav = &session.nav;
    let caption = source.map(|id| {
        id.map_or_else(
            || "Create a bar in Patterns".into(),
            |id| format!("Source P{}", id.as_u64()),
        )
    })?;
    let cycle = next_pattern(session, shared, inspector);
    let mut controls = vec![
        Label::new(caption).key("roll-title"),
        cycle,
        pert_ui::Toggle::new(shared.copy.clone(), "Independent copy").key("independent"),
    ];
    for (action, title) in [
        ("repeat", "Clip / Repeat"),
        ("natural", "Natural length"),
        ("down", "Pitch −"),
        ("up", "Pitch +"),
        ("softer", "Gain −"),
        ("louder", "Gain +"),
    ] {
        let selected = nav.objects.placement()?;
        let feedback = shared.message.clone();
        let owner = session.owner.clone();
        controls.push(
            Button::new(title, move |_| {
                let Some(id) = selected.get()? else {
                    return feedback.set("Select a clip first".into());
                };
                feedback.set(
                    drag::adjust(&owner, id, action)
                        .err()
                        .map_or_else(String::new, |e| e.to_string()),
                )
            })
            .key(format!("clip-{action}")),
        );
    }
    Ok(roll::panels::toolbar(
        Row::new(controls).key("source-tools"),
        "source-actions",
    ))
}

fn next_pattern(
    session: &Session,
    shared: &Shared,
    inspector: &roll::inspector::Inspector,
) -> Element {
    let owner = session.owner.clone();
    let browser = session.nav.objects.clone();
    let feedback = shared.message.clone();
    let next_inspector = inspector.clone();
    Button::new("Next pattern", move |_| {
        let snapshot = owner.borrow().core.snapshot();
        let patterns = &snapshot.document().data().patterns;
        let current = browser.current(Workspace::Patterns)?;
        let next = patterns
            .iter()
            .position(|p| Some(Object::Pattern(p.id)) == current)
            .and_then(|i| patterns.get(i + 1))
            .or_else(|| patterns.first());
        let Some(next) = next else {
            return feedback.set("Create a bar in Patterns".into());
        };
        if browser.select(Object::Pattern(next.id))?.is_none() {
            return feedback.set("Source pattern removed".into());
        }
        next_inspector.pattern(next.id)?;
        feedback.set(String::new())
    })
    .key("cycle-pattern")
}
