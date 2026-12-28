//! A finished set of rules, and the questions asked of it.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;
use std::sync::Arc;

use adblock::Engine;
use adblock::request::Request;

use crate::settings::Parts;

/// What a page asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Script,
    Image,
    Style,
    Font,
    Media,
    Fetch,
    Socket,
    Ping,
    Frame,
    Other,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Self::Script => "script",
            Self::Image => "image",
            Self::Style => "stylesheet",
            Self::Font => "font",
            Self::Media => "media",
            Self::Fetch => "xmlhttprequest",
            Self::Socket => "websocket",
            Self::Ping => "ping",
            Self::Frame => "subdocument",
            Self::Other => "other",
        }
    }
}

/// Which rules a request was blocked by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Ad,
    /// A list of trackers names it. Nothing else is called a tracker.
    Tracker,
    /// One of the person's own rules.
    Own,
    /// No rule: every frame and ping to another site is blocked, because the person wants it so.
    Aggressive,
}

/// The rules, each in the matcher of its own kind, so that changing one compiles only that one.
#[derive(Clone, Default)]
pub(crate) struct Engines {
    pub ads: Option<Arc<Engine>>,
    pub trackers: Option<Arc<Engine>>,
    pub own: Option<Arc<Engine>>,
}

/// A finished set of rules. It never changes, so it can be asked from anywhere without waiting.
#[derive(Clone, Default)]
pub struct Filter {
    pub(crate) engines: Engines,
    pub(crate) parts: Option<Parts>,
    pub(crate) aggressive: bool,
    /// Sites where nothing is done, always and until Auren closes.
    pub(crate) sites: Arc<BTreeSet<String>>,
    pub(crate) paused: Arc<BTreeSet<String>>,
}

/// The most that is hidden by name on one page, and the most names asked about at a time.
const MOST_SELECTORS: usize = 8000;
const MOST_NAMES: usize = 6000;
const LONGEST_NAME: usize = 200;

impl Filter {
    /// What is done on pages that are not excepted.
    pub fn parts(&self) -> Parts {
        self.parts.unwrap_or(Parts::NONE)
    }

    /// Whether there is anything to ask at all.
    pub fn idle(&self) -> bool {
        self.parts() == Parts::NONE && !self.aggressive
    }

    /// Whether Shield does nothing on the site of this page.
    pub fn excepts(&self, page: &str) -> bool {
        site_of(page).is_none_or(|site| self.sites.contains(&site) || self.paused.contains(&site))
    }

    /// Whether what a page asks for is blocked, and by what. The page's own document is never asked about.
    pub fn check(&self, url: &str, page: &str, kind: Kind) -> Option<Reason> {
        self.check_within(url, page, page, kind)
    }

    /// The same for something in a page that asks, such as a frame of another site. Rules go by who asks, and leaving
    /// a site alone by the page the person sees.
    pub fn check_within(&self, url: &str, asker: &str, page: &str, kind: Kind) -> Option<Reason> {
        let parts = self.parts();
        if self.idle() || self.excepts(page) {
            return None;
        }
        let request = Request::new(url, asker, kind.word(), "get").ok()?;
        let ask = |engine: &Option<Arc<Engine>>, on: bool| {
            let engine = engine.as_ref().filter(|_| on)?;
            // Exceptions are always looked for, since one in any list lets the request through.
            Some(engine.check_network_request_subset(&request, false, true))
        };
        let own = ask(&self.engines.own, true);
        let ads = ask(&self.engines.ads, parts.ads);
        let trackers = ask(&self.engines.trackers, parts.trackers);
        let found = [(own, Reason::Own), (trackers, Reason::Tracker), (ads, Reason::Ad)];
        let mut found = found.into_iter().filter_map(|(result, reason)| Some((result?, reason))).collect::<Vec<_>>();
        if let Some((_, reason)) = found.iter().find(|(result, _)| result.important) {
            return Some(*reason);
        }
        if found.iter().any(|(result, _)| result.exception.is_some()) {
            return None;
        }
        found.retain(|(result, _)| result.filter.is_some());
        let foreign = self.aggressive && matches!(kind, Kind::Frame | Kind::Ping) && request.is_third_party;
        found.first().map(|(_, reason)| *reason).or(foreign.then_some(Reason::Aggressive))
    }

    /// What asks to be hidden on a page whatever it holds, and what must not be. `None` if hiding is off.
    fn hiding(&self, page: &str) -> Option<(HashSet<String>, HashSet<String>, bool)> {
        let parts = self.parts();
        if !parts.hiding || self.excepts(page) {
            return None;
        }
        let (mut hide, mut keep, mut plain) = (HashSet::new(), HashSet::new(), false);
        for engine in self.hiders(parts) {
            let told = engine.url_cosmetic_resources(page);
            hide.extend(told.hide_selectors);
            keep.extend(told.exceptions);
            plain |= told.generichide;
        }
        Some((hide, keep, plain))
    }

    fn hiders(&self, parts: Parts) -> impl Iterator<Item = &Engine> {
        let Engines { ads, trackers, own } = &self.engines;
        [(ads, parts.ads), (trackers, parts.trackers), (own, true)]
            .into_iter()
            .filter_map(|(engine, on)| engine.as_deref().filter(|_| on))
    }

    /// The style sheet that hides what rules name on this page. Empty if there is nothing to hide.
    pub fn sheet(&self, page: &str) -> String {
        let Some((hide, keep, _)) = self.hiding(page) else { return String::new() };
        write_sheet(hide.iter().filter(|selector| !keep.contains(*selector)))
    }

    /// The style sheet for rules that go by class or id, given those the page has.
    pub fn sheet_for(&self, page: &str, classes: &[String], ids: &[String]) -> String {
        let Some((_, keep, false)) = self.hiding(page) else { return String::new() };
        let sensible = |names: &[String]| -> Vec<String> {
            names.iter().filter(|n| !n.is_empty() && n.len() <= LONGEST_NAME).take(MOST_NAMES).cloned().collect()
        };
        let (classes, ids) = (sensible(classes), sensible(ids));
        let mut hide = BTreeSet::new();
        for engine in self.hiders(self.parts()) {
            hide.extend(engine.hidden_class_id_selectors(&classes, &ids, &keep));
        }
        write_sheet(hide.iter())
    }
}

/// One rule for each selector, so that one the browser does not know takes no other with it. The matcher has
/// parsed each as a selector and nothing more, so none can close the rule and begin another.
fn write_sheet<'a>(selectors: impl Iterator<Item = &'a String>) -> String {
    let mut sheet = String::new();
    for selector in selectors.take(MOST_SELECTORS) {
        writeln!(sheet, "{selector}{{display:none!important}}").ok();
    }
    sheet
}

/// The site a page belongs to: its registrable domain, or its host if it has none, as `localhost` and
/// addresses made of numbers.
pub fn site_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#', '\\']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = if host.starts_with('[') { host.split(']').next()?.get(1..)? } else { host.split(':').next()? };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    if host.contains(':') || host.rsplit('.').next().is_some_and(|last| last.bytes().all(|b| b.is_ascii_digit())) {
        return Some(host);
    }
    let root = addr::parse_domain_name(&host).ok().and_then(|name| name.root().map(str::to_owned));
    Some(root.unwrap_or(host))
}
