//! The pages Auren draws itself.

use auren_core::{InternalPage, Location, Motion, SearchProvider, Startup, ThemePreference, Visit, display_url};
use chrono::{DateTime, Local, NaiveDate};
use rune::{Align, El, ScrollSpec, col, el, row, spacer, text};

use crate::Shell;
use crate::command::Command;
use crate::finder::matches;
use crate::glyph::{Glyph, glyph, mark};
use crate::sidebar::tab_count;
use crate::theme::{BODY, CLOCK, COLUMN_W, HEADING, INPUT, LABEL, RADIUS, SMALL, TITLE, Theme};
use crate::widgets::{button, field, hairline, row_button, runs, segmented, toggle};

/// History rows drawn at once. Older visits are still found by typing in the filter.
const MOST_VISITS: usize = 150;

pub fn view(page: InternalPage, s: &Shell, t: &Theme) -> El {
    match page {
        InternalPage::NewTab => new_tab(s, t),
        InternalPage::Settings => settings(s, t),
        InternalPage::History => history(s, t),
        InternalPage::Bookmarks => bookmarks(s, t),
        InternalPage::About => about(s, t),
    }
}

/// A scrolling page with one centred column.
fn page(title: &str, column: impl FnOnce(El) -> El) -> El {
    col()
        .role("document")
        .label(title)
        .w_full()
        .scroll(ScrollSpec::default())
        .items_center()
        .child(column(col().key("column").w_full().max_w(COLUMN_W + 64.0).px(32.0).pt(40.0).pb(48.0)))
}

fn heading(title: &str, t: &Theme) -> El {
    text(title.to_owned()).font(TITLE).color(t.text)
}

// New tab.

fn new_tab(s: &Shell, t: &Theme) -> El {
    let search = row()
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
        );
    let mut column =
        col().w_full().max_w(560.0).child(row().w_full().justify_center().child(if s.browser.prefs.clock {
            text(s.clock.clone()).key("clock").font(CLOCK).color(t.text)
        } else {
            mark(56.0, t.text, t.accent)
        }));
    column = column.child(search.mt(24.0));
    let tiles = shortcuts(s);
    if tiles.is_empty() {
        column = column.child(
            text("Bookmark pages with Ctrl D and they appear here.")
                .font(LABEL)
                .color(t.muted)
                .align(Align::Center)
                .wrap()
                .w_full()
                .mt(20.0),
        );
    } else {
        let list =
            tiles.into_iter().enumerate().fold(col().w_full().mt(16.0).gap(1.0), |list, (i, (icon, url, title))| {
                let Some(location) = Location::from_url(&url) else { return list };
                list.child(link_row(format!("recent-{i}"), icon, &title, &url, location, t))
            });
        column = column.child(list);
    }
    col().role("document").label("New tab").w_full().center().px(32.0).child(column)
}

/// Bookmarks first, then recent pages that are not bookmarked.
fn shortcuts(s: &Shell) -> Vec<(Glyph, String, String)> {
    let library = &s.browser.library;
    let mut out: Vec<(Glyph, String, String)> =
        library.bookmarks().iter().take(4).map(|b| (Glyph::Bookmark, b.url.clone(), b.title.clone())).collect();
    for visit in library.visits() {
        if out.len() >= 6 {
            break;
        }
        if !out.iter().any(|(_, url, _)| *url == visit.url) {
            out.push((Glyph::History, visit.url.clone(), visit.title.clone()));
        }
    }
    out
}

fn link_row(key: String, icon: Glyph, title: &str, url: &str, location: Location, t: &Theme) -> El {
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
        .child(glyph(icon, t.muted))
        .child(text(title.to_owned()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
        .child(text(shown.to_owned()).font(SMALL).color(t.muted).max_w(220.0).truncate())
}

// Settings.

fn settings(s: &Shell, t: &Theme) -> El {
    let p = &s.browser.prefs;
    page("Settings", |column| {
        column
            .child(heading("Settings", t))
            .child(section("Appearance", t))
            .child(setting(
                "Theme",
                "System follows Windows.",
                segmented("Theme", &ThemePreference::ALL, p.theme, ThemePreference::name, Command::SetTheme, t),
                t,
            ))
            .child(setting(
                "Animation",
                "Reduced replaces movement with short fades.",
                segmented("Animation", &Motion::ALL, p.motion, Motion::name, Command::SetMotion, t),
                t,
            ))
            .child(setting(
                "Sidebar",
                "Ctrl B folds it to icons. Drag its edge to resize it.",
                toggle("Show sidebar labels", p.sidebar_open, Command::ToggleSidebar, t),
                t,
            ))
            .child(section("Startup", t))
            .child(setting(
                "Open with",
                "New tab keeps workspaces and pinned tabs.",
                segmented("Open with", &Startup::ALL, p.startup, Startup::name, Command::SetStartup, t),
                t,
            ))
            .child(section("New tab", t))
            .child(setting(
                "Clock",
                "Shows the time above the search field.",
                toggle("Clock", p.clock, Command::SetClock(!p.clock), t),
                t,
            ))
            .child(section("Search", t))
            .child(setting(
                "Search with",
                "Used when what you type isn’t an address.",
                segmented("Search with", &SearchProvider::ALL, p.search, SearchProvider::name, Command::SetSearch, t),
                t,
            ))
            .child(section("Privacy", t))
            .child(setting(
                "History",
                "Stored only on this PC.",
                button("clear-history", "Clear history", t.danger, Command::ClearHistory, t),
                t,
            ))
    })
}

fn section(title: &str, t: &Theme) -> El {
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

fn empty(line: &str, t: &Theme) -> El {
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
        top = top.child(button("clear-history", "Clear history", t.danger, Command::ClearHistory, t));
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
                row().w_full().center_y().child(text(time).font(SMALL).color(t.muted).w(44.0)).child(
                    link_row(format!("visit-{i}"), Glyph::Globe, &visit.title, &visit.url, location, t)
                        .grow(1.0)
                        .min_w(0.0),
                ),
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
    let all = s.browser.library.bookmarks();
    let query = s.filter.text.trim().to_lowercase();
    page("Bookmarks", |mut column| {
        column = column.child(heading("Bookmarks", t));
        if all.is_empty() {
            return column.child(empty("Press Ctrl D on a page to keep it here.", t));
        }
        column = column.child(filter_box(s, "Filter bookmarks", t));
        let mut any = false;
        for (i, b) in all.iter().enumerate().filter(|(_, b)| matches(&query, &b.title, &b.url)) {
            let Some(location) = Location::from_url(&b.url) else { continue };
            any = true;
            column = column.child(
                row()
                    .key(format!("row-{i}"))
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(
                        link_row(format!("bookmark-{i}"), Glyph::Bookmark, &b.title, &b.url, location, t)
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(row_button(
                        "remove",
                        format!("Remove {}", b.title),
                        Glyph::Close,
                        t.muted,
                        Command::RemoveBookmark(b.url.clone()),
                        t,
                    )),
            );
        }
        if any { column } else { column.child(empty("No bookmarks match.", t)) }
    })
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
