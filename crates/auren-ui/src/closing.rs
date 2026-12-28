//! What comes under the pointer when a tab is closed with it.
//!
//! The next tab moves up to where the closed one was, so several can be closed without aiming again. Where
//! something else would come there, such as the name of the next group, the room is kept until the
//! pointer leaves: a second press must not do another thing than the first.

use auren_core::{GroupId, Row, TabId, Workspace, WorkspaceId};
use rune::{Tx, WakeKey};

use crate::command::Command;
use crate::wing::Contact;
use crate::{Shell, sidebar};

/// A line of the sidebar's list, whatever its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Group(GroupId),
    Tab(TabId),
}

impl Line {
    pub fn of(row: &Row) -> Self {
        match row {
            Row::Group(group) => Self::Group(group.id()),
            Row::Tab(tab) => Self::Tab(tab.id()),
        }
    }
}

/// Room kept above a line, or below the last one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    above: Option<Line>,
    height: f32,
}

#[derive(Debug, Default)]
pub struct Closing {
    workspace: Option<WorkspaceId>,
    holds: Vec<Hold>,
    /// The tab that has come under the pointer, which Rune notices only once nothing moves any more.
    pub heir: Option<TabId>,
    pub list: Contact,
}

impl Closing {
    /// The room kept above each line, and at last below them all.
    pub fn rooms(&self, workspace: WorkspaceId, rows: &[Row]) -> Vec<f32> {
        let mut rooms = vec![0.0; rows.len() + 1];
        for hold in self.holds.iter().filter(|_| self.workspace == Some(workspace)) {
            let place = match hold.above {
                Some(line) => rows.iter().position(|row| Line::of(row) == line),
                None => Some(rows.len()),
            };
            if let Some(place) = place {
                rooms[place] += hold.height;
            }
        }
        rooms
    }
}

/// What the sidebar does once a tab is closed: at once, or when its page has said that nothing typed is lost.
pub enum After {
    /// It was closed with the pointer, from here.
    Pointer(Before),
    /// It was closed by the keyboard, which goes on to this tab.
    Key(TabId, Option<TabId>),
}

/// How the list stood before one of its tabs was closed.
pub struct Before {
    id: TabId,
    here: WorkspaceId,
    group: Option<GroupId>,
    place: usize,
    lines: Vec<Line>,
    tops: Vec<f32>,
}

impl After {
    pub fn settle(self, s: &mut Shell, tx: &mut Tx) {
        match self {
            Self::Pointer(before) => before.settle(s),
            Self::Key(id, next) if s.browser.tab(id).is_none() => {
                let next = next.unwrap_or(s.browser.active());
                // The page of a tab that is now the one in use would have it otherwise.
                s.with_engine(|engine| engine.unfocus());
                tx.focus_when_shown(format!("tab-{}", next.get()), true);
            }
            Self::Key(..) => {}
        }
    }
}

/// Closes a tab whose button, or whose row with the middle button, was pressed.
pub fn close(s: &mut Shell, id: TabId, tx: &mut Tx) {
    let workspace = s.browser.workspace();
    let (here, rows) = (workspace.id(), workspace.rows());
    let place = rows.iter().position(|row| Line::of(row) == Line::Tab(id));
    let group = s.browser.tab(id).and_then(|tab| tab.group());
    let (lines, tops) = (rows.iter().map(Line::of).collect(), sidebar::tops(s, &rows));
    let wing = s.wing;
    s.run(Command::CloseTab(id), tx);
    s.wing = wing;
    s.give_back_caret();
    let Some(place) = place else { return };
    let after = After::Pointer(Before { id, here, group, place, lines, tops });
    if s.care.waits() { s.care.after = Some(after) } else { after.settle(s, tx) }
}

impl Before {
    fn settle(self, s: &mut Shell) {
        let Self { id, here, group, place, lines, tops } = self;
        if s.browser.tab(id).is_some() || s.browser.workspace().id() != here {
            return;
        }
        if lines.len() == 1 {
            // A new tab has taken its place, which nobody means to close.
            return s.wing.pass(None, place, tops[place]);
        }

        if s.closing.workspace.replace(here) != Some(here) {
            s.closing.holds.clear();
        }
        let rows = s.browser.workspace().rows();
        let now = sidebar::tops(s, &rows);
        let heir = rows.iter().zip(&now).find_map(|(row, top)| match row {
            Row::Tab(tab) if (top - tops[place]).abs() < 0.5 && tab.group() == group => Some(tab.id()),
            _ => None,
        });
        if heir.is_none() {
            let above = lines.get(place + 1).copied();
            let at = above.map_or(Some(rows.len()), |line| rows.iter().position(|row| Line::of(row) == line));
            if let Some(at) = at {
                s.closing.holds.push(Hold { above, height: tops[place + 1] - now[at] });
            }
        }
        s.wing.pass(heir, place, tops[place]);
        s.closing.heir = heir;
    }
}

/// Closes a tab from its own row by the keyboard, which goes on to the row beside it.
pub fn close_by_key(s: &mut Shell, id: TabId, tx: &mut Tx) {
    // Held down, the key would empty the list.
    if tx.key_repeat() {
        return;
    }
    let after = After::Key(id, beside(s.browser.workspace(), id));
    s.run(Command::CloseTab(id), tx);
    if s.care.waits() { s.care.after = Some(after) } else { after.settle(s, tx) }
}

/// The tab below, or the one above. One of the same group goes first.
fn beside(workspace: &Workspace, id: TabId) -> Option<TabId> {
    let rows = workspace.rows();
    let tab = |row: &Row| if let Row::Tab(tab) = row { Some((tab.id(), tab.group())) } else { None };
    let tabs: Vec<_> = rows.iter().filter_map(tab).collect();
    let at = tabs.iter().position(|(tab, _)| *tab == id)?;
    let near = [tabs.get(at + 1), at.checked_sub(1).and_then(|above| tabs.get(above))];
    let mut near = near.into_iter().flatten();
    near.clone().find(|(_, group)| *group == tabs[at].1).or(near.next()).map(|(tab, _)| *tab)
}

/// Lets go of the room kept once the pointer is elsewhere.
pub fn step(s: &mut Shell, now: f64, tx: &mut Tx) -> bool {
    const TIMER: WakeKey = WakeKey::new(3);
    let (folded, due) = s.wing.step(now);
    let there = s.closing.list.holds(now) || s.wing.is_out();
    match due.into_iter().chain(s.closing.list.due()).filter(|due| *due > now).reduce(f64::max) {
        Some(due) => tx.wake_at_key(TIMER, due),
        None => tx.cancel_wake(TIMER),
    }
    let keeps = !s.closing.holds.is_empty() || s.closing.heir.is_some();
    if keeps && !there {
        s.closing = Closing::default();
    }
    if folded || (keeps && !there) {
        tx.animated();
        return true;
    }
    false
}
