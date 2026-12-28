//! Workspaces and tabs.

use std::time::Duration;

use auren_core::{
    Group, GroupId, InternalPage, Load, Motion, Preferences, Reveal, Row, SidebarMode, Tab, TabId, Workspace, site,
};
use rune::{
    Align, Color, Cursor, Drag, El, Key, KeyEvent, Mods, Phase, PointerPress, ScrollSpec, Side, Spring, SurfaceFit,
    TextEdit, Transition, Tx, col, el, row, spacer, text,
};

use crate::command::Command;
use crate::finder::location_glyph;
use crate::glyph::{Glyph, glyph, mark};
use crate::overlay::MenuKind;
use crate::theme::{
    GROUP, GUTTER, INSET, LABEL, PANEL_RADIUS, PANEL_TOP, RADIUS, RAIL_W, REACH, ROW_GAP, ROW_H, SMALL, STRIP_H,
    STRONG, TAB, TAB_ON, TILE_GAP, TILE_H, TILES, TOOLBAR_H, Theme, WORDMARK,
};
use crate::widgets::{field, glass, hairline, icon_button, overlay, panel, row_button, runs, sheen};
use crate::{Named, SELECT, Shell, TabDrag, closing, toolbar};

pub fn width(prefs: &Preferences) -> f32 {
    match prefs.sidebar() {
        SidebarMode::Pinned => prefs.sidebar_width,
        SidebarMode::Compact => RAIL_W,
        SidebarMode::Sleek | SidebarMode::Immersive => 0.0,
    }
}

/// Where the sidebar's own top left corner is.
pub fn origin(s: &Shell) -> [f32; 2] {
    if s.sleek() { [INSET, PANEL_TOP] } else { [0.0, 0.0] }
}

/// Along the window's edge, where the pointer calls a hidden sidebar out.
pub fn edge(s: &Shell) -> El {
    let top = if s.immersive() { 0.0 } else { STRIP_H };
    el().key(EDGE).absolute(0.0, top).w(s.browser.prefs.sidebar_sense.points()).h_full().on_hover_change(
        |s: &mut Shell, over, _: &mut Tx| {
            s.over_edge = over;
        },
    )
}

pub const EDGE: &str = "sidebar-call";
pub const FLOATING: &str = "floating";

/// The sidebar out over the page. The page keeps its size and place under it.
///
/// The space it stands in stays put while the panel slides, so the pointer cannot fall between the
/// window's edge and a panel that is still arriving.
pub fn floating(s: &Shell, height: f32, t: &Theme) -> El {
    let width = s.browser.prefs.sidebar_width;
    let out = s.reveal.shown();
    let motion = if out { Spring::new(Reveal::IN as f32, 0.0) } else { Spring::new(Reveal::OUT as f32, 0.0) };
    // Windows blurs a web page behind it, but not one Auren drew itself.
    let left = s.browser.workspace().split().map_or(s.browser.active(), |split| split.left);
    let drawn = s.browser.tab(left).is_some_and(|tab| tab.location().is_web() && !matches!(tab.load, Load::Failed(_)));
    let surface = match s.frosted.get() {
        Some(_) if drawn => panel(el(), t).fill(t.frosted),
        None if drawn => panel(el(), t),
        // Rune cannot blur its own drawing in a composed window, so over that the panel hides it, also
        // before the first web page has brought the glass.
        _ => panel(el(), t).fill(t.panel.alpha(1.0)),
    };
    let subtle = s.browser.prefs.motion == Motion::Subtle;
    let (away, faint) = if subtle { (24.0, 0.0) } else { (width + 3.0 * INSET, 0.6) };
    let panel = surface
        .key("panel")
        // Whole, so that the strip under it does not move the window through it.
        .hit()
        .absolute(INSET, PANEL_TOP)
        .w(width)
        .h(height - PANEL_TOP - INSET)
        .clip_rounded(PANEL_RADIUS)
        .offset(if out { 0.0 } else { -away }, 0.0)
        .offset_motion(motion)
        .opacity(if out { 1.0 } else { faint })
        .opacity_motion(motion)
        .child(sheen(t))
        .child(view(s, t))
        .child(resizer(width - GRIP));
    let place = el()
        .key(FLOATING)
        .absolute(0.0, 0.0)
        .w(INSET + width + REACH)
        .h_full()
        .transition(Transition::none())
        .on_hover_change(|s: &mut Shell, over, _: &mut Tx| s.over_panel = over);
    // On its way out it takes no more presses, and Tab does not find it.
    place.child(if out { panel } else { panel.inert() })
}

