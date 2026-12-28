//! Finding a setting: by its name, by what it says, or by a word people have for it that it does not use itself.

/// Every setting by its name, with such words. A test holds this against the page.
pub const SETTINGS: &[(&str, &str)] = &[
    ("Theme", "dark light night mode colour color"),
    ("Material", "tint colour color glass obsidian graphite midnight espresso mist"),
    ("Reduce transparency", "opaque solid blur accessibility"),
    ("Navigation", "address bar toolbar back forward"),
    ("Glass", "blur quality graphics speed"),
    ("Animation", "motion movement effects accessibility"),
    ("Sidebar", "vertical tabs hide sleek immersive compact"),
    ("Always show close buttons", "x cross"),
    ("Sleek reveal", "sidebar hover delay"),
    ("Edge width", "sidebar hover"),
    ("Sleek dismissal", "sidebar hide delay"),
    ("New tab", "home homepage start page"),
    ("Clock", "time"),
    ("Date", "day"),
    ("Note", "memo"),
    ("Shortcuts", "favourites favorites history"),
    ("New tab picture", "wallpaper background image photo"),
    ("Picture brightness", "wallpaper background dim"),
    ("Open with", "startup start restore session last tabs"),
    ("Search with", "search engine default duckduckgo google bing brave"),
    ("Your own search engines", "custom"),
    ("Profiles", "person people account user"),
    ("Take along", "export import backup transfer"),
    ("Shortcuts and gestures", "keyboard hotkeys mouse"),
    ("Ctrl Tab goes to the last used tab", "switch recent order"),
    ("Save files to", "download folder location"),
    ("Background tabs", "memory ram sleep suspend"),
    ("Save power", "battery energy"),
    ("Auren Shield", "ads adblock ad blocker"),
    ("Tracking prevention", "privacy trackers"),
    ("History", "delete browsing data"),
    ("Site permissions", "notifications"),
    ("Cache", "delete browsing data temporary"),
    ("Cookies and site data", "delete browsing data sign out"),
];

/// What else a setting is found by.
pub fn words(setting: &str) -> &'static str {
    SETTINGS.iter().find(|(name, _)| *name == setting).map_or("", |(_, words)| words)
}
