//! The pages Auren draws itself.

use auren_core::{
    Bookmark, Dwell, Home, InternalPage, Layout, Linger, Location, Material, Memory, Motion, Power, Preferences,
    Quality, SearchEngine, SearchProvider, Sense, SidebarMode, Startup, Tab, ThemePreference, Tracking, Visit,
    display_url, site,
};
use chrono::{DateTime, Local, NaiveDate};
use rune::{Align, El, ScrollSpec, SurfaceFit, TextEdit, Tx, col, el, row, spacer, text, text_input};

use crate::command::Command;
use crate::engine::{Direction, Download, DownloadState};
use crate::finder::matches;
use crate::glyph::{Glyph, glyph, mark};
use crate::keymap::{self, ACTIONS, Action};
use crate::sidebar::tab_count;
use crate::theme::{
    BODY, CLOCK, CLOCK_LARGE, COLUMN_W, HEADING, INPUT, LABEL, MONOGRAM, PANEL_RADIUS, RADIUS, SMALL, STRONG, TITLE,
    Theme,
};
use crate::widgets::{button, field, glass, hairline, rim, row_button, runs, segmented, toggle};
use crate::{Kept, Rest, Retitled, Shell, SiteIcon};
use crate::{profiles, shield, worksets};

/// History rows drawn at once. Older visits are still found by typing in the filter.
const MOST_VISITS: usize = 150;

pub fn view(page: InternalPage, private: bool, s: &Shell, t: &Theme) -> El {
    match page {
        InternalPage::NewTab if private => private_tab(s, t),
        InternalPage::NewTab => new_tab(s, t),
        InternalPage::Settings => settings(s, t),
        InternalPage::History => history(s, t),
        InternalPage::Bookmarks => bookmarks(s, t),
        InternalPage::Worksets => worksets::page(s, t),
        InternalPage::Downloads => downloads(s, t),
        InternalPage::Permissions => permissions(s, t),
        InternalPage::Resources => resources(s, t),
        InternalPage::About => about(s, t),
        InternalPage::Appearance => appearance(s, t),
        InternalPage::Keyboard => keyboard(s, t),
        InternalPage::Shield => shield::page(s, t),
        InternalPage::Profiles => profiles::page(s, t),
    }
}

/// A scrolling page with one centred column.
pub fn page(title: &str, column: impl FnOnce(El) -> El) -> El {
    col()
        .role("document")
        .label(title)
        .w_full()
        .scroll(ScrollSpec::default())
        .items_center()
        .child(column(col().key("column").w_full().max_w(COLUMN_W + 64.0).px(32.0).pt(40.0).pb(48.0)))
}

pub fn heading(title: &str, t: &Theme) -> El {
    text(title.to_owned()).font(TITLE).color(t.text)
}

// New tab.

fn private_tab(s: &Shell, t: &Theme) -> El {
    let says = |line: &'static str| text(line).font(LABEL).color(t.muted).align(Align::Center).wrap().w_full();
    let column = col()
        .w_full()
        .max_w(560.0)
        .items_center()
        .gap(10.0)
        .child(glyph(Glyph::Private, t.accent))
        .child(text("Private tab").font(TITLE).color(t.text))
        .child(search_field(s, t).my(14.0))
        .child(says(
            "Auren doesn’t record what you visit here or reopen it next time. Cookies and site data are kept apart and \
             are not written to disk. They last until the last private page closes.",
        ))
        .child(says(
            "Downloads and bookmarks stay. Websites, your network and your internet provider can still see you.",
        ));
    col().role("document").label("New private tab").w_full().center().px(32.0).child(column)
}

fn search_field(s: &Shell, t: &Theme) -> El {
    let hint = format!("Search {} or enter an address", s.browser.prefs.search_name());
    row()
        .key("search")
        .role("button")
        .label(hint.clone())
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(48.0)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(t.field)
        .border(1.0, t.hairline)
        .hover(t.hover)
        .on_press(runs(Command::EditAddress))
        .child(glyph(Glyph::Search, t.muted))
        .child(text(hint).font(INPUT).color(t.muted).truncate())
}

fn new_tab(s: &Shell, t: &Theme) -> El {
    let home = s.browser.prefs.home;
    let ambient = home == Home::Ambient;
    let time = s.browser.prefs.clock.then(|| {
        let clock = text(s.clock.clone()).key("clock").font(if ambient { CLOCK_LARGE } else { CLOCK }).color(t.text);
        let date = s.browser.prefs.date.then(|| text(date()).key("date").font(BODY).color(t.text.alpha(0.82)));
        col().items_center().child(clock).children(date)
    });
    let mut column = col().w_full().max_w(600.0).items_center();
    column = column.child(time.unwrap_or_else(|| mark(56.0, t)));
    column = column.child(search_field(s, t).fill(t.overlay).mt(if ambient { 40.0 } else { 26.0 }));
    if home == Home::Productivity {
        column = column.children(offers(s, t));
    }
    let page = col().role("document").label("New tab").w_full().center().px(32.0);
    match &s.picture {
        // The veil keeps the clock and labels readable over any picture.
        Some(picture) => {
            let whole = || el().absolute(0.0, 0.0).w_full().h_full();
            let least = if t.dark { 0.24 } else { 0.34 };
            let veil = least + (1.0 - s.browser.prefs.picture_light) * (0.94 - least);
            page.child(whole().key("wallpaper").pixels_fit(picture, SurfaceFit::Fill))
                .child(whole().key("veil").fill(t.stage.alpha(veil)))
        }
        // Light from above in the workspace's colour. It is drawn once, not animated.
        // Light themes go without: so pale a slope shows as rings.
        None if t.glows && t.dark => {
            let light = t.workspace(s.browser.workspace().accent());
            let strength = if ambient { 2.0 } else { 1.0 };
            let fade =
                [(0.0, light.alpha(0.13 * strength)), (0.45, light.alpha(0.05 * strength)), (1.0, light.alpha(0.0))];
            page.radial_gradient([0.5, -0.05], if ambient { [1100.0, 760.0] } else { [820.0, 520.0] }, fade)
        }
        None => page,
    }
    .child(column)
}

