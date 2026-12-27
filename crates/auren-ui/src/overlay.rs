//! What floats above the window: the finder, menus and confirmations. One at a time.

use auren_core::{Browser, TabId, Workspace, WorkspaceId};
use rune::{Align, ChromeInsets, El, Side, TextEdit, Tx, col, el, row, text};

use crate::command::Command;
use crate::finder::{Finder, FinderMode};
use crate::glyph::{Glyph, glyph};
use crate::theme::{BODY, GUTTER, HEADING, INPUT, LABEL, RADIUS, SMALL, TOOLBAR_H, Theme};
use crate::widgets::{button, field, hairline, keys, overlay, runs};
use crate::{Shell, toolbar};
use auren_core::site;

pub enum Overlay {
    Finder(Box<Finder>),
    Menu(Menu),
    /// Asks before running a command that cannot simply be undone.
    Confirm(Command),
}

pub struct Menu {
    pub kind: MenuKind,
    /// Where it opens, in window points.
    pub at: [f32; 2],
    pub selected: Option<usize>,
    /// Whether the tab is muted, if it has a page to mute.
    pub muted: Option<bool>,
    /// Whether the tab has a page that could be unloaded.
    pub idle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    Tab(TabId),
    Workspaces,
}

pub struct MenuItem {
    label: String,
    detail: &'static str,
    /// A workspace's colour in place of an icon.
    accent: Option<u8>,
    checked: bool,
    danger: bool,
    pub command: Command,
    /// Starts a new group.
    divided: bool,
}

impl MenuItem {
    fn new(label: impl Into<String>, command: Command) -> Self {
        Self { label: label.into(), detail: "", accent: None, checked: false, danger: false, command, divided: false }
    }

    fn keys(mut self, keys: &'static str) -> Self {
        self.detail = keys;
        self
    }

    fn divided(mut self) -> Self {
        self.divided = true;
        self
    }
}

impl Menu {
    pub fn new(kind: MenuKind, at: [f32; 2]) -> Self {
        Self { kind, at, selected: None, muted: None, idle: false }
    }

    pub fn items(&self, b: &Browser) -> Vec<MenuItem> {
        match self.kind {
            MenuKind::Tab(id) => tab_items(id, self.muted, self.idle, b),
            MenuKind::Workspaces => workspace_items(b),
        }
    }

    pub fn step(&mut self, by: isize, b: &Browser) {
        let len = self.items(b).len() as isize;
        if len > 0 {
            let from = self.selected.map_or(if by > 0 { -1 } else { 0 }, |s| s as isize);
            self.selected = Some((from + by).rem_euclid(len) as usize);
        }
    }
}

fn tab_items(id: TabId, muted: Option<bool>, idle: bool, b: &Browser) -> Vec<MenuItem> {
    let Some(tab) = b.tab(id) else { return Vec::new() };
    let mut items = vec![
        MenuItem::new("New tab", Command::NewTab).keys("Ctrl T"),
        MenuItem::new("Duplicate", Command::Duplicate(id)),
        MenuItem::new(if tab.pinned() { "Unpin" } else { "Pin" }, Command::SetPinned(id, !tab.pinned())),
    ];
    if tab.location().is_web() {
        items.push(MenuItem::new("Copy address", Command::CopyAddress(id)));
    }
    if let Some(muted) = muted {
        items.push(MenuItem::new(if muted { "Unmute" } else { "Mute" }, Command::SetMuted(id, !muted)));
    }
    if idle {
        items.push(MenuItem::new("Unload", Command::Unload(id)));
    }
    if b.workspace().split().is_some_and(|s| s.contains(id)) {
        items.push(MenuItem::new("Leave split view", Command::ExitSplit));
    } else if id == b.active() {
        items.push(MenuItem::new("Split view", Command::SplitNew).keys("Ctrl Shift S"));
    } else {
        items.push(MenuItem::new("Open beside current tab", Command::SplitWith(id)));
    }
    for (i, w) in b.workspaces().iter().filter(|w| w.id() != b.workspace().id()).enumerate() {
        let mut item = MenuItem::new(format!("Move to {}", w.name()), Command::MoveToWorkspace(id, w.id()));
        item.divided = i == 0;
        items.push(item);
    }
    items.push(MenuItem::new("Close", Command::CloseTab(id)).keys("Ctrl W").divided());
    let tabs = b.workspace().tabs();
    let at = tabs.iter().position(|t| t.id() == id).unwrap_or(0);
    if tabs.iter().any(|t| !t.pinned() && t.id() != id) {
        items.push(MenuItem::new("Close others", Command::CloseOthers(id)));
    }
    if tabs[at + 1..].iter().any(|t| !t.pinned()) {
        items.push(MenuItem::new("Close tabs below", Command::CloseAfter(id)));
    }
    if b.can_reopen() {
        items.push(MenuItem::new("Reopen closed tab", Command::ReopenTab).keys("Ctrl Shift T"));
    }
    items
}

