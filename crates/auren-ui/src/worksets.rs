//! Worksets: the page they are made and opened on, and the note that offers to undo.

use std::collections::HashSet;

use auren_core::{Arrangement, Beside, Opened, Tab, TabId, Workset, site};
use rune::{El, TextEdit, Tx, col, el, row, spacer, text};

use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::pages::{chip, empty, heading, page as scrolled, retitle_row, section, site_mark};
use crate::theme::{BODY, LABEL, RADIUS, SMALL, STRONG, Theme};
use crate::widgets::{button, field, overlay, row_button, runs};
use crate::{Retitled, Shell};

/// How long the note offering to undo stays, in seconds.
pub const NOTE: f64 = 10.0;

/// A workset being put together.
pub struct Draft {
    pub name: TextEdit,
    pub left_out: HashSet<TabId>,
}

/// What can be taken back.
#[derive(Clone)]
pub enum Undo {
    /// What was opened, and its name.
    Opened(String, Opened),
    Saved(String),
    Removed(usize, Workset),
    /// Tabs that were closed at once.
    Closed(Vec<TabId>),
    /// A tab that was opened for a link.
    Arrived(TabId),
    /// Addresses that were not bookmarked before.
    Bookmarked(Vec<String>),
    /// A bookmark that was moved, and where it was.
    Sorted(String, Beside),
    /// A rule that hides something, as Shield keeps it.
    Hidden(String),
    /// A site Shield was told to leave alone for now.
    Fixed(String),
    /// What was moved, in words, where everything was before, and the tab to go back to.
    Moved(String, Arrangement, Option<TabId>),
    /// What was tidied, in words, the tabs that closed, and where the others were.
    Tidied(String, Vec<TabId>, Arrangement),
}

impl Undo {
    pub fn says(&self) -> String {
        match self {
            Self::Hidden(_) => "Hidden on this site from now on".to_owned(),
            Self::Fixed(site) => format!("Shield is paused on {site}"),
            Self::Moved(what, ..) | Self::Tidied(what, ..) => what.clone(),
            Self::Closed(ids) => format!("Closed {}", tabs(ids.len())),
            Self::Arrived(_) => "Opened a link".to_owned(),
            Self::Sorted(..) => "Moved a bookmark".to_owned(),
            Self::Bookmarked(urls) if urls.len() == 1 => "Bookmarked 1 page".to_owned(),
            Self::Bookmarked(urls) => format!("Bookmarked {} pages", urls.len()),
            Self::Opened(name, opened) => match (opened.added.len(), opened.already) {
                (0, _) => format!("{name} was open already"),
                (n, 0) => format!("Opened {} from {name}", tabs(n)),
                (n, old) => format!("Opened {} from {name}. {old} open already", tabs(n)),
            },
            Self::Saved(name) => format!("Saved {name}"),
            Self::Removed(_, set) => format!("Removed {}", set.name()),
        }
    }
}

pub fn tabs(n: usize) -> String {
    if n == 1 { "1 tab".to_owned() } else { format!("{n} tabs") }
}

pub fn page(s: &Shell, t: &Theme) -> El {
    let sets = s.browser.library.worksets();
    scrolled("Worksets", |mut column| {
        let mut top = row().w_full().gap(8.0).center_y().child(heading("Worksets", t)).child(spacer());
        if s.draft.is_none() && s.browser.workset_tabs().next().is_some() {
            top = top.child(button("new-workset", "Save tabs", t.text, Command::NewWorkset, t));
        }
        column = column.child(top);
        if let Some(undo) = s.undo.as_ref().filter(|_| s.note_until.is_none()) {
            column = column.child(
                row()
                    .key("undo-row")
                    .w_full()
                    .mt(12.0)
                    .gap(12.0)
                    .center_y()
                    .child(text(undo.says()).font(LABEL).color(t.muted).shrink().truncate())
                    .child(button("undo", "Undo", t.text, Command::Undo, t).h(26.0)),
            );
        }
        if let Some(draft) = &s.draft {
            column = column.child(making(s, draft, t));
        }
        if sets.is_empty() && s.draft.is_none() {
            let column = column.child(empty(
                "Keep tabs together under a name, with their groups and split view, and open them again later. Private \
                 tabs are never saved.",
                t,
            ));
            return earlier(s, column, t);
        }
        if s.draft.is_some() && !sets.is_empty() {
            column = column.child(section("Saved", t));
        }
        earlier(s, column.children(sets.iter().enumerate().map(|(i, set)| saved(s, i, set, t))), t)
    })
}

