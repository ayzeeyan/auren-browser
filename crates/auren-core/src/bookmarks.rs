//! Bookmarks as the HTML file every browser reads and writes.

use std::fmt::Write;

use crate::{Bookmark, Location};

/// Writes bookmarks for another browser to import. Folders follow the loose ones.
pub fn write_html(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    let mut folders: Vec<&str> = vec![""];
    for b in bookmarks {
        if !folders.contains(&b.folder.as_str()) {
            folders.push(&b.folder);
        }
    }
    for folder in folders {
        if !folder.is_empty() {
            writeln!(out, "    <DT><H3>{}</H3>\n    <DL><p>", escape(folder)).ok();
        }
        for b in bookmarks.iter().filter(|b| b.folder == folder) {
            writeln!(out, "    <DT><A HREF=\"{}\">{}</A>", escape(&b.url), escape(&b.title)).ok();
        }
        if !folder.is_empty() {
            out.push_str("    </DL><p>\n");
        }
    }
    out.push_str("</DL><p>\n");
    out
}

/// Reads such a file. A folder inside another becomes one named after both, and the bar's own
/// folder becomes none. Anything that is not a web page is left out.
pub fn read_html(html: &str) -> Vec<Bookmark> {
    let mut out: Vec<Bookmark> = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut named = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let Some(end) = tag_end(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        let name = tag.split(|c: char| c.is_whitespace()).next().unwrap_or_default().to_ascii_lowercase();
        let text = || unescape(after.split('<').next().unwrap_or_default()).trim().to_owned();
        match name.as_str() {
            "h3" => {
                let bar = attribute(tag, "personal_toolbar_folder").is_some_and(|v| v.eq_ignore_ascii_case("true"));
                named = if bar { String::new() } else { text() };
            }
            "dl" => path.push(std::mem::take(&mut named)),
            "/dl" => drop(path.pop()),
            "a" => {
                let url = attribute(tag, "href").map(|url| unescape(&url)).unwrap_or_default();
                if let Some(location) = Location::from_url(&url).filter(Location::is_web) {
                    let folder: Vec<&str> = path.iter().map(String::as_str).filter(|p| !p.is_empty()).collect();
                    out.push(Bookmark { url: location.url().to_owned(), title: text(), folder: folder.join(" / ") });
                }
            }
            _ => {}
        }
    }
    out
}

/// Where a tag closes, past any `>` inside quotes.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quoted = false;
    for (i, c) in tag.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '>' if !quoted => return Some(i),
            _ => {}
        }
    }
    None
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    // Letters outside ASCII keep their length, so places in one are places in the other.
    let lower = tag.to_ascii_lowercase();
    let start = lower.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = tag[start..].find('"')?;
    Some(tag[start..start + len].to_owned())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest.find(';').filter(|&end| end <= 10).and_then(|end| {
            let code = &rest[1..end];
            let c = match code {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                _ => {
                    let number = code.strip_prefix('#')?;
                    let number = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(number).filter(|c| !c.is_control())?
                }
            };
            Some((c, end))
        });
        let (c, end) = entity.unwrap_or(('&', 0));
        out.push(c);
        rest = &rest[end + 1..];
    }
    out + rest
}
