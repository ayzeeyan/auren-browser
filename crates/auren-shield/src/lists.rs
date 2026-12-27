//! The lists Auren knows where to find, and what makes one good enough to use.

/// A list of rules somebody maintains. Auren fetches it only once asked to, and never carries a copy.
#[derive(Debug, PartialEq, Eq)]
pub struct List {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub url: &'static str,
    pub home: &'static str,
    pub licence: &'static str,
    /// What it blocks is counted as a tracker.
    pub trackers: bool,
}

const LICENCE: &str = "GPLv3 or CC BY-SA 3.0, by the EasyList authors";

pub const CATALOGUE: [List; 3] = [
    List {
        id: "easylist",
        name: "EasyList",
        about: "Advertisements, and the empty frames they leave.",
        url: "https://easylist.to/easylist/easylist.txt",
        home: "https://easylist.to/",
        licence: LICENCE,
        trackers: false,
    },
    List {
        id: "easyprivacy",
        name: "EasyPrivacy",
        about: "Scripts and pictures that follow people from site to site.",
        url: "https://easylist.to/easylist/easyprivacy.txt",
        home: "https://easylist.to/",
        licence: LICENCE,
        trackers: true,
    },
    List {
        id: "annoyances",
        name: "Fanboy’s Annoyances",
        about: "Cookie notices, newsletter boxes and buttons of social networks. Breaks some sites.",
        url: "https://easylist.to/easylist/fanboy-annoyance.txt",
        home: "https://easylist.to/",
        licence: LICENCE,
        trackers: false,
    },
];

pub fn by_id(id: &str) -> Option<&'static List> {
    CATALOGUE.iter().find(|list| list.id == id)
}

/// The most lines a list may have. The longest here has under 90,000.
const MOST_LINES: usize = 400_000;
/// The fewest rules that are believed to be a whole list.
const FEWEST_RULES: usize = 50;

/// Whether what came is a list at all, before anything is made of it.
pub fn plausible(text: &str) -> Result<(), &'static str> {
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if !(start.starts_with('[') || start.starts_with('!')) {
        return Err("What came is not a filter list.");
    }
    if text.lines().take(MOST_LINES + 1).count() > MOST_LINES {
        return Err("The list is too long.");
    }
    Ok(())
}

/// Whether what a list was made into can take the place of what is in use, which had `before` rules.
pub fn sound(rules: usize, refused: usize, before: usize) -> Result<(), &'static str> {
    if rules < FEWEST_RULES || refused > rules {
        return Err("Hardly any rule in it can be used.");
    }
    // An error at the source, or a list cut short on the way.
    if rules < before / 4 {
        return Err("It lost most of its rules, so the one from before stays.");
    }
    Ok(())
}
