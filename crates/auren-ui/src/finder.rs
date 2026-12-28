//! The floating field behind the address bar and the command palette: what it offers, and for what
//! typing. Drawing it is `overlay`'s job.

use auren_core::{Browser, InternalPage, Location, SidebarMode, TabId, ThemePreference, display_url, reckon, site};
use rune::TextEdit;

use crate::command::Command;
use crate::glyph::Glyph;
use crate::keymap::shown_for;
use crate::seek::SETTINGS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinderMode {
    Address,
    Palette,
    /// Tabs only, the last used first.
    Switch,
}

pub struct Finder {
    pub mode: FinderMode,
    pub edit: TextEdit,
    /// The chosen row. `None` while the field still shows the untouched address.
    pub selected: Option<usize>,
    /// The text as of the last look, to notice typing.
    seen: String,
    /// Tabs in the order they were last used, for switching.
    recent: Vec<TabId>,
    /// What can be taken back, in words.
    undo: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// How well it fits what was typed; the lowest first.
    pub rank: u32,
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
        Self { mode: FinderMode::Address, edit, selected: None, seen: url.to_owned(), ..Self::palette(None) }
    }

    /// The address field already holding what was typed.
    pub fn typed(text: &str) -> Self {
        let mut edit = TextEdit::new(text);
        edit.set_selection(text.len(), text.len());
        Self { mode: FinderMode::Address, edit, selected: Some(0), seen: text.to_owned(), ..Self::palette(None) }
    }

    /// Commands, of which one takes back what `undo` says.
    pub fn palette(undo: Option<String>) -> Self {
        Self {
            mode: FinderMode::Palette,
            edit: TextEdit::new(""),
            selected: Some(0),
            seen: String::new(),
            recent: Vec::new(),
            undo,
        }
    }

    pub fn switch(recent: Vec<TabId>) -> Self {
        Self { mode: FinderMode::Switch, recent, ..Self::palette(None) }
    }

    /// The tab that is chosen, if tabs are being switched between.
    pub fn chosen_tab(&self, browser: &Browser) -> Option<TabId> {
        match self.submit(browser)? {
            Command::SelectTab(id) if self.mode == FinderMode::Switch => Some(id),
            _ => None,
        }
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
            None => browser.prefs.find(&self.edit.text).map(|(location, _)| Command::Open(location)),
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
            FinderMode::Palette => palette_offers(&query, self.undo.as_deref(), browser),
            FinderMode::Switch => switch_offers(&query, &self.recent, browser),
        }
    }
}

fn address_offers(typed: &str, query: &str, untouched: bool, browser: &Browser) -> Vec<Offer> {
    let mut offers = Vec::with_capacity(MOST);
    if !untouched && let Some((location, searched)) = browser.prefs.find(typed) {
        offers.push(typed_offer(typed.trim(), location, searched));
    }
    if let Some(answer) = reckon(typed).filter(|_| !untouched) {
        offers.push(Offer {
            rank: 0,
            icon: Glyph::Check,
            title: format!("= {answer}"),
            detail: "Copy the answer".to_owned(),
            command: Command::Copy(answer),
        });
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
        // Something recent that fits is enough while nothing better can be told from the list.
        if (query.is_empty() && offers.len() >= MOST) || seen.contains(url) {
            continue;
        }
        let Some(rank) = rank(query, title, url) else { continue };
        let Some(location) = Location::from_url(url) else { continue };
        seen.push(url.clone());
        let name = if title.is_empty() { display_url(url) } else { title };
        offers.push(Offer {
            rank,
            icon,
            title: name.to_owned(),
            detail: display_url(url).to_owned(),
            command: Command::Open(location),
        });
    }
    // What was typed stays on top, open tabs next, and the rest by fit.
    let first = offers.iter().take_while(|o| !matches!(o.icon, Glyph::Bookmark | Glyph::History)).count();
    offers[first..].sort_by_key(|o| o.rank);
    offers.truncate(MOST);
    offers
}

fn typed_offer(typed: &str, location: Location, searched: Option<String>) -> Offer {
    Offer {
        rank: 0,
        icon: if searched.is_some() { Glyph::Search } else { Glyph::Globe },
        title: if searched.is_some() { typed.to_owned() } else { display_url(location.url()).to_owned() },
        detail: searched.map_or_else(|| "Open address".to_owned(), |name| format!("Search {name}")),
        command: Command::Open(location),
    }
}

