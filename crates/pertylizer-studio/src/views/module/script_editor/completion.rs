//! Bridge between the Script draft, graph binding choices and YAMS suggestions.
use super::{Error, GraphDefinition, Offer, ScriptBindingTarget, ScriptParameterAddress, script};
use pert_ui::{DescribeContext, ReadSignal, Signal, TextArea, TextStyle, prelude::*};
use pert_ui_extras::document::{CompletionTrigger, Document, DocumentCompletion, TextDocument};
use std::{
    collections::BTreeMap,
    num::{NonZeroU8, NonZeroU32},
};
use synth_project_v2::scripts::{ScriptDefinition, ScriptDomain};
use synth_script_v2::{
    MAX_SOURCE_LEN,
    completion::{Cursor, Dialect, ModuleMember, complete},
};

/// Count *all* nodes with a given script prefix in graph order, including
/// nodes without offers, just as script::proposal does. Only menu entries
/// that can be spelled in a src binding are completion candidates.
pub(super) fn addresses(
    graph: &GraphDefinition,
    offers: &[Offer],
) -> Result<Vec<ModuleMember>, Error> {
    let mut counts = BTreeMap::new();
    let mut modules = BTreeMap::new();
    for node in &graph.nodes {
        if let Some(prefix) = script::module_name(&node.definition) {
            let count = counts.entry(prefix).or_insert(0usize);
            *count += 1;
            modules.insert(
                node.id,
                (prefix, NonZeroU32::try_from(u32::try_from(*count)?)?),
            );
        }
    }
    let mut addresses = Vec::new();
    for offer in offers {
        let (id, member) = match &offer.target {
            ScriptBindingTarget::Signal { node, port } => (node, port.as_str()),
            ScriptBindingTarget::Parameter {
                address: ScriptParameterAddress::Native { node, parameter },
                ..
            } => (node, parameter.as_str()),
            _ => continue,
        };
        // A menu target may be valid but impossible to spell in YAMS,
        // such as the "out" keyword used as a stereo module prefix.
        if let Some(&(prefix, instance)) = modules.get(id)
            && let Ok(address) = ModuleMember::new(prefix, instance, member)
        {
            addresses.push(address);
        }
    }
    Ok(addresses)
}

fn suggestions(
    doc: &TextDocument,
    at: usize,
    trigger: CompletionTrigger,
    dialect: Dialect,
    addresses: &[ModuleMember],
) -> Vec<DocumentCompletion> {
    if doc.len() > MAX_SOURCE_LEN {
        return Vec::new();
    }
    let text = doc.to_string();
    let Ok(cursor) = Cursor::new(&text, at) else {
        return Vec::new();
    };
    let result = complete(cursor, dialect, addresses);
    let range = result.replace.start as usize..result.replace.end as usize;
    // A valid value may also prefix another value, e.g. in and in_l.
    // Keep Enter available for newlines, while Ctrl+Space still lists extensions.
    if trigger == CompletionTrigger::Word
        && at == range.end
        && result
            .items
            .iter()
            .any(|item| item.arguments.is_none() && item.text == text[range.clone()])
    {
        return Vec::new();
    }
    let suffix = text[range.end..].trim_start_matches([' ', '\t']);
    result
        .items
        .into_iter()
        .filter_map(|item| {
            let mut insert = item.text;
            let label = if let Some(arguments) = item.arguments {
                format!("{insert}({arguments})")
            } else {
                insert.clone()
            };
            let mut caret = insert.len();
            if let Some(arguments) = item.arguments
                && !suffix.starts_with('(')
            {
                insert.push_str("()");
                caret += if arguments.is_empty() { 2 } else { 1 };
            }
            // An identical completion would eat Enter at the end of a statement.
            if (text[range.clone()] == insert && at == range.end)
                || text.len() - range.len() + insert.len() > MAX_SOURCE_LEN
            {
                return None;
            }
            // A YAMS byte boundary can split a grapheme (e.g. a combining
            // mark after an identifier). Omit that edit without touching the draft.
            DocumentCompletion::new(doc, range.clone(), label, &insert, caret).ok()
        })
        .take(usize::from(NonZeroU8::MAX.get()))
        .collect()
}

