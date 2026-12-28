use serde::{Deserialize, Serialize};

/// Pages Auren draws itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InternalPage {
    #[default]
    NewTab,
    Settings,
    History,
    Bookmarks,
    Worksets,
    Downloads,
    Permissions,
    Resources,
    About,
    Appearance,
    Keyboard,
    Shield,
    Profiles,
}

impl InternalPage {
    pub const ALL: [Self; 13] = [
        Self::NewTab,
        Self::Settings,
        Self::History,
        Self::Bookmarks,
        Self::Worksets,
        Self::Downloads,
        Self::Permissions,
        Self::Resources,
        Self::About,
        Self::Appearance,
        Self::Keyboard,
        Self::Shield,
        Self::Profiles,
    ];

    pub fn url(self) -> &'static str {
        match self {
            Self::NewTab => "auren://newtab",
            Self::Settings => "auren://settings",
            Self::History => "auren://history",
            Self::Bookmarks => "auren://bookmarks",
            Self::Worksets => "auren://worksets",
            Self::Downloads => "auren://downloads",
            Self::Permissions => "auren://permissions",
            Self::Resources => "auren://resources",
            Self::About => "auren://about",
            Self::Appearance => "auren://appearance",
            Self::Keyboard => "auren://keyboard",
            Self::Shield => "auren://shield",
            Self::Profiles => "auren://profiles",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::NewTab => "New tab",
            Self::Settings => "Settings",
            Self::History => "History",
            Self::Bookmarks => "Bookmarks",
            Self::Worksets => "Worksets",
            Self::Downloads => "Downloads",
            Self::Permissions => "Site permissions",
            Self::Resources => "Resources",
            Self::About => "About Auren",
            Self::Appearance => "Appearance",
            Self::Keyboard => "Keyboard and gestures",
            Self::Shield => "Auren Shield",
            Self::Profiles => "Profiles",
        }
    }

    fn parse(url: &str) -> Option<Self> {
        let url = url.trim_end_matches('/');
        Self::ALL.into_iter().find(|page| page.url().eq_ignore_ascii_case(url))
    }
}

/// Where a tab is. Stored as its URL.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Location {
    Internal(InternalPage),
    /// An `http`, `https` or `file` URL.
    Web(String),
}

impl Default for Location {
    fn default() -> Self {
        Self::Internal(InternalPage::NewTab)
    }
}

impl Location {
    /// Parses an absolute URL Auren is willing to open. `javascript:`, `data:` and every other
    /// scheme are refused, whoever asks.
    pub fn from_url(url: &str) -> Option<Self> {
        // Browsers drop line breaks and tabs, and read a backslash before the query as a slash. Doing
        // the same here keeps the site Auren names the site that is opened.
        let mut url: String = url.trim().chars().filter(|c| !c.is_control()).collect();
        if url.get(..4).is_some_and(|scheme| scheme.eq_ignore_ascii_case("http")) {
            let end = url.find(['?', '#']).unwrap_or(url.len());
            url = url[..end].replace('\\', "/") + &url[end..];
        }
        let url = url.as_str();
        let (scheme, rest) = url.split_once(':')?;
        match scheme.to_ascii_lowercase().as_str() {
            "auren" => InternalPage::parse(url).map(Self::Internal),
            "http" | "https" => {
                let host = rest.strip_prefix("//")?;
                (!host.is_empty() && !host.starts_with('/')).then(|| Self::Web(url.replace(' ', "%20")))
            }
            "file" => rest.starts_with("///").then(|| Self::Web(url.replace(' ', "%20"))),
            _ => None,
        }
    }

    /// What a page or another program hands over, if it is a web address. Never a file or a page of Auren's: those are
    /// for the person at the keyboard to open.
    pub fn from_outside(text: &str) -> Option<Self> {
        let text = text.trim();
        let web = text.get(..4).is_some_and(|scheme| scheme.eq_ignore_ascii_case("http"));
        Self::from_url(text).filter(|_| web && !text.contains(char::is_whitespace))
    }

    pub fn url(&self) -> &str {
        match self {
            Self::Internal(page) => page.url(),
            Self::Web(url) => url,
        }
    }

    pub fn is_new_tab(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_web(&self) -> bool {
        matches!(self, Self::Web(_))
    }
}

impl From<String> for Location {
    /// Anything unrecognised becomes a new tab, so a damaged session cannot smuggle in a scheme.
    fn from(url: String) -> Self {
        Self::from_url(&url).unwrap_or_default()
    }
}

impl From<Location> for String {
    fn from(location: Location) -> Self {
        location.url().to_owned()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchProvider {
    #[default]
    DuckDuckGo,
    Google,
    Bing,
    Brave,
}

impl SearchProvider {
    pub const ALL: [Self; 4] = [Self::DuckDuckGo, Self::Google, Self::Bing, Self::Brave];

    pub fn name(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Google => "Google",
            Self::Bing => "Bing",
            Self::Brave => "Brave",
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let base = match self {
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
            Self::Google => "https://www.google.com/search?q=",
            Self::Bing => "https://www.bing.com/search?q=",
            Self::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", encode(query))
    }
}

/// Text as it goes into the query of an address.
pub(crate) fn encode(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    for byte in query.trim().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            b' ' => out.push('+'),
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[usize::from(byte >> 4)] as char);
                out.push(HEX[usize::from(byte & 15)] as char);
            }
        }
    }
    out
}

