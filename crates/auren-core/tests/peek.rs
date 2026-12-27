//! Looking at a page without opening a tab for it.

use auren_core::{Browser, LibraryFile, Location, clean_link};

fn web(url: &str) -> Location {
    Location::Web(url.to_owned())
}

#[test]
fn a_peek_is_in_no_list_and_never_saved() {
    let mut b = Browser::default();
    let from = b.active();
    b.navigate(from, web("https://a.example/")).unwrap();
    let before = b.session();
    let peek = b.peek(from, web("https://b.example/")).unwrap();
    assert_eq!(b.check(), Ok(()));
    assert_eq!(b.active(), from, "the tab it came from stays the one in use");
    assert_eq!(b.all_tabs().count(), 1);
    b.commit(peek, "https://b.example/home").unwrap();
    b.set_title(peek, "B").unwrap();
    assert_eq!(b.tab(peek).unwrap().title(), "B");
    assert_eq!(b.session(), before);
    b.end_peek();
    assert!(b.tab(peek).is_none() && !b.can_reopen());
}

#[test]
fn a_kept_peek_is_the_same_page_as_a_tab() {
    let mut b = Browser::default();
    let from = b.active();
    b.navigate(from, web("https://a.example/")).unwrap();
    b.new_group(from).unwrap();
    let last = b.open_tab(web("https://z.example/"));
    b.select_tab(from).unwrap();
    let peek = b.peek(from, web("https://b.example/")).unwrap();
    b.commit(peek, "https://b.example/").unwrap();
    assert_eq!(b.keep_peek(), Some(peek));
    assert_eq!(b.check(), Ok(()));
    let ids: Vec<_> = b.workspace().tabs().iter().map(|t| t.id()).collect();
    assert_eq!(ids, [from, peek, last]);
    assert_eq!(b.active(), peek);
    assert_eq!(b.tab(peek).unwrap().group(), b.tab(from).unwrap().group());
    assert!(b.peeked().is_none());
}

#[test]
fn a_peek_goes_with_its_tab_and_is_as_private() {
    let mut b = Browser::default();
    let private = b.open_private_tab();
    let peek = b.peek(private, web("https://b.example/")).unwrap();
    assert!(b.tab(peek).unwrap().private());
    let first = b.keep_peek().unwrap();
    assert!(b.tab(first).unwrap().private());
    b.peek(first, web("https://c.example/")).unwrap();
    b.close_tab(first).unwrap();
    assert!(b.peeked().is_none());
    assert_eq!(b.check(), Ok(()));

    let work = b.add_workspace("Work");
    b.select_workspace(work).unwrap();
    b.peek(b.active(), web("https://d.example/")).unwrap();
    assert!(b.delete_workspace(work).unwrap());
    assert!(b.peeked().is_none());
    let restored = Browser::restore(b.session(), LibraryFile::default());
    assert!(restored.peeked().is_none());
}

#[test]
fn links_lose_only_what_is_known_to_track() {
    let clean = |url| clean_link(url).map(|(url, names)| (url, names.join(" ")));
    let some = |url: &str, names: &str| Some((url.to_owned(), names.to_owned()));
    assert_eq!(
        clean("https://a.example/x?id=4&utm_source=mail&UTM_medium=b&fbclid=z&utm_source=c#part"),
        some("https://a.example/x?id=4#part", "utm_source utm_medium fbclid")
    );
    assert_eq!(clean("https://a.example/?gclid=1"), some("https://a.example/", "gclid"));
    // The order, the spelling and empty parts of the rest are the site's business.
    assert_eq!(clean("http://a.example/?b=%20&&a&msclkid=1"), some("http://a.example/?b=%20&&a", "msclkid"));
    assert_eq!(clean("https://a.example/?ref=x&source=y"), None, "may mean something to the site");
    assert_eq!(clean("https://a.example/"), None);
    // Changing a signed address would break it.
    assert_eq!(clean("https://s3.example/f?X-Amz-Signature=1&utm_source=a"), None);
    assert_eq!(clean("https://a.example/f?token=1&utm_source=a"), None);
    assert_eq!(clean("https://me:pass@a.example/?utm_source=a"), None);
    assert_eq!(clean("mailto:a@b.example?utm_source=a"), None);
    assert_eq!(clean("https://a.example/#?utm_source=a"), None);
}
