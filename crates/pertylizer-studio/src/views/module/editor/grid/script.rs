//! Compile the saved note source with the same portable compiler used for playback.
use super::*;

use std::{cell::RefCell, collections::BTreeMap};
use synth_project_v2::identity::NodeId;

/// A card and its Inspector share one buffer even across canvas remounts.
#[derive(Default)]
pub(crate) struct NoteDrafts(RefCell<BTreeMap<NodeId, Buffer>>);

#[derive(Clone)]
struct Buffer {
    text: Signal<String>,
    base: Signal<String>,
    saved: Signal<String>,
}

pub(super) fn editor(
    ui: &impl pert_ui::StateOwner,
    source: &str,
    target: &Target,
) -> Result<Element, Error> {
    let buffer = {
        let owner = target.owner.borrow();
        let mut drafts = owner.note_drafts.0.borrow_mut();
        let new = || Buffer {
            text: ui.signal(source.to_owned()),
            base: ui.signal(source.to_owned()),
            saved: ui.signal(source.to_owned()),
        };
        let entry = drafts.entry(target.node).or_insert_with(new);
        let saved = entry.saved.get()?;
        if saved != source {
            let text = entry.text.get()?;
            if text == saved || text == source {
                *entry = new();
            } else {
                // Preserve both the draft and its original conflict check.
                entry.saved = ui.signal(source.to_owned());
            }
        }
        entry.clone()
    };
    let changes = ReadSignal::combine(
        (&buffer.text.read_only(), &buffer.saved.read_only()),
        |(text, saved)| text != saved,
    )?;
    let at = target.clone();
    let pending = buffer.clone();
    let apply = Button::new("Apply", move |_| {
        let text = pending.text.get()?;
        let base = Value::String(pending.base.get()?).to_string();
        match Draft::new(&at, &base).publish(Value::String(text.clone()).to_string()) {
            Ok(()) => {
                pending.saved.set(text.clone())?;
                pending.base.set(text)?;
                at.status.set(String::new())
            }
            Err(error) => at.status.set(error.to_string()),
        }
    })
    .enabled(changes.clone())
    .key("apply-source");
    let at = target.clone();
    let pending = buffer.clone();
    let revert = Button::new("Reload", move |_| {
        let values = match at.owner.borrow().module_values(at.node) {
            Ok(values) => values,
            Err(error) => return at.status.set(error.to_string()),
        };
        let Some(saved) = values.get(&at.path).and_then(Value::as_str) else {
            return at.status.set("Note Script removed".into());
        };
        pending.saved.set(saved.to_owned())?;
        pending.base.set(saved.to_owned())?;
        pending.text.set(saved.to_owned())?;
        at.status.set(String::new())
    })
    .key("reload-source");
    let feedback = buffer.saved.map(|saved| diagnostics(saved))?;
    Ok(Column::new([
        TextArea::new(buffer.text).key("note-source"),
        Row::new([apply, revert]).gap(4).key("source-actions"),
        Label::new(ReadSignal::combine(
            (&changes, &feedback),
            |(dirty, feedback)| {
                if *dirty {
                    "Unapplied changes".to_owned()
                } else {
                    feedback.clone()
                }
            },
        )?)
        .key("note-diagnostics"),
    ])
    .gap(2)
    .key("note-script"))
}

fn diagnostics(source: &str) -> String {
    match synth_script_v2::compile_note_portable(source) {
        Err(error) => error.to_string(),
        Ok((program, messages)) => {
            if let Some(d) = messages
                .iter()
                .find(|d| d.is_error())
                .or_else(|| messages.first())
            {
                let pos = synth_script_v2::span::LineCol::resolve(source, d.span.start);
                format!("{:?} {}:{} · {}", d.severity, pos.line, pos.col, d.message)
            } else if program.is_some() {
                "Saved source compiled".into()
            } else {
                "No note program".into()
            }
        }
    }
}

#[test]
fn portable_note_diagnostics_locate_errors() {
    assert_eq!(
        diagnostics("out.pitch = note_pitch"),
        "Saved source compiled"
    );
    assert!(diagnostics("out.pitch = note_pitch\nout.vel = unknown_input").contains("Error 2:"));
}