fn tab_offers<'a>(query: &'a str, browser: &'a Browser) -> impl Iterator<Item = Offer> + 'a {
    let several = browser.workspaces().len() > 1;
    browser
        .workspaces()
        .iter()
        .flat_map(|w| w.tabs().iter().map(move |t| (w, t)))
        .filter(|(_, t)| t.id() != browser.active() && !t.is_blank())
        .filter_map(move |(w, t)| Some((rank(query, t.title(), t.location().url())?, w, t)))
        .map(move |(rank, w, t)| Offer {
            rank,
            icon: location_glyph(t.location()),
            title: t.title().to_owned(),
            detail: if several { format!("Open tab in {}", w.name()) } else { "Open tab".to_owned() },
            command: Command::SelectTab(t.id()),
        })
}

/// Private tabs are listed only from a private one, and the others only from another.
fn switch_offers(query: &str, recent: &[TabId], browser: &Browser) -> Vec<Offer> {
    let private = browser.active_tab().private();
    let mut offers: Vec<Offer> = tab_offers(query, browser)
        .filter(|offer| {
            let Command::SelectTab(id) = offer.command else { return false };
            browser.tab(id).is_some_and(|tab| tab.private() == private)
        })
        .collect();
    let used = |offer: &Offer| {
        let Command::SelectTab(id) = offer.command else { return usize::MAX };
        recent.iter().position(|&known| known == id).unwrap_or(usize::MAX)
    };
    offers.sort_by_key(|offer| (offer.rank, used(offer)));
    offers.truncate(MOST);
    offers
}

