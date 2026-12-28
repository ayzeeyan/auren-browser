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
    /// Where in the list the last tab closed was, if none took its place. The wing stays there with
    /// nothing to press, so that one press too many does not land on the page.
    spent: Option<f32>,
    over_icon: bool,
    over_wing: bool,
    named: bool,
    /// The keyboard is on the icon.
    by_key: bool,
    /// A finger tapped the icon, which has no way to rest on it. It stays until the next press.
    by_touch: bool,
}

/// How long the pointer may be on neither, on its way from one to the other.
const BRIDGE: Duration = Duration::from_millis(180);
/// How long it rests before the name comes. After that, names follow it from icon to icon.
const REST: Duration = Duration::from_millis(350);
const SEAT: &str = "wing-seat";

/// Gives an icon of the folded sidebar its wing.
pub fn spread(icon: El, id: TabId) -> El {
    let rested = el().key("rested").absolute(0.0, 0.0).w_full().h_full().hover_delays(REST, Duration::ZERO);
    icon.on_press(move |s: &mut Shell, tx: &mut Tx| {
        s.run(Command::SelectTab(id), tx);
        if tx.touch_tap() {
            s.wing.tapped(id);
        }
    })
    .hover_delays(Duration::ZERO, BRIDGE)
    .on_hover_change(move |s: &mut Shell, over, _: &mut Tx| {
        if over {
            s.wing = Wing { tab: Some(id), over_icon: true, named: s.wing.named, ..Wing::default() };
        } else if s.wing.tab == Some(id) {
            s.wing.over_icon = false;
            s.wing.settle();
        }
    })
    .on_focus_change(move |s: &mut Shell, on, tx: &mut Tx| {
        if on && tx.focus_visible() {
            s.wing = Wing { tab: Some(id), named: true, by_key: true, ..Wing::default() };
        } else if s.wing.tab == Some(id) {
            s.wing.by_key = false;
            s.wing.settle();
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
        self.by_touch = false;
        self.settle();
    }

    /// Goes on to the tab that came to where the closed one was, `top` down the list.
    pub fn pass(&mut self, heir: Option<TabId>, top: f32) {
        // Beside an icon that is gone, the next one calls its own wing.
        let kept = Self { tab: heir, spent: heir.is_none().then_some(top), over_icon: false, ..*self };
        *self = if self.over_wing || (self.by_touch && heir.is_some()) { kept } else { Self::default() };
    }

    /// Where in the list it hangs. Icons slide when one is closed, and a wing that slid along would leave
    /// the pointer over the page meanwhile.
    pub fn seat(&self, rows: &[Row], tops: &[f32]) -> Option<El> {
        let of = |id| rows.iter().position(|row| matches!(row, Row::Tab(tab) if tab.id() == id));
        let top = self.tab.and_then(of).map(|at| tops[at]).or(self.spent)?;
        Some(el().key(SEAT).absolute(0.0, top).w_full().h(ROW_H).inert())
    }

    fn settle(&mut self) {
        if !self.over_icon && !self.over_wing && !self.by_key && !self.by_touch {
            *self = Self::default();
        }
    }
}

/// The wing, and the name beyond it. `keyboard` tells whether Auren's own window has the keyboard.
pub fn view(s: &Shell, keyboard: bool, t: &Theme) -> Vec<El> {
    let compact = s.browser.prefs.sidebar() == SidebarMode::Compact && s.overlay.is_none() && s.tab_drag.is_none();
    // The icon keeps its focus while the page has the keyboard.
    let pointed = s.wing.over_icon || s.wing.over_wing || s.wing.by_touch;
    let compact = compact && (pointed || keyboard);
    if s.wing.spent.is_some() && compact {
        let still = el().size(TARGET, TARGET).center().child(glyph(Glyph::Close, t.muted)).opacity(0.35);
        return vec![attached(still, "Closed".to_owned(), SEAT.to_owned(), t)];
    }
    let Some(tab) = s.wing.tab.filter(|_| compact).and_then(|id| s.browser.tab(id)) else { return Vec::new() };
    let icon = if tab.pinned() { format!("tab-{}", tab.id().get()) } else { SEAT.to_owned() };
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
    let place = place.hover_delays(Duration::ZERO, BRIDGE).on_hover_change(|s: &mut Shell, over, _: &mut Tx| {
        s.wing.over_wing = over;
        s.wing.settle();
    });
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