/// Kept clear under the last row of a group: within its pane, and then below it.
const FOOT: f32 = 5.0;
const APART: f32 = 4.0;

/// Where each row of the list begins, and where the next one would.
pub(crate) fn tops(s: &Shell, rows: &[Row]) -> Vec<f32> {
    let rooms = s.closing.rooms(s.browser.workspace().id(), rows);
    let mut y = rooms[0];
    let mut tops = vec![y];
    for (i, row) in rows.iter().enumerate() {
        y += ROW_H + ROW_GAP + if ends_group(rows, i, row) { FOOT + APART } else { 0.0 } + rooms[i + 1];
        tops.push(y);
    }
    tops
}

/// Whether this is the last row of a group that shows its tabs.
fn ends_group(rows: &[Row], i: usize, row: &Row) -> bool {
    let of = |row: &Row| match row {
        Row::Group(group) => Some(group.id()),
        Row::Tab(tab) => tab.group(),
    };
    of(row).is_some() && rows.get(i + 1).is_none_or(|next| matches!(next, Row::Group(_)) || of(next) != of(row))
}

/// The row that a row picked up at `from` now lies on.
fn row_under(tops: &[f32], from: usize, by: f32) -> usize {
    let at = tops[from.min(tops.len() - 1)] + by;
    let last = tops.len().saturating_sub(2);
    (0..=last).min_by(|a, b| (tops[*a] - at).abs().total_cmp(&(tops[*b] - at).abs())).unwrap_or(0)
}

/// How far a group's tabs stand in from its edges.
const INDENT: f32 = 5.0;
/// Strength of the names of tabs that are not selected, and of those whose pages are not loaded.
const QUIET: f32 = 0.86;
const ASLEEP: f32 = 0.62;

/// Labels fade while the sidebar folds, so the width spring never squeezes text.
fn shown(open: bool) -> f32 {
    if open { 1.0 } else { 0.0 }
}

