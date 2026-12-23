//! Modules moved and cables drawn on the canvas.
use super::*;

impl Palette {
    /// Saves moved modules and connects drawn cables, on every instrument's canvas.
    pub(super) fn follow_gestures(self: &Rc<Self>) {
        for (key, instrument) in &self.instruments {
            let owner = Rc::downgrade(self);
            let instrument_key = key.clone();
            instrument.memory.on_move(move |_| {
                let owner = owner.upgrade().ok_or(RuntimeError::Unmounted)?;
                match owner.save_positions(&instrument_key) {
                    Ok(()) => Ok(()),
                    Err(error) => owner
                        .action_status
                        .set(format!("Could not save module positions. {error}")),
                }
            });
            let owner = Rc::downgrade(self);
            let instrument_key = key.clone();
            instrument.memory.on_connect(move |ui, cable| {
                let owner = owner.upgrade().ok_or(RuntimeError::Unmounted)?;
                // A cable the patch does not take is made as a matrix route.
                let routed = match (&cable, owner.instruments.get(&instrument_key)) {
                    (Ok(cable), Some(editor)) => {
                        editor.song.borrow().check_connection(cable).is_err()
                    }
                    _ => false,
                };
                let result = cable.map_err(Error::from).and_then(|cable| {
                    owner.apply_action(ui, &instrument_key, "connect", None, Some(cable))
                });
                owner.action_status.set(match result {
                    Ok(()) if routed => "Added a Mod matrix route".to_owned(),
                    Ok(()) => "Connected".to_owned(),
                    Err(e) => e.to_string(),
                })
            });
        }
    }
}
