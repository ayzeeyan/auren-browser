//! Links and files other programs ask Auren to open.
//!
//! They come as arguments. A profile is open once, so a second Auren leaves them in the profile's folder for the one
//! that has it, signals it and ends. The one that has it takes them out and removes them at once.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, Prefix};
use std::time::{SystemTime, UNIX_EPOCH};

use auren_core::Location;

const FOLDER: &str = "links";
/// The most taken at once, and the longest.
const MOST: usize = 20;
const LONGEST: usize = 32 * 1024;

/// What the arguments name: web pages and files that are there. Anything else is ignored, Auren's own pages too.
pub fn asked(arguments: impl Iterator<Item = OsString>) -> Vec<Location> {
    arguments.filter_map(|argument| argument.into_string().ok()).filter_map(|text| read(&text)).take(MOST).collect()
}

fn read(text: &str) -> Option<Location> {
    if text.len() > LONGEST {
        return None;
    }
    let named = Location::from_url(text).filter(|link| is_here(link.url()));
    named.or_else(|| from_path(Path::new(text))).filter(Location::is_web)
}

/// Whether an address is on the web, or on a drive of this PC: `file:////server/page` would open a share.
fn is_here(url: &str) -> bool {
    let Some(file) = url.get(..5).filter(|scheme| scheme.eq_ignore_ascii_case("file:")) else { return true };
    let path = url[file.len()..].strip_prefix("///").unwrap_or_default().as_bytes();
    matches!(path, [drive, b':', b'/', ..] if drive.is_ascii_alphabetic())
}

fn from_path(path: &Path) -> Option<Location> {
    let path = std::path::absolute(path).ok().filter(|path| path.is_file())?;
    // Only drives of this PC: opening a share would send the account's name to its server.
    let Component::Prefix(prefix) = path.components().next()? else { return None };
    if !matches!(prefix.kind(), Prefix::Disk(_)) {
        return None;
    }
    let mut url = "file:///".to_owned();
    for c in path.to_str()?.chars() {
        match c {
            '\\' => url.push('/'),
            '%' => url.push_str("%25"),
            '#' => url.push_str("%23"),
            '?' => url.push_str("%3F"),
            c => url.push(c),
        }
    }
    Location::from_url(&url)
}

/// Leaves links for the Auren that has the profile.
pub fn leave(profile: &Path, links: &[Location]) -> io::Result<()> {
    if links.is_empty() {
        return Ok(());
    }
    let dir = profile.join(FOLDER);
    fs::create_dir_all(&dir)?;
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let text: Vec<&str> = links.iter().map(Location::url).collect();
    // Under another name until it is whole.
    let whole = dir.join(format!("{since:039}-{}.txt", std::process::id()));
    let part = whole.with_extension("part");
    fs::write(&part, text.join("\n"))?;
    fs::rename(part, whole)
}

/// Takes out what was left, oldest first.
pub fn take(profile: &Path) -> Vec<Location> {
    let Ok(files) = fs::read_dir(profile.join(FOLDER)) else { return Vec::new() };
    let mut files: Vec<_> = files.flatten().map(|file| file.path()).collect();
    files.retain(|path| path.extension().is_some_and(|kind| kind == "txt"));
    files.sort();
    let mut links = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).unwrap_or_default();
        // One that cannot be removed would open again and again.
        if fs::remove_file(&path).is_ok() {
            links.extend(text.lines().filter_map(read));
        }
    }
    links.truncate(MOST);
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked_for(texts: &[&str]) -> Vec<String> {
        asked(texts.iter().map(OsString::from)).iter().map(|link| link.url().to_owned()).collect()
    }

    #[test]
    fn only_web_pages_and_files_are_opened() {
        assert_eq!(asked_for(&["https://a.example/x?y=1#z", "HTTP://b.example"]).len(), 2);
        let refused =
            ["--", "--anything", "auren://settings", "javascript:alert(1)", "ms-settings:", "", "no-such.html"];
        assert!(asked_for(&refused).is_empty());
        let shares = [
            "\\\\server\\share\\page.html",
            "file:////server/share/page.html",
            "FILE://///server/share/page.html",
            "file:///\\\\server\\share\\page.html",
            "file:///server/share/page.html",
        ];
        assert!(asked_for(&shares).is_empty());
        assert_eq!(asked_for(&["file:///C:/pages/one.html"]), ["file:///C:/pages/one.html"]);
    }

    #[test]
    fn a_path_becomes_an_address() {
        let dir = std::env::temp_dir().join(format!("auren links #1 {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let page = dir.join("50% off?.html".replace('?', ""));
        fs::write(&page, "x").unwrap();
        let found = asked_for(&[page.to_str().unwrap()]);
        fs::remove_dir_all(&dir).ok();
        assert!(
            found[0].starts_with("file:///") && found[0].contains("%231") && found[0].ends_with("/50%25%20off.html")
        );
    }

    #[test]
    fn links_left_are_taken_once_and_in_order() {
        let dir = std::env::temp_dir().join(format!("auren-links-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        assert!(take(&dir).is_empty());
        leave(&dir, &asked(["https://a.example/", "https://b.example/"].iter().map(OsString::from))).unwrap();
        leave(&dir, &asked(["https://c.example/"].iter().map(OsString::from))).unwrap();
        fs::write(dir.join(FOLDER).join("9.txt"), "auren://settings\njavascript:1").unwrap();
        let urls: Vec<_> = take(&dir).iter().map(|link| link.url().to_owned()).collect();
        assert_eq!(urls, ["https://a.example/", "https://b.example/", "https://c.example/"]);
        assert!(take(&dir).is_empty());
        fs::remove_dir_all(&dir).ok();
    }
}