fn palette_offers(query: &str, undo: Option<&str>, browser: &Browser) -> Vec<Offer> {
    let active = browser.active();
    let workspace = browser.workspace();
    let offer = |icon, title: &str, detail: &str, command| Offer {
        rank: 0,
        icon,
        title: title.to_owned(),
        detail: detail.to_owned(),
        command,
    };
    let mut all = vec![
        offer(Glyph::Plus, "New tab", "", Command::NewTab),
        offer(Glyph::Private, "New private tab", "", Command::NewPrivateTab),
        offer(Glyph::Close, "Close tab", "", Command::CloseActiveTab),
        offer(Glyph::Page, "Duplicate tab", "", Command::Duplicate(active)),
    ];
    all.extend(undo.map(|what| offer(Glyph::Back, &format!("Undo: {what}"), "", Command::Undo)));
    all.push(offer(Glyph::Globe, "Paste and go", "Ctrl Shift V in the address", Command::PasteAndGo));
    match browser.duplicates().len() {
        0 => {}
        1 => all.push(offer(Glyph::Close, "Close 1 duplicate tab", "", Command::CloseDuplicates)),
        n => all.push(offer(Glyph::Close, &format!("Close {n} duplicate tabs"), "", Command::CloseDuplicates)),
    }
    all.push(offer(Glyph::Page, "Quick switch", "", Command::QuickSwitch));
    if browser.can_reopen() {
        all.push(offer(Glyph::History, "Reopen closed tab", "", Command::ReopenTab));
    }
    all.push(match browser.active_tab().pinned() {
        true => offer(Glyph::Pin, "Unpin tab", "", Command::SetPinned(active, false)),
        false => offer(Glyph::Pin, "Pin tab", "", Command::SetPinned(active, true)),
    });
    all.push(match workspace.split() {
        Some(_) => offer(Glyph::Split, "Leave split view", "", Command::ExitSplit),
        None => offer(Glyph::Split, "Split view", "", Command::SplitNew),
    });
    if browser.active_tab().location().is_web() {
        all.push(offer(Glyph::Bookmark, "Bookmark this page", "", Command::ToggleBookmark));
        all.push(offer(Glyph::Reload, "Reload page", "", Command::Reload));
        all.push(offer(Glyph::Search, "Find in page", "", Command::Find));
        all.push(offer(Glyph::Page, "Print", "", Command::Print));
        all.push(offer(Glyph::Page, "Copy address", "", Command::CopyAddress(active)));
        if !site(browser.active_tab().location().url()).is_empty() {
            all.push(offer(Glyph::Lock, "About this site", "Permissions, sound, zoom", Command::ShowSite));
            all.push(offer(Glyph::Shield, "Shield for this site", "", Command::ShowShield));
            all.push(offer(Glyph::ShieldOff, "Fix this site", "Pauses Shield and reloads", Command::FixSite(true)));
            all.push(offer(Glyph::Lock, "Clear this site’s data", "", Command::ClearThisSite));
        }
    }
    for page in InternalPage::ALL.into_iter().filter(|&p| p != InternalPage::NewTab) {
        all.push(offer(page_glyph(page), page.title(), "Page", Command::ShowPage(page)));
    }
    all.push(offer(Glyph::Sidebar, "Toggle sidebar", "", Command::ToggleSidebar));
    let immersive =
        if browser.prefs.sidebar() == SidebarMode::Immersive { "Leave Immersive mode" } else { "Immersive mode" };
    all.push(offer(Glyph::Sidebar, immersive, "", Command::ToggleImmersive));
    let sleek = if browser.prefs.sidebar() == SidebarMode::Sleek { "Leave Sleek mode" } else { "Sleek mode" };
    all.push(offer(Glyph::Sidebar, sleek, "", Command::ToggleSleek));
    all.push(offer(Glyph::Sidebar, "Toggle full screen", "", Command::ToggleFullScreen));
    all.push(offer(Glyph::Page, "Focus mode", "", Command::ToggleFocusMode));
    if browser.workset_tabs().next().is_some() {
        all.push(offer(Glyph::Stack, "Save tabs as a workset", "", Command::NewWorkset));
        all.push(offer(Glyph::Stack, "Tidy tabs", "Shows what it would do", Command::PreviewTidy));
    }
    for (index, set) in browser.library.worksets().iter().enumerate() {
        all.push(offer(Glyph::Stack, &format!("Open {}", set.name()), "Workset", Command::OpenWorkset(index, false)));
    }
    for theme in ThemePreference::ALL {
        all.push(offer(Glyph::Theme, &format!("Theme: {}", theme.name()), "", Command::SetTheme(theme)));
    }
    all.push(offer(Glyph::Plus, "New workspace", "", Command::NewWorkspace));
    all.push(offer(Glyph::More, "Rename workspace", workspace.name(), Command::RenameWorkspace(workspace.id())));
    for w in browser.workspaces().iter().filter(|w| w.id() != workspace.id()) {
        all.push(offer(Glyph::Forward, &format!("Go to {}", w.name()), "Workspace", Command::SelectWorkspace(w.id())));
    }
    for g in workspace.groups() {
        let (name, fold) = if g.collapsed() { ("Unfold", false) } else { ("Fold", true) };
        all.push(offer(Glyph::Chevron, &format!("{name} {}", g.name()), "Group", Command::SetCollapsed(g.id(), fold)));
    }
    if workspace.split().is_some() {
        all.push(offer(Glyph::Split, "Go to other pane", "", Command::OtherPane));
        all.push(offer(Glyph::Split, "Swap panes", "", Command::SwapPanes));
        all.push(offer(Glyph::Split, "Even panes", "", Command::EvenPanes));
    }
    let grouped = browser.active_tab().group().is_some();
    let name = if grouped { "Remove tab from group" } else { "Group this tab" };
    all.push(offer(Glyph::More, name, "", Command::GroupActive));
    for o in all.iter_mut().filter(|o| o.detail.is_empty()) {
        o.detail = shown_for(&browser.prefs, &o.command);
    }
    all.retain_mut(|o| {
        let fit = rank(query, &o.title, "");
        o.rank = fit.unwrap_or_default();
        fit.is_some()
    });
    all.extend(tab_offers(query, browser));
    if !query.is_empty() {
        // Behind a command of the same name, and by another word for it behind both.
        for (name, words) in SETTINGS {
            let fit = rank(query, name, "").or_else(|| matches(query, words, name).then_some(5));
            all.extend(fit.map(|rank| Offer {
                rank: rank + 1,
                ..offer(Glyph::Settings, name, "Setting", Command::FindSetting(name))
            }));
        }
        for (index, title, location) in browser.closed_tabs() {
            let shown = if title.is_empty() { display_url(location.url()) } else { title };
            if let Some(rank) = rank(query, title, location.url()) {
                all.push(Offer { rank, ..offer(Glyph::History, shown, "Closed tab", Command::Reopen(index)) });
            }
        }
        // The best few from the library, so it never crowds out commands and tabs that fit as well.
        let mut library = address_offers("", query, true, browser);
        library.retain(|o| matches!(o.icon, Glyph::Bookmark | Glyph::History));
        for o in &mut library {
            if let Command::Open(location) = &o.command {
                o.command = Command::OpenInNewTab(location.clone());
            }
            o.rank += 1;
        }
        all.extend(library);
    }
    // Stable, so equals keep the order above.
    all.sort_by_key(|o| o.rank);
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
        InternalPage::Worksets => Glyph::Stack,
        InternalPage::Downloads => Glyph::Download,
        InternalPage::Permissions => Glyph::Lock,
        InternalPage::Resources => Glyph::Gauge,
        InternalPage::About => Glyph::Info,
        InternalPage::Appearance => Glyph::Theme,
        InternalPage::Keyboard => Glyph::Keyboard,
        InternalPage::Shield => Glyph::Shield,
        InternalPage::Profiles => Glyph::Person,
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

/// How well a name or address fits what was typed, the lower the better; `None` if it does not.
/// Every word has to fit: at the start, at the start of a word, anywhere, or, in the title only,
/// as its letters in order. `query` is already lower case.
pub fn rank(query: &str, title: &str, url: &str) -> Option<u32> {
    if query.is_empty() {
        return Some(0);
    }
    let title = title.to_lowercase();
    let shown = display_url(url).to_lowercase();
    let begins = |text: &str, word: &str| {
        text.match_indices(word).any(|(i, _)| !text[..i].chars().next_back().is_some_and(char::is_alphanumeric))
    };
    query.split_whitespace().try_fold(0, |total, word| {
        let fit = if title.starts_with(word) {
            0
        } else if title.split(|c: char| !c.is_alphanumeric()).any(|part| part == word) || shown.starts_with(word) {
            1
        } else if begins(&title, word) {
            2
        } else if begins(&shown, word) {
            3
        } else if title.contains(word) {
            4
        } else if shown.contains(word) {
            5
        } else if word.chars().count() >= 3 && in_order(word, &title) {
            9
        } else {
            return None;
        };
        Some(total + fit)
    })
}

/// Whether the letters of `word` come in order in `text`, from the start of one of its words and
/// without long gaps: `dwnl` and `gthb` fit, letters scattered over a sentence do not.
fn in_order(word: &str, text: &str) -> bool {
    let span = word.chars().count() * 2 + 2;
    let mut before = None;
    let mut starts = Vec::new();
    for (i, c) in text.char_indices() {
        if !before.is_some_and(char::is_alphanumeric) {
            starts.push(i);
        }
        before = Some(c);
    }
    starts.into_iter().any(|start| {
        let mut letters = word.chars();
        let mut wanted = letters.next();
        for (n, c) in text[start..].chars().take(span).enumerate() {
            if Some(c) == wanted {
                wanted = letters.next();
            } else if n == 0 {
                return false;
            }
        }
        wanted.is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::rank;

    #[test]
    fn better_fits_come_first() {
        let order = ["Rust", "Trust the rust", "A crust"].map(|title| rank("rust", title, "").unwrap());
        assert!(order[0] < order[1] && order[1] < order[2], "{order:?}");
        assert!(rank("git", "Code host", "https://github.com/a") < rank("git", "My digits", ""));
        assert!(rank("work", "Go to Work", "") < rank("work", "New workspace", ""));
        assert_eq!(rank("", "Anything", ""), Some(0));
    }

    #[test]
    fn letters_in_order_find_a_name_but_not_a_sentence() {
        assert!(rank("dwnl", "Downloads", "").is_some());
        assert!(rank("gthb", "GitHub", "").is_some());
        assert!(rank("site prm", "Site permissions", "").is_some());
        assert_eq!(rank("abc", "A big old tall cat", ""), None);
        assert_eq!(rank("wls", "Downloads", ""), None);
        assert_eq!(rank("dn", "Downloads", ""), None);
    }
}
