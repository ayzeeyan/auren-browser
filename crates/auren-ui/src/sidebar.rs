//! Workspaces and tabs.

use auren_core::{Preferences, Tab, TabId, Workspace};
use rune::{
    Cursor, Drag, El, Phase, PointerPress, ScrollSpec, Side, SurfaceFit, TextEdit, Tx, col, el, row, spacer, text,
};

use crate::command::Command;
use crate::finder::location_glyph;
use crate::glyph::{Glyph, glyph, mark};
use crate::overlay::MenuKind;
use crate::theme::{GUTTER, LABEL, RADIUS, RAIL_W, ROW_GAP, ROW_H, TOOLBAR_H, Theme, WORDMARK};
use crate::widgets::{field, hairline, row_button, runs};
use crate::{Shell, TabDrag};

pub fn width(prefs: &Preferences) -> f32 {
    if prefs.sidebar_open { prefs.sidebar_width } else { RAIL_W }
}

/// Labels fade while the sidebar folds, so the width spring never squeezes text.
fn shown(open: bool) -> f32 {
    if open { 1.0 } else { 0.0 }
}

pub fn view(s: &Shell, t: &Theme) -> El {
    let b = &s.browser;
    let open = b.prefs.sidebar_open;
    let workspace = b.workspace();
    let brand = row()
        .key("brand")
        .h(TOOLBAR_H)
        .px(8.0)
        .gap(10.0)
        .center_y()
        .window_drag()
        .child(mark(20.0, t.text, t.accent))
        .child(text("Auren").key("wordmark").font(WORDMARK).color(t.text).opacity(shown(open)));

    let pinned = workspace.tabs().iter().filter(|tab| tab.pinned()).count();
    // Keyed by workspace, so switching changes the list at once instead of morphing one into another.
    let mut tabs = col()
        .key(format!("tabs-{}", workspace.id().get()))
        .role("tablist")
        .label("Tabs")
        .w_full()
        .gap(ROW_GAP)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    for (i, tab) in workspace.tabs().iter().enumerate() {
        if i == pinned && i > 0 {
            tabs = tabs.child(el().key("pinned-end").w_full().py(4.0).px(8.0).child(hairline(t)));
        }
        tabs = tabs.child(tab_row(tab, s, open, t));
    }

    col()
        .key("sidebar")
        .role("navigation")
        .label("Sidebar")
        .w(width(&b.prefs))
        .h_full()
        .px(GUTTER)
        .pb(GUTTER)
        .clip_soft(0.0)
        .child(brand)
        .child(workspace_row(s, workspace, open, t))
        .child(tabs)
        .child(command_row("New tab", Glyph::Plus, Command::NewTab, open, t).mt(ROW_GAP))
        .child(spacer())
        .child(command_row("Settings", Glyph::Settings, Command::ShowPage(auren_core::InternalPage::Settings), open, t))
}

fn rename_edit(s: &mut Shell) -> Option<&mut TextEdit> {
    s.rename.as_mut().map(|(_, edit)| edit)
}

fn workspace_row(s: &Shell, workspace: &Workspace, open: bool, t: &Theme) -> El {
    let dot =
        el().size(16.0, 16.0).center().child(el().size(10.0, 10.0).radius(5.0).fill(t.workspace(workspace.accent())));
    let base = row().w_full().h(ROW_H).px(10.0).gap(10.0).center_y().radius(RADIUS).mb(6.0);
    if let Some((_, edit)) = s.rename.as_ref().filter(|(id, _)| *id == workspace.id() && open) {
        return base.key("workspace-rename").fill(t.well).border(1.0, t.accent).child(dot).child(
            field(edit, "rename-input", "Workspace name", LABEL, t)
                .grow(1.0)
                .on_edit_opt(rename_edit)
                .on_submit(|s: &mut Shell, tx: &mut Tx| s.finish_rename(true, tx))
                .on_focus_lost(|s: &mut Shell, tx: &mut Tx| s.finish_rename(true, tx)),
        );
    }
    let row = base
        .key("workspace")
        .role("button")
        .label(format!("Workspace: {}", workspace.name()))
        .focusable(true)
        .press_on_return()
        .hover(t.hover)
        .press(t.press)
        .on_press(|s: &mut Shell, tx: &mut Tx| {
            let at = [GUTTER, TOOLBAR_H + ROW_H];
            s.open_menu(MenuKind::Workspaces, at, tx);
        })
        .child(dot)
        .child(text(workspace.name()).key("name").font(LABEL).color(t.text).grow(1.0).truncate().opacity(shown(open)))
        .child(el().key("chevron").opacity(shown(open)).child(glyph(Glyph::Chevron, t.muted)));
    if open { row } else { row.help(workspace.name()).help_side(Side::Right) }
}

