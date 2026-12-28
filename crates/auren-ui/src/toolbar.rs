//! Navigation and the address, at rest. Editing the address opens the finder over it.

use auren_core::{InternalPage, Layout, Load, Location, Reveal, SidebarMode, Tab, Trust, display_url};
use rune::{ChromeInsets, Color, El, Spring, Tx, el, row, text};

use crate::command::{Command, ZoomStep};
use crate::engine::DownloadState;
use crate::finder::location_glyph;
use crate::glyph::{Glyph, glyph};
use crate::theme::{ADDRESS, LABEL, SMALL, STRIP_H, TOOLBAR_H, Theme};
use crate::widgets::{icon_button, row_button, runs, sunken};
use crate::{Shell, shield};

/// Whether the sidebar holds navigation and the address, rather than the bar above the page.
pub fn in_sidebar(s: &Shell) -> bool {
    match s.browser.prefs.sidebar() {
        SidebarMode::Pinned => s.browser.prefs.layout == Layout::Sidebar,
        SidebarMode::Compact => false,
        SidebarMode::Sleek | SidebarMode::Immersive => true,
    }
}

/// Back, forward and reload.
pub fn navigation(s: &Shell, t: &Theme) -> [El; 3] {
    let tab = s.browser.active_tab();
    let web = tab.location().is_web() && s.has_engine();
    let reload = if tab.load == Load::Loading {
        icon_button("reload", "Stop", Glyph::Close, Some(Command::Stop), t)
    } else {
        icon_button("reload", "Reload", Glyph::Reload, web.then_some(Command::Reload), t)
    };
    [
        icon_button("back", "Back", Glyph::Back, tab.can_go_back().then_some(Command::Back), t),
        icon_button("forward", "Forward", Glyph::Forward, tab.can_go_forward().then_some(Command::Forward), t),
        reload,
    ]
}

/// Keeps a floating sidebar beside the page from now on.
pub fn pin(t: &Theme) -> El {
    icon_button("pin-sidebar", "Pin sidebar", Glyph::Pin, Some(Command::SetSidebar(SidebarMode::Pinned)), t)
}

pub fn sidebar_toggle(t: &Theme) -> El {
    icon_button("toggle-sidebar", "Toggle sidebar", Glyph::Sidebar, Some(Command::ToggleSidebar), t)
}

/// Above the page in Sleek mode. It is Auren's own, so no page can reach or imitate it: it moves the
/// window, says whose page this is, and brings the sidebar out for those without a pointer.
pub fn strip(s: &Shell, insets: ChromeInsets, t: &Theme) -> El {
    let tab = s.browser.active_tab();
    let (icon, shown, ink) = shown_address(tab, t);
    let drag = |key| el().key(key).grow(1.0).flex_basis(0.0).h_full().window_drag();
    let origin = row()
        .key("origin")
        .role("button")
        .label(spoken_address(tab, shown))
        .focusable(true)
        .press_on_return()
        .h(24.0)
        .max_w(420.0)
        .min_w(0.0)
        .px(10.0)
        .gap(7.0)
        .center_y()
        .radius(8.0)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::EditAddress))
        .child(glyph(icon, t.muted))
        .child(text(shown).key("origin-text").font(SMALL).color(ink).truncate())
        .children(tab.private().then(|| text("Private").font(SMALL).color(t.accent).shrink_by(0.0)));
    let origin = if tab.load == Load::Loading { origin.border(1.0, t.accent) } else { origin };
    let toggle = icon_button("toggle-sidebar", "Show sidebar", Glyph::Sidebar, Some(Command::ToggleSidebar), t);
    row()
        .key("strip")
        .role("toolbar")
        .label("Window")
        .h(STRIP_H)
        .w_full()
        .pl(6.0)
        .center_y()
        .child(toggle.size(28.0, 26.0))
        .child(drag("drag-left"))
        .child(origin)
        .child(drag("drag-right"))
        .children(shield::sign(s, "strip-shield", t))
        .children(coming(s).then(|| downloads(s, "arriving", t).size(28.0, 26.0)))
        .child(el().w(insets.trailing + 4.0).h(1.0))
}

pub const TOP: &str = "crown-call";

/// Along the window's upper edge, where the pointer calls the strip of Immersive mode out.
pub fn top(s: &Shell) -> El {
    let sense = s.browser.prefs.sidebar_sense.points();
    el().key(TOP).absolute(0.0, 0.0).w_full().h(sense).on_hover_change(|s: &mut Shell, over, _: &mut Tx| {
        s.over_top = over;
    })
}

/// The strip over the page in Immersive mode. It hides what is under it, so that nothing in a page can
/// pass for part of it.
pub fn crown(s: &Shell, insets: ChromeInsets, t: &Theme) -> Option<El> {
    if !s.crown.mounted() {
        return None;
    }
    let out = s.crown.shown();
    let spring = Spring::new(if out { Reveal::IN } else { Reveal::OUT } as f32, 0.0);
    let bar = strip(s, insets, t)
        .key("crown")
        .hit()
        .absolute(0.0, 0.0)
        .fill(t.panel.alpha(1.0))
        .shadow(4.0, 18.0, t.shadow)
        .offset(0.0, if out { 0.0 } else { -(STRIP_H + 12.0) })
        .offset_motion(spring)
        .on_hover_change(|s: &mut Shell, over, _: &mut Tx| s.over_crown = over);
    Some(if out { bar } else { bar.inert() })
}