pub fn view(s: &Shell, t: &Theme) -> El {
    let b = &s.browser;
    let open = b.prefs.sidebar() != SidebarMode::Compact;
    let sleek = s.sleek();
    let workspace = b.workspace();
    let brand = row()
        .key("brand")
        .h(TOOLBAR_H)
        .px(8.0)
        .gap(10.0)
        .center_y()
        .child(mark(22.0, t))
        .child(text("Auren").key("wordmark").font(WORDMARK).color(t.text).opacity(shown(open)));
    let holds_address = toolbar::in_sidebar(s);
    // Windows takes the pointer over a part that moves the window, and would seem to have left the panel.
    let brand = if sleek { brand } else { brand.window_drag() };
    let brand = if holds_address {
        let pin = if sleek { toolbar::pin(t) } else { toolbar::sidebar_toggle(t) };
        brand.gap(8.0).pr(0.0).child(row().grow(1.0).justify_end().children(toolbar::navigation(s, t)).child(pin))
    } else {
        brand
    };

    // Keyed by workspace, so switching changes the list at once instead of morphing one into another.
    let mut tabs = col()
        .key(format!("tabs-{}", workspace.id().get()))
        .role("tablist")
        .label("Tabs")
        .w_full()
        .gap(ROW_GAP)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_hover_change(|s: &mut Shell, over, _: &mut Tx| s.closing.over_list = over)
        .transition(Transition::offset(18.0, 0.0).combined(Transition::opacity()));
    let rows = workspace.rows();
    let tops = tops(s, &rows);
    // Each group lies on a pane of its own, tinted with its colour.
    for (start, row) in rows.iter().enumerate() {
        let Row::Group(group) = row else { continue };
        let own = |row: &&Row| matches!(row, Row::Tab(tab) if tab.group() == Some(group.id()));
        let count = 1 + rows[start + 1..].iter().take_while(own).count();
        let above = el().key("above").w_full().animated_height(tops[start], SELECT).shrink_by(0.0);
        let foot = if count > 1 { FOOT } else { 0.0 };
        let height = count as f32 * (ROW_H + ROW_GAP) - ROW_GAP + foot;
        let pane = el().key("pane").w_full().animated_height(height, SELECT).shrink_by(0.0).radius(RADIUS + 3.0);
        let pane = if t.glows {
            let tint = t.workspace(group.accent()).alpha(if t.dark { 0.075 } else { 0.10 });
            pane.fill(tint).border_gradient(1.0, t.hairline, t.hairline.alpha(0.03))
        } else {
            pane.border(1.0, t.hairline)
        };
        let track = col().key(format!("group-pane-{}", group.id().get())).absolute(0.0, 0.0).w_full();
        tabs = tabs.child(track.transition(Transition::opacity()).child(above).child(pane));
    }
    // One piece of glass for the whole list, so the selection travels instead of blinking.
    if let Some(row) = rows.iter().position(|row| matches!(row, Row::Tab(tab) if tab.id() == workspace.active())) {
        // Rune springs sizes, not places: a spacer above pushes the slab down.
        let above = el().key("selection-above").w_full().animated_height(tops[row], SELECT).shrink_by(0.0);
        let slab = glass(el().key("selection").w_full().h(ROW_H).shrink_by(0.0).radius(RADIUS), t);
        // In a group it keeps clear of the group's own edge, on both sides.
        let inset = if open && b.active_tab().group().is_some() { INDENT } else { 0.0 };
        let track = col().key("selection-track").absolute(0.0, 0.0).w_full().px(inset);
        tabs = tabs.child(track.child(above).child(slab));
    }
    for (i, row) in rows.iter().enumerate() {
        let below = tops[i + 1] - tops[i] - ROW_H - ROW_GAP;
        let line = match row {
            Row::Group(group) => group_row(s, group, workspace, open, t),
            Row::Tab(tab) => tab_row(tab, s, open, t),
        };
        let line = if i == 0 && tops[0] > 0.0 { line.mt(tops[0]) } else { line };
        tabs = tabs.child(if below > 0.0 { line.mb(below) } else { line });
    }

    col()
        .key("sidebar")
        .role("navigation")
        .label("Sidebar")
        .w(if open { b.prefs.sidebar_width } else { RAIL_W })
        .h_full()
        .px(GUTTER)
        .pb(GUTTER)
        .clip_soft(0.0)
        .child(brand)
        .children(holds_address.then(|| row().w_full().pb(8.0).child(toolbar::address(s, t))))
        .children(tiles(s, workspace, open, t))
        .child(workspace_row(s, workspace, open, t))
        .child(command_row("New tab", Glyph::Plus, Command::NewTab, open, t).mb(ROW_GAP))
        .child(tabs)
        .child(spacer())
        .child(if open { utilities(s, t) } else { command_row("Settings", Glyph::Gear, SETTINGS, open, t) })
}

const SETTINGS: Command = Command::ShowPage(InternalPage::Settings);

/// What is wanted now and then, along the bottom.
fn utilities(s: &Shell, t: &Theme) -> El {
    let history = Some(Command::ShowPage(InternalPage::History));
    row()
        .key("utilities")
        .role("toolbar")
        .label("Tools")
        .w_full()
        .shrink_by(0.0)
        .pt(8.0)
        .gap(6.0)
        .center_y()
        .child(el().absolute(4.0, 0.0).w_full().pr(8.0).child(hairline(t)))
        .child(icon_button("Settings", "Settings", Glyph::Gear, Some(SETTINGS), t))
        .child(toolbar::downloads(s, "downloads", t))
        .child(icon_button("history", "History", Glyph::History, history, t))
        .children(crate::profiles::sign(s, t))
        .child(spacer())
        .child(toolbar::split(s, t))
}

/// Where the workspace's row ends, for its menu to open.
fn under_workspace(s: &Shell) -> f32 {
    let open = s.browser.prefs.sidebar() != SidebarMode::Compact;
    let pinned = s.browser.workspace().tabs().iter().filter(|tab| tab.pinned()).count();
    let lines = pinned.div_ceil(if open { TILES } else { 1 }) as f32;
    let tiles = if pinned > 0 { lines * (TILE_H + TILE_GAP) - TILE_GAP + 10.0 } else { 0.0 };
    let address = if toolbar::in_sidebar(s) { 40.0 } else { 0.0 };
    TOOLBAR_H + address + tiles + ROW_H + 4.0
}

fn rename_edit(s: &mut Shell) -> Option<&mut TextEdit> {
    s.rename.as_mut().map(|(_, edit)| edit)
}

