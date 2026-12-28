//! Quitting. Pages first say where they are scrolled to, so that each opens there again next time.

use std::collections::HashSet;
use std::time::Duration;

use auren_core::{Load, TabId};
use rune::Tx;

use crate::{Rest, Shell};

/// The longest that quitting waits for them. A page too busy to answer opens where it last rested, or at its top.
const PATIENCE: f64 = 0.3;

#[derive(Default)]
pub struct Leaving {
    until: Option<f64>,
    asked: HashSet<TabId>,
}

impl Shell {
    /// Whether Auren can quit now. If not, it does by itself in a moment, or when told to again.
    pub(crate) fn may_leave(&mut self, tx: &mut Tx) -> bool {
        if self.store.is_none() || self.leaving.until.is_some() {
            return true;
        }
        let settled = |id: &TabId| {
            let tab = self.browser.tab(*id);
            tab.is_some_and(|tab| !tab.private() && tab.location().is_web() && tab.load == Load::Idle)
        };
        // One that is paused said so as it went to rest, and one not yet put back where it was would say its top.
        let running = self.pages.iter().filter(|(_, page)| !page.fresh && !matches!(page.rest, Rest::Paused { .. }));
        self.leaving.asked = running.map(|(id, _)| *id).filter(settled).collect();
        if self.leaving.asked.is_empty() {
            return true;
        }
        for id in self.leaving.asked.clone() {
            self.with_engine(|engine| engine.ask_scroll(id));
        }
        self.leaving.until = Some(tx.clock() + PATIENCE);
        tx.wake_after(Duration::from_secs_f64(PATIENCE));
        false
    }

    /// Whether Auren is only waiting for pages to say where they are.
    pub(crate) fn is_leaving(&self) -> bool {
        self.leaving.until.is_some()
    }

    pub(crate) fn scrolled(&mut self, id: TabId, scroll: [i32; 2]) {
        self.keep_view(id, |view| view.scroll = scroll);
        self.leaving.asked.remove(&id);
    }
}

/// Quits once every page has answered, or has had its time.
pub fn step(s: &mut Shell, now: f64, tx: &mut Tx) {
    if s.leaving.until.take_if(|until| s.leaving.asked.is_empty() || now >= *until).is_some() {
        s.keep();
        tx.quit();
    }
}