pub fn view(s: &Shell, insets: ChromeInsets, t: &Theme) -> El {
    let bar = row().key("toolbar").role("toolbar").label("Navigation").w_full().center_y().window_drag();
    if in_sidebar(s) {
        // Everything is in the sidebar. This is what the window is moved by.
        return bar.h(STRIP_H);
    }
    bar.h(TOOLBAR_H)
        .pl(6.0)
        .pr(insets.trailing + 12.0)
        .gap(2.0)
        .child(sidebar_toggle(t))
        .children(navigation(s, t))
        .child(row().key("address-slot").grow(1.0).min_w(0.0).justify_center().px(10.0).child(address(s, t)))
        // An open sidebar has these at its foot.
        .children(
            (s.browser.prefs.sidebar() == SidebarMode::Compact)
                .then(|| [downloads(s, "downloads", t), split(s, t)])
                .into_iter()
                .flatten(),
        )
}

pub fn split(s: &Shell, t: &Theme) -> El {
    match s.browser.workspace().split() {
        Some(_) => icon_button("split", "Leave split view", Glyph::Split, Some(Command::ExitSplit), t),
        None => icon_button("split", "Split view", Glyph::Split, Some(Command::SplitNew), t),
    }
}

/// Whether a file is coming in.
fn coming(s: &Shell) -> bool {
    s.downloads.iter().any(|d| d.state == DownloadState::Running)
}

/// Lit while something is coming in.
pub fn downloads(s: &Shell, key: &'static str, t: &Theme) -> El {
    let running = s.downloads.iter().filter(|d| d.state == DownloadState::Running).count();
    let label = match running {
        0 => "Downloads".to_owned(),
        1 => "Downloads: 1 in progress".to_owned(),
        n => format!("Downloads: {n} in progress"),
    };
    let button = icon_button(key, &label, Glyph::Download, Some(Command::ShowPage(InternalPage::Downloads)), t);
    if running > 0 { button.border(1.0, t.accent) } else { button }
}

/// Opens what there is to know and do about the page's site.
fn site(tab: &Tab, icon: Glyph, t: &Theme) -> El {
    let label = format!("About this site. {}", said(tab.trust()));
    row_button("site", label, icon, t.muted, Command::ShowSite, t).size(24.0, 24.0).help("About this site")
}

/// What is known of how a page came, in words.
pub fn said(trust: Trust) -> &'static str {
    match trust {
        Trust::Encrypted => "The connection is encrypted.",
        Trust::Open => "The connection is not encrypted.",
        Trust::Unknown => "The page has not come yet.",
    }
}

fn bookmark(s: &Shell, tab: &Tab, t: &Theme) -> El {
    let marked = s.browser.library.is_bookmarked(tab.location().url());
    let (label, icon) =
        if marked { ("Remove bookmark", Glyph::Bookmarked) } else { ("Bookmark this page", Glyph::Bookmark) };
    let ink = if marked { t.accent } else { t.muted };
    row_button("bookmark", label.to_owned(), icon, ink, Command::ToggleBookmark, t).size(24.0, 24.0).help(label)
}

/// A sign for how the page came, whose it is, and the ink to say so in.
fn shown_address<'a>(tab: &'a Tab, t: &Theme) -> (Glyph, &'a str, Color) {
    match tab.location() {
        Location::Internal(InternalPage::NewTab) => (Glyph::Search, "Search or enter address", t.muted),
        Location::Internal(page) => (location_glyph(tab.location()), page.title(), t.text),
        // Until a page has arrived, the address is only where the tab is going.
        Location::Web(url) => match tab.trust() {
            Trust::Encrypted => (Glyph::Lock, display_url(url), t.text),
            Trust::Open => (Glyph::Info, display_url(url), t.text),
            Trust::Unknown => (Glyph::Globe, display_url(url), t.muted),
        },
    }
}

/// The whole address of a web page, which may be shown cut short, or the name of one of Auren's own.
fn spoken_address(tab: &Tab, shown: &str) -> String {
    if tab.location().is_web() { format!("Address: {}", tab.location().url()) } else { shown.to_owned() }
}

/// The address at rest: what is known of the page and what can be done about its site, where it is, and
/// whether it is bookmarked.
pub fn address(s: &Shell, t: &Theme) -> El {
    let tab = s.browser.active_tab();
    let web = tab.location().is_web();
    let (icon, shown, ink) = shown_address(tab, t);
    let field = row()
        .key("address")
        .role("button")
        .label(spoken_address(tab, shown))
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .min_w(0.0)
        .max_w(620.0)
        .h(34.0)
        // The sign and the text stand over those of the rows, whether or not the sign is a button.
        .px(if web { 6.0 } else { 10.0 })
        .gap(if web { 6.0 } else { 10.0 })
        .center_y()
        .radius(12.0)
        .hover(t.hover)
        .on_press(runs(Command::EditAddress))
        .child(if web { site(tab, icon, t) } else { glyph(icon, t.muted) })
        .child(text(shown).key("address-text").font(ADDRESS).color(ink).min_w(0.0).grow(1.0).truncate())
        .children((tab.location().is_web() && tab.view.zoom != 100).then(|| {
            text(format!("{}%", tab.view.zoom))
                .key("zoom")
                .role("button")
                .label(format!("Zoom {}%. Reset", tab.view.zoom))
                .focusable(true)
                .font(LABEL)
                .color(t.muted)
                .shrink_by(0.0)
                .on_press(runs(Command::Zoom(ZoomStep::Reset)))
        }))
        .children(tab.private().then(|| text("Private").font(LABEL).color(t.accent).shrink_by(0.0)))
        .children(web.then(|| shield::sign(s, "shield", t)).flatten())
        .children(web.then(|| bookmark(s, tab, t)));
    let field = sunken(field, t);
    if tab.load == Load::Loading { field.border(1.0, t.accent) } else { field }
}