/// Turns what someone typed into a place to go: an address if it reads as one, else a search.
/// `None` only when there is nothing typed.
pub fn resolve(input: &str, search: SearchProvider) -> Option<Location> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if let Some(location) = Location::from_url(input) {
        return Some(location);
    }
    if let Some(scheme) = bare_host_scheme(input) {
        return Some(Location::Web(format!("{scheme}://{input}")));
    }
    Some(Location::Web(search.search_url(input)))
}

/// The scheme to assume for input such as `example.com/a` or `localhost:8080`, or `None` when it
/// does not look like a host.
fn bare_host_scheme(input: &str) -> Option<&'static str> {
    if input.contains(char::is_whitespace) {
        return None;
    }
    let authority = input.split(['/', '?', '#']).next()?;
    // `user@host` typed bare is far more often an email address.
    if authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    if port.is_some_and(|port| port.parse::<u16>().is_err()) {
        return None;
    }
    // Names under localhost are this PC as well.
    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".localhost") {
        return Some("http");
    }
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return Some(if ip.is_loopback() || ip.is_private() { "http" } else { "https" });
    }
    let label_ok = |label: &str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let (rest, tld) = host.trim_end_matches('.').rsplit_once('.')?;
    let tld_ok = tld.chars().count() >= 2 && (tld.chars().all(char::is_alphabetic) || tld.starts_with("xn--"));
    (tld_ok && rest.split('.').all(label_ok)).then_some("https")
}

/// A URL as shown at rest: no `https://`, no `www.`, no lone trailing slash. Plain `http` stays
/// visible because it matters. A name before the host is left out, because it can pose as the host.
pub fn display_url(url: &str) -> &str {
    let shown = url.strip_prefix("https://").unwrap_or(url);
    let host = shown.find("://").map_or(0, |i| i + 3);
    let end = shown[host..].find(['/', '?', '#']).map_or(shown.len(), |i| host + i);
    let shown = shown[..end].rfind('@').map_or(shown, |i| &shown[i + 1..]);
    let shown = shown.strip_prefix("www.").unwrap_or(shown);
    match shown.strip_suffix('/') {
        Some(host) if !host.contains('/') => host,
        _ => shown,
    }
}

/// The site a URL belongs to, with its port: `example.com`, `127.0.0.1:8000`. Nothing for files.
pub fn site(url: &str) -> &str {
    let rest = url.split_once("://").filter(|(scheme, _)| *scheme != "file").map_or("", |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit_once('@').map_or(host, |(_, host)| host)
}

/// What advertisers and mailing lists add to links to follow who presses them.
const TRACKERS: [&str; 24] = [
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "igshid",
    "igsh",
    "mc_cid",
    "mc_eid",
    "mkt_tok",
    "_hsenc",
    "_hsmi",
    "hsctatracking",
    "vero_id",
    "oly_anon_id",
    "oly_enc_id",
    "srsltid",
    "wickedid",
];

/// Parts that say an address is signed, or carries a key: it may stop working if anything is changed.
const SIGNED: [&str; 14] = [
    "sig",
    "sign",
    "signature",
    "hmac",
    "hash",
    "hdnts",
    "token",
    "access_token",
    "auth",
    "key",
    "policy",
    "expires",
    "key-pair-id",
    "st",
];

/// An address without the parts known to be there only for tracking, and the names of those parts.
/// `None` if there are none, or if the address may depend on every part of it.
pub fn clean_link(url: &str) -> Option<(String, Vec<String>)> {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    if rest.split(['/', '?', '#']).next().is_some_and(|host| host.contains('@')) {
        return None;
    }
    let (address, fragment) = url.split_once('#').map_or((url, None), |(a, f)| (a, Some(f)));
    let (base, query) = address.split_once('?')?;
    let name = |part: &str| part.split('=').next().unwrap_or_default().to_ascii_lowercase();
    let signed = |name: &str| SIGNED.contains(&name) || name.starts_with("x-amz-") || name.starts_with("x-goog-");
    if query.split('&').any(|part| signed(&name(part))) {
        return None;
    }
    let tracks = |part: &&str| {
        let name = name(part);
        name.starts_with("utm_") || TRACKERS.contains(&name.as_str())
    };
    let (gone, kept): (Vec<&str>, Vec<&str>) = query.split('&').partition(tracks);
    if gone.is_empty() {
        return None;
    }
    let mut clean = base.to_owned();
    if !kept.is_empty() {
        clean.push('?');
        clean.push_str(&kept.join("&"));
    }
    if let Some(fragment) = fragment {
        clean.push('#');
        clean.push_str(fragment);
    }
    let mut names: Vec<String> = Vec::new();
    for name in gone.into_iter().map(name) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Some((clean, names))
}