fn workspace_row(s: &Shell, workspace: &Workspace, open: bool, t: &Theme) -> El {
    let dot =
        el().size(16.0, 16.0).center().child(el().size(10.0, 10.0).radius(5.0).fill(t.workspace(workspace.accent())));
    let base = row().w_full().h(ROW_H).px(10.0).gap(10.0).center_y().radius(RADIUS).mb(6.0);
    if let Some((_, edit)) = s.rename.as_ref().filter(|(what, _)| *what == Named::Workspace(workspace.id()) && open) {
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
            let [x, y] = origin(s);
            let at = [x + GUTTER, y + under_workspace(s)];
            s.open_menu(MenuKind::Workspaces, at, tx);
        })
        .child(dot)
        .child(text(workspace.name()).key("name").font(STRONG).color(t.text).grow(1.0).truncate().opacity(shown(open)))
        .child(el().key("chevron").opacity(shown(open)).child(glyph(Glyph::Chevron, t.muted)));
    if open { row } else { row.help(workspace.name()).help_side(Side::Right) }
}

/// A group's name above its tabs. A press folds them away.
fn group_row(s: &Shell, group: &Group, workspace: &Workspace, open: bool, t: &Theme) -> El {
    let id = group.id();
    let ink = t.workspace(group.accent());
    let chip = glyph(Glyph::Folder, ink);
    let base = row().w_full().h(ROW_H).shrink_by(0.0).px(10.0).gap(10.0).center_y().radius(RADIUS);
    if let Some((_, edit)) = s.rename.as_ref().filter(|(what, _)| *what == Named::Group(id) && open) {
        return base.key("group-rename").fill(t.well).border(1.0, ink).child(chip).child(
            field(edit, "rename-input", "Group name", LABEL, t)
                .grow(1.0)
                .on_edit_opt(rename_edit)
                .on_submit(|s: &mut Shell, tx: &mut Tx| s.finish_rename(true, tx))
                .on_focus_lost(|s: &mut Shell, tx: &mut Tx| s.finish_rename(true, tx)),
        );
    }
    let folded = group.collapsed();
    let count = workspace.members(id).count();
    let state = if folded { "folded" } else { "open" };
    let row = base
        .key(format!("group-{}", id.get()))
        .role("button")
        .label(format!("Group: {}, {count} {}, {state}", group.name(), if count == 1 { "tab" } else { "tabs" }))
        .focusable(true)
        .press_on_return()
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::SetCollapsed(id, !folded)))
        .on_secondary_press(move |s: &mut Shell, at: PointerPress, tx: &mut Tx| {
            s.open_menu(MenuKind::Group(id), [at.x, at.y], tx);
        })
        .on_drag(move |s: &mut Shell, d: &mut Drag, tx: &mut Tx| drag_group(s, id, d, tx))
        .focus_ring(1.5, -1.5, t.accent)
        .transition(Transition::opacity())
        .child(chip)
        .child(text(group.name()).key("name").font(GROUP).color(t.text).grow(1.0).truncate().opacity(shown(open)));
    if !open {
        return row.help(group.name()).help_side(Side::Right);
    }
    // A folded group shows whose pages are in it.
    let inside = workspace.members(id).take(if folded { 3 } else { 0 }).map(|tab| site_icon(tab, s, false, t));
    row.child(row_of_icons(inside))
        .children(folded.then(|| {
            let number = text(count.to_string()).font(SMALL).color(t.muted);
            rune::row().key("count").h(18.0).min_w(18.0).px(6.0).center().radius(9.0).fill(t.well).child(number)
        }))
        .child(
            el().key("chevron")
                .rotate(if folded { -std::f32::consts::FRAC_PI_2 } else { 0.0 })
                .child(glyph(Glyph::Chevron, t.muted)),
        )
}

/// Moves a whole group past the other tabs and groups; Escape puts it back.
fn drag_group(s: &mut Shell, id: GroupId, d: &mut Drag, tx: &mut Tx) {
    let line = |s: &Shell| {
        s.browser.workspace().rows().iter().position(|row| matches!(row, Row::Group(group) if group.id() == id))
    };
    match d.phase {
        Phase::Down => {
            let was = s.browser.arrangement();
            s.tab_drag = line(s).map(|from| TabDrag {
                from,
                start: d.window_point(),
                was,
                tops: tops(s, &s.browser.workspace().rows()),
            });
        }
        Phase::Move => {
            let Some(drag) = &s.tab_drag else { return };
            let to = row_under(&drag.tops, drag.from, d.window_point()[1] - drag.start[1]);
            let before = s.browser.arrangement();
            let index = s.browser.workspace().group_place(id, to);
            s.browser.move_group(id, index).ok();
            if s.browser.arrangement() != before {
                tx.animated();
            }
        }
        Phase::Up => end_drag(s, d, tx),
    }
}