/// What a new tab offers to go on with: favourites, recent pages, worksets and a note.
fn offers(s: &Shell, t: &Theme) -> Vec<El> {
    let library = &s.browser.library;
    let shortcuts = s.browser.prefs.shortcuts;
    let mut parts = Vec::new();
    let favourites: Vec<El> = library
        .bookmarks()
        .iter()
        .filter_map(|b| Some((b, Location::from_url(&b.url)?)))
        .take(if shortcuts { FAVOURITES } else { 0 })
        .enumerate()
        .map(|(i, (b, location))| favourite(i, b, location, s.site_icon(&b.url), t))
        .collect();
    let some = !favourites.is_empty();
    if some {
        parts.push(row().key("favourites").w_full().justify_center().gap(12.0).mt(28.0).children(favourites));
    }

    let mut seen: Vec<&str> = library.bookmarks().iter().map(|b| b.url.as_str()).collect();
    let mut recent = Vec::new();
    for visit in library.visits() {
        if recent.len() == RECENT || !shortcuts {
            break;
        }
        if !seen.contains(&visit.url.as_str()) {
            seen.push(&visit.url);
            recent.extend(Location::from_url(&visit.url).map(|location| (visit, location)));
        }
    }
    let over = |list: El| if s.picture.is_some() { list.fill(t.stage.alpha(0.82)) } else { list };
    if !recent.is_empty() {
        let rows = recent.into_iter().enumerate().map(|(i, (v, location))| {
            link_row(format!("recent-{i}"), site_mark(s, &v.url, Glyph::History, t), &v.title, &v.url, location, t)
        });
        parts.push(over(col().key("recent").w_full().mt(20.0).padding(6.0).radius(14.0).children(rows)));
    } else if !some && shortcuts {
        parts.push(
            text("Bookmark pages with Ctrl D and they appear here.")
                .font(LABEL)
                .color(t.muted)
                .align(Align::Center)
                .wrap()
                .w_full()
                .mt(20.0),
        );
    }
    let sets = library.worksets();
    if shortcuts && !sets.is_empty() {
        let chips = sets
            .iter()
            .enumerate()
            .take(4)
            .map(|(i, set)| chip(format!("home-set-{i}"), set.name(), Command::OpenWorkset(i, false), t));
        parts.push(row().key("home-sets").w_full().justify_center().gap(8.0).mt(14.0).children(chips));
    }
    if s.browser.prefs.note {
        let note = text_input(&s.note, LABEL)
            .key("note")
            .label("Note")
            .color(t.text)
            .caret_color(t.accent)
            .selection_color(t.selection)
            .no_focus_ring()
            .w_full()
            .min_h(54.0)
            .max_h(140.0)
            .placeholder("A note to yourself. It stays on this PC.", t.muted)
            .on_edit(|s: &mut Shell| &mut s.note);
        let card = col().key("note-card").w_full().mt(16.0).px(16.0).py(12.0).radius(14.0).border(1.0, t.hairline);
        parts.push(over(card.fill(t.field)).child(note));
    }
    parts
}

fn date() -> String {
    Local::now().format("%A, %-d %B").to_string()
}

/// Bookmarks a new tab shows as tiles, and recent pages under them.
const FAVOURITES: usize = 5;
const RECENT: usize = 4;

/// A bookmark as a tile: its site's icon, or the first letter of its name in a colour that stays the
/// site's own.
fn favourite(i: usize, b: &Bookmark, location: Location, icon: Option<&SiteIcon>, t: &Theme) -> El {
    let here = site(&b.url);
    let name = here.strip_prefix("www.").unwrap_or(here);
    let title = if b.title.is_empty() { name } else { &b.title };
    let initial = title.chars().find(|c| c.is_alphanumeric()).unwrap_or('·').to_uppercase().to_string();
    let hue = name.bytes().fold(0u8, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte));
    let letter = el()
        .size(52.0, 52.0)
        .center()
        .radius(15.0)
        .fill(t.overlay)
        .border_gradient(1.0, t.edge.0, t.edge.1)
        .shadow(2.0, 8.0, t.shadow.alpha(0.2))
        .child(match icon.filter(|icon| icon.shows_on(t.dark)) {
            Some(SiteIcon { icon, pixels, .. }) => {
                // A small one looks worse the more it is enlarged.
                let side = if icon.width < 32 { 18.0 } else { 26.0 };
                el().size(side, side).radius(side * 0.19).pixels_fit(pixels, SurfaceFit::Fit)
            }
            None => text(initial).font(MONOGRAM).color(t.workspace(hue)),
        });
    col()
        .key(format!("favourite-{i}"))
        .role("link")
        .label(title.to_owned())
        .focusable(true)
        .press_on_return()
        .w(104.0)
        .items_center()
        .gap(8.0)
        .px(6.0)
        .py(10.0)
        .radius(14.0)
        .hover(t.hover)
        .press(t.press)
        .on_middle_press(runs(Command::OpenInNewTab(location.clone())))
        .on_press(runs(Command::Open(location)))
        .child(letter)
        .child(text(title.to_owned()).font(SMALL).color(t.text).align(Align::Center).w_full().truncate())
}

/// The icon of a page's site, or a sign for what the row is.
pub fn site_mark(s: &Shell, url: &str, or: Glyph, t: &Theme) -> El {
    match s.site_icon(url).filter(|icon| icon.shows_on(t.dark)) {
        Some(icon) => el().size(16.0, 16.0).shrink_by(0.0).radius(3.0).pixels_fit(&icon.pixels, SurfaceFit::Fit),
        None => glyph(or, t.muted),
    }
}

