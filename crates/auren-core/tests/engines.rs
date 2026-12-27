//! Search engines somebody added.

use auren_core::{Preferences, SearchEngine};

fn found(prefs: &Preferences, typed: &str) -> (String, Option<String>) {
    let (location, name) = prefs.find(typed).unwrap();
    (location.url().to_owned(), name)
}

#[test]
fn a_keyword_searches_there_and_addresses_stay_addresses() {
    let mut prefs = Preferences::default();
    prefs.add_engine(SearchEngine::read("W https://wiki.example/find?q=%s&x=1").unwrap()).unwrap();
    assert_eq!(
        found(&prefs, "w a&b c"),
        ("https://wiki.example/find?q=a%26b+c&x=1".into(), Some("wiki.example".into()))
    );
    assert_eq!(found(&prefs, "w").1.as_deref(), Some("DuckDuckGo"), "the keyword alone is looked for");
    assert_eq!(found(&prefs, "example.com"), ("https://example.com".into(), None));
    prefs.engine = Some("w".into());
    assert_eq!(found(&prefs, "rust").0, "https://wiki.example/find?q=rust&x=1");
    assert_eq!(prefs.search_name(), "wiki.example");
    assert_eq!(found(&prefs, "example.com").1, None);
}

#[test]
fn an_engine_has_to_name_its_site() {
    for typed in [
        "w",
        "w https://a.example/",
        "w javascript:alert(%s)",
        "w https://%s/",
        "w https://a.example%s",
        "w! https://a.example/?q=%s",
        "w file:///c:/%s",
    ] {
        assert!(SearchEngine::read(typed).is_err(), "{typed}");
    }
}
