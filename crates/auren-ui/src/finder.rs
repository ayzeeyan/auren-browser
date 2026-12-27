//! The floating field behind the address bar and the command palette: what it offers, and for what
//! typing. Drawing it is `overlay`'s job.

use auren_core::{Browser, InternalPage, Location, SearchProvider, ThemePreference, display_url, resolve, site};
use rune::TextEdit;

use crate::command::Command;
use crate::glyph::Glyph;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinderMode {
    Address,
    Palette,
}

pub struct Finder {
    pub mode: FinderMode,
    pub edit: TextEdit,
    /// The chosen row. `None` while the field still shows the untouched address.
    pub selected: Option<usize>,
    /// The text as of the last look, to notice typing.
    seen: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub icon: Glyph,
    pub title: String,
    pub detail: String,
    pub command: Command,
}

const MOST: usize = 8;

impl Finder {
    pub fn address(current: &Location) -> Self {
        let url = if current.is_new_tab() { "" } else { current.url() };
        let mut edit = TextEdit::new(url);
        edit.set_selection(0, url.len());
        Self { mode: FinderMode::Address, edit, selected: None, seen: url.to_owned() }
    }

    /// The address field already holding what was typed.
    pub fn typed(text: &str) -> Self {
        let mut edit = TextEdit::new(text);
        edit.set_selection(text.len(), text.len());
        Self { mode: FinderMode::Address, edit, selected: Some(0), seen: text.to_owned() }
    }

    pub fn palette() -> Self {
        Self { mode: FinderMode::Palette, edit: TextEdit::new(""), selected: Some(0), seen: String::new() }
    }

    /// Typing starts the choice over at the best offer.
    pub fn notice_typing(&mut self) -> bool {
        if self.edit.text == self.seen {
            return false;
        }
        self.seen.clone_from(&self.edit.text);
        self.selected = Some(0);
        true
    }

    pub fn step(&mut self, by: isize, browser: &Browser) {
        let len = self.offers(browser).len() as isize;
        if len > 0 {
            let from = self.selected.map_or(if by > 0 { -1 } else { 0 }, |s| s as isize);
            self.selected = Some((from + by).rem_euclid(len) as usize);
        }
    }

    /// What Enter does.
    pub fn submit(&self, browser: &Browser) -> Option<Command> {
        match self.selected {
            Some(index) => self.offers(browser).into_iter().nth(index).map(|offer| offer.command),
            None => resolve(&self.edit.text, browser.prefs.search).map(Command::Open),
        }
    }

    pub fn offers(&self, browser: &Browser) -> Vec<Offer> {
        // An untouched address is not a query.
        let query = if self.selected.is_none() || self.edit.text.trim().is_empty() {
            String::new()
        } else {
            self.edit.text.trim().to_lowercase()
        };
        match self.mode {
            FinderMode::Address => address_offers(&self.edit.text, &query, self.selected.is_none(), browser),
            FinderMode::Palette => palette_offers(&query, browser),
        }
    }
}

fn address_offers(typed: &str, query: &str, untouched: bool, browser: &Browser) -> Vec<Offer> {
    let mut offers = Vec::with_capacity(MOST);
    if !untouched && let Some(location) = resolve(typed, browser.prefs.search) {
        offers.push(typed_offer(typed.trim(), location, browser.prefs.search));
    }
    offers.extend(tab_offers(query, browser).take(3));
    // A page already open is offered as its tab, not again from the library.
    let mut seen: Vec<String> = offers
        .iter()
        .filter_map(|o| match &o.command {
            Command::Open(location) => Some(location.url().to_owned()),
            Command::SelectTab(id) => browser.tab(*id).map(|tab| tab.location().url().to_owned()),
            _ => None,
        })
        .collect();
    let library = browser.library.bookmarks().iter().map(|b| (Glyph::Bookmark, &b.url, &b.title));
    let library = library.chain(browser.library.visits().map(|v| (Glyph::History, &v.url, &v.title)));
    for (icon, url, title) in library {
        if offers.len() >= MOST {
            break;
        }
        if !matches(query, title, url) || seen.contains(url) {
            continue;
        }
        let Some(location) = Location::from_url(url) else { continue };
        seen.push(url.clone());
        let name = if title.is_empty() { display_url(url) } else { title };
        offers.push(Offer {
            icon,
            title: name.to_owned(),
            detail: display_url(url).to_owned(),
            command: Command::Open(location),
        });
    }
    offers
}

fn typed_offer(typed: &str, location: Location, search: SearchProvider) -> Offer {
    let searching = location.url() == search.search_url(typed);
    Offer {
        icon: if searching { Glyph::Search } else { Glyph::Globe },
        title: if searching { typed.to_owned() } else { display_url(location.url()).to_owned() },
        detail: if searching { format!("Search {}", search.name()) } else { "Open address".to_owned() },
        command: Command::Open(location),
    }
}