pub(super) struct Source {
    pub(super) heading: Signal<String>,
    pub(super) field: Element,
    pub(super) draft: ReadSignal<String>,
}

pub(super) fn source(
    cx: &DescribeContext<'_>,
    definition: &ScriptDefinition,
    graph: &GraphDefinition,
    offers: &[Offer],
    name: &str,
) -> Result<Source, Error> {
    let original = definition.source().as_str();
    let Ok(document) = TextDocument::new(original) else {
        // TextDocument rejects CRLF and some control characters. Keep the
        // existing source intact, including when only bindings are applied.
        let heading = cx.signal(format!("Source of {name} · Plain text"));
        let draft = cx.signal(original.to_owned());
        let field = TextArea::new(draft.clone())
            .style(TextStyle::Monospace)
            .key("source");
        return Ok(Source {
            heading,
            field,
            draft: draft.read_only(),
        });
    };
    let dialect = match definition.domain() {
        ScriptDomain::Control => Dialect::Control,
        ScriptDomain::AudioMono | ScriptDomain::AudioStereo => Dialect::Audio,
    };
    let addresses = addresses(graph, offers)?;
    let document = cx.signal(document);
    let draft = document.map(ToString::to_string)?;
    let title = format!("Source of {name} · Ctrl+Space for suggestions");
    let heading = cx.signal(title.clone());
    let caption = heading.clone();
    let field = document_editor(document, dialect, addresses)
        .on_selection_change(move |selection, doc, _| {
            let hint = if selection.range().is_empty() && doc.len() <= MAX_SOURCE_LEN {
                argument_hint(&doc.to_string(), selection.focus_byte(), dialect)
            } else {
                None
            };
            caption.set(hint.unwrap_or_else(|| title.clone()))
        })
        .key("source");
    Ok(Source {
        heading,
        field,
        draft,
    })
}

fn document_editor(
    document: Signal<TextDocument>,
    dialect: Dialect,
    addresses: Vec<ModuleMember>,
) -> Document {
    Document::edit(document)
        .style(TextStyle::Monospace)
        .line_numbers(true)
        .highlight_caret_line(true)
        .completion_provider(".", move |doc, at, trigger| {
            suggestions(doc, at, trigger, dialect, &addresses)
        })
        .completion_limit(NonZeroU8::MAX)
        .completion_visible_rows(NonZeroU8::new(8).unwrap_or(NonZeroU8::MIN))
}

