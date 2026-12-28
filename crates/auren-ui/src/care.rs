//! Closing and unloading pages, and quitting. Tabs can be reopened, but not what was typed into them, so that is
//! looked for first. Pages with nothing typed go without a question.

use std::collections::HashSet;
use std::time::Duration;

use auren_core::{Browser, Load, TabId};
use rune::Tx;

use crate::closing::After;
use crate::command::Command;
use crate::worksets::Undo;
use crate::{Rest, Shell};

/// The longest that pages are waited for. One that does not answer may hold something.
const PATIENCE: f64 = 0.3;

#[derive(Default)]
pub struct Care {
    /// What waits for the answers, whose, and until when.
    waiting: Option<(Command, f64)>,
    asked: HashSet<TabId>,
    /// What the sidebar does once the tab that waits is closed.
    pub after: Option<After>,
    /// How many tabs would close, and how many of them may hold something typed.
    pub going: usize,
    pub typed: usize,
}

impl Care {
    pub fn waits(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn hear(&mut self, id: TabId, edited: bool) {
        self.typed += usize::from(self.asked.remove(&id) && edited);
    }
}

impl Shell {
    /// Whether the command has to wait until pages have said if something typed would be lost.
    pub(crate) fn looks_first(&mut self, command: &Command, tx: &mut Tx) -> bool {
        // What still waits goes on doing so if this has nothing to wait for.
        if !self.care.waits() {
            self.care = Care::default();
        }
        let going = self.going(command);
        let page = |id: &TabId| self.pages.get(id).map(|page| page.rest);
        let resting = going.iter().filter(|id| matches!(page(id), Some(Rest::Paused { edited: true }))).count();
        // Nothing is left of a page that crashed or never came.
        let failed = |id: &TabId| self.browser.tab(*id).is_some_and(|tab| matches!(tab.load, Load::Failed(_)));
        let running = |id: &TabId| matches!(page(id), Some(Rest::Running | Rest::Asked)) && !failed(id);
        let asked: HashSet<TabId> = going.iter().copied().filter(running).collect();
        if resting == 0 && asked.is_empty() {
            return false;
        }
        for id in asked.iter().copied() {
            self.with_engine(|engine| engine.ask_edited(id));
        }
        let waiting = Some((command.clone(), tx.clock() + PATIENCE));
        self.care = Care { waiting, asked, after: None, going: going.len(), typed: resting };
        tx.wake_after(Duration::from_secs_f64(PATIENCE));
        true
    }

    /// The tabs whose pages a command closes.
    fn going(&self, command: &Command) -> Vec<TabId> {
        let ids = |b: &Browser| b.all_tabs().map(|tab| tab.id()).collect::<Vec<_>>();
        let mut after = self.browser.clone();
        match command {
            Command::CloseTab(id) | Command::PutAway(id) => return vec![*id],
            // The page in view stays, whatever was typed into it.
            Command::Unload(id) => return if self.shown().contains(id) { Vec::new() } else { vec![*id] },
            Command::ClosePeek => return self.peeking().into_iter().collect(),
            Command::Quit if self.is_leaving() => return Vec::new(),
            Command::Quit => return self.pages.keys().copied().collect(),
            Command::CloseChosen => return self.chosen.iter().copied().collect(),
            Command::CloseDuplicates => return self.browser.duplicates(),
            Command::TidyUp(plan) => return plan.close.clone(),
            // Tabs that go as if they had never been opened cannot be reopened either.
            Command::Undo => {
                let opened: Vec<TabId> = match &self.undo {
                    Some(Undo::Opened(_, opened)) => opened.added.iter().map(|(id, _)| *id).collect(),
                    Some(Undo::Arrived(id)) => vec![*id],
                    _ => Vec::new(),
                };
                return opened.into_iter().filter(|id| after.tab(*id).is_some()).collect();
            }
            Command::CloseOthers(id) => after.close_others(*id).ok(),
            Command::CloseAfter(id) => after.close_after(*id).ok(),
            Command::CloseGroup(id) => after.close_group(*id).ok().map(drop),
            Command::DeleteWorkspace(id) => after.delete_workspace(*id).ok().map(drop),
            _ => return Vec::new(),
        };
        let left: HashSet<TabId> = ids(&after).into_iter().collect();
        ids(&self.browser).into_iter().filter(|id| !left.contains(id)).collect()
    }
}

/// Goes on once every page has answered, or has had its time.
pub fn step(s: &mut Shell, now: f64, tx: &mut Tx) -> bool {
    let ready = |until: f64| s.care.asked.is_empty() || now >= until;
    let Some((command, _)) = s.care.waiting.take_if(|(_, until)| ready(*until)) else { return false };
    s.care.typed += std::mem::take(&mut s.care.asked).len();
    if s.care.typed > 0 || s.asks(&command) {
        s.ask(command, tx);
    } else {
        let after = s.care.after.take();
        s.apply(command, tx);
        if let Some(after) = after {
            after.settle(s, tx);
        }
    }
    true
}