fn end_drag(s: &mut Shell, d: &Drag, tx: &mut Tx) {
    let Some(drag) = s.tab_drag.take() else { return };
    if d.cancelled() {
        s.browser.rearrange(drag.was);
    }
    s.changed(tx);
}

/// Pinned tabs, as a grid of site icons. A folded sidebar stacks them.
fn tiles(s: &Shell, workspace: &Workspace, open: bool, t: &Theme) -> Option<El> {
    let pinned: Vec<&Tab> = workspace.tabs().iter().filter(|tab| tab.pinned()).collect();
    if pinned.is_empty() {
        return None;
    }
    let across = if open { TILES } else { 1 };
    let grid = col().key("pinned").role("tablist").label("Pinned tabs").w_full().gap(TILE_GAP).pb(10.0);
    Some(grid.children(pinned.chunks(across).enumerate().map(|(i, line)| {
        let row = row()
            .key(format!("line-{i}"))
            .w_full()
            .gap(TILE_GAP)
            .children(line.iter().map(|tab| tile(tab, s, open, t)));
        // Empty places keep the last row's tiles the size of the others.
        row.children((line.len()..across).map(|_| el().grow(1.0).flex_basis(0.0)))
    })))
}

fn tile(tab: &Tab, s: &Shell, open: bool, t: &Theme) -> El {
    let id = tab.id();
    let active = id == s.browser.workspace().active();
    let tile = el()
        .key(format!("tab-{}", id.get()))
        .role("tab")
        .label(if tab.private() { format!("{}, private", tab.title()) } else { tab.title().to_owned() })
        .a11y_selected(active)
        .focusable(true)
        .press_on_return()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(0.0)
        .h(TILE_H)
        .center()
        .radius(RADIUS + 2.0)
        .hover(t.hover)
        .press(t.press)
        .press_scale(0.95)
        .on_press(runs(Command::SelectTab(id)))
        .on_secondary_press(move |s: &mut Shell, at: PointerPress, tx: &mut Tx| {
            s.open_menu(MenuKind::Tab(id), [at.x, at.y], tx);
        })
        // Only its page goes. A pin is taken off by its menu, not by a stray press.
        .on_middle_press(runs(Command::PutAway(id)))
        .on_drag(move |s: &mut Shell, d: &mut Drag, tx: &mut Tx| drag_tab(s, id, d, tx))
        .on_key(move |s: &mut Shell, key: &KeyEvent, tx: &mut Tx| tab_key(s, id, key, tx))
        .child(site_icon(tab, s, active, t));
    let tile = if open {
        // Its own target in the corner, which leaves the rest of the tile to selecting.
        let sound = sound_button(tab, s, t).map(|sound| {
            row().absolute(0.0, 0.0).w_full().justify_end().padding(2.0).child(sound.size(20.0, 20.0).radius(6.0))
        });
        tile.help(tab.title()).help_side(Side::Bottom).children(sound)
    } else {
        flown(tile, id).children(sound_sign(tab, s, t))
    };
    if active { glass(tile, t) } else { tile.fill(t.well) }
}

/// Mutes a tab that is heard, or lets it be heard again.
fn sound_button(tab: &Tab, s: &Shell, t: &Theme) -> Option<El> {
    let page = s.pages.get(&tab.id()).filter(|p| p.playing || p.muted)?;
    let (label, icon) = if page.muted { ("Unmute", Glyph::Muted) } else { ("Mute", Glyph::Sound) };
    let command = Command::SetMuted(tab.id(), !page.muted);
    Some(own_target(row_button("sound", format!("{label} {}", tab.title()), icon, t.accent, command, t)).help(label))
}

/// Side of what is pressed on a tab. Every row keeps the last such square for closing.
const TARGET: f32 = 28.0;

fn own_target(button: El) -> El {
    button.size(TARGET, TARGET).radius(7.0)
}