fn argument_hint(text: &str, at: usize, dialect: Dialect) -> Option<String> {
    // A transient out-of-range caret has no argument hint.
    let cursor = Cursor::new(text, at).ok()?;
    let call = synth_script_v2::completion::signature_at(cursor, dialect)?;
    if call.arguments.is_empty() {
        return Some(format!("{}()", call.name));
    }
    Some(format!(
        "{}({}) · Argument {}",
        call.name,
        call.arguments,
        call.active.as_usize() + 1
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::{Element, KeyAction, KeyCode, Runtime, Viewport};
    use std::time::Duration;

    #[test]
    fn hints_follow_nested_arguments() {
        let text = "out = lerp(sin(1), ";
        assert_eq!(
            argument_hint(text, text.len(), Dialect::Control).as_deref(),
            Some("lerp(a, b, t) · Argument 2")
        );
        assert_eq!(
            argument_hint(text, text.find('1').unwrap(), Dialect::Control).as_deref(),
            Some("sin(x) · Argument 1")
        );
        assert!(argument_hint("# sin(", 6, Dialect::Audio).is_none());
    }

    #[test]
    fn calls_preserve_existing_arguments_and_complete_inside_words() -> Result<(), Error> {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(420., 240., 1.)?)?;
        let doc = ui.signal(TextDocument::new("")?);
        let editor = document_editor(doc.clone(), Dialect::Audio, Vec::new());
        let id = ui.mount_tree(Element::new("editor", editor))?;
        ui.flush(Duration::ZERO)?;
        ui.focus(&id)?;
        let key = |ui: &mut Runtime, key| -> Result<(), Error> {
            ui.key_input(key, KeyAction::Press)?;
            ui.key_input(key, KeyAction::Release)?;
            ui.flush(Duration::ZERO)?;
            Ok(())
        };
        ui.text_input("out = pha(1)")?;
        for _ in 0..3 {
            key(&mut ui, KeyCode::ArrowLeft)?;
        }
        ui.key_input(KeyCode::primary(), KeyAction::Press)?;
        key(&mut ui, KeyCode::Space)?;
        ui.key_input(KeyCode::primary(), KeyAction::Release)?;
        key(&mut ui, KeyCode::Enter)?;
        assert_eq!(doc.get()?.to_string(), "out = phasor(1)");
        key(&mut ui, KeyCode::End)?;
        ui.text_input(" + pha")?;
        key(&mut ui, KeyCode::Enter)?;
        ui.text_input("2")?;
        assert_eq!(doc.get()?.to_string(), "out = phasor(1) + phasor(2)");
        Ok(())
    }

    #[test]
    fn backspace_refreshes_members_only_while_open() -> Result<(), Box<dyn std::error::Error>> {
        use pert_ui::testing::Driver;
        for (dismiss, expected) in [(false, "out.left"), (true, "out.\n")] {
            let mut ui = crate::test_runtime();
            ui.set_viewport(Viewport::new(420., 160., 1.)?)?;
            let doc = ui.signal(TextDocument::new("")?);
            let editor = document_editor(doc.clone(), Dialect::Audio, Vec::new());
            let id = ui.mount_tree(Element::new("editor", editor))?;
            Driver::new(&mut ui).settle()?;
            ui.focus(&id)?;
            let mut driver = Driver::new(&mut ui);
            driver.type_text("out.r")?;
            if dismiss {
                driver.key(KeyCode::Escape)?;
            }
            driver.key(KeyCode::Backspace)?;
            driver.key(KeyCode::Enter)?;
            assert_eq!(doc.get()?.to_string(), expected);
        }
        Ok(())
    }

    #[test]
    fn short_popup_reaches_the_last_functions() -> Result<(), Box<dyn std::error::Error>> {
        use pert_ui::testing::Driver;
        for (steps, expected) in [(8, "out = slew()"), (9, "out = sah()")] {
            let mut ui = crate::test_runtime();
            ui.set_viewport(Viewport::new(420., 100., 1.)?)?;
            let doc = ui.signal(TextDocument::new("")?);
            let editor = document_editor(doc.clone(), Dialect::Audio, Vec::new())
                .completion_visible_rows(NonZeroU8::new(2).unwrap());
            let id = ui.mount_tree(Element::new("editor", editor))?;
            Driver::new(&mut ui).settle()?;
            ui.focus(&id)?;
            let mut driver = Driver::new(&mut ui);
            driver.type_text("out = s")?;
            for _ in 0..steps {
                driver.key(KeyCode::ArrowDown)?;
            }
            driver.key(KeyCode::Enter)?;
            assert_eq!(doc.get()?.to_string(), expected);
        }
        Ok(())
    }

    #[test]
    fn exact_value_does_not_intercept_enter() -> Result<(), Error> {
        for text in ["out = in_l", "out = in"] {
            let doc = TextDocument::new(text)?;
            assert!(
                suggestions(
                    &doc,
                    doc.len(),
                    CompletionTrigger::Word,
                    Dialect::Audio,
                    &[]
                )
                .is_empty()
            );
        }
        let doc = TextDocument::new("out = in")?;
        assert_eq!(
            suggestions(
                &doc,
                doc.len(),
                CompletionTrigger::Explicit,
                Dialect::Audio,
                &[]
            )
            .len(),
            2
        );
        Ok(())
    }
}