fn tab_offers<'a>(query: &'a str, browser: &'a Browser) -> impl Iterator<Item = Offer> + 'a {
    let several = browser.workspaces().len() > 1;
    browser
        .workspaces()
        .iter()
        .flat_map(|w| w.tabs().iter().map(move |t| (w, t)))
        .filter(move |(_, t)| {
            t.id() != browser.active() && !t.is_blank() && matches(query, t.title(), t.location().url())
        })
        .map(move |(w, t)| Offer {
            icon: location_glyph(t.location()),
            title: t.title().to_owned(),
            detail: if several { format!("Open tab in {}", w.name()) } else { "Open tab".to_owned() },
            command: Command::SelectTab(t.id()),
        })
}

fn palette_offers(query: &str, browser: &Browser) -> Vec<Offer> {
    let active = browser.active();
    let workspace = browser.workspace();
    let offer = |icon, title: &str, detail: &str, command| Offer {
        icon,
        title: title.to_owned(),
        detail: detail.to_owned(),
        command,
    };
    let mut all = vec![
        offer(Glyph::Plus, "New tab", "Ctrl T", Command::NewTab),
        offer(Glyph::Close, "Close tab", "Ctrl W", Command::CloseActiveTab),
        offer(Glyph::Page, "Duplicate tab", "", Command::Duplicate(active)),
    ];
    if browser.can_reopen() {
        all.push(offer(Glyph::History, "Reopen closed tab", "Ctrl Shift T", Command::ReopenTab));
    }
    all.push(match browser.active_tab().pinned() {
        true => offer(Glyph::Pin, "Unpin tab", "", Command::SetPinned(active, false)),
        false => offer(Glyph::Pin, "Pin tab", "", Command::SetPinned(active, true)),
    });
    all.push(match workspace.split() {
        Some(_) => offer(Glyph::Split, "Leave split view", "", Command::ExitSplit),
        None => offer(Glyph::Split, "Split view", "Ctrl Shift S", Command::SplitNew),
    });
    if browser.active_tab().location().is_web() {
        all.push(offer(Glyph::Bookmark, "Bookmark this page", "Ctrl D", Command::ToggleBookmark));
        all.push(offer(Glyph::Reload, "Reload page", "Ctrl R", Command::Reload));
        all.push(offer(Glyph::Search, "Find in page", "Ctrl F", Command::Find));
        all.push(offer(Glyph::Page, "Print", "Ctrl P", Command::Print));
        all.push(offer(Glyph::Page, "Copy address", "", Command::CopyAddress(active)));
        if !site(browser.active_tab().location().url()).is_empty() {
            all.push(offer(Glyph::Lock, "Clear this site’s data", "", Command::ClearThisSite));
        }
    }
    for page in InternalPage::ALL.into_iter().filter(|&p| p != InternalPage::NewTab) {
        all.push(offer(page_glyph(page), page.title(), "Page", Command::ShowPage(page)));
    }
    all.push(offer(Glyph::Sidebar, "Toggle sidebar", "Ctrl B", Command::ToggleSidebar));
    all.push(offer(Glyph::Sidebar, "Toggle full screen", "F11", Command::ToggleFullScreen));
    all.push(offer(Glyph::Page, "Focus mode", "Ctrl Shift F", Command::ToggleFocusMode));
    for theme in ThemePreference::ALL {
        all.push(offer(Glyph::Theme, &format!("Theme: {}", theme.name()), "", Command::SetTheme(theme)));
    }
    all.push(offer(Glyph::Plus, "New workspace", "", Command::NewWorkspace));
    all.push(offer(Glyph::More, "Rename workspace", workspace.name(), Command::RenameWorkspace(workspace.id())));
    for w in browser.workspaces().iter().filter(|w| w.id() != workspace.id()) {
        all.push(offer(Glyph::Forward, &format!("Go to {}", w.name()), "Workspace", Command::SelectWorkspace(w.id())));
    }
    all.retain(|o| matches(query, &o.title, ""));
    if !query.is_empty() {
        // Names that start with what was typed come first; the sort is stable.
        all.sort_by_key(|o| !o.title.to_lowercase().starts_with(query));
    }
    all.extend(tab_offers(query, browser));
    all.truncate(MOST);
    all
}

pub fn location_glyph(location: &Location) -> Glyph {
    match location {
        Location::Internal(page) => page_glyph(*page),
        Location::Web(_) => Glyph::Globe,
    }
}

fn page_glyph(page: InternalPage) -> Glyph {
    match page {
        InternalPage::NewTab => Glyph::Page,
        InternalPage::Settings => Glyph::Settings,
        InternalPage::History => Glyph::History,
        InternalPage::Bookmarks => Glyph::Bookmark,
        InternalPage::Downloads => Glyph::Download,
        InternalPage::Permissions => Glyph::Lock,
        InternalPage::Resources => Glyph::Gauge,
        InternalPage::About => Glyph::Info,
    }
}

/// Every word typed appears somewhere. `query` is already lower case.
pub fn matches(query: &str, title: &str, url: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let title = title.to_lowercase();
    let url = url.to_lowercase();
    query.split_whitespace().all(|word| title.contains(word) || url.contains(word))
}