/// Shows on a bare icon that its page is heard or muted. The control for it is on the card beside it.
fn sound_sign(tab: &Tab, s: &Shell, t: &Theme) -> Option<El> {
    let page = s.pages.get(&tab.id()).filter(|p| p.playing || p.muted)?;
    let ink = if page.muted { t.muted } else { t.accent };
    let dot = el().size(7.0, 7.0).radius(3.5).fill(ink).border(1.0, t.stage);
    Some(row().key("sound-sign").absolute(0.0, 0.0).w_full().justify_end().padding(5.0).child(dot).inert())
}

/// Closes a tab, or lets a pinned one's page go. Rows and cards have it in the same place for every tab.
fn close_button(tab: &Tab, s: &Shell, t: &Theme) -> Option<El> {
    let id = tab.id();
    if tab.pinned() {
        let label = format!("Unload {}", tab.title());
        let button = own_target(row_button("close", label, Glyph::Moon, t.muted, Command::PutAway(id), t));
        return s.pages.contains_key(&id).then(|| button.help("Unload. The pin stays"));
    }
    let label = format!("Close {}", tab.title());
    let button = own_target(row_button("close", label, Glyph::Close, t.muted, Command::CloseTab(id), t));
    Some(button.on_press(move |s: &mut Shell, tx: &mut Tx| closing::close(s, id, tx)))
}

/// What the keyboard can do to a tab it is on.
fn tab_key(s: &mut Shell, id: TabId, event: &KeyEvent, tx: &mut Tx) -> bool {
    let pinned = s.browser.tab(id).is_some_and(Tab::pinned);
    match event.key {
        Key::Delete if event.mods == Mods::NONE => {
            s.run(if pinned { Command::PutAway(id) } else { Command::CloseTab(id) }, tx);
        }
        Key::ContextMenu => s.open_menu_at_tab(id, tx),
        Key::Function(10) if event.mods.shift => s.open_menu_at_tab(id, tx),
        Key::Up | Key::Down if event.mods.alt && event.mods.shift && !pinned => {
            let rows = s.browser.workspace().rows();
            let Some(at) = rows.iter().position(|row| matches!(row, Row::Tab(tab) if tab.id() == id)) else {
                return false;
            };
            let to = if event.key == Key::Up { at.saturating_sub(1) } else { (at + 1).min(rows.len() - 1) };
            let (index, group) = s.browser.workspace().tab_place(id, to);
            s.browser.place_tab(id, index, group).ok();
            s.changed(tx);
        }
        _ => return false,
    }
    true
}

/// The folded sidebar's icon under the pointer, which shows a card beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flyout {
    pub tab: Option<TabId>,
    /// Whether the pointer is on the icon, and whether it is on the card.
    pub row: bool,
    pub card: bool,
}

/// Has an icon of the folded sidebar bring out its card.
fn flown(el: El, id: TabId) -> El {
    el.hover_delays(Duration::from_millis(90), Duration::from_millis(180)).on_hover_change(
        move |s: &mut Shell, over, _: &mut Tx| {
            if over {
                s.flyout = Flyout { tab: Some(id), row: true, card: false };
            } else if s.flyout.tab == Some(id) {
                s.flyout.row = false;
                if !s.flyout.card {
                    s.flyout.tab = None;
                }
            }
        },
    )
}