/// What was open at the end of earlier days.
fn earlier(s: &Shell, column: El, t: &Theme) -> El {
    if s.snapshots.is_empty() {
        return column;
    }
    let about = text("What was open at the end of earlier days. Clearing the history clears these too.");
    let column = column.child(section("Earlier days", t)).child(about.font(LABEL).color(t.muted).wrap());
    column.children(s.snapshots.iter().enumerate().map(|(i, (day, session))| {
        let (count, homes) = session.size();
        let day = chrono::DateTime::from_timestamp(*day as i64, 0).unwrap_or_default().format("%A, %-d %B").to_string();
        let what = if homes > 1 { format!("{} in {homes} workspaces", tabs(count)) } else { tabs(count) };
        row()
            .key(format!("snapshot-{i}"))
            .w_full()
            .h(48.0)
            .px(12.0)
            .gap(12.0)
            .center_y()
            .child(text(day).font(LABEL).color(t.text))
            .child(text(what).font(SMALL).color(t.muted))
            .child(spacer())
            .child(button("open-snapshot", "Open", t.text, Command::OpenSnapshot(i), t).h(28.0))
    }))
}

fn making(s: &Shell, draft: &Draft, t: &Theme) -> El {
    let name = row().key("workset-name-box").w_full().h(40.0).px(12.0).center_y().radius(10.0).fill(t.field).child(
        field(&draft.name, "workset-name", "Name", BODY, t)
            .grow(1.0)
            .placeholder("Name", t.muted)
            .on_edit_opt(|s: &mut Shell| s.draft.as_mut().map(|draft| &mut draft.name))
            .on_submit(|s: &mut Shell, tx: &mut Tx| s.run(Command::SaveWorkset, tx)),
    );
    let picks = s.browser.workset_tabs().map(|tab| pick(s, tab, !draft.left_out.contains(&tab.id()), t));
    let buttons = row()
        .gap(8.0)
        .mt(8.0)
        .child(button("save-workset", "Save", t.text, Command::SaveWorkset, t).fill(t.press))
        .child(button("cancel-workset", "Cancel", t.muted, Command::CancelWorkset, t));
    col().key("making").w_full().mt(20.0).gap(2.0).child(name.mb(8.0)).children(picks).child(buttons)
}

fn pick(s: &Shell, tab: &Tab, chosen: bool, t: &Theme) -> El {
    let mark = el().size(18.0, 18.0).shrink_by(0.0).radius(5.0).center();
    let mark =
        if chosen { mark.fill(t.accent).child(glyph(Glyph::Check, t.stage)) } else { mark.border(1.0, t.disabled) };
    let group = tab.group().and_then(|id| s.browser.workspace().group(id));
    row()
        .key(format!("pick-{}", tab.id().get()))
        .role("checkbox")
        .label(tab.title().to_owned())
        .checked(chosen)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(36.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(RADIUS)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::PickTab(tab.id())))
        .child(mark)
        .child(site_mark(s, tab.location().url(), Glyph::Globe, t))
        .child(text(tab.title().to_owned()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
        .children(group.map(|g| text(g.name().to_owned()).font(SMALL).color(t.workspace(g.accent()))))
}

fn saved(s: &Shell, i: usize, set: &Workset, t: &Theme) -> El {
    if let Some((_, edit)) = s.retitle.as_ref().filter(|(what, _)| *what == Retitled::Workset(i)) {
        return retitle_row(edit, Glyph::Stack, "Workset name", t).mt(8.0);
    }
    let mut sites: Vec<&str> = Vec::new();
    for tab in set.tabs() {
        let here = site(&tab.url);
        if !here.is_empty() && !sites.contains(&here) {
            sites.push(here);
        }
    }
    let about = [vec![tabs(set.tabs().len())], sites.iter().take(4).map(|s| (*s).to_owned()).collect()].concat();
    let does =
        |key, verb: &str, icon, command| row_button(key, format!("{verb} {}", set.name()), icon, t.muted, command, t);
    row()
        .key(format!("workset-{i}"))
        .w_full()
        .py(10.0)
        .px(12.0)
        .gap(12.0)
        .mt(4.0)
        .center_y()
        .radius(RADIUS)
        .child(glyph(Glyph::Stack, t.accent))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(set.name().to_owned()).font(STRONG).color(t.text).truncate())
                .child(text(about.join(" · ")).font(SMALL).color(t.muted).truncate()),
        )
        .child(button("open-here", "Open here", t.text, Command::OpenWorkset(i, false), t).h(28.0))
        .child(button("open-own", "In a workspace", t.text, Command::OpenWorkset(i, true), t).h(28.0))
        .child(does("rename-workset", "Rename", Glyph::Edit, Command::RenameWorkset(i)))
        .child(does("remove-workset", "Remove", Glyph::Close, Command::RemoveWorkset(i)))
}

