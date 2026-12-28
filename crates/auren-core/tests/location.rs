use auren_core::{InternalPage, Location, SearchProvider, display_url, resolve, site};

fn go(input: &str) -> String {
    resolve(input, SearchProvider::DuckDuckGo).map(|l| l.url().to_owned()).unwrap_or_default()
}

#[test]
fn addresses() {
    for (input, url) in [
        ("https://example.com/a?b#c", "https://example.com/a?b#c"),
        ("  HTTP://example.com ", "HTTP://example.com"),
        ("example.com", "https://example.com"),
        ("docs.rs/serde", "https://docs.rs/serde"),
        ("example.com:8443/x", "https://example.com:8443/x"),
        ("münchen.de", "https://münchen.de"),
        ("localhost:3000/x", "http://localhost:3000/x"),
        ("app.localhost:3000/x", "http://app.localhost:3000/x"),
        ("127.0.0.1:80", "http://127.0.0.1:80"),
        ("192.168.1.1", "http://192.168.1.1"),
        ("1.1.1.1", "https://1.1.1.1"),
        ("https://example.com/a b", "https://example.com/a%20b"),
        ("file:///C:/a b.html", "file:///C:/a%20b.html"),
        ("auren://settings", "auren://settings"),
        ("AUREN://History/", "auren://history"),
    ] {
        assert_eq!(go(input), url, "{input:?}");
    }
}

#[test]
fn searches() {
    const S: &str = "https://duckduckgo.com/?q=";
    for (input, query) in [
        ("rust", "rust"),
        ("rust gui frameworks", "rust+gui+frameworks"),
        ("what is example.com", "what+is+example.com"),
        ("3.14", "3.14"),
        ("a..b", "a..b"),
        ("me@example.com", "me%40example.com"),
        ("c++ & c#", "c%2B%2B+%26+c%23"),
        ("café", "caf%C3%A9"),
        ("note: buy milk", "note%3A+buy+milk"),
        ("auren://nowhere", "auren%3A%2F%2Fnowhere"),
        ("https://", "https%3A%2F%2F"),
    ] {
        assert_eq!(go(input), format!("{S}{query}"), "{input:?}");
    }
    assert_eq!(resolve("   ", SearchProvider::Bing), None);
    for provider in SearchProvider::ALL {
        assert!(Location::from_url(&provider.search_url("a b")).unwrap().is_web());
    }
}

#[test]
fn dangerous_schemes_are_never_addresses() {
    for url in ["javascript:alert(1)", "data:text/html,x", "vbscript:x", "ms-settings:display", "file://server/share"] {
        assert_eq!(Location::from_url(url), None, "{url}");
        assert!(go(url).starts_with("https://duckduckgo.com/"), "{url} becomes a search");
    }
}

#[test]
fn only_web_addresses_are_taken_from_outside() {
    let taken = |text: &str| Location::from_outside(text).map(|location| location.url().to_owned());
    assert_eq!(taken(" HTTPS://a.example/x\r\n").as_deref(), Some("HTTPS://a.example/x"));
    assert_eq!(taken("http://a.example").as_deref(), Some("http://a.example"));
    for text in [
        "file:///C:/Windows/notepad.exe",
        "auren://settings",
        "javascript:alert(1)",
        "httpx://a.example",
        "https://",
        "https://a.example and more",
        "https://a.example\nhttps://b.example",
        "a.example",
        "",
    ] {
        assert_eq!(taken(text), None, "{text:?}");
    }
}

#[test]
fn internal_pages_round_trip() {
    for page in InternalPage::ALL {
        assert_eq!(Location::from_url(page.url()), Some(Location::Internal(page)));
    }
}

#[test]
fn display() {
    assert_eq!(display_url("https://www.example.com/"), "example.com");
    assert_eq!(display_url("https://example.com/a/"), "example.com/a/");
    assert_eq!(display_url("http://example.com/"), "http://example.com/");
    assert_eq!(site("http://127.0.0.1:8765/a?b"), "127.0.0.1:8765");
    assert_eq!(site("https://me@example.com"), "example.com");
    assert_eq!(site("file:///C:/a.html"), "");
}

#[test]
fn a_site_cannot_pose_as_another() {
    let sneaky = Location::from_url("https://evil.example\\@bank.example/a\\b?c\\d").unwrap();
    assert_eq!(sneaky.url(), "https://evil.example/@bank.example/a/b?c\\d");
    assert_eq!(site(sneaky.url()), "evil.example");
    assert_eq!(display_url("https://bank.example@evil.example/a@b"), "evil.example/a@b");
    assert_eq!(Location::from_url("java\nscript:alert(1)"), None);
    assert_eq!(Location::from_url("https://a.exam\nple/").unwrap().url(), "https://a.example/");
}