fn link_row(key: String, icon: El, title: &str, url: &str, location: Location, t: &Theme) -> El {
    let shown = display_url(url);
    let title = if title.is_empty() { shown } else { title };
    row()
        .key(key)
        .role("link")
        .label(title.to_owned())
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(RADIUS)
        .hover(t.hover)
        .press(t.press)
        .on_middle_press(runs(Command::OpenInNewTab(location.clone())))
        .on_press(runs(Command::Open(location)))
        .child(icon)
        .child(text(title.to_owned()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
        .child(text(shown.to_owned()).font(SMALL).color(t.muted).max_w(220.0).truncate())
}

// Settings.

/// A setting: its name, what it does, and its control.
type Setting = (&'static str, &'static str, El);

fn all_settings(s: &Shell, t: &Theme) -> Vec<(&'static str, Vec<Setting>)> {
    let p = &s.browser.prefs;
    let danger = |key, label, command| button(key, label, t.danger, command, t);
    vec![
        (
            "Appearance",
            vec![
                (
                    "Theme",
                    "System follows Windows. Websites that support it follow too.",
                    segmented("Theme", &ThemePreference::ALL, p.theme, ThemePreference::name, Command::SetTheme, t),
                ),
                (
                    "Material",
                    "The tint of the glass around the page.",
                    segmented("Material", &Material::ALL, p.material, Material::name, Command::SetMaterial, t),
                ),
                (
                    "Reduce transparency",
                    if s.opaque && !p.solid {
                        "Glass comes back when Auren next starts."
                    } else {
                        "Opaque surfaces instead of glass. Auren then also starts faster. Windows itself turns glass \
                         off to save battery."
                    },
                    toggle("Reduce transparency", p.solid, Command::SetSolid(!p.solid), t),
                ),
                (
                    "Navigation",
                    "Where the address and navigation buttons go while the sidebar is open.",
                    segmented("Navigation", &Layout::ALL, p.layout, Layout::name, Command::SetLayout, t),
                ),
                (
                    "Glass",
                    match p.quality {
                        Quality::Performance => "Opaque surfaces, which cost the graphics processor nothing.",
                        Quality::Balanced => "A short blur behind a floating sidebar.",
                        Quality::Fluid => "A deep blur and richer colour behind a floating sidebar.",
                        Quality::Adaptive => "Fluid, and Balanced while power is being saved.",
                    },
                    segmented("Glass", &Quality::ALL, p.quality, Quality::name, Command::SetQuality, t),
                ),
                (
                    "Animation",
                    "Subtle keeps movement short. Reduced replaces it with fades.",
                    segmented("Animation", &Motion::ALL, p.motion, Motion::name, Command::SetMotion, t),
                ),
                (
                    "Sidebar",
                    match p.sidebar() {
                        SidebarMode::Pinned => "Beside the page. Ctrl B folds it, and its edge can be dragged.",
                        SidebarMode::Compact => "Folded to icons beside the page. Ctrl B unfolds it.",
                        SidebarMode::Sleek => {
                            "The page has the whole window. Rest the pointer at the left edge, or press Ctrl B, and the \
                             sidebar comes out over it."
                        }
                        SidebarMode::Immersive => {
                            "Only the page. The sidebar comes out at the left edge, and the address and window buttons at \
                             the top one. They also show by themselves when a page asks for something."
                        }
                    },
                    segmented("Sidebar", &SidebarMode::ALL, p.sidebar(), SidebarMode::name, Command::SetSidebar, t),
                ),
                (
                    "Always show close buttons",
                    "On every tab in the open sidebar. Off, only on the one in use and the one under the pointer.",
                    toggle("Always show close buttons", p.close_shown, Command::SetCloseShown(!p.close_shown), t),
                ),
                (
                    "Sleek reveal",
                    "How soon a hidden sidebar comes out when the pointer rests at the edge.",
                    segmented("Sleek reveal", &Dwell::ALL, p.sidebar_dwell, Dwell::name, Command::SetDwell, t),
                ),
                (
                    "Edge width",
                    "How near the window’s edge the pointer has to come.",
                    segmented("Edge width", &Sense::ALL, p.sidebar_sense, Sense::name, Command::SetSense, t),
                ),
                (
                    "Sleek dismissal",
                    "How long a sidebar stays once the pointer has left it.",
                    segmented("Sleek dismissal", &Linger::ALL, p.sidebar_linger, Linger::name, Command::SetLinger, t),
                ),
                (
                    "New tab",
                    match p.home {
                        Home::Minimal => "The time and a field to type in.",
                        Home::Productivity => "Favourites, recent pages, worksets and a note as well.",
                        Home::Ambient => "Large time over your picture, or over the workspace’s colour.",
                    },
                    segmented("New tab", &Home::ALL, p.home, Home::name, Command::SetHome, t),
                ),
                (
                    "Clock",
                    "Shows the time on new tabs, above the search field.",
                    toggle("Clock", p.clock, Command::SetClock(!p.clock), t),
                ),
                ("Date", "Shows the date under the clock.", toggle("Date", p.date, Command::SetDate(!p.date), t)),
                (
                    "Note",
                    "A place on new tabs to write something down. It is kept in Auren’s own folder.",
                    toggle("Note", p.note, Command::SetNote(!p.note), t),
                ),
                (
                    "Shortcuts",
                    "Shows bookmarks and recent pages on new tabs, under the search field.",
                    toggle("Shortcuts", p.shortcuts, Command::SetShortcuts(!p.shortcuts), t),
                ),
                (
                    "New tab picture",
                    if s.picture_missing {
                        "The picture can’t be read. It may have been moved or deleted."
                    } else {
                        "One of your own, behind new tabs. It stays where it is."
                    },
                    wallpaper(p, t),
                ),
                (
                    "Picture brightness",
                    "How much of the picture shows through.",
                    segmented(
                        "Picture brightness",
                        &[30, 60, 80, 100],
                        (p.picture_light * 100.0).round() as u8,
                        |light| match light {
                            30 => "Faint",
                            60 => "Soft",
                            80 => "Clear",
                            _ => "Full",
                        },
                        Command::SetPictureLight,
                        t,
                    ),
                ),
            ],
        ),
        (
            "Browsing",
            vec![
                (
                    "Open with",
                    "New tab keeps workspaces and pinned tabs.",
                    segmented("Open with", &Startup::ALL, p.startup, Startup::name, Command::SetStartup, t),
                ),
                (
                    "Search with",
                    "Used when what you type isn’t an address.",
                    segmented(
                        "Search with",
                        &SearchProvider::ALL,
                        p.search,
                        SearchProvider::name,
                        Command::SetSearch,
                        t,
                    ),
                ),
                (
                    "Your own search engines",
                    "Typed as a keyword and an address with %s in it. The keyword before a search uses that engine once.",
                    engines(s, t),
                ),
            ],
        ),
        (
            "Profiles and files",
            vec![
                (
                    "Profiles",
                    "Separate tabs, history, settings and sign-ins, each in a window of its own.",
                    button("profiles", "Open", t.text, Command::ShowPage(InternalPage::Profiles), t),
                ),
                (
                    "Take along",
                    "Settings and worksets, or the open tabs, as a file for another profile or PC. Taking one in replaces the settings and adds the rest.",
                    row()
                        .gap(8.0)
                        .child(button("export-settings", "Save settings", t.text, Command::ExportSettings, t))
                        .child(button("export-tabs", "Save tabs", t.text, Command::ExportTabs, t))
                        .child(button("import-portable", "Take in", t.text, Command::ImportPortable, t)),
                ),
            ],
        ),
        (
            "Keyboard and mouse",
            vec![
                (
                    "Shortcuts and gestures",
                    "See and change the keys, and what dragging with the right button does.",
                    button("keyboard", "Open", t.text, Command::ShowPage(InternalPage::Keyboard), t),
                ),
                (
                    "Ctrl Tab goes to the last used tab",
                    "Press it again soon to go further back. Off, it goes down the list.",
                    toggle(
                        "Ctrl Tab goes to the last used tab",
                        p.recent_tabs,
                        Command::SetRecentTabs(!p.recent_tabs),
                        t,
                    ),
                ),
            ],
        ),
        ("Downloads", vec![("Save files to", "Auren never opens a downloaded file by itself.", download_folder(p, t))]),
        (
            "Memory and power",
            vec![
                (
                    "Background tabs",
                    match p.memory {
                        Memory::Performance => {
                            "Pages keep running out of sight, and switching back is instant. They unload only if this PC has \
                         almost no memory left."
                        }
                        Memory::Balanced => {
                            "Pages pause after 10 minutes out of sight and unload after 2 hours, sooner if memory is short, \
                         unless they play, download, may be in a call, are pinned or hold something you typed."
                        }
                        Memory::Saver => {
                            "Pages pause after 30 seconds out of sight and unload after 15 minutes, sooner if memory is short, \
                         unless they play, download, may be in a call, are pinned or hold something you typed."
                        }
                    },
                    segmented("Background tabs", &Memory::ALL, p.memory, Memory::name, Command::SetMemory, t),
                ),
                (
                    "Save power",
                    match p.power {
                        Power::Off => "On its battery, Auren does the same as on mains.",
                        Power::Auto => {
                            "While Windows saves power, glass is simpler and pages out of sight pause within a minute."
                        }
                        Power::Battery => {
                            "On the battery, glass is simpler and pages out of sight pause within a minute."
                        }
                    },
                    segmented("Save power", &Power::ALL, p.power, Power::name, Command::SetPower, t),
                ),
            ],
        ),
        (
            "Privacy",
            vec![
                (
                    "Auren Shield",
                    "Blocks advertisements and trackers by lists you choose.",
                    button("shield", "Open", t.text, Command::ShowPage(InternalPage::Shield), t),
                ),
                (
                    "Tracking prevention",
                    match p.tracking {
                        Tracking::Basic => "The web engine blocks only trackers known to be harmful.",
                        Tracking::Balanced => "The web engine blocks trackers from sites you haven’t visited.",
                        Tracking::Strict => {
                            "The web engine blocks most trackers from every site. Some pages may not work."
                        }
                    },
                    segmented(
                        "Tracking prevention",
                        &Tracking::ALL,
                        p.tracking,
                        Tracking::name,
                        Command::SetTracking,
                        t,
                    ),
                ),
                (
                    "History",
                    "Kept only on this PC, until you clear it.",
                    danger("clear-history", "Clear history", Command::ClearHistory),
                ),
                (
                    "Site permissions",
                    "Camera, microphone, location and other things sites may ask for.",
                    button("permissions", "Review", t.text, Command::ShowPage(InternalPage::Permissions), t),
                ),
                (
                    "Cache",
                    "Copies of pages and pictures that make sites open faster. Clearing them signs you out of nothing.",
                    button("clear-cache", "Clear cache", t.text, Command::ClearCache, t),
                ),
                (
                    "Cookies and site data",
                    "Kept in Auren’s own folder, apart from other browsers.",
                    danger("clear-site-data", "Clear data", Command::ClearSiteData),
                ),
            ],
        ),
    ]
}

fn settings(s: &Shell, t: &Theme) -> El {
    let query = s.filter.text.trim().to_lowercase();
    page("Settings", |mut column| {
        column = column.child(heading("Settings", t)).child(filter_box(s, "Filter settings", t));
        let mut any = false;
        for (name, list) in all_settings(s, t) {
            // A section's own name finds all of it.
            let whole = matches(&query, name, "");
            let mut found =
                list.into_iter().filter(|(title, about, _)| whole || matches(&query, title, about)).peekable();
            if found.peek().is_none() {
                continue;
            }
            any = true;
            column = column.child(section(name, t));
            for (title, about, control) in found {
                column = column.child(setting(title, about, control, t));
            }
        }
        if any { column } else { column.child(empty("No settings match.", t)) }
    })
}

fn engines(s: &Shell, t: &Theme) -> El {
    let p = &s.browser.prefs;
    let one = |engine: &SearchEngine| {
        let used = p.engine.as_ref() == Some(&engine.keyword);
        let remove = Command::RemoveEngine(engine.keyword.clone());
        let label = format!("Remove {}", engine.name());
        row()
            .key(format!("engine-{}", engine.keyword))
            .w_full()
            .h(30.0)
            .gap(8.0)
            .center_y()
            .child(text(engine.keyword.clone()).font(STRONG).color(t.text))
            .child(text(engine.name()).font(LABEL).color(t.muted).grow(1.0).min_w(0.0).truncate())
            .child(if used {
                text("Used always").font(SMALL).color(t.accent)
            } else {
                chip("use-engine".to_owned(), "Use always", Command::UseEngine(engine.keyword.clone()), t)
            })
            .child(row_button("remove-engine", label, Glyph::Close, t.muted, remove, t))
    };
    let typing = field(&s.engine_edit, "engine", "Keyword and address", LABEL, t)
        .grow(1.0)
        .min_h(24.0)
        .placeholder("w https://en.wikipedia.org/w/index.php?search=%s", t.muted)
        .on_submit(|s: &mut Shell, tx: &mut Tx| s.run(Command::AddEngine, tx))
        .on_edit(|s: &mut Shell| &mut s.engine_edit);
    let field =
        row().h(34.0).px(10.0).grow(1.0).min_w(0.0).center_y().radius(9.0).fill(t.field).border(1.0, t.hairline);
    col()
        .w(360.0)
        .gap(4.0)
        .children(p.engines.iter().map(one))
        .child(row().w_full().gap(8.0).center_y().child(field.child(typing)).child(button(
            "add-engine",
            "Add",
            t.text,
            Command::AddEngine,
            t,
        )))
        .children(
            (!s.engine_says.is_empty()).then(|| text(s.engine_says).role("status").font(SMALL).color(t.danger).wrap()),
        )
}

pub fn section(title: &str, t: &Theme) -> El {
    text(title.to_owned()).font(HEADING).color(t.text).mt(30.0).mb(4.0)
}

pub fn setting(title: &str, about: &str, control: El, t: &Theme) -> El {
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .py(12.0)
                .gap(20.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(text(title.to_owned()).font(BODY).color(t.text))
                        .child(text(about.to_owned()).font(LABEL).color(t.muted).wrap()),
                )
                .child(control.shrink_by(0.0)),
        )
        .child(hairline(t))
}

// Library.

pub fn filter_box(s: &Shell, label: &'static str, t: &Theme) -> El {
    row()
        .key("filter-box")
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(10.0)
        .fill(t.field)
        .border(1.0, t.hairline)
        .mt(20.0)
        .mb(8.0)
        .child(glyph(Glyph::Search, t.muted))
        .child(
            field(&s.filter, "filter", label, BODY, t)
                .min_h(24.0)
                .grow(1.0)
                .placeholder(label, t.muted)
                .on_edit(|s: &mut Shell| &mut s.filter),
        )
}

pub fn empty(line: &str, t: &Theme) -> El {
    text(line.to_owned()).font(BODY).color(t.muted).wrap().mt(16.0)
}

fn history(s: &Shell, t: &Theme) -> El {
    let library = &s.browser.library;
    let query = s.filter.text.trim().to_lowercase();
    page("History", |mut column| {
        let mut top = row().w_full().center_y().child(heading("History", t)).child(spacer());
        if library.visits().next().is_none() {
            return column.child(top).child(empty("Pages you visit are listed here.", t));
        }
        top = top
            .gap(8.0)
            .child(button("clear-hour", "Clear last hour", t.text, Command::ClearLastHour, t))
            .child(button("clear-history", "Clear all", t.danger, Command::ClearHistory, t));
        column = column.child(top).child(filter_box(s, "Filter history", t));
        let today = Local::now().date_naive();
        let mut day = None;
        let mut found = library.visits().filter(|v| matches(&query, &v.title, &v.url)).peekable();
        if found.peek().is_none() {
            return column.child(empty("No visits match.", t));
        }
        for (i, visit) in found.by_ref().take(MOST_VISITS).enumerate() {
            let when = local(visit);
            let date = when.map(|w| w.date_naive());
            if date != day {
                day = date;
                column = column.child(
                    text(date.map_or_else(String::new, |d| day_name(d, today)))
                        .font(HEADING)
                        .color(t.accent)
                        .mt(18.0)
                        .mb(4.0),
                );
            }
            let Some(location) = Location::from_url(&visit.url) else { continue };
            let time = when.map_or_else(String::new, |w| w.format("%H:%M").to_string());
            column = column.child(
                row()
                    .key(format!("row-{i}"))
                    .w_full()
                    .center_y()
                    .child(text(time).font(SMALL).color(t.muted).w(44.0))
                    .child(
                        link_row(
                            format!("visit-{i}"),
                            site_mark(s, &visit.url, Glyph::Globe, t),
                            &visit.title,
                            &visit.url,
                            location,
                            t,
                        )
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(row_button(
                        "remove",
                        format!("Remove {}", visit.title),
                        Glyph::Close,
                        t.disabled,
                        Command::RemoveVisit(visit.url.clone(), visit.at),
                        t,
                    )),
            );
        }
        if found.next().is_some() {
            column = column.child(empty("Older visits are kept. Filter to find them.", t));
        }
        column
    })
}

fn local(visit: &Visit) -> Option<DateTime<Local>> {
    let utc = DateTime::from_timestamp(i64::try_from(visit.at).ok()?, 0)?;
    Some(utc.with_timezone(&Local))
}

fn day_name(day: NaiveDate, today: NaiveDate) -> String {
    match (today - day).num_days() {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => day.format("%A").to_string(),
        _ => day.format("%-d %B %Y").to_string(),
    }
}

fn bookmarks(s: &Shell, t: &Theme) -> El {
    let library = &s.browser.library;
    let all = library.bookmarks();
    let query = s.filter.text.trim().to_lowercase();
    page("Bookmarks", |mut column| {
        let mut top = row().w_full().gap(8.0).center_y().child(heading("Bookmarks", t)).child(spacer());
        top = top.child(button("import", "Import", t.text, Command::ImportBookmarks, t));
        if !all.is_empty() {
            top = top.child(button("export", "Export", t.text, Command::ExportBookmarks, t));
        }
        column = column.child(top);
        if !s.outcome.is_empty() {
            column =
                column.child(text(s.outcome.clone()).role("status").font(LABEL).color(t.muted).wrap().w_full().mt(8.0));
        }
        if all.is_empty() {
            return column.child(empty(
                "Press Ctrl D on a page to keep it here, or import a file that another browser exported.",
                t,
            ));
        }
        column = column.child(filter_box(s, "Filter bookmarks", t));
        let mut any = false;
        for folder in std::iter::once("").chain(library.folders()) {
            // A folder's own name finds all of it.
            let whole = !folder.is_empty() && matches(&query, folder, "");
            let mut found = all
                .iter()
                .enumerate()
                .filter(|(_, b)| b.folder == folder && (whole || matches(&query, &b.title, &b.url)))
                .peekable();
            if found.peek().is_none() {
                continue;
            }
            any = true;
            if !folder.is_empty() {
                column = column.child(folder_row(s, folder, t));
            }
            for (i, b) in found {
                let Some(location) = Location::from_url(&b.url) else { continue };
                column = column.child(bookmark_row(s, i, b, location, t));
                if s.filing.as_ref() == Some(&b.url) {
                    column = column.child(folder_choice(b, &library.folders(), t));
                }
            }
        }
        if any { column } else { column.child(empty("No bookmarks match.", t)) }
    })
}

fn folder_row(s: &Shell, folder: &str, t: &Theme) -> El {
    let what = Retitled::Folder(folder.to_owned());
    if let Some((_, edit)) = s.retitle.as_ref().filter(|(renamed, _)| *renamed == what) {
        return retitle_row(edit, Glyph::Folder, "Folder name", t).mt(18.0);
    }
    row()
        .key(format!("folder-{folder}"))
        .w_full()
        .h(38.0)
        .mt(18.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .child(glyph(Glyph::Folder, t.accent))
        .child(text(folder.to_owned()).font(STRONG).color(t.text).grow(1.0).min_w(0.0).truncate())
        .child(row_button(
            "rename-folder",
            format!("Rename folder {folder}"),
            Glyph::Edit,
            t.muted,
            Command::RenameFolder(folder.to_owned()),
            t,
        ))
}

fn bookmark_row(s: &Shell, i: usize, b: &Bookmark, location: Location, t: &Theme) -> El {
    let what = Retitled::Bookmark(b.url.clone());
    if let Some((_, edit)) = s.retitle.as_ref().filter(|(renamed, _)| *renamed == what) {
        return retitle_row(edit, Glyph::Bookmark, "Bookmark name", t);
    }
    let does =
        |key, verb: &str, icon, command| row_button(key, format!("{verb} {}", b.title), icon, t.muted, command, t);
    row()
        .key(format!("row-{i}"))
        .w_full()
        .gap(4.0)
        .center_y()
        .child(
            link_row(format!("bookmark-{i}"), site_mark(s, &b.url, Glyph::Bookmark, t), &b.title, &b.url, location, t)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(does("file", "Choose a folder for", Glyph::Folder, Command::ChooseFolder(b.url.clone())))
        .child(does("rename", "Rename", Glyph::Edit, Command::RenameBookmark(b.url.clone())))
        .child(does("remove", "Remove", Glyph::Close, Command::RemoveBookmark(b.url.clone())))
}

/// The folders a bookmark could go to, under its row.
fn folder_choice(b: &Bookmark, folders: &[&str], t: &Theme) -> El {
    let to = |folder: &str| Command::FileBookmark(b.url.clone(), folder.to_owned());
    let mut line = row().key("folders").role("group").label("Folder").w_full().flex_wrap().gap(8.0).px(40.0).py(8.0);
    if !b.folder.is_empty() {
        line = line.child(chip("no-folder".to_owned(), "No folder", to(""), t));
    }
    for folder in folders.iter().filter(|f| **f != b.folder) {
        line = line.child(chip(format!("to-{folder}"), folder, to(folder), t));
    }
    line.child(chip("new-folder".to_owned(), "New folder", Command::NewFolder(b.url.clone()), t))
}

pub fn chip(key: String, label: &str, command: Command, t: &Theme) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(14.0)
        .fill(t.field)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(command))
        .child(text(label.to_owned()).font(LABEL).color(t.text).max_w(200.0).truncate())
}

// Downloads.

fn downloads(s: &Shell, t: &Theme) -> El {
    page("Downloads", |mut column| {
        let mut top = row().w_full().center_y().child(heading("Downloads", t)).child(spacer());
        if s.downloads.is_empty() {
            return column
                .child(top)
                .child(empty("Files you download are listed here until Auren closes. They stay in your folder.", t));
        }
        if s.downloads.iter().any(|d| !matches!(d.state, DownloadState::Running | DownloadState::Paused)) {
            top = top.child(button("clear-downloads", "Clear list", t.text, Command::ClearDownloads, t));
        }
        column = column.child(top.mb(12.0));
        for download in s.downloads.iter().rev() {
            column = column.child(download_row(download, s.speeds.get(&download.id).and_then(|speed| speed.rate), t));
        }
        column
    })
}

fn wallpaper(p: &Preferences, t: &Theme) -> El {
    let name = p.wallpaper.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned());
    row()
        .gap(8.0)
        .center_y()
        .children(name.map(|name| text(name).font(LABEL).color(t.muted).max_w(180.0).truncate()))
        .children(
            p.wallpaper.is_some().then(|| button("wallpaper-reset", "Remove", t.text, Command::ResetWallpaper, t)),
        )
        .child(button("wallpaper", "Choose", t.text, Command::ChooseWallpaper, t))
}

fn download_folder(p: &Preferences, t: &Theme) -> El {
    let name = p.download_folder.as_ref().map(|path| {
        path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
    });
    let shown = name.unwrap_or_else(|| "Downloads".to_owned());
    row()
        .gap(8.0)
        .center_y()
        .child(text(shown).font(LABEL).color(t.muted).max_w(180.0).truncate())
        .children(
            p.download_folder
                .is_some()
                .then(|| button("folder-reset", "Reset", t.text, Command::ResetDownloadFolder, t)),
        )
        .child(button("folder", "Change", t.text, Command::ChooseDownloadFolder, t))
}

/// Time left, in words.
fn left(seconds: f64) -> String {
    match seconds.ceil() as u64 {
        s @ 0..60 => format!("{s} s left"),
        s @ 60..3600 => format!("{} min left", s.div_ceil(60)),
        s => format!("{} h {} min left", s / 3600, s % 3600 / 60),
    }
}

fn permissions(s: &Shell, t: &Theme) -> El {
    page("Site permissions", |column| {
        let column = column.child(heading("Site permissions", t));
        let column = column.child(
            text("What you have allowed or blocked. A site not listed here has to ask.")
                .font(BODY)
                .color(t.muted)
                .wrap()
                .mt(8.0),
        );
        let Some(grants) = &s.grants else {
            return column
                .child(empty("Open any website first. The list is kept by the web engine, which starts with it.", t));
        };
        if grants.is_empty() {
            return column.child(empty("No site has been allowed or blocked.", t));
        }
        let mut column = column;
        let mut last = "";
        for (i, grant) in grants.iter().enumerate() {
            if grant.origin != last {
                last = &grant.origin;
                column = column.child(section(display_url(last), t));
            }
            let set = |allowed| Command::SetGrant(grant.origin.clone(), grant.permission, allowed);
            let (state, other, command) = if grant.allowed {
                ("Allowed", "Block", set(Some(false)))
            } else {
                ("Blocked", "Allow", set(Some(true)))
            };
            column = column.child(
                row()
                    .key(format!("grant-{i}"))
                    .w_full()
                    .py(10.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(text(grant.permission.name()).font(BODY).color(t.text).truncate())
                            .child(text(state).font(SMALL).color(if grant.allowed { t.accent } else { t.muted })),
                    )
                    .child(button("switch", other, t.text, command, t))
                    .child(button("reset", "Ask again", t.text, set(None), t)),
            );
        }
        column
    })
}

fn download_row(d: &Download, rate: Option<f64>, t: &Theme) -> El {
    let name = d.path.file_name().map_or_else(|| d.url.clone(), |n| n.to_string_lossy().into_owned());
    let progress = match d.total.filter(|&total| total > 0) {
        Some(total) => format!("{} of {}", size(d.received), size(total)),
        None => size(d.received),
    };
    let status = match d.state {
        DownloadState::Running => match (rate.filter(|&rate| rate >= 1.0), d.total) {
            (Some(rate), Some(total)) => {
                let time = left(total.saturating_sub(d.received) as f64 / rate);
                format!("{progress} · {}/s · {time}", size(rate as u64))
            }
            (Some(rate), None) => format!("{progress} · {}/s", size(rate as u64)),
            _ => progress,
        },
        DownloadState::Paused => format!("Paused at {progress}"),
        DownloadState::Done => size(d.received),
        DownloadState::Cancelled => "Cancelled".to_owned(),
        DownloadState::Failed => "Didn’t finish".to_owned(),
    };
    // Files a page made itself have no site in their address.
    let site = d.url.split_once("://").and_then(|(_, rest)| rest.split('/').next()).filter(|site| !site.is_empty());
    let about = site.map_or_else(|| status.clone(), |site| format!("{status} · {site}"));
    let mut line = row()
        .w_full()
        .py(10.0)
        .gap(14.0)
        .center_y()
        .child(glyph(Glyph::Download, if d.state == DownloadState::Running { t.accent } else { t.muted }))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(name).font(BODY).color(t.text).truncate())
                .child(text(about).font(SMALL).color(t.muted).truncate()),
        );
    line = match d.state {
        DownloadState::Running | DownloadState::Paused => {
            let (key, label, command) = if d.state == DownloadState::Running {
                ("pause", "Pause", Command::PauseDownload(d.id))
            } else {
                ("resume", "Resume", Command::ResumeDownload(d.id))
            };
            line.child(button(key, label, t.text, command, t)).child(button(
                "cancel",
                "Cancel",
                t.text,
                Command::CancelDownload(d.id),
                t,
            ))
        }
        DownloadState::Failed if d.resumable => {
            line.child(button("resume", "Resume", t.text, Command::ResumeDownload(d.id), t))
        }
        DownloadState::Done => line.child(button("reveal", "Show in folder", t.text, Command::RevealDownload(d.id), t)),
        _ => line,
    };
    let done = d.total.filter(|&total| total > 0).map_or(0.0, |total| d.received as f32 / total as f32);
    let rule = if matches!(d.state, DownloadState::Running | DownloadState::Paused) {
        row()
            .w_full()
            .h(2.0)
            .fill(t.hairline)
            .child(el().h(2.0).grow(done.clamp(0.001, 1.0)).fill(t.accent))
            .child(el().h(2.0).grow((1.0 - done).max(0.001)))
    } else {
        hairline(t)
    };
    col().key(format!("download-{}", d.id)).w_full().child(line).child(rule)
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if value < 10.0 { format!("{value:.1} {}", UNITS[unit]) } else { format!("{value:.0} {}", UNITS[unit]) }
}

