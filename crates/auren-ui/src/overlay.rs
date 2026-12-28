//! What floats above the window: the finder, menus and confirmations. One at a time.

use auren_core::{Browser, Cargo, GroupId, Material, Place, Section, SidebarMode, Tab, TabId, Workspace, WorkspaceId};
use rune::{Align, ChromeInsets, El, ScrollSpec, Side, TextEdit, Tx, col, el, row, text};

use crate::command::Command;
use crate::finder::{Finder, FinderMode};
use crate::glyph::{Glyph, glyph};
use crate::keymap::shown;
use crate::theme::{BODY, GUTTER, HEADING, INPUT, LABEL, RADIUS, SMALL, TOOLBAR_H, Theme};
use crate::tidy::Preview;
use crate::widgets::{button, field, hairline, keys, overlay, row_button, runs};
use crate::{Shell, favourites, shield, sidebar, site_panel, tidy, toolbar};
use auren_core::{clean_link, site};

pub enum Overlay {
    Finder(Box<Finder>),
    Menu(Menu),
    /// Asks before running a command that cannot simply be undone.
    Confirm(Command),
    /// What Shield did on the page, opening here.
    Shield([f32; 2]),
    /// What could be tidied up among the tabs.
    Tidy(Box<Preview>),
    /// All that holds for the site of the page being shown, opening here.
    Site([f32; 2]),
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
    /// Opens beside the tab itself, for the keyboard.
    pub beside: bool,
    /// All tabs that are chosen, if the tab is one of several.
    pub chosen: Vec<TabId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    Tab(TabId),
    Group(GroupId),
    Workspaces,
    /// One of the favourites on a new tab, by its place.
    Favourite(usize),
}

pub struct MenuItem {
    label: String,
    detail: String,
    /// A workspace's colour in place of an icon.
    accent: Option<u8>,
    checked: bool,
    danger: bool,
    pub command: Command,
    /// Starts a new section.
    divided: bool,
    /// One of a row of colours to choose from.
    swatch: bool,
}

impl MenuItem {
    fn new(label: impl Into<String>, command: Command) -> Self {
        Self {
            label: label.into(),
            detail: String::new(),
            accent: None,
            checked: false,
            danger: false,
            command,
            divided: false,
            swatch: false,
        }
    }

    /// Shows the keys that do the same, by their action's id.
    fn keys(mut self, b: &Browser, action: &str) -> Self {
        self.detail = shown(&b.prefs, action);
        self
    }

    fn divided(mut self) -> Self {
        self.divided = true;
        self
    }
}

impl Menu {
    pub fn new(kind: MenuKind, at: [f32; 2]) -> Self {
        Self { kind, at, selected: None, muted: None, idle: false, beside: false, chosen: Vec::new() }
    }

