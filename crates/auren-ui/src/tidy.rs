//! Tidying tabs. What could be closed, grouped or put to sleep is shown first, and nothing happens until asked for.

use std::collections::{HashMap, HashSet};

use auren_core::{Browser, Location, TabId};
use rune::{El, ScrollSpec, Tx, col, el, row, spacer, text};

use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::overlay::dismiss;
use crate::theme::{BODY, HEADING, LABEL, SMALL, STRONG, Theme};
use crate::widgets::{button, hairline, overlay, runs};
use crate::worksets::{Undo, tabs};
use crate::{Going, Rest, Shell, motion, why_kept};

/// What is to be done.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub close: Vec<TabId>,
    /// Each with the name its group gets.
    pub group: Vec<(String, Vec<TabId>)>,
    pub sleep: Vec<TabId>,
}

/// One line of the preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Close(TabId),
    Group(usize),
    Sleep(TabId),
}

/// All that could be done, and what of it was unticked.
pub struct Preview {
    all: Plan,
    off: HashSet<Item>,
    /// For how many seconds a page has not been looked at.
    unseen: HashMap<TabId, f64>,
}

/// A page seen within this many seconds is offered, but not ticked.
const LATELY: f64 = 600.0;

impl Preview {
    pub fn of(s: &Shell, now: f64) -> Self {
        let b = &s.browser;
        let mut close = b.duplicates();
        // As many as can be brought back.
        close.truncate(Browser::MAX_CLOSED);
        let (shown, busy) = (s.shown(), s.downloading());
        let mut unseen = HashMap::new();
        for (&id, page) in &s.pages {
            let Some(tab) = b.tab(id) else { continue };
            let still = matches!(page.rest, Rest::Running | Rest::Paused { edited: false });
            let put = tab.pinned() || tab.private() || why_kept(page, tab, b, &s.grants, busy).is_some();
            if still && !put && !shown.contains(&id) && !close.contains(&id) {
                unseen.insert(id, now - page.hidden_since.unwrap_or(now));
            }
        }
        let mut sleep: Vec<TabId> = unseen.keys().copied().collect();
        sleep.sort_by(|a, b| unseen[b].total_cmp(&unseen[a]).then(a.get().cmp(&b.get())));
        let off = sleep.iter().filter(|id| unseen[id] < LATELY).map(|id| Item::Sleep(*id)).collect();
        Self { all: Plan { close, group: b.related(), sleep }, off, unseen }
    }

    pub fn tick(&mut self, item: Item) {
        if !self.off.remove(&item) {
            self.off.insert(item);
        }
    }

    /// What is ticked.
    fn plan(&self) -> Plan {
        let on = |item| !self.off.contains(&item);
        let group = self.all.group.iter().enumerate().filter(|(i, _)| on(Item::Group(*i)));
        Plan {
            close: self.all.close.iter().copied().filter(|id| on(Item::Close(*id))).collect(),
            group: group.map(|(_, group)| group.clone()).collect(),
            sleep: self.all.sleep.iter().copied().filter(|id| on(Item::Sleep(*id))).collect(),
        }
    }
}

impl Shell {
    pub(crate) fn preview_tidy(&mut self, tx: &mut Tx) {
        self.overlay = Some(crate::Overlay::Tidy(Box::new(Preview::of(self, tx.clock()))));
        tx.motion(motion::SNAP);
    }

    pub(crate) fn tidy_up(&mut self, plan: Plan, tx: &mut Tx) {
        let b = &mut self.browser;
        let closed: Vec<TabId> = plan.close.iter().copied().filter(|id| b.close_tab(*id).is_ok()).collect();
        // Taken back in two steps: first the groups, then the tabs that were closed before there were any.
        let was = b.arrangement();
        for (name, ids) in &plan.group {
            b.gather(name, ids);
        }
        let grouped = plan.group.iter().map(|(_, ids)| ids.len()).sum();
        for id in plan.sleep {
            self.let_go(id, Going::IfUntouched);
        }
        let says = match (closed.len(), grouped) {
            (0, 0) => return,
            (n, 0) => format!("Closed {}", tabs(n)),
            (0, n) => format!("Grouped {}", tabs(n)),
            (n, m) => format!("Closed {} and grouped {m}", tabs(n)),
        };
        self.can_undo(Undo::Tidied(says, closed, was), tx);
        tx.motion(motion::SNAP);
    }
}

