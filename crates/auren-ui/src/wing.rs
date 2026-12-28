//! What can be done to a tab of the folded sidebar, beside its icon.
//!
//! The icon only ever selects. Its wing begins where the icon ends, with closing first and sound further
//! out, and is there as soon as the pointer is. The name follows once the pointer has rested. It lies
//! beyond the wing and takes no presses, so it is never in the way.

use std::time::Duration;

use auren_core::{Row, SidebarMode, Tab, TabId, site};
use rune::{Align, El, Side, Tx, col, el, row, text};

use crate::Shell;
use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::sidebar::{TARGET, close_button, sound_button};
use crate::theme::{ROW_H, SMALL, TAB_ON, Theme};
use crate::widgets::overlay;

/// The icon the wing belongs to, and where the pointer is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wing {
    pub tab: Option<TabId>,
    /// The line of the list where the last tab closed was and how far down that is, if none took its place. The
    /// wing stays there with nothing to press, so that one press too many does not land on the page.
    spent: Option<(usize, f32)>,
    icon: Contact,
    wing: Contact,
    named: bool,
    /// The keyboard is on the icon.
    by_key: bool,
    /// A finger tapped the icon, which has no way to rest on it. It stays until the next press.
    by_touch: bool,
}

/// Whether the pointer is on something. It counts as there for a moment longer: on its way from an icon to its wing
/// it is on neither, and when a page is given the keyboard back Rune takes it for gone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Contact {
    #[default]
    None,
    On,
    Left(f64),
}

impl Contact {
    const LINGER: f64 = 0.18;

    pub fn change(&mut self, over: bool, now: f64) {
        *self = if over { Self::On } else { Self::Left(now + Self::LINGER) };
    }

    pub fn holds(self, now: f64) -> bool {
        self == Self::On || self.due().is_some_and(|due| now < due)
    }

    /// When it stops holding, unless the pointer comes back.
    pub fn due(self) -> Option<f64> {
        if let Self::Left(due) = self { Some(due) } else { None }
    }
}

/// How long it rests before the name comes. After that, names follow it from icon to icon.
const REST: Duration = Duration::from_millis(350);

fn seat(line: usize) -> String {
    format!("wing-seat-{line}")
}

/// Gives an icon of the folded sidebar its wing.
pub fn spread(icon: El, id: TabId) -> El {
    let rested = el().key("rested").absolute(0.0, 0.0).w_full().h_full().hover_delays(REST, Duration::ZERO);
    icon.on_press(move |s: &mut Shell, tx: &mut Tx| {
        s.run(Command::SelectTab(id), tx);
        if tx.touch_tap() {
            s.wing.tapped(id);
        }
    })
    .on_hover_change(move |s: &mut Shell, over, tx: &mut Tx| {
        if over {
            s.wing = Wing { tab: Some(id), icon: Contact::On, named: s.wing.named, ..Wing::default() };
        } else if s.wing.tab == Some(id) {
            s.wing.icon.change(false, tx.clock());
        }
    })
    .on_focus_change(move |s: &mut Shell, on, tx: &mut Tx| {
        if on && tx.focus_visible() {
            s.wing = Wing { tab: Some(id), named: true, by_key: true, ..Wing::default() };
        } else if s.wing.tab == Some(id) {
            s.wing.by_key = false;
        }
    })
    .child(rested.on_hover_change(|s: &mut Shell, over, _: &mut Tx| s.wing.named |= over))
}

impl Wing {
    pub fn is_out(&self) -> bool {
        self.tab.is_some() || self.spent.is_some()
    }

    pub fn tapped(&mut self, tab: TabId) {
        *self = Self { tab: Some(tab), named: true, by_touch: true, ..Self::default() };
    }

    /// Something else was pressed.
    pub fn let_go(&mut self) {
        if self.by_touch {
            *self = Self::default();
        }
    }

    /// Goes on to the tab that came to where the closed one was, on line `at` and `top` down the list.
    pub fn pass(&mut self, heir: Option<TabId>, at: usize, top: f32) {
        // Beside an icon that is gone, the next one calls its own wing.
        let kept = Self { tab: heir, spent: heir.is_none().then_some((at, top)), icon: Contact::None, ..*self };
        *self = if self.wing != Contact::None || (self.by_touch && heir.is_some()) { kept } else { Self::default() };
    }