    pub fn items(&self, b: &Browser) -> Vec<MenuItem> {
        match self.kind {
            MenuKind::Tab(_) if self.chosen.len() > 1 => chosen_items(&self.chosen, b),
            MenuKind::Tab(id) => tab_items(id, self.muted, self.idle, b),
            MenuKind::Group(id) => group_items(id, b),
            MenuKind::Workspaces => workspace_items(b),
            MenuKind::Favourite(at) => favourite_items(at, b),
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

/// What can be done to several tabs at once.
fn chosen_items(chosen: &[TabId], b: &Browser) -> Vec<MenuItem> {
    let count = chosen.len();
    let mut items = vec![
        MenuItem::new(format!("Group {count} tabs"), Command::GroupChosen),
        MenuItem::new("Save as a workset", Command::KeepChosen),
    ];
    let cargo = Cargo::Tabs(chosen.to_vec());
    if !b.as_bookmarks(&cargo).is_empty() {
        items.push(MenuItem::new("Bookmark all", Command::Bookmark(cargo)));
    }
    for (i, w) in b.workspaces().iter().filter(|w| w.id() != b.workspace().id()).enumerate() {
        let mut item = MenuItem::new(format!("Move to {}", w.name()), Command::MoveChosen(w.id()));
        item.divided = i == 0;
        items.push(item);
    }
    items.push(MenuItem::new("Choose none", Command::ChooseNone).divided());
    items.push(MenuItem::new(format!("Close {count} tabs"), Command::CloseChosen));
    items
}

fn tab_items(id: TabId, muted: Option<bool>, idle: bool, b: &Browser) -> Vec<MenuItem> {
    let Some(tab) = b.tab(id) else { return Vec::new() };
    let mut items = vec![
        MenuItem::new("New tab", Command::NewTab).keys(b, "tab.new"),
        MenuItem::new("New private tab", Command::NewPrivateTab).keys(b, "tab.private"),
        MenuItem::new("Duplicate", Command::Duplicate(id)),
        MenuItem::new(if tab.pinned() { "Unpin" } else { "Pin" }, Command::SetPinned(id, !tab.pinned())),
    ];
    if tab.location().is_web() {
        items.insert(2, MenuItem::new("Reload", Command::ReloadTab(id)));
        items.push(MenuItem::new("Copy address", Command::CopyAddress(id)));
        items.extend(clean_item(id, tab.location().url()));
        let cargo = Cargo::Tabs(vec![id]);
        if !b.as_bookmarks(&cargo).is_empty() {
            items.push(MenuItem::new("Bookmark", Command::Bookmark(cargo)));
        }
    }
    if let Some(muted) = muted {
        items.push(MenuItem::new(if muted { "Unmute" } else { "Mute" }, Command::SetMuted(id, !muted)));
    }
    if idle {
        items.push(MenuItem::new("Unload", if tab.pinned() { Command::PutAway(id) } else { Command::Unload(id) }));
    }
    if tab.location().is_web() {
        let mut keep = MenuItem::new("Keep loaded", Command::SetKeep(id, !tab.keep));
        keep.checked = tab.keep;
        items.push(keep);
        items.extend(awake_item(tab, b));
    }
    let own = tab.group();
    let mut group = MenuItem::new("New group", Command::NewGroup(id)).divided();
    if id == b.active() && own.is_none() {
        group = group.keys(b, "tab.group");
    }
    items.push(group);
    for group in b.workspace().groups().iter().filter(|group| own != Some(group.id())) {
        let mut item = MenuItem::new(format!("Add to {}", group.name()), Command::SetGroup(id, Some(group.id())));
        item.accent = Some(group.accent());
        items.push(item);
    }
    if own.is_some() {
        items.push(MenuItem::new("Remove from group", Command::SetGroup(id, None)));
    }
    let split = items.len();
    if b.workspace().split().is_some_and(|s| s.contains(id)) {
        items.push(MenuItem::new("Swap panes", Command::SwapPanes));
        items.push(MenuItem::new("Even panes", Command::EvenPanes));
        items.push(MenuItem::new("Leave split view", Command::ExitSplit));
    } else if id == b.active() {
        items.push(MenuItem::new("Split view", Command::SplitNew).keys(b, "split"));
    } else {
        items.push(MenuItem::new("Open beside current tab", Command::SplitWith(id)));
    }
    items[split].divided = true;
    for (i, w) in b.workspaces().iter().filter(|w| w.id() != b.workspace().id()).enumerate() {
        let mut item = MenuItem::new(format!("Move to {}", w.name()), Command::MoveToWorkspace(id, w.id()));
        item.divided = i == 0;
        items.push(item);
    }
    if tab.pinned() {
        // Closing by the usual keys only lets its page go, so what takes the tab away says so.
        items.push(MenuItem::new("Close and unpin", Command::CloseTab(id)).divided());
    } else {
        items.push(MenuItem::new("Close", Command::CloseTab(id)).keys(b, "tab.close").divided());
    }
    let tabs = b.workspace().tabs();
    let at = tabs.iter().position(|t| t.id() == id).unwrap_or(0);
    if tabs.iter().any(|t| !t.pinned() && t.id() != id) {
        items.push(MenuItem::new("Close others", Command::CloseOthers(id)));
    }
    if tabs[at + 1..].iter().any(|t| !t.pinned()) {
        items.push(MenuItem::new("Close tabs below", Command::CloseAfter(id)));
    }
    if b.can_reopen() {
        items.push(MenuItem::new("Reopen closed tab", Command::ReopenTab).keys(b, "tab.reopen"));
    }
    items
}

fn favourite_items(at: usize, b: &Browser) -> Vec<MenuItem> {
    let Some((bookmark, location)) = favourites::list(b).nth(at) else { return Vec::new() };
    let url = &bookmark.url;
    let mut items = vec![MenuItem::new("Open in new tab", Command::OpenInNewTab(location))];
    for (name, right) in [("Move left", false), ("Move right", true)] {
        items.extend(favourites::step(b, url, right).map(|command| MenuItem::new(name, command)));
    }
    items.push(MenuItem::new("Remove bookmark", Command::RemoveBookmark(url.clone())).divided());
    items
}

/// A row of colours, the current one ticked.
fn swatches(current: u8, command: impl Fn(u8) -> Command) -> impl Iterator<Item = MenuItem> {
    const NAMES: [&str; Workspace::ACCENTS as usize] = ["Sand", "Coral", "Green", "Teal", "Blue", "Rose"];
    (0..Workspace::ACCENTS).map(move |accent| {
        let mut item = MenuItem::new(NAMES[usize::from(accent)], command(accent));
        item.accent = Some(accent);
        item.checked = accent == current;
        item.divided = accent == 0;
        item.swatch = true;
        item
    })
}

fn group_items(id: GroupId, b: &Browser) -> Vec<MenuItem> {
    let Some(group) = b.workspace().group(id) else { return Vec::new() };
    let folded = group.collapsed();
    let mut items = vec![
        MenuItem::new("New tab in group", Command::NewTabIn(id)),
        MenuItem::new(if folded { "Unfold" } else { "Fold" }, Command::SetCollapsed(id, !folded)),
        MenuItem::new("Rename", Command::RenameGroup(id)),
    ];
    items.extend(swatches(group.accent(), |accent| Command::SetGroupAccent(id, accent)));
    let whole = Cargo::Group(id);
    items.push(MenuItem::new("Save as a workset", Command::KeepTabs(whole.clone())).divided());
    if !b.as_bookmarks(&whole).is_empty() {
        items.push(MenuItem::new("Bookmark all", Command::Bookmark(whole.clone())));
    }
    for (i, w) in b.workspaces().iter().filter(|w| w.id() != b.workspace().id()).enumerate() {
        let end = Place { workspace: w.id(), section: Section::Loose, before: None };
        let mut item = MenuItem::new(format!("Move to {}", w.name()), Command::Put(whole.clone(), end));
        item.divided = i == 0;
        items.push(item);
    }
    items.push(MenuItem::new("Ungroup", Command::Ungroup(id)).divided());
    let mut close = MenuItem::new("Close group", Command::CloseGroup(id));
    close.danger = true;
    items.push(close);
    items
}

/// Offers an address without its trackers, saying which would go.
fn clean_item(id: TabId, url: &str) -> Option<MenuItem> {
    let (_, names) = clean_link(url)?;
    let shown = if names.len() > 2 { format!("{} and {} more", names[0], names.len() - 1) } else { names.join(", ") };
    Some(MenuItem::new(format!("Copy without {shown}"), Command::CopyCleanAddress(id)))
}

/// Offers to leave a site's pages running. A private tab's site is not written down.
fn awake_item(tab: &Tab, b: &Browser) -> Option<MenuItem> {
    let here = site(tab.location().url());
    if here.is_empty() || tab.private() {
        return None;
    }
    let awake = b.library.is_awake(here);
    let mut item = MenuItem::new(format!("Keep {here} awake"), Command::SetAwake(here.to_owned(), !awake));
    item.checked = awake;
    Some(item)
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
    let mut sleek = MenuItem::new("Sleek mode", Command::ToggleSleek).keys(b, "sleek");
    sleek.checked = b.prefs.sidebar() == SidebarMode::Sleek;
    items.push(sleek);
    let mut immersive = MenuItem::new("Immersive mode", Command::ToggleImmersive).keys(b, "immersive");
    immersive.checked = b.prefs.sidebar() == SidebarMode::Immersive;
    items.push(immersive);
    if b.workset_tabs().next().is_some() {
        items.push(MenuItem::new("Save tabs as a workset", Command::NewWorkset).keys(b, "workset"));
    }
    items.push(MenuItem::new("Tidy tabs", Command::PreviewTidy).keys(b, "tidy"));
    items.push(MenuItem::new("Rename", Command::RenameWorkspace(id)).divided());
    let (next, shown) = next_material(current.material());
    items.push(MenuItem::new(format!("Material: {shown}"), Command::SetWorkspaceMaterial(id, next)));
    items.extend(swatches(current.accent(), |accent| Command::SetAccent(id, accent)));
    let first = items.len();
    let index = b.workspaces().iter().position(|w| w.id() == id).unwrap_or(0);
    if index > 0 {
        items.push(MenuItem::new("Move up", Command::MoveWorkspace(id, index - 1)));
    }
    if index + 1 < b.workspaces().len() {
        items.push(MenuItem::new("Move down", Command::MoveWorkspace(id, index + 1)));
    }
    if let Some(item) = items.get_mut(first) {
        item.divided = true;
    }
    if b.workspaces().len() > 1 {
        let mut delete = MenuItem::new("Delete workspace", Command::DeleteWorkspace(id)).divided();
        delete.danger = true;
        items.push(delete);
    }
    items
}

/// The material after this one, and this one's name. After the last comes the usual one again.
fn next_material(now: Option<Material>) -> (Option<Material>, &'static str) {
    let Some(now) = now else { return (Some(Material::ALL[0]), "as in Settings") };
    let index = Material::ALL.iter().position(|m| *m == now).unwrap_or(0);
    (Material::ALL.get(index + 1).copied(), now.name())
}

pub fn view(s: &Shell, sidebar_w: f32, height: f32, insets: ChromeInsets, t: &Theme) -> Option<El> {
    let layer = || el().absolute(0.0, 0.0).w_full().h_full();
    Some(match s.overlay.as_ref()? {
        Overlay::Finder(finder) => {
            // The address card opens over the address itself, wherever that is.
            let [x, y] = sidebar::origin(s);
            let there = !s.sleek() || s.reveal.mounted();
            let beside = finder.mode == FinderMode::Address && !s.focus && there && toolbar::in_sidebar(s);
            let (scrim, top) = match finder.mode {
                FinderMode::Address if beside => (None, y + TOOLBAR_H - 6.0),
                FinderMode::Address if s.sleek() && !s.focus => (None, 96.0),
                FinderMode::Address => (None, 1.0),
                FinderMode::Palette | FinderMode::Switch => (Some(t.scrim), 96.0),
            };
            let mut layer = layer()
                .key("finder-layer")
                .pl(if beside { x + GUTTER - 6.0 } else { sidebar_w + 24.0 })
                .pr(if finder.mode == FinderMode::Address && !s.sleek() { insets.trailing + 12.0 } else { 24.0 })
                .pt(top)
                .child({
                    let line = row().w_full().items_start();
                    let line = if beside { line } else { line.justify_center() };
                    line.child(finder_card(finder, s, t))
                });
            if let Some(scrim) = scrim {
                layer = layer.fill(scrim);
            }
            layer
        }
        Overlay::Menu(menu) => layer().key("menu-layer").child(menu_card(menu, height, &s.browser, t)),
        Overlay::Shield(at) => layer().key("shield-layer").children(shield::panel(s, *at, height, insets, t)),
        Overlay::Site(at) => layer().key("site-layer").child(site_panel::panel(s, *at, height, t)),
        Overlay::Tidy(preview) => {
            layer().key("tidy-layer").fill(t.scrim).center().child(tidy::card(preview, s, height, t))
        }
        Overlay::Confirm(command) => {
            layer().key("confirm-layer").fill(t.scrim).center().child(confirm_card(command, s, t))
        }
    })
}

pub fn dismiss(s: &mut Shell, tx: &mut Tx) {
    s.run(Command::Dismiss, tx);
}

fn finder_edit(s: &mut Shell) -> Option<&mut TextEdit> {
    match &mut s.overlay {
        Some(Overlay::Finder(finder)) => Some(&mut finder.edit),
        _ => None,
    }
}

fn finder_card(finder: &Finder, s: &Shell, t: &Theme) -> El {
    let b = &s.browser;
    let (label, hint) = match finder.mode {
        FinderMode::Address => ("Address", format!("Search {} or enter an address", b.prefs.search_name())),
        FinderMode::Palette => ("Command palette", "Search commands and tabs".to_owned()),
        FinderMode::Switch => ("Quick switch", "Go to a tab".to_owned()),
    };
    // The field keeps the keyboard, so it is the field that says which row Enter would take.
    let field = field(&finder.edit, "finder-input", label, INPUT, t).role("combobox").controls("offers");
    let field = match finder.selected {
        Some(i) => field.active_descendant(format!("offer-{i}")),
        None => field,
    };
    let input = row()
        .key("finder-field")
        .w_full()
        .h(44.0)
        .px(14.0)
        .gap(10.0)
        .center_y()
        .child(glyph(Glyph::Search, t.accent))
        .child(field.grow(1.0).placeholder(hint, t.muted).on_edit_opt(finder_edit));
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
                if let (FinderMode::Switch, Command::SelectTab(id)) = (finder.mode, &offer.command) {
                    return list.children(b.tab(*id).map(|tab| switch_row(tab, s, i, chosen, t)));
                }
                let mut item = row()
                    .key(format!("offer-{i}"))
                    .role("option")
                    .label(format!("{} {}", offer.title, offer.detail).trim_end().to_owned())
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
        if finder.mode == FinderMode::Switch {
            let hint = "Enter to go there. Ctrl Enter to open it beside this tab.";
            card = card.child(hairline(t)).child(
                row().w_full().h(32.0).px(16.0).center_y().child(text(hint).font(SMALL).color(t.muted).truncate()),
            );
        }
    } else if finder.mode == FinderMode::Switch && finder.edit.text.trim().is_empty() {
        card = card
            .child(hairline(t))
            .child(row().px(16.0).h(48.0).center_y().child(text("No other tab is open").font(LABEL).color(t.muted)));
    } else if finder.mode != FinderMode::Address {
        card = card
            .child(hairline(t))
            .child(row().px(16.0).h(48.0).center_y().child(text("Nothing matches").font(LABEL).color(t.muted)));
    }
    card
}

/// A tab to switch to: whose page it is, where it is kept, and whether it can be heard.
fn switch_row(tab: &Tab, s: &Shell, i: usize, chosen: bool, t: &Theme) -> El {
    let id = tab.id();
    let home = s.browser.workspaces().iter().find(|w| w.tabs().iter().any(|tab| tab.id() == id));
    let several = s.browser.workspaces().len() > 1;
    let place = home.filter(|_| several).map(|w| {
        row()
            .gap(6.0)
            .center_y()
            .shrink_by(0.0)
            .max_w(150.0)
            .child(el().size(8.0, 8.0).radius(4.0).fill(t.workspace(w.accent())))
            .child(text(w.name().to_owned()).font(SMALL).color(t.muted).truncate())
    });
    let sound = s.pages.get(&id).filter(|page| page.playing).map(|page| {
        let (label, icon) = if page.muted { ("Muted", Glyph::Muted) } else { ("Playing sound", Glyph::Sound) };
        el().role("img").label(label).child(glyph(icon, t.accent))
    });
    let url = tab.location().url();
    let host = if tab.location().is_web() { site(url) } else { "" };
    let beside = s.beside(id).then(|| {
        let label = format!("Open {} beside this tab", tab.title());
        row_button("beside", label, Glyph::Split, t.muted, Command::SplitWith(id), t)
            .help("Open beside this tab")
            .group_opacity(if chosen { 1.0 } else { 0.0 }, 1.0)
    });
    let item = row()
        .key(format!("offer-{i}"))
        .role("option")
        .label(format!("{} {host}", tab.title()).trim_end().to_owned())
        .a11y_selected(chosen)
        .w_full()
        .h(38.0)
        .pl(10.0)
        .pr(6.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS)
        .press(t.press)
        .on_press(runs(Command::SelectTab(id)))
        .hover_group()
        .child(sidebar::site_icon(tab, s, chosen, t))
        .child(text(tab.title().to_owned()).font(LABEL).color(t.text).shrink().truncate())
        .child(text(host.to_owned()).font(SMALL).color(t.muted).grow(1.0).min_w(0.0).truncate())
        .children(sound)
        .children(place)
        .children(beside);
    if chosen { item.fill(t.press) } else { item.hover(t.hover) }
}

const ROW: f32 = 34.0;
const MENU_ROW: f32 = 30.0;
const SWATCH_ROW: f32 = 32.0;

fn menu_card(menu: &Menu, height: f32, b: &Browser, t: &Theme) -> El {
    let items = menu.items(b);
    // Moved up if it would run past the bottom, and scrolled if the window is shorter than it.
    let swatches = items.iter().filter(|item| item.swatch).count();
    let lines = (items.len() - swatches) as f32 * MENU_ROW + if swatches > 0 { SWATCH_ROW } else { 0.0 };
    let tall = lines + items.iter().filter(|item| item.divided).count() as f32 * 9.0 + 12.0;
    let top = menu.at[1].min(height - tall - 10.0).max(6.0);
    let label = match menu.kind {
        MenuKind::Tab(_) => "Tab",
        MenuKind::Group(_) => "Group",
        MenuKind::Workspaces => "Workspaces",
        MenuKind::Favourite(_) => "Favourite",
    };
    let card = overlay(t)
        .key("menu")
        .role("menu")
        .label(label)
        .min_w(220.0)
        .max_w(320.0)
        .padding(5.0)
        .max_h(height - 14.0)
        .scroll(ScrollSpec::default())
        // It keeps the keyboard, and says which line Enter would take.
        .focusable(true)
        .no_focus_ring()
        .active_descendant(menu.selected.map(|i| format!("menu-{i}")).unwrap_or_default())
        .modal_tx(true, dismiss);
    let card = match menu.kind {
        MenuKind::Tab(id) if menu.beside => card.anchored(format!("tab-{}", id.get()), Side::Bottom, Align::Start, 2.0),
        _ => card.anchored_rect([menu.at[0], top, 0.0, 0.0], Side::Bottom, Align::Start, 2.0),
    };
    let mut colours = Vec::new();
    items.into_iter().enumerate().fold(card, |mut card, (i, item)| {
        if item.divided {
            card = card.child(el().w_full().py(4.0).px(6.0).child(hairline(t)));
        }
        if item.swatch {
            colours.push(swatch(i, item, menu.selected == Some(i), t));
            if colours.len() == usize::from(Workspace::ACCENTS) {
                card = card.child(row().w_full().shrink_by(0.0).px(4.0).children(colours.drain(..)));
            }
            return card;
        }
        let ink = if item.danger { t.danger } else { t.text };
        let mut line = row()
            .key(format!("menu-{i}"))
            .role("menuitem")
            .label(format!("{} {}", item.label, item.detail).trim_end().to_owned())
            .w_full()
            .h(MENU_ROW)
            .shrink_by(0.0)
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
            line = line.child(keys(&item.detail, t));
        }
        line = if menu.selected == Some(i) { line.fill(t.press) } else { line.hover(t.hover) };
        card.child(line)
    })
}

fn confirm_card(command: &Command, s: &Shell, t: &Theme) -> El {
    let b = &s.browser;
    let typed = match s.care.typed {
        1 => "One of them may hold something you typed, which would be lost.".to_owned(),
        n => format!("{n} of them may hold something you typed, which would be lost."),
    };
    let (title, body, action) = match command {
        Command::ClosePeek => (
            "Close this page?".to_owned(),
            "It may hold something you typed, which would be lost.".to_owned(),
            "Close page",
        ),
        Command::Unload(_) | Command::PutAway(_) => (
            "Unload this tab?".to_owned(),
            "It may hold something you typed, which would be lost. The tab itself stays.".to_owned(),
            "Unload",
        ),
        Command::CloseTab(_)
        | Command::CloseChosen
        | Command::CloseOthers(_)
        | Command::CloseAfter(_)
        | Command::CloseDuplicates
        | Command::TidyUp(_)
        | Command::Undo
        | Command::CloseGroup(_) => match s.care.going {
            1 => {
                let body = "It may hold something you typed, which would be lost.".to_owned();
                ("Close this tab?".to_owned(), body, "Close tab")
            }
            n => (format!("Close {n} tabs?"), typed, "Close tabs"),
        },
        Command::DeleteWorkspace(id) => {
            let (title, body, action) = delete_text(*id, b);
            (title, if s.care.typed > 0 { format!("{body} {typed}") } else { body }, action)
        }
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
        Command::RemoveProfile(_, name) => (
            format!("Remove {name}?"),
            "Its tabs, history, bookmarks, settings and sign-ins are deleted from this PC. This cannot be undone.".to_owned(),
            "Remove profile",
        ),
        Command::ReloadTab(_) => (
            "Reload this page?".to_owned(),
            "What you typed into it would be lost. Shield’s change applies the next time the page loads.".to_owned(),
            "Reload",
        ),
        Command::Quit if s.care.typed > 0 => {
            let body = match s.care.typed {
                1 => "A tab may hold something you typed, which would be lost.".to_owned(),
                n => format!("{n} tabs may hold something you typed, which would be lost."),
            };
            let downloads = if s.downloading() { " Files still arriving are cancelled." } else { "" };
            ("Close Auren?".to_owned(), format!("{body}{downloads}"), "Close Auren")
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
                .children((*command == Command::Quit && s.downloading()).then(|| {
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
        1 => "Its tab closes too. It can be reopened.".to_owned(),
        n => format!("Its {n} tabs close too. Recent ones can be reopened."),
    };
    (format!("Delete “{name}”?"), body, "Delete")
}

fn swatch(i: usize, item: MenuItem, chosen: bool, t: &Theme) -> El {
    let colour = t.workspace(item.accent.unwrap_or(0));
    let ring = el().size(20.0, 20.0).center().radius(10.0);
    let ring = if item.checked { ring.border(1.5, colour) } else { ring };
    let spot = el()
        .key(format!("menu-{i}"))
        .role("menuitemradio")
        .label(item.label.clone())
        .a11y_selected(item.checked)
        .help(item.label)
        .grow(1.0)
        .h(SWATCH_ROW)
        .center()
        .radius(7.0)
        .press(t.press)
        .on_press(runs(item.command))
        .child(ring.child(el().size(12.0, 12.0).radius(6.0).fill(colour)));
    if chosen { spot.fill(t.press) } else { spot.hover(t.hover) }
}