fn tab_row(tab: &Tab, s: &Shell, open: bool, t: &Theme) -> El {
    let id = tab.id();
    let workspace = s.browser.workspace();
    let active = id == workspace.active();
    let beside = !active && workspace.split().is_some_and(|split| split.contains(id));
    let icon = location_glyph(tab.location());
    let title = text(tab.title())
        .key("title")
        .font(LABEL)
        .color(if active { t.text } else { t.muted })
        .grow(1.0)
        .truncate()
        .opacity(shown(open));
    let mut item = row()
        .key(format!("tab-{}", id.get()))
        .role("tab")
        .label(tab.title())
        .a11y_selected(active)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(ROW_H)
        .shrink_by(0.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::SelectTab(id)))
        .on_middle_press(runs(Command::CloseTab(id)))
        .on_secondary_press(move |s: &mut Shell, at: PointerPress, tx: &mut Tx| {
            s.open_menu(MenuKind::Tab(id), [at.x, at.y], tx);
        })
        .on_drag(move |s: &mut Shell, d: &mut Drag, tx: &mut Tx| drag_tab(s, id, d, tx))
        .child(match s.icons.get(&id).filter(|_| tab.location().is_web()) {
            Some(pixels) => el().size(16.0, 16.0).shrink_by(0.0).radius(3.0).pixels_fit(pixels, SurfaceFit::Fit),
            None => glyph(icon, if active { t.accent } else { t.muted }),
        })
        .child(title);
    if active {
        item = item.fill(t.raised);
    } else if beside {
        item = item.border(1.0, t.hairline);
    }
    if !open {
        return item.help(tab.title()).help_side(Side::Right);
    }
    if let Some(page) = s.pages.get(&id).filter(|p| p.playing || p.muted) {
        let (label, icon) = if page.muted { ("Unmute", Glyph::Muted) } else { ("Mute", Glyph::Sound) };
        let command = Command::SetMuted(id, !page.muted);
        item = item.child(row_button("sound", format!("{label} {}", tab.title()), icon, t.accent, command, t));
    }
    if tab.pinned() {
        return item.child(el().key("pin").child(glyph(Glyph::Pin, t.disabled)));
    }
    // Quiet until the row matters.
    let ink = if active { t.muted } else { t.disabled };
    item.child(
        row_button("close", format!("Close {}", tab.title()), Glyph::Close, ink, Command::CloseTab(id), t).mr(-4.0),
    )
}

/// Rows trade places as the pointer passes them; Escape puts the tab back.
fn drag_tab(s: &mut Shell, id: TabId, d: &mut Drag, tx: &mut Tx) {
    let index = |s: &Shell| s.browser.workspace().tabs().iter().position(|tab| tab.id() == id);
    match d.phase {
        Phase::Down => {
            s.tab_drag = index(s).map(|from| TabDrag { from, start_y: d.window_point()[1] });
        }
        Phase::Move => {
            let Some(drag) = &s.tab_drag else { return };
            let rows = ((d.window_point()[1] - drag.start_y) / (ROW_H + ROW_GAP)).round() as isize;
            let to = drag.from.saturating_add_signed(rows);
            if index(s).is_some_and(|now| now != to) {
                s.browser.move_tab(id, to).ok();
                tx.animated();
            }
        }
        Phase::Up => {
            let Some(drag) = s.tab_drag.take() else { return };
            if d.cancelled() {
                s.browser.move_tab(id, drag.from).ok();
            }
            s.changed(tx);
        }
    }
}

fn command_row(label: &'static str, icon: Glyph, command: Command, open: bool, t: &Theme) -> El {
    let row = row()
        .key(label)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(ROW_H)
        .shrink_by(0.0)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(command))
        .child(glyph(icon, t.muted))
        .child(text(label).key("label").font(LABEL).color(t.muted).opacity(shown(open)));
    if open { row } else { row.help(label).help_side(Side::Right) }
}

/// The draggable edge between the sidebar and the page. Double-press resets it.
pub fn resizer(sidebar_w: f32) -> El {
    el().key("sidebar-edge")
        .absolute(sidebar_w - 4.0, TOOLBAR_H)
        .w(8.0)
        .h_full()
        .cursor(Cursor::ResizeColumn)
        .on_double_press(runs(Command::ResetSidebarWidth))
        .on_drag(|s: &mut Shell, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {}
            Phase::Move => {
                let width = d.window_point()[0];
                s.browser.prefs.sidebar_width = width.clamp(Preferences::SIDEBAR_MIN, Preferences::SIDEBAR_MAX);
            }
            Phase::Up => s.changed(tx),
        })
}

/// For the About page.
pub fn tab_count(s: &Shell) -> String {
    match s.browser.all_tabs().count() {
        1 => "1 tab".to_owned(),
        n => format!("{n} tabs"),
    }
}