    /// Where in the list wings hang: one place for each line, whatever tab is on it. Icons slide when one is
    /// closed, and a wing that slid along would leave the pointer over the page meanwhile.
    pub fn seats(&self, tops: &[f32]) -> impl Iterator<Item = El> {
        let spent = self.spent;
        tops.iter().copied().enumerate().map(move |(i, top)| {
            let top = spent.filter(|(at, _)| *at == i).map_or(top, |(_, top)| top);
            el().key(seat(i)).absolute(0.0, top).w_full().h(ROW_H).inert()
        })
    }

    /// Folds it away once nothing holds it. Returns whether it did, and when to look again.
    pub fn step(&mut self, now: f64) -> (bool, Option<f64>) {
        let held = self.icon.holds(now) || self.wing.holds(now) || self.by_key || self.by_touch;
        if held || !self.is_out() {
            return (
                false,
                self.icon.due().into_iter().chain(self.wing.due()).filter(|due| *due > now).reduce(f64::max),
            );
        }
        *self = Self::default();
        (true, None)
    }
}

/// The wing, and the name beyond it. `keyboard` tells whether Auren's own window has the keyboard.
pub fn view(s: &Shell, keyboard: bool, t: &Theme) -> Vec<El> {
    let compact = s.browser.prefs.sidebar() == SidebarMode::Compact && s.overlay.is_none() && !s.carry.under_way();
    // The icon keeps its focus while the page has the keyboard.
    let pointed = s.wing.icon != Contact::None || s.wing.wing != Contact::None || s.wing.by_touch;
    let compact = compact && (pointed || keyboard);
    if let Some((at, _)) = s.wing.spent.filter(|_| compact) {
        let still = el().size(TARGET, TARGET).center().child(glyph(Glyph::Close, t.muted)).opacity(0.35);
        return vec![attached(still, "Closed".to_owned(), seat(at), t)];
    }
    let Some(tab) = s.wing.tab.filter(|_| compact).and_then(|id| s.browser.tab(id)) else { return Vec::new() };
    let own = |row: &Row| matches!(row, Row::Tab(other) if other.id() == tab.id());
    let line = s.browser.workspace().rows().iter().position(own);
    let icon = line.map_or_else(|| format!("tab-{}", tab.id().get()), seat);
    let actions: Vec<El> = close_button(tab, s, t).into_iter().chain(sound_button(tab, s, t)).collect();
    let bare = actions.is_empty();
    let mut parts = Vec::new();
    if !bare {
        // The buttons are this tab's own, so that a press begun on one never ends on another's.
        let own = row().key(format!("of-{}", tab.id().get())).gap(2.0).center_y().children(actions);
        parts.push(attached(own, format!("Tab: {}", tab.title()), icon.clone(), t));
    }
    if s.wing.named {
        let beside = if bare { icon } else { "tab-wing".to_owned() };
        parts.push(name(tab, s, t).anchored(beside, Side::Right, Align::Center, 6.0));
    }
    parts
}

/// The wing itself. It touches the icon, so that nothing lies between the two.
fn attached(inside: El, label: String, to: String, t: &Theme) -> El {
    let place = el().key("tab-wing").role("group").label(label).pl(2.0);
    let place = place.on_hover_change(|s: &mut Shell, over, tx: &mut Tx| s.wing.wing.change(over, tx.clock()));
    place.child(overlay(t).radius(10.0).padding(3.0).child(inside)).anchored(to, Side::Right, Align::Center, 0.0)
}

/// Whose tab it is, for whoever does not know it by its icon.
fn name(tab: &Tab, s: &Shell, t: &Theme) -> El {
    let web = tab.location().is_web();
    let host = if web { site(tab.location().url()) } else { "" };
    let asleep = if web && !s.pages.contains_key(&tab.id()) { "not loaded" } else { "" };
    let about: Vec<&str> = [host, asleep].into_iter().filter(|part| !part.is_empty()).collect();
    let names = col()
        .min_w(0.0)
        .max_w(240.0)
        .child(text(tab.title().to_owned()).font(TAB_ON).color(t.text).truncate())
        .children((!about.is_empty()).then(|| text(about.join(" · ")).font(SMALL).color(t.muted).truncate()));
    overlay(t).key("tab-name").radius(10.0).px(12.0).py(6.0).child(names).inert()
}