/// Offers on a new tab to go on with a workset, and below it to open others.
pub fn resume(s: &Shell, t: &Theme) -> Option<El> {
    let sets = s.browser.library.worksets();
    let first = s.browser.resumable();
    let others = (0..sets.len()).rev().filter(|i| first.is_none_or(|(first, _)| first != *i));
    let chips = others.take(3).map(|i| {
        let label = sets[i].name();
        chip(format!("home-set-{i}"), label, Command::OpenWorkset(i, false), t)
    });
    let chips = (sets.len() > usize::from(first.is_some()))
        .then(|| row().key("home-sets").w_full().justify_center().gap(8.0).mt(12.0).children(chips));
    let card = first.map(|(i, open)| card(s, i, open, t));
    (!sets.is_empty()).then(|| col().w_full().mt(22.0).children(card).children(chips))
}

fn card(s: &Shell, i: usize, open: usize, t: &Theme) -> El {
    let set = &s.browser.library.worksets()[i];
    let count = set.tabs().len();
    let title = format!("Resume {}", set.name());
    let about = if open > 0 { format!("{open} of {} open", tabs(count)) } else { tabs(count) };
    let icons = set.tabs().iter().filter(|tab| s.site_icon(&tab.url).is_some());
    let icons = icons.take(4).map(|tab| site_mark(s, &tab.url, Glyph::Globe, t));
    let sign = el().size(32.0, 32.0).shrink_by(0.0).center().radius(10.0).fill(t.accent.alpha(0.13));
    let card = row()
        .key("resume")
        .role("button")
        .label(format!("{title}, {about}"))
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(58.0)
        .px(13.0)
        .gap(13.0)
        .center_y()
        .radius(16.0)
        .fill(if s.picture.is_some() { t.stage.alpha(0.82) } else { t.field })
        .border(1.0, t.hairline)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::OpenWorkset(i, false)));
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(text(title).font(STRONG).color(t.text).truncate())
        .child(text(about).font(SMALL).color(t.muted).truncate());
    card.child(sign.child(glyph(Glyph::Stack, t.accent)))
        .child(words)
        .child(row().gap(7.0).center_y().shrink_by(0.0).children(icons))
        .child(glyph(Glyph::Forward, t.muted))
}

/// Says that something is wrong with the profile's files.
pub fn alarm(s: &Shell, window: (f32, f32), t: &Theme) -> Option<El> {
    let what = s.alarm.clone()?;
    // Paths may break after each folder, or a long one would run under the button.
    let shown = what.replace('\\', "\\\u{200b}").replace('/', "/\u{200b}");
    let width = 520.0_f32.min(window.0 - 32.0);
    Some(
        overlay(t).key("alarm").absolute((window.0 - width) / 2.0, 56.0).w(width).border(1.0, t.danger).child(
            row()
                .role("alert")
                .label(what)
                .w_full()
                .py(10.0)
                .pl(16.0)
                .pr(10.0)
                .gap(12.0)
                .center_y()
                .child(glyph(Glyph::Warning, t.danger))
                .child(text(shown).font(LABEL).color(t.text).grow(1.0).min_w(0.0).wrap())
                .child(button("dismiss-alarm", "Close", t.text, Command::DismissAlarm, t)),
        ),
    )
}

/// Says over the page what was just done, for a while.
pub fn note(s: &Shell, window: (f32, f32), t: &Theme) -> Option<El> {
    s.note_until?;
    let undo = s.undo.as_ref()?;
    let width = 420.0_f32.min(window.0 - 32.0);
    Some(
        overlay(t).key("note").absolute((window.0 - width) / 2.0, window.1 - 72.0).w(width).child(
            row()
                .role("status")
                .label(undo.says())
                .w_full()
                .h(48.0)
                .pl(16.0)
                .pr(8.0)
                .gap(12.0)
                .center_y()
                .child(text(undo.says()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate())
                .child(button("note-undo", "Undo", t.accent, Command::Undo, t)),
        ),
    )
}
