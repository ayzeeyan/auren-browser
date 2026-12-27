//! The pages Auren draws itself.

use auren_core::{
    Bookmark, Dwell, InternalPage, Layout, Location, Material, Memory, Motion, Preferences, SearchProvider,
    SidebarMode, Startup, Tab, ThemePreference, Tracking, Visit, display_url, site,
};
use chrono::{DateTime, Local, NaiveDate};
use rune::{Align, El, ScrollSpec, SurfaceFit, TextEdit, Tx, col, el, row, spacer, text};

use crate::command::Command;
use crate::engine::{Download, DownloadState};
use crate::finder::matches;
use crate::glyph::{Glyph, glyph, mark};
use crate::sidebar::tab_count;
use crate::theme::{BODY, CLOCK, COLUMN_W, HEADING, INPUT, LABEL, MONOGRAM, RADIUS, SMALL, STRONG, TITLE, Theme};
use crate::widgets::{button, field, hairline, row_button, runs, segmented, toggle};
use crate::worksets;
use crate::{Kept, Rest, Retitled, Shell, SiteIcon};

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
    row()
        .key("search")
        .role("button")
        .label("Search or enter address")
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
        .child(
            text(format!("Search {} or enter an address", s.browser.prefs.search.name()))
                .font(INPUT)
                .color(t.muted)
                .truncate(),
        )
}

fn new_tab(s: &Shell, t: &Theme) -> El {
    let library = &s.browser.library;
    let mut column = col().w_full().max_w(600.0).items_center();
    column = column.child(if s.browser.prefs.clock {
        text(s.clock.clone()).key("clock").font(CLOCK).color(t.text)
    } else {
        mark(56.0, t.text, t.accent)
    });
    column = column.child(search_field(s, t).fill(t.overlay).mt(24.0));

    let favourites: Vec<El> = library
        .bookmarks()
        .iter()
        .filter_map(|b| Some((b, Location::from_url(&b.url)?)))
        .take(if s.browser.prefs.shortcuts { FAVOURITES } else { 0 })
        .enumerate()
        .map(|(i, (b, location))| favourite(i, b, location, s.site_icon(&b.url), t))
        .collect();
    let some = !favourites.is_empty();
    if some {
        column =
            column.child(row().key("favourites").w_full().justify_center().gap(12.0).mt(28.0).children(favourites));
    }

    let mut seen: Vec<&str> = library.bookmarks().iter().map(|b| b.url.as_str()).collect();
    let mut recent = Vec::new();
    for visit in library.visits() {
        if recent.len() == RECENT || !s.browser.prefs.shortcuts {
            break;
        }
        if !seen.contains(&visit.url.as_str()) {
            seen.push(&visit.url);
            recent.extend(Location::from_url(&visit.url).map(|location| (visit, location)));
        }
    }
    if !recent.is_empty() {
        let rows = recent.into_iter().enumerate().map(|(i, (v, location))| {
            link_row(format!("recent-{i}"), site_mark(s, &v.url, Glyph::History, t), &v.title, &v.url, location, t)
        });
        let list = col().key("recent").w_full().mt(24.0).padding(6.0).radius(14.0).children(rows);
        let list = if s.picture.is_some() { list.fill(t.stage.alpha(0.82)) } else { list };
        column = column.child(list);
    } else if !some && s.browser.prefs.shortcuts {
        column = column.child(
            text("Bookmark pages with Ctrl D and they appear here.")
                .font(LABEL)
                .color(t.muted)
                .align(Align::Center)
                .wrap()
                .w_full()
                .mt(20.0),
        );
    }

    let page = col().role("document").label("New tab").w_full().center().px(32.0);
    match &s.picture {
        // The veil keeps the clock and labels readable over any picture.
        Some(picture) => {
            let whole = || el().absolute(0.0, 0.0).w_full().h_full();
            page.child(whole().key("wallpaper").pixels_fit(picture, SurfaceFit::Fill))
                .child(whole().key("veil").fill(t.stage.alpha(if t.dark { 0.42 } else { 0.55 })))
        }
        // Light from above in the workspace's colour. It is drawn once, not animated.
        // Light themes go without: so pale a slope shows as rings.
        None if t.glows && t.dark => {
            let light = t.workspace(s.browser.workspace().accent());
            let fade = [(0.0, light.alpha(0.13)), (0.45, light.alpha(0.05)), (1.0, light.alpha(0.0))];
            page.radial_gradient([0.5, -0.05], [820.0, 520.0], fade)
        }
        None => page,
    }
    .child(column)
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
                    "Animation",
                    "Reduced replaces movement with short fades.",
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
                    },
                    segmented("Sidebar", &SidebarMode::ALL, p.sidebar(), SidebarMode::name, Command::SetSidebar, t),
                ),
                (
                    "Sleek reveal",
                    "How soon a hidden sidebar comes out when the pointer rests at the edge.",
                    segmented("Sleek reveal", &Dwell::ALL, p.sidebar_dwell, Dwell::name, Command::SetDwell, t),
                ),
                (
                    "Clock",
                    "Shows the time on new tabs, above the search field.",
                    toggle("Clock", p.clock, Command::SetClock(!p.clock), t),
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
            ],
        ),
        ("Downloads", vec![("Save files to", "Auren never opens a downloaded file by itself.", download_folder(p, t))]),
        (
            "Memory",
            vec![(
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
            )],
        ),
        (
            "Privacy",
            vec![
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

pub fn section(title: &str, t: &Theme) -> El {
    text(title.to_owned()).font(HEADING).color(t.text).mt(30.0).mb(4.0)
}

fn setting(title: &str, about: &str, control: El, t: &Theme) -> El {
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

fn filter_box(s: &Shell, label: &'static str, t: &Theme) -> El {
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

fn chip(key: String, label: &str, command: Command, t: &Theme) -> El {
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
                row().w_full().gap(16.0).center_y().child(mark(48.0, t.text, t.accent)).child(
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
            .child(section("Keyboard", t));
        Command::SHORTCUTS.iter().fold(column, |column, (keys, label)| {
            column.child(
                row()
                    .w_full()
                    .h(32.0)
                    .center_y()
                    .child(text(*label).font(LABEL).color(t.text).grow(1.0))
                    .child(text(*keys).font(LABEL).color(t.muted)),
            )
        })
    })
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