pub fn card(preview: &Preview, s: &Shell, height: f32, t: &Theme) -> El {
    let b = &s.browser;
    let all = &preview.all;
    let title = |id: TabId| b.tab(id).map_or(String::new(), |tab| tab.title().to_owned());
    let line = |item, title: String, detail: String| tick(item, title, detail, !preview.off.contains(&item), t);
    let mut list = col().key("tidy-list").w_full().min_h(0.0).shrink_by(1.0).scroll(ScrollSpec::default()).px(14.0);
    if !all.close.is_empty() {
        list = list.child(head("Open more than once", "Closes them. One of each stays.", t));
        for &id in &all.close {
            let url = b.tab(id).map_or(String::new(), |tab| shown(tab.location()));
            list = list.child(line(Item::Close(id), title(id), url));
        }
    }
    if !all.group.is_empty() {
        list = list.child(head("From one site", "Puts them together in a group.", t));
        for (i, (name, ids)) in all.group.iter().enumerate() {
            let titles: Vec<String> = ids.iter().map(|id| title(*id)).collect();
            list = list.child(line(Item::Group(i), format!("{name}, {}", tabs(ids.len())), titles.join(", ")));
        }
    }
    if !all.sleep.is_empty() {
        list = list.child(head("In the background", "Frees their memory. They load again when opened.", t));
        for &id in &all.sleep {
            let ago = match (preview.unseen[&id] / 60.0) as u64 {
                0 => "Seen just now".to_owned(),
                1 => "Not seen for a minute".to_owned(),
                n @ 2..120 => format!("Not seen for {n} minutes"),
                n => format!("Not seen for {} hours", n / 60),
            };
            list = list.child(line(Item::Sleep(id), title(id), ago));
        }
    }
    let nothing = *all == Plan::default();
    let plan = preview.plan();
    let idle = plan == Plan::default();
    let about = if nothing {
        "Nothing to tidy. No tab is open twice, no site has many tabs, and no page in the background can sleep."
    } else {
        "Only what is ticked happens. Closing and grouping can be undone."
    };
    let go = button("tidy-up", "Tidy up", if idle { t.disabled } else { t.accent }, Command::TidyUp(plan), t);
    overlay(t)
        .key("tidy")
        .role("dialog")
        .label("Tidy tabs")
        .w(480.0)
        .max_h((height - 80.0).max(200.0))
        .modal_tx(true, dismiss)
        .child(
            col()
                .w_full()
                .shrink_by(0.0)
                .px(22.0)
                .pt(20.0)
                .pb(if nothing { 0.0 } else { 6.0 })
                .child(text("Tidy tabs").font(HEADING).color(t.text))
                .child(text(about).font(BODY).color(t.muted).wrap().mt(4.0)),
        )
        .children((!nothing).then_some(list))
        .children((!nothing).then(|| hairline(t).mt(8.0)))
        .child(
            row()
                .w_full()
                .shrink_by(0.0)
                .px(22.0)
                .py(14.0)
                .gap(8.0)
                .child(spacer())
                .child(button("cancel", if nothing { "Close" } else { "Cancel" }, t.text, Command::Dismiss, t))
                .children((!nothing).then(|| go.disabled(idle))),
        )
}

fn shown(location: &Location) -> String {
    auren_core::display_url(location.url()).to_owned()
}

fn head(title: &'static str, about: &'static str, t: &Theme) -> El {
    col()
        .w_full()
        .shrink_by(0.0)
        .px(8.0)
        .pt(12.0)
        .pb(4.0)
        .child(text(title).font(STRONG).color(t.text))
        .child(text(about).font(SMALL).color(t.muted))
}

fn tick(item: Item, title: String, detail: String, on: bool, t: &Theme) -> El {
    let key = match item {
        Item::Close(id) => format!("tidy-close-{}", id.get()),
        Item::Group(i) => format!("tidy-group-{i}"),
        Item::Sleep(id) => format!("tidy-sleep-{}", id.get()),
    };
    let mark = el().size(18.0, 18.0).shrink_by(0.0).center().radius(5.0);
    let mark =
        if on { mark.fill(t.accent).child(glyph(Glyph::Check, t.stage)) } else { mark.border(1.0, t.muted.alpha(0.6)) };
    row()
        .key(key)
        .role("checkbox")
        .label(format!("{title}. {detail}"))
        .checked(on)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(42.0)
        .shrink_by(0.0)
        .px(8.0)
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::Tick(item)))
        .child(mark)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(title).font(LABEL).color(t.text).truncate())
                .child(text(detail).font(SMALL).color(t.muted).truncate()),
        )
}