fn workspace_items(b: &Browser) -> Vec<MenuItem> {
    let current = b.workspace();
    let id = current.id();
    let mut items: Vec<MenuItem> = b
        .workspaces()
        .iter()
        .map(|w| {
            let mut item = MenuItem::new(w.name(), Command::SelectWorkspace(w.id()));
            item.accent = Some(w.accent());
            item.checked = w.id() == id;
            item
        })
        .collect();
    items.push(MenuItem::new("New workspace", Command::NewWorkspace).divided());
    items.push(MenuItem::new("Rename", Command::RenameWorkspace(id)).divided());
    items.push(MenuItem::new("Change colour", Command::SetAccent(id, (current.accent() + 1) % Workspace::ACCENTS)));
    let index = b.workspaces().iter().position(|w| w.id() == id).unwrap_or(0);
    if index > 0 {
        items.push(MenuItem::new("Move up", Command::MoveWorkspace(id, index - 1)));
    }
    if b.workspaces().len() > 1 {
        let mut delete = MenuItem::new("Delete workspace", Command::DeleteWorkspace(id)).divided();
        delete.danger = true;
        items.push(delete);
    }
    items
}

pub fn view(s: &Shell, sidebar_w: f32, insets: ChromeInsets, t: &Theme) -> Option<El> {
    let layer = || el().absolute(0.0, 0.0).w_full().h_full();
    Some(match s.overlay.as_ref()? {
        Overlay::Finder(finder) => {
            // The address card opens over the address itself, wherever that is.
            let beside = finder.mode == FinderMode::Address && !s.focus && toolbar::in_sidebar(s);
            let (scrim, top) = match finder.mode {
                FinderMode::Address if beside => (None, TOOLBAR_H - 6.0),
                FinderMode::Address => (None, 1.0),
                FinderMode::Palette => (Some(t.scrim), 96.0),
            };
            let mut layer = layer()
                .key("finder-layer")
                .pl(if beside { GUTTER - 6.0 } else { sidebar_w + 24.0 })
                .pr(if finder.mode == FinderMode::Address { insets.trailing + 12.0 } else { 24.0 })
                .pt(top)
                .child({
                    let line = row().w_full().items_start();
                    let line = if beside { line } else { line.justify_center() };
                    line.child(finder_card(finder, &s.browser, t))
                });
            if let Some(scrim) = scrim {
                layer = layer.fill(scrim);
            }
            layer
        }
        Overlay::Menu(menu) => layer().key("menu-layer").child(menu_card(menu, &s.browser, t)),
        Overlay::Confirm(command) => {
            layer().key("confirm-layer").fill(t.scrim).center().child(confirm_card(command, &s.browser, t))
        }
    })
}

fn dismiss(s: &mut Shell, tx: &mut Tx) {
    s.run(Command::Dismiss, tx);
}

fn finder_edit(s: &mut Shell) -> Option<&mut TextEdit> {
    match &mut s.overlay {
        Some(Overlay::Finder(finder)) => Some(&mut finder.edit),
        _ => None,
    }
}

