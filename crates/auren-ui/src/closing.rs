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

/// Closes a tab whose button, or whose row with the middle button, was pressed.
pub fn close(s: &mut Shell, id: TabId, tx: &mut Tx) {
    let workspace = s.browser.workspace();
    let (here, rows) = (workspace.id(), workspace.rows());
    let place = rows.iter().position(|row| Line::of(row) == Line::Tab(id));
    let group = s.browser.tab(id).and_then(|tab| tab.group());
    let lines: Vec<Line> = rows.iter().map(Line::of).collect();
    let tops = sidebar::tops(s, &rows);
    let wing = s.wing;
    s.run(Command::CloseTab(id), tx);
    s.wing = wing;
    s.give_back_caret();
    let Some(place) = place.filter(|_| s.browser.tab(id).is_none()) else { return };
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

/// Closes a tab from its own row by the keyboard, which goes on to the row beside it.
pub fn close_by_key(s: &mut Shell, id: TabId, tx: &mut Tx) {
    // Held down, the key would empty the list.
    if tx.key_repeat() {
        return;
    }
    let next = beside(s.browser.workspace(), id);
    s.run(Command::CloseTab(id), tx);
    let next = next.unwrap_or(s.browser.active());
    // The page of a tab that is now the one in use would have it otherwise.
    s.with_engine(|engine| engine.unfocus());
    tx.focus_when_shown(format!("tab-{}", next.get()), true);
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
