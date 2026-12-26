//! Navigation and the address, at rest. Editing the address opens the finder over it.

use auren_core::{InternalPage, Load, Location, Tab, display_url};
use rune::{ChromeInsets, El, row, text};

use crate::Shell;
use crate::command::Command;
use crate::engine::DownloadState;
use crate::finder::location_glyph;
use crate::glyph::{Glyph, glyph};
use crate::theme::{LABEL, TOOLBAR_H, Theme};
use crate::widgets::{icon_button, runs};

pub fn view(s: &Shell, insets: ChromeInsets, t: &Theme) -> El {
    let tab = s.browser.active_tab();
    let web = tab.location().is_web() && s.has_engine();
    let reload = if tab.load == Load::Loading {
        icon_button("reload", "Stop", Glyph::Close, Some(Command::Stop), t)
    } else {
        icon_button("reload", "Reload", Glyph::Reload, web.then_some(Command::Reload), t)
    };
    row()
        .key("toolbar")
        .role("toolbar")
        .label("Navigation")
        .h(TOOLBAR_H)
        .w_full()
        .pl(6.0)
        .pr(insets.trailing + 12.0)
        .gap(2.0)
        .center_y()
        .window_drag()
        .child(icon_button("toggle-sidebar", "Toggle sidebar", Glyph::Sidebar, Some(Command::ToggleSidebar), t))
        .child(icon_button("back", "Back", Glyph::Back, tab.can_go_back().then_some(Command::Back), t))
        .child(icon_button("forward", "Forward", Glyph::Forward, tab.can_go_forward().then_some(Command::Forward), t))
        .child(reload)
        .child(row().key("address-slot").grow(1.0).min_w(0.0).justify_center().px(10.0).child(address(tab, t)))
        .children(downloads(s, t))
        .child(bookmark(s, tab, t))
        .child(match s.browser.workspace().split() {
            Some(_) => icon_button("split", "Leave split view", Glyph::Split, Some(Command::ExitSplit), t),
            None => icon_button("split", "Split view", Glyph::Split, Some(Command::SplitNew), t),
        })
}

/// Only there once something has been downloaded, and lit while something is coming in.
fn downloads(s: &Shell, t: &Theme) -> Option<El> {
    let running = s.downloads.iter().filter(|d| d.state == DownloadState::Running).count();
    let label = match running {
        0 => "Downloads".to_owned(),
        1 => "Downloads: 1 in progress".to_owned(),
        n => format!("Downloads: {n} in progress"),
    };
    let command = Some(Command::ShowPage(InternalPage::Downloads));
    let button = icon_button("downloads", &label, Glyph::Download, command, t);
    let button = if running > 0 { button.border(1.0, t.accent) } else { button };
    (!s.downloads.is_empty()).then_some(button)
}

fn bookmark(s: &Shell, tab: &Tab, t: &Theme) -> El {
    let marked = s.browser.library.is_bookmarked(tab.location().url());
    let (label, icon) =
        if marked { ("Remove bookmark", Glyph::Bookmarked) } else { ("Bookmark this page", Glyph::Bookmark) };
    icon_button("bookmark", label, icon, tab.location().is_web().then_some(Command::ToggleBookmark), t)
}

fn address(tab: &Tab, t: &Theme) -> El {
    let url = tab.location().url();
    let (icon, shown, ink) = match tab.location() {
        Location::Internal(InternalPage::NewTab) => (Glyph::Search, "Search or enter address", t.muted),
        Location::Internal(page) => (location_glyph(tab.location()), page.title(), t.text),
        // Nothing is known to be secure about a page that did not arrive.
        Location::Web(url) if url.starts_with("https:") && !matches!(tab.load, Load::Failed(_)) => {
            (Glyph::Lock, display_url(url), t.text)
        }
        Location::Web(url) => (Glyph::Info, display_url(url), t.text),
    };
    let field = row()
        .key("address")
        .role("button")
        .label(if tab.location().is_new_tab() { "Address".to_owned() } else { format!("Address: {url}") })
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .min_w(0.0)
        .max_w(620.0)
        .h(32.0)
        .px(14.0)
        .gap(8.0)
        .center()
        .radius(10.0)
        .fill(t.well)
        .hover(t.hover)
        .on_press(runs(Command::EditAddress))
        .child(glyph(icon, t.muted))
        .child(text(shown).key("address-text").font(LABEL).color(ink).min_w(0.0).truncate());
    if tab.load == Load::Loading { field.border(1.0, t.accent) } else { field }
}