fn finder_card(finder: &Finder, b: &Browser, t: &Theme) -> El {
    let (label, hint) = match finder.mode {
        FinderMode::Address => ("Address", format!("Search {} or enter an address", b.prefs.search.name())),
        FinderMode::Palette => ("Command palette", "Search commands and tabs".to_owned()),
    };
    let input = row()
        .key("finder-field")
        .w_full()
        .h(44.0)
        .px(14.0)
        .gap(10.0)
        .center_y()
        .child(glyph(Glyph::Search, t.accent))
        .child(
            field(&finder.edit, "finder-input", label, INPUT, t)
                .grow(1.0)
                .placeholder(hint, t.muted)
                .on_edit_opt(finder_edit),
        );
    let offers = finder.offers(b);
    let mut card = overlay(t)
        .key("finder")
        .role("dialog")
        .label(label)
        .w_full()
        .max_w(620.0)
        .clip_soft(0.0)
        .modal_tx(true, dismiss)
        .child(input);
    if !offers.is_empty() {
        let list = offers.into_iter().enumerate().fold(
            col().key("offers").role("listbox").label("Suggestions").w_full().padding(6.0).gap(1.0),
            |list, (i, offer)| {
                let chosen = finder.selected == Some(i);
                let mut item = row()
                    .key(format!("offer-{i}"))
                    .role("option")
                    .label(offer.title.clone())
                    .a11y_selected(chosen)
                    .w_full()
                    .h(ROW)
                    .px(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(RADIUS)
                    .press(t.press)
                    .on_press(runs(offer.command))
                    .child(glyph(offer.icon, if chosen { t.accent } else { t.muted }))
                    .child(text(offer.title).font(LABEL).color(t.text).grow(1.0).truncate())
                    .child(text(offer.detail).font(SMALL).color(t.muted).max_w(240.0).truncate());
                item = if chosen { item.fill(t.press) } else { item.hover(t.hover) };
                list.child(item)
            },
        );
        card = card.child(hairline(t)).child(list);
    } else if finder.mode == FinderMode::Palette {
        card = card
            .child(hairline(t))
            .child(row().px(16.0).h(48.0).center_y().child(text("Nothing matches").font(LABEL).color(t.muted)));
    }
    card
}

const ROW: f32 = 34.0;

fn menu_card(menu: &Menu, b: &Browser, t: &Theme) -> El {
    let label = match menu.kind {
        MenuKind::Tab(_) => "Tab",
        MenuKind::Workspaces => "Workspaces",
    };
    let card = overlay(t)
        .key("menu")
        .role("menu")
        .label(label)
        .min_w(220.0)
        .max_w(320.0)
        .padding(5.0)
        .anchored_rect([menu.at[0], menu.at[1], 0.0, 0.0], Side::Bottom, Align::Start, 2.0)
        .modal_tx(true, dismiss);
    menu.items(b).into_iter().enumerate().fold(card, |mut card, (i, item)| {
        if item.divided {
            card = card.child(el().w_full().py(4.0).px(6.0).child(hairline(t)));
        }
        let ink = if item.danger { t.danger } else { t.text };
        let mut line = row()
            .key(format!("menu-{i}"))
            .role("menuitem")
            .label(item.label.clone())
            .w_full()
            .h(30.0)
            .px(10.0)
            .gap(10.0)
            .center_y()
            .radius(7.0)
            .press(t.press)
            .on_press(runs(item.command));
        if let Some(accent) = item.accent {
            line = line.child(el().size(10.0, 10.0).radius(5.0).fill(t.workspace(accent)));
        }
        line = line.child(text(item.label).font(LABEL).color(ink).grow(1.0).truncate());
        if item.checked {
            line = line.child(glyph(Glyph::Check, t.accent));
        } else if !item.detail.is_empty() {
            line = line.child(keys(item.detail, t));
        }
        line = if menu.selected == Some(i) { line.fill(t.press) } else { line.hover(t.hover) };
        card.child(line)
    })
}

fn confirm_card(command: &Command, b: &Browser, t: &Theme) -> El {
    let (title, body, action) = match command {
        Command::DeleteWorkspace(id) => delete_text(*id, b),
        Command::ClearSiteData => (
            "Clear cookies and site data?".to_owned(),
            "You will be signed out of websites, and their caches are emptied.".to_owned(),
            "Clear data",
        ),
        Command::ClearThisSite => {
            let site = site(b.active_tab().location().url());
            (
                format!("Clear data for {site}?"),
                "You will be signed out of this site, and what it stored here is removed. Other sites are left alone.".to_owned(),
                "Clear data",
            )
        }
        Command::Quit => (
            "Close and cancel downloads?".to_owned(),
            "Files are still arriving. Closing Auren cancels them and removes the unfinished parts.".to_owned(),
            "Cancel and close",
        ),
        _ => (
            "Clear all history?".to_owned(),
            "Every recorded visit, the list of closed tabs and each tab’s way back are removed. Bookmarks and open tabs stay.".to_owned(),
            "Clear history",
        ),
    };
    overlay(t)
        .key("confirm")
        .role("alertdialog")
        .label(title.clone())
        .w(if *command == Command::Quit { 460.0 } else { 380.0 })
        .padding(22.0)
        .modal_tx(true, dismiss)
        .child(text(title).font(HEADING).color(t.text).wrap())
        .child(text(body).font(BODY).color(t.muted).wrap().mt(6.0))
        .child(
            row()
                .w_full()
                .mt(20.0)
                .gap(8.0)
                .justify_end()
                .children((*command == Command::Quit).then(|| {
                    let see = Command::ShowPage(auren_core::InternalPage::Downloads);
                    button("see-downloads", "See downloads", t.text, see, t)
                }))
                .child(button(
                    "cancel",
                    if *command == Command::Quit { "Keep open" } else { "Cancel" },
                    t.text,
                    Command::Dismiss,
                    t,
                ))
                .child(
                    row()
                        .key("proceed")
                        .role("button")
                        .label(action)
                        .focusable(true)
                        .press_on_return()
                        .h(32.0)
                        .px(14.0)
                        .center()
                        .radius(RADIUS)
                        .border(1.0, t.danger)
                        .hover(t.hover)
                        .press(t.press)
                        .on_press(|s: &mut Shell, tx: &mut Tx| s.confirm(tx))
                        .child(text(action).font(LABEL).color(t.danger)),
                ),
        )
}

fn delete_text(id: WorkspaceId, b: &Browser) -> (String, String, &'static str) {
    let workspace = b.workspaces().iter().find(|w| w.id() == id);
    let name = workspace.map_or("workspace", |w| w.name());
    let body = match workspace.map_or(0, |w| w.tabs().len()) {
        1 => "Its tab closes too. Reopen it with Ctrl Shift T.".to_owned(),
        n => format!("Its {n} tabs close too. Reopen recent ones with Ctrl Shift T."),
    };
    (format!("Delete “{name}”?"), body, "Delete")
}
