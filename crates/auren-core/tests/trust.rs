//! Whose page an address may claim to be.

use auren_core::{Browser, Load, Location, Trust};

fn web(url: &str) -> Location {
    Location::Web(url.to_owned())
}

#[test]
fn an_address_is_not_vouched_for_until_its_page_has_come() {
    let mut b = Browser::default();
    let id = b.active();
    let trust = |b: &Browser| b.active_tab().trust();
    b.navigate(id, web("https://a.example/")).unwrap();
    assert_eq!(trust(&b), Trust::Unknown, "typed, and nothing more");
    b.set_load(id, Load::Loading).unwrap();
    assert_eq!(trust(&b), Trust::Unknown);
    b.commit(id, "https://a.example/home").unwrap();
    assert_eq!((trust(&b), b.active_tab().location().url()), (Trust::Encrypted, "https://a.example/home"));

    // A page may change its own address within its site, which is still the same page.
    b.set_web_url(id, "https://a.example/home#part").unwrap();
    assert_eq!(trust(&b), Trust::Encrypted);
    // A redirect elsewhere waits for the page there, whatever it is served over.
    b.set_web_url(id, "https://a.example.evil.example/").unwrap();
    assert_eq!(trust(&b), Trust::Unknown);
    b.commit(id, "http://b.example/").unwrap();
    assert_eq!(trust(&b), Trust::Open);

    b.navigate(id, web("https://c.example/")).unwrap();
    b.set_load(id, Load::Failed("no".into())).unwrap();
    assert_eq!(trust(&b), Trust::Unknown);
    // Stopped before it came: the engine says which page is still there.
    b.navigate(id, web("https://d.example/")).unwrap();
    b.commit(id, "https://a.example/home").unwrap();
    assert_eq!((trust(&b), b.active_tab().location().url()), (Trust::Encrypted, "https://a.example/home"));

    // Unloaded, it has no page to speak for.
    b.rest_tab(id).unwrap();
    assert_eq!(trust(&b), Trust::Unknown);
    b.commit(id, "file:///C:/page.html").unwrap();
    assert_eq!(trust(&b), Trust::Open);
}
