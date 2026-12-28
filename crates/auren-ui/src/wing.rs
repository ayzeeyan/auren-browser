//! What can be done to a tab of the folded sidebar, beside its icon.
//!
//! The icon only ever selects. Its wing begins where the icon ends, with closing first and sound further
//! out, and is there as soon as the pointer is. The name follows once the pointer has rested. It lies
//! beyond the wing and takes no presses, so it is never in the way.

use std::time::Duration;

use auren_core::{SidebarMode, Tab, TabId, site};
use rune::{Align, El, Side, Tx, col, el, row, text};

use crate::Shell;
use crate::sidebar::{close_button, sound_button};
use crate::theme::{SMALL, TAB_ON, Theme};
use crate::widgets::overlay;

/// The icon the wing belongs to, and where the pointer is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wing {
    pub tab: Option<TabId>,
    over_icon: bool,
    over_wing: bool,
    named: bool,
}

/// How long the pointer may be on neither, on its way from one to the other.
const BRIDGE: Duration = Duration::from_millis(180);
/// How long it rests before the name comes. After that, names follow it from icon to icon.
const REST: Duration = Duration::from_millis(350);

/// Gives an icon of the folded sidebar its wing.
pub fn spread(icon: El, id: TabId) -> El {
    let rested = el().key("rested").absolute(0.0, 0.0).w_full().h_full().hover_delays(REST, Duration::ZERO);
    icon.hover_delays(Duration::ZERO, BRIDGE)
        .on_hover_change(move |s: &mut Shell, over, _: &mut Tx| {
            if over {
                s.wing = Wing { tab: Some(id), over_icon: true, over_wing: false, named: s.wing.named };
            } else if s.wing.tab == Some(id) {
                s.wing.over_icon = false;
                s.wing.settle();
            }
        })
        .child(rested.on_hover_change(|s: &mut Shell, over, _: &mut Tx| s.wing.named |= over))
}

impl Wing {
    fn settle(&mut self) {
        if !self.over_icon && !self.over_wing {
            *self = Self::default();
        }
    }
}

/// The wing, and the name beyond it.
pub fn view(s: &Shell, t: &Theme) -> Vec<El> {
    let compact = s.browser.prefs.sidebar() == SidebarMode::Compact && s.overlay.is_none() && s.tab_drag.is_none();
    let Some(tab) = s.wing.tab.filter(|_| compact).and_then(|id| s.browser.tab(id)) else { return Vec::new() };
    let icon = format!("tab-{}", tab.id().get());
    let actions: Vec<El> = close_button(tab, s, t).into_iter().chain(sound_button(tab, s, t)).collect();
    let bare = actions.is_empty();
    let mut parts = Vec::new();
    if !bare {
        // The buttons are this tab's own, so that a press begun on one never ends on another's.
        let own = row().key(format!("of-{}", tab.id().get())).gap(2.0).center_y().children(actions);
        let card = overlay(t).radius(10.0).padding(3.0).child(own);
        // It touches the icon, so that nothing lies between the two.
        let place = el().key("tab-wing").role("group").label(format!("Tab: {}", tab.title())).pl(2.0);
        let place = place.hover_delays(Duration::ZERO, BRIDGE).on_hover_change(|s: &mut Shell, over, _: &mut Tx| {
            s.wing.over_wing = over;
            s.wing.settle();
        });
        parts.push(place.child(card).anchored(icon.clone(), Side::Right, Align::Center, 0.0));
    }
    if s.wing.named {
        let beside = if bare { icon } else { "tab-wing".to_owned() };
        parts.push(name(tab, s, t).anchored(beside, Side::Right, Align::Center, 6.0));
    }
    parts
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