/// Everything a row has room for and an icon has not: the name, its site, sound and closing. The
/// sidebar keeps its width, and the page its place.
pub fn flyout(s: &Shell, t: &Theme) -> Option<El> {
    let compact = s.browser.prefs.sidebar() == SidebarMode::Compact && s.overlay.is_none() && s.tab_drag.is_none();
    let tab = s.flyout.tab.filter(|_| compact).and_then(|id| s.browser.tab(id))?;
    let id = tab.id();
    let host = if tab.location().is_web() { site(tab.location().url()) } else { "" };
    let about = if tab.location().is_web() && !s.pages.contains_key(&id) {
        format!("{host} · not loaded").trim_start_matches(" · ").to_owned()
    } else {
        host.to_owned()
    };
    let names = col()
        .min_w(0.0)
        .max_w(230.0)
        .child(text(tab.title().to_owned()).font(TAB_ON).color(t.text).truncate())
        .children((!about.is_empty()).then(|| text(about).font(SMALL).color(t.muted).truncate()));
    let sound = sound_button(tab, s, t).or_else(|| {
        let page = s.pages.get(&id).filter(|_| tab.location().is_web())?;
        let command = Command::SetMuted(id, !page.muted);
        Some(row_button("sound", format!("Mute {}", tab.title()), Glyph::Sound, t.muted, command, t).help("Mute"))
    });
    // Touches the sidebar, so that nothing lies between an icon and its card.
    let card = overlay(t).radius(12.0).min_h(44.0).pl(14.0).pr(8.0).py(7.0).justify_center().child(
        row().gap(6.0).center_y().child(names).child(el().w(4.0)).children(sound).children(close_button(tab, s, t)),
    );
    let place = el()
        .key("tab-card")
        .role("group")
        .label(format!("Tab: {}", tab.title()))
        .pl(GUTTER - 2.0)
        .hover_delays(Duration::ZERO, Duration::from_millis(180))
        .on_hover_change(|s: &mut Shell, over, _: &mut Tx| {
            s.flyout.card = over;
            if !over && !s.flyout.row {
                s.flyout.tab = None;
            }
        })
        .anchored(format!("tab-{}", id.get()), Side::Right, Align::Center, 0.0);
    Some(place.child(card))
}

fn row_of_icons(icons: impl Iterator<Item = El>) -> El {
    row().key("inside").gap(5.0).center_y().shrink_by(0.0).children(icons)
}

pub fn site_icon(tab: &Tab, s: &Shell, active: bool, t: &Theme) -> El {
    if tab.load == Load::Loading && tab.location().is_web() {
        // Stands still: a slow site must not keep the window drawing.
        return glyph(Glyph::Wait, t.accent);
    }
    if tab.private() {
        return glyph(Glyph::Private, if active { t.text } else { t.muted });
    }
    match s.icon(tab).filter(|icon| icon.shows_on(t.dark)) {
        Some(icon) => el().size(16.0, 16.0).shrink_by(0.0).radius(3.0).pixels_fit(&icon.pixels, SurfaceFit::Fit),
        None => glyph(location_glyph(tab.location()), if active { t.text } else { t.muted }),
    }
}

fn tab_row(tab: &Tab, s: &Shell, open: bool, t: &Theme) -> El {
    let id = tab.id();
    let workspace = s.browser.workspace();
    let active = id == workspace.active();
    let grouped = tab.group().is_some();
    let beside = !active && workspace.split().is_some_and(|split| split.contains(id));
    let asleep = tab.location().is_web() && s.has_engine() && !s.pages.contains_key(&id);
    let ink = t.text.alpha(if asleep { ASLEEP } else { QUIET });
    let title = text(tab.title())
        .key("title")
        .font(if active { TAB_ON } else { TAB })
        .color(if active || !t.glows { t.text } else { ink })
        .grow(1.0)
        .truncate()
        .opacity(shown(open));
    let mut item = row()
        .key(format!("tab-{}", id.get()))
        .role("tab")
        .label(if tab.private() { format!("{}, private", tab.title()) } else { tab.title().to_owned() })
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
        .on_press_with(Mods { cmd: true, ..Mods::default() }, runs(Command::ChooseTab(id)))
        .on_press_with(Mods { shift: true, ..Mods::default() }, runs(Command::ChooseTo(id)))
        .on_middle_press(move |s: &mut Shell, tx: &mut Tx| closing::close(s, id, tx))
        .on_secondary_press(move |s: &mut Shell, at: PointerPress, tx: &mut Tx| {
            s.open_menu(MenuKind::Tab(id), [at.x, at.y], tx);
        })
        .on_drag(move |s: &mut Shell, d: &mut Drag, tx: &mut Tx| drag_tab(s, id, d, tx))
        .on_key(move |s: &mut Shell, key: &KeyEvent, tx: &mut Tx| tab_key(s, id, key, tx))
        .hover_group()
        // Inside, since the list cuts off what reaches out of it.
        .focus_ring(1.5, -1.5, t.accent)
        .transition(Transition::offset(-8.0, 0.0).combined(Transition::opacity()))
        .child(site_icon(tab, s, active, t))
        .child(title);
    if open && grouped {
        // Drawn within the group, as the selection is.
        item = item.w(s.browser.prefs.sidebar_width - 2.0 * (GUTTER + INDENT)).ml(INDENT).px(9.0);
    }
    if s.chosen.contains(&id) {
        item = item.fill(t.accent.alpha(0.14)).border(1.0, t.accent.alpha(0.55));
    } else if active {
        item = item.hover(Color::TRANSPARENT);
    } else if beside {
        item = item.border(1.0, t.hairline);
    }
    if !open {
        return flown(item, id).children(sound_sign(tab, s, t));
    }
    // Each has a place of its own. Closing is there whatever the page does: on the selected row and the
    // one under the pointer it is seen, and elsewhere its place is kept, so that nothing jumps.
    let end = row().key("controls").gap(2.0).mr(-6.0).shrink_by(0.0).center_y().children(sound_button(tab, s, t));
    let close = if active || s.closing.heir == Some(id) {
        1.0
    } else if s.browser.prefs.close_shown {
        0.6
    } else {
        0.0
    };
    item.child(end.children(close_button(tab, s, t).map(|button| button.group_opacity(close, 1.0))))
}

