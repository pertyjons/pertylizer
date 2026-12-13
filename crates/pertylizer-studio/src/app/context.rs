//! Document-local audition follows explicit instrument choices, independent of editor focus.
use pert_ui::prelude::*;
use std::{collections::BTreeMap, rc::Rc};
use synth_project_v2::identity::InstrumentId;

#[derive(Clone)]
pub(super) struct Instruments {
    names: Rc<BTreeMap<InstrumentId, String>>,
    following: Signal<Option<InstrumentId>>,
    pinned: Signal<Option<InstrumentId>>,
}

impl Instruments {
    pub(super) fn new(
        ui: &Runtime,
        names: BTreeMap<InstrumentId, String>,
        initial: Option<InstrumentId>,
    ) -> Self {
        Self {
            following: ui.signal(initial.filter(|id| names.contains_key(id))),
            pinned: ui.signal(None),
            names: Rc::new(names),
        }
    }

    pub(super) fn key(id: InstrumentId) -> String {
        format!("instrument-{}", id.as_u64())
    }

    pub(super) fn resolve(&self, key: Option<&str>) -> Option<InstrumentId> {
        let id = key?.strip_prefix("instrument-")?.parse().ok()?;
        self.names.contains_key(&id).then_some(id)
    }

    pub(super) fn name(&self, id: InstrumentId) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    pub(super) fn choose(&self, key: Option<&str>) -> Result<(), RuntimeError> {
        if let Some(id) = self.resolve(key) {
            self.following.set(Some(id))?;
        }
        Ok(())
    }

    pub(super) fn toggle_pin(&self) -> Result<(), RuntimeError> {
        let next = if self.pinned.get()?.is_some() {
            None
        } else {
            self.following.get()?
        };
        self.pinned.set(next)
    }

    pub(super) fn pin(&self) -> ReadSignal<Option<InstrumentId>> {
        self.pinned.read_only()
    }

    pub(super) fn target(&self) -> Result<ReadSignal<Option<InstrumentId>>, RuntimeError> {
        ReadSignal::combine((&self.following, &self.pinned), |(choice, pin)| {
            pin.or(*choice)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_uses_ids_and_unpin_resumes_the_last_eligible_choice()
    -> Result<(), Box<dyn std::error::Error>> {
        let ui = Runtime::new();
        let a = InstrumentId::try_from(23)?;
        let b = InstrumentId::try_from(25)?;
        let context = Instruments::new(
            &ui,
            [(a, "Bass".into()), (b, "Bass".into())].into(),
            Some(a),
        );
        let target = context.target()?;
        context.toggle_pin()?;
        context.choose(Some(&Instruments::key(b)))?;
        assert_eq!(target.get()?, Some(a));
        for key in [
            None,
            Some("category-1"),
            Some("instrument-99"),
            Some("instrument-023"),
        ] {
            context.choose(key)?;
            assert_eq!(context.resolve(key), None);
        }
        context.toggle_pin()?;
        assert_eq!(target.get()?, Some(b));
        let empty = Instruments::new(&ui, BTreeMap::new(), Some(a));
        empty.toggle_pin()?;
        assert_eq!(empty.target()?.get()?, None);
        Ok(())
    }
}