pub fn retitle_row(edit: &TextEdit, icon: Glyph, label: &str, t: &Theme) -> El {
    row()
        .key("retitle")
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.well)
        .border(1.0, t.accent)
        .child(glyph(icon, t.muted))
        .child(
            field(edit, "retitle-input", label, LABEL, t)
                .grow(1.0)
                .on_edit_opt(|s: &mut Shell| s.retitle.as_mut().map(|(_, edit)| edit))
                .on_submit(|s: &mut Shell, tx: &mut Tx| s.finish_retitle(true, tx))
                .on_focus_lost(|s: &mut Shell, tx: &mut Tx| s.finish_retitle(true, tx)),
        )
}

// Resources.

fn resources(s: &Shell, t: &Theme) -> El {
    page("Resources", |mut column| {
        column = column.child(heading("Resources", t));
        let processes = &s.usage.processes;
        if processes.is_empty() {
            return column.child(empty("Nothing has been measured yet.", t));
        }
        let memory: u64 = processes.iter().map(|(p, _)| p.memory).sum();
        let cpu: Option<f64> = processes.iter().filter_map(|(_, share)| *share).reduce(|a, b| a + b);
        let count = match processes.len() {
            1 => "1 process".to_owned(),
            n => format!("{n} processes"),
        };
        let used = cpu.map_or_else(String::new, |cpu| format!(" · {} of the processor", percent(cpu)));
        let total = format!("{} in {count}{used}", size(memory));
        let free = s.usage.memory.map(|(free, all)| format!(" · {} of {} free on this PC", size(free), size(all)));
        let total = total + &free.unwrap_or_default();
        column = column.child(text(total).key("total").font(BODY).color(t.muted).mt(6.0)).child(section("Tabs", t));
        for workspace in s.browser.workspaces() {
            for tab in workspace.tabs().iter().filter(|tab| tab.location().is_web()) {
                column = column.child(tab_state(s, tab, t));
            }
        }
        if s.browser.library.awake().next().is_some() {
            column = column.child(section("Sites kept awake", t));
        }
        for site in s.browser.library.awake() {
            let forget = Command::SetAwake(site.to_owned(), false);
            column = column.child(
                row()
                    .key(format!("awake-{site}"))
                    .w_full()
                    .h(34.0)
                    .center_y()
                    .child(text(site.to_owned()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
                    .child(row_button("sleep", format!("Let {site} rest"), Glyph::Close, t.muted, forget, t)),
            );
        }
        column = column.child(section("Processes", t));
        let most = processes.iter().map(|(p, _)| p.memory).max().unwrap_or(1).max(1);
        for (process, share) in processes {
            let part = (process.memory as f32 / most as f32).clamp(0.005, 1.0);
            let bar = row()
                .grow(1.0)
                .h(4.0)
                .radius(2.0)
                .fill(t.field)
                .child(el().h(4.0).radius(2.0).grow(part).fill(t.accent))
                .child(el().h(4.0).grow((1.0 - part).max(0.001)));
            let figure = |value: String| text(value).font(LABEL).color(t.muted).w(72.0).align(Align::End);
            column = column.child(
                row()
                    .key(format!("process-{}", process.id))
                    .w_full()
                    .h(32.0)
                    .gap(14.0)
                    .center_y()
                    .child(text(process.role).font(LABEL).color(t.text).w(150.0).truncate())
                    .child(bar)
                    .child(figure(size(process.memory)))
                    .child(figure(share.map_or_else(String::new, percent))),
            );
        }
        column.child(
            text("Memory is what only that process uses. A website can have several processes, or share one.")
                .font(SMALL)
                .color(t.muted)
                .wrap()
                .mt(12.0),
        )
    })
}

fn tab_state(s: &Shell, tab: &Tab, t: &Theme) -> El {
    let id = tab.id();
    let shown = s.shown().contains(&id);
    let kept = s.pages.get(&id).and_then(|page| s.kept(page, tab));
    let performance = s.browser.prefs.memory == Memory::Performance;
    let (state, why, idle) = match s.pages.get(&id).map(|page| page.rest) {
        None => ("Not loaded", s.asleep.get(&id).copied().unwrap_or("loads when you go to it"), false),
        Some(_) if shown => ("On screen", "", false),
        Some(Rest::Paused { edited: true }) => ("Paused", "holds something you typed, so it stays loaded", true),
        Some(Rest::Paused { .. }) => match kept {
            Some(kept) => ("Paused", kept.why(), true),
            None if tab.pinned() => ("Paused", "pinned, so it stays loaded", true),
            None if tab.private() => ("Paused", "private, so it stays loaded", true),
            None => ("Paused", "out of sight", true),
        },
        Some(_) => match kept {
            Some(kept) => ("Kept awake", kept.why(), true),
            None if performance => ("Running", "out of sight, as Settings say", true),
            None => ("Running", "pauses if it stays out of sight", true),
        },
    };
    let line = row()
        .key(format!("state-{}", id.get()))
        .w_full()
        .h(34.0)
        .gap(12.0)
        .center_y()
        .child(text(tab.title()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
        .child(text(why).font(SMALL).color(t.muted).max_w(270.0).truncate())
        .child(text(state).font(LABEL).color(t.text));
    if idle && kept != Some(Kept::Capturing) {
        line.child(button("unload", "Unload", t.text, Command::Unload(id), t).h(26.0))
    } else {
        line
    }
}

fn percent(share: f64) -> String {
    format!("{:.1}%", share * 100.0)
}

// About.

fn about(s: &Shell, t: &Theme) -> El {
    let fact = |name: &str, value: String| {
        row()
            .w_full()
            .py(8.0)
            .gap(16.0)
            .child(text(name.to_owned()).font(LABEL).color(t.muted).w(130.0))
            .child(text(value).font(LABEL).color(t.text).grow(1.0).min_w(0.0).wrap())
    };
    let engine = s.engine_description().unwrap_or_else(|| "None found. Web pages can’t be shown.".to_owned());
    page("About Auren", |column| {
        let column = column
            .child(
                row().w_full().gap(16.0).center_y().child(mark(52.0, t)).child(
                    col()
                        .child(heading("Auren", t))
                        .child(text("An independent browser, in early development.").font(BODY).color(t.muted)),
                ),
            )
            .child(el().h(20.0))
            .child(fact("Version", format!("{} ({})", env!("CARGO_PKG_VERSION"), build())))
            .child(fact("Interface", "Rune, drawn natively in Rust".to_owned()))
            .child(fact("Web engine", engine))
            .child(fact("Open now", tab_count(s)))
            .child(fact("Profile", s.profile.clone()));
        column.child(
            row()
                .gap(8.0)
                .mt(18.0)
                .child(button(
                    "keyboard",
                    "Keyboard and gestures",
                    t.text,
                    Command::ShowPage(InternalPage::Keyboard),
                    t,
                ))
                .child(button("settings", "Settings", t.text, Command::ShowPage(InternalPage::Settings), t)),
        )
    })
}

// Appearance.

/// What Auren looks like, with each choice shown as it would be.
fn appearance(s: &Shell, t: &Theme) -> El {
    let p = &s.browser.prefs;
    page("Appearance", |column| {
        let mut column = column.child(heading("Appearance", t)).child(preview(s, t));
        column = column.child(section("Material", t)).child(
            row().key("materials").role("radiogroup").label("Material").w_full().gap(10.0).py(8.0).children(
                Material::ALL.into_iter().map(|material| {
                    let look = Theme::new(if t.dark { DARK } else { LIGHT }, material, false);
                    let chosen = p.material == material;
                    let tile = col()
                        .key(material.name())
                        .role("radio")
                        .label(material.name())
                        .checked(chosen)
                        .focusable(true)
                        .press_on_return()
                        .grow(1.0)
                        .flex_basis(0.0)
                        .h(76.0)
                        .padding(8.0)
                        .gap(5.0)
                        .radius(12.0)
                        .fill(look.panel.alpha(1.0))
                        .on_press(runs(Command::SetMaterial(material)))
                        .child(glass(el().w_full().h(16.0).radius(5.0), &look))
                        .child(el().w_full().h(6.0).radius(3.0).fill(look.hover))
                        .child(spacer())
                        .child(text(material.name()).font(SMALL).color(look.text).truncate());
                    if chosen { tile.border(1.5, t.accent) } else { rim(tile, 0.7, t) }
                }),
            ),
        );
        for (name, list) in all_settings(s, t).into_iter().take(1) {
            column = column.child(section(name, t));
            for (title, about, control) in list.into_iter().filter(|(title, ..)| *title != "Material") {
                column = column.child(setting(title, about, control, t));
            }
        }
        column
    })
}

const DARK: auren_core::Appearance = auren_core::Appearance::Dark;
const LIGHT: auren_core::Appearance = auren_core::Appearance::Light;

/// A window in small, in the colours now chosen.
fn preview(s: &Shell, t: &Theme) -> El {
    let accent = t.workspace(s.browser.workspace().accent());
    let bar = |share: f32, ink| el().w(share).h(5.0).radius(2.5).fill(ink);
    let line = |share: f32| {
        row()
            .h(20.0)
            .px(7.0)
            .gap(7.0)
            .center_y()
            .child(el().size(8.0, 8.0).radius(2.5).fill(t.muted.alpha(0.6)))
            .child(bar(share, t.text.alpha(0.45)))
    };
    let side = col()
        .w(168.0)
        .h_full()
        .padding(9.0)
        .gap(4.0)
        .radius(PANEL_RADIUS * 0.7)
        .fill(t.panel.alpha(1.0))
        .child(row().h(22.0).gap(6.0).center_y().child(mark(14.0, t)).child(bar(38.0, t.text.alpha(0.7))))
        .child(row().h(20.0).px(7.0).center_y().radius(7.0).fill(t.well).child(bar(74.0, t.muted.alpha(0.6))))
        .child(line(64.0))
        .child(
            glass(row().h(22.0).px(7.0).gap(7.0).center_y().radius(7.0), t)
                .child(el().size(8.0, 8.0).radius(2.5).fill(accent))
                .child(bar(82.0, t.text.alpha(0.85))),
        )
        .child(line(56.0))
        .child(line(72.0));
    let light = [(0.0, accent.alpha(0.30)), (1.0, accent.alpha(0.0))];
    row()
        .key("preview")
        .role("img")
        .label("A window in the chosen colours")
        .w_full()
        .h(190.0)
        .mt(18.0)
        .padding(9.0)
        .radius(16.0)
        .fill(t.stage)
        .border(1.0, t.hairline)
        .child(rim(side, 1.0, t).shadow(6.0, 20.0, t.shadow))
        .child(el().key("light").grow(1.0).h_full().radius(12.0).radial_gradient([0.6, 0.0], [420.0, 220.0], light))
}

// Keyboard.

fn keyboard(s: &Shell, t: &Theme) -> El {
    let prefs = &s.browser.prefs;
    let query = s.filter.text.trim().to_lowercase();
    page("Keyboard and gestures", |column| {
        let mut top = row().w_full().gap(8.0).center_y().child(heading("Keyboard and gestures", t)).child(spacer());
        if !prefs.keys.is_empty() {
            top = top.child(button("reset-keys", "Restore all", t.text, Command::ResetKeys(None), t));
        }
        let mut column = column.child(top).child(
            text("Press a shortcut to change it. Keys that belong to Windows or to editing text can’t be taken.")
                .font(LABEL)
                .color(t.muted)
                .wrap()
                .mt(8.0),
        );
        column = column.child(filter_box(s, "Filter shortcuts", t));
        let mut last = "";
        let mut any = false;
        for action in ACTIONS {
            let keys: Vec<String> = keymap::keys_of(prefs, action).iter().map(|key| keymap::spelled(key)).collect();
            if !matches(&query, action.name, &keys.join(" ")) && !matches(&query, action.section, "") {
                continue;
            }
            any = true;
            if action.section != last {
                last = action.section;
                column = column.child(section(last, t));
            }
            column = column.child(shortcut_row(s, action, &keys, t));
        }
        if !any {
            column = column.child(empty("No shortcuts match.", t));
        }
        if !query.is_empty() {
            return column;
        }
        column = column.child(section("Mouse gestures", t)).child(setting(
            "Drag with the right button",
            "Over a page, press the right button, move and let go. A right click without moving still opens the menu.",
            toggle("Mouse gestures", prefs.gestures, Command::SetGestures(!prefs.gestures), t),
            t,
        ));
        if prefs.gestures {
            for (direction, name) in Direction::ALL.into_iter().zip(["Left", "Right", "Up", "Down"]) {
                let now = prefs.gesture_actions.get(direction.id()).map_or(direction.usual(), String::as_str);
                column = column.child(
                    row()
                        .key(format!("gesture-{}", direction.id()))
                        .role("radiogroup")
                        .label(format!("Drag {}", name.to_lowercase()))
                        .w_full()
                        .py(8.0)
                        .gap(6.0)
                        .center_y()
                        .child(text(name).font(BODY).color(t.text).w(72.0))
                        .child(row().grow(1.0).min_w(0.0).flex_wrap().gap(6.0).children(GESTURES.iter().map(
                            |&(id, label)| {
                                let command = Command::SetGesture(direction.id(), id);
                                let item =
                                    chip(format!("does-{id}"), label, command, t).role("radio").checked(id == now);
                                if id == now { item.border(1.0, t.accent) } else { item }
                            },
                        ))),
                );
            }
        }
        column
    })
}

/// What a gesture can do, by the action's id.
const GESTURES: [(&str, &str); 7] = [
    ("back", "Back"),
    ("forward", "Forward"),
    ("tab.new", "New tab"),
    ("tab.close", "Close tab"),
    ("tab.switch", "Quick switch"),
    ("reload", "Reload"),
    ("", "Nothing"),
];

fn shortcut_row(s: &Shell, action: &'static Action, keys: &[String], t: &Theme) -> El {
    let asking = s.asking == Some(action.id);
    let changed = s.browser.prefs.keys.contains_key(action.id);
    let shown = match keys {
        _ if asking => "Press keys, or Esc".to_owned(),
        [] => "None".to_owned(),
        keys => keys.join("  or  "),
    };
    let field = row()
        .key("keys")
        .role("button")
        .label(format!("{}: {shown}. Change", action.name))
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .min_w(108.0)
        .px(12.0)
        .center()
        .radius(8.0)
        .fill(t.field)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::AskKeys(action.id)))
        .child(text(shown).font(LABEL).color(if keys.is_empty() && !asking { t.muted } else { t.text }));
    let field = if asking { field.border(1.5, t.accent) } else { field.border(1.0, t.hairline) };
    let clear = (!keys.is_empty()).then(|| {
        let label = format!("Remove the keys of {}", action.name);
        row_button("clear", label, Glyph::Close, t.muted, Command::ClearKeys(action.id), t)
    });
    let reset = changed.then(|| {
        let label = format!("Restore the keys of {}", action.name);
        row_button("restore", label, Glyph::Reload, t.muted, Command::ResetKeys(Some(action.id)), t)
    });
    let line = row()
        .w_full()
        .h(40.0)
        .gap(6.0)
        .center_y()
        .child(text(action.name).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
        .children(reset)
        .child(field)
        .child(el().size(24.0, 24.0).children(clear));
    let says = (asking && !s.answer.is_empty())
        .then(|| text(s.answer.clone()).role("status").font(SMALL).color(t.danger).pb(8.0));
    col().key(format!("action-{}", action.id)).w_full().child(line).children(says)
}

fn build() -> &'static str {
    if cfg!(debug_assertions) { "debug" } else { "release" }
}

/// The local time as the new tab shows it.
pub fn clock() -> String {
    Local::now().format("%H:%M").to_string()
}

/// Seconds until the clock next changes.
pub fn until_next_minute() -> u64 {
    use chrono::Timelike;
    60 - u64::from(Local::now().second().min(59))
}