/// Rows trade places as the pointer passes them; Escape puts the tab back.
fn drag_tab(s: &mut Shell, id: TabId, d: &mut Drag, tx: &mut Tx) {
    let pinned = s.browser.tab(id).is_some_and(|tab| tab.pinned());
    let index = |s: &Shell| {
        let workspace = s.browser.workspace();
        if pinned {
            workspace.tabs().iter().position(|tab| tab.id() == id)
        } else {
            workspace.rows().iter().position(|row| matches!(row, Row::Tab(tab) if tab.id() == id))
        }
    };
    match d.phase {
        Phase::Down => {
            let was = s.browser.arrangement();
            s.tab_drag = index(s).map(|from| TabDrag {
                from,
                start: d.window_point(),
                was,
                tops: tops(s, &s.browser.workspace().rows()),
            });
        }
        Phase::Move => {
            let Some(drag) = &s.tab_drag else { return };
            let [x, y] = d.window_point();
            let (dx, dy) = (x - drag.start[0], y - drag.start[1]);
            let to = if pinned && s.browser.prefs.sidebar() != SidebarMode::Compact {
                let across = (s.browser.prefs.sidebar_width - 2.0 * GUTTER + TILE_GAP) / TILES as f32;
                drag.from.saturating_add_signed(
                    (dx / across).round() as isize + (dy / (TILE_H + TILE_GAP)).round() as isize * TILES as isize,
                )
            } else if pinned {
                drag.from.saturating_add_signed((dy / (TILE_H + TILE_GAP)).round() as isize)
            } else {
                row_under(&drag.tops, drag.from, dy)
            };
            if index(s).is_some_and(|now| now != to) {
                if pinned {
                    s.browser.move_tab(id, to).ok();
                } else {
                    let (index, group) = s.browser.workspace().tab_place(id, to);
                    s.browser.place_tab(id, index, group).ok();
                }
                tx.animated();
            }
        }
        Phase::Up => end_drag(s, d, tx),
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
        .child(text(label).key("label").font(LABEL).color(t.text.alpha(QUIET)).opacity(shown(open)));
    if open { row } else { row.help(label).help_side(Side::Right) }
}

/// Half the width of the draggable edge.
const GRIP: f32 = 4.0;

/// The draggable edge between the sidebar and the page. Double-press resets it.
pub fn resizer(at: f32) -> El {
    el().key("sidebar-edge")
        .absolute(at - GRIP, TOOLBAR_H)
        .w(2.0 * GRIP)
        .h_full()
        .cursor(Cursor::ResizeColumn)
        .on_double_press(runs(Command::ResetSidebarWidth))
        .on_drag(|s: &mut Shell, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => s.sizing = true,
            Phase::Move => {
                // Over a page it lies inside the panel, since the page has every press outside it.
                let inside = if s.sleek() { GRIP } else { 0.0 };
                let width = d.window_point()[0] - origin(s)[0] + inside;
                s.browser.prefs.sidebar_width = width.clamp(Preferences::SIDEBAR_MIN, Preferences::SIDEBAR_MAX);
            }
            Phase::Up => {
                s.sizing = false;
                s.changed(tx);
            }
        })
}

/// For the About page.
pub fn tab_count(s: &Shell) -> String {
    match s.browser.all_tabs().count() {
        1 => "1 tab".to_owned(),
        n => format!("{n} tabs"),
    }
}
