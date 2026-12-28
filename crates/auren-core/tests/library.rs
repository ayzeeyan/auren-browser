use auren_core::{Beside, Bookmark, Browser, Library, Location, read_html, write_html};

fn mark(url: &str, title: &str, folder: &str) -> Bookmark {
    Bookmark { url: url.into(), title: title.into(), folder: folder.into() }
}

#[test]
fn bookmarks_survive_a_trip_through_a_file() {
    let all = vec![
        mark("https://a.example/?q=1&r=2", "Fish & <Chips> \"now\"", ""),
        mark("https://b.example/", "日本語", "Work & play"),
        mark("https://c.example/", "", "Work & play"),
    ];
    assert_eq!(read_html(&write_html(&all)), all);
}

#[test]
fn reads_what_other_browsers_write() {
    let html = r##"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL><p>
    <DT><H3 ADD_DATE="1" PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>
    <DL><p>
        <DT><A HREF="https://one.example/" ADD_DATE="1" ICON="data:image/png;base64,a>b">One &#38; only</A>
        <DT><H3>Work</H3>
        <DL><p>
            <DT><a href="https://two.example/">Two</a>
            <DT><H3>Docs</H3>
            <DL><p><DT><A HREF="https://three.example/">Three</A></DL><p>
        </DL><p>
        <DT><A HREF="javascript:alert(1)">Script</A>
        <DT><A HREF="place:sort=8">Smart</A>
    </DL><p>
    <DT><A HREF="https://four.example/">Four</A>
</DL>"##;
    let expected = [
        mark("https://one.example/", "One & only", ""),
        mark("https://two.example/", "Two", "Work"),
        mark("https://three.example/", "Three", "Work / Docs"),
        mark("https://four.example/", "Four", ""),
    ];
    assert_eq!(read_html(html), expected);
}

#[test]
fn a_broken_file_is_read_as_far_as_it_goes() {
    for html in ["", "<", "<A HREF=\"https://a.example", "</DL></DL><A HREF=>x", "<é \"", "&;&#x;<A HREF=\"&#0;\">&"] {
        assert!(read_html(html).is_empty(), "{html}");
    }
}

#[test]
fn folders_come_and_go_with_what_is_in_them() {
    let mut library = Library::default();
    let marks = vec![mark("https://a.example/", "A", ""), mark("https://b.example/", "B", "Work")];
    assert_eq!(library.add_bookmarks(marks.clone()), 2);
    assert_eq!(library.add_bookmarks(marks), 0, "none twice");
    library.file_bookmark("https://a.example/", " Reading ");
    assert_eq!(library.folders(), ["Reading", "Work"]);
    library.rename_folder("Reading", "Work");
    assert_eq!(library.folders(), ["Work"]);
    library.rename_folder("Work", "");
    assert!(library.folders().is_empty());
    assert_eq!(library.bookmarks().len(), 2);
}

#[test]
fn a_site_keeps_its_zoom() {
    let mut b = Browser::default();
    b.library.set_zoom("a.example", 125);
    b.library.set_zoom("b.example", 150);
    b.library.set_zoom("b.example", 100);
    let b = Browser::restore(b.session(), b.library_file());
    assert_eq!((b.library.zoom("a.example"), b.library.zoom("b.example")), (Some(125), None));
}

#[test]
fn duplicates_leave_the_active_tab_and_what_was_put_somewhere() {
    let mut b = Browser::default();
    let at = |url: &str| Location::from_url(url).unwrap();
    let first = b.open_tab(at("https://a.example"));
    let pinned = b.open_tab(at("https://a.example"));
    b.set_pinned(pinned, true).unwrap();
    let other = b.open_tab(at("https://b.example"));
    let again = b.open_tab(at("https://b.example"));
    let active = b.open_tab(at("https://a.example"));
    assert_eq!(b.duplicates(), [first, again]);
    b.select_tab(other).unwrap();
    assert_eq!(b.duplicates(), [first, again, active]);

    // An ordinary tab is not the copy of a private one, which will be gone.
    let mut b = Browser::default();
    let kept = b.open_tab(at("https://a.example"));
    let private = b.open_private_tab();
    b.navigate(private, at("https://a.example")).unwrap();
    assert_eq!(b.active(), private);
    assert!(b.duplicates().is_empty());
    let copy = b.open_tab(at("https://a.example"));
    b.select_tab(private).unwrap();
    assert_eq!(b.duplicates(), [copy], "one of the two ordinary ones is");
    assert!(b.tab(kept).is_some());
}

#[test]
fn a_bookmark_moves_next_to_another_and_back() {
    let url = |name: char| format!("https://{name}.example/");
    let marks = || ['a', 'b', 'c', 'd'].map(|name| mark(&url(name), "", "")).to_vec();
    let order = |library: &Library| library.bookmarks().iter().map(|b| b.url.as_bytes()[8] as char).collect::<String>();
    for (which, to, after) in [
        ('a', Beside::Before(url('d')), "bcad"),
        ('a', Beside::Behind(url('d')), "bcda"),
        ('d', Beside::Before(url('a')), "dabc"),
        ('c', Beside::Behind(url('a')), "acbd"),
        ('b', Beside::Behind(url('a')), "abcd"),
        ('b', Beside::Before(url('b')), "abcd"),
        ('b', Beside::Before("https://gone.example/".into()), "abcd"),
    ] {
        let mut library = Library::default();
        library.add_bookmarks(marks());
        let was = library.bookmark_place(&url(which)).unwrap();
        assert_eq!(library.move_bookmark(&url(which), &to), after != "abcd", "{which} {to:?}");
        assert_eq!(order(&library), after, "{which} {to:?}");
        library.move_bookmark(&url(which), &was);
        assert_eq!(order(&library), "abcd", "{which} {to:?} and back");
    }
    let mut one = Library::default();
    one.add_bookmarks(vec![mark(&url('a'), "", "")]);
    assert_eq!(one.bookmark_place(&url('a')), None);
}
