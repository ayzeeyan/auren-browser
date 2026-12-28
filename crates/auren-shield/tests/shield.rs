//! Rules, exceptions, hiding, and lists that come from a server that cannot be trusted.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use auren_shield::{Counts, Fetched, Kind, Level, Parts, Reason, Refused, Settings, Shield, check_rule, site_of};

const PAGE: &str = "https://news.example/story";

fn with(rules: &[&str]) -> Shield {
    let rules = rules.iter().map(|r| (*r).to_owned()).collect();
    Shield::in_memory(Settings { rules, ..Settings::default() })
}

fn blocks(shield: &Shield, url: &str, kind: Kind) -> bool {
    shield.filter().check(url, PAGE, kind).is_some()
}

/// The table in docs/SHIELD.md, in code.
#[test]
fn rules_do_what_the_table_says() {
    let cases: &[(&str, &str, Kind, bool)] = &[
        // Domains.
        ("||ads.test^", "https://ads.test/a.js", Kind::Script, true),
        ("||ads.test^", "https://cdn.ads.test/a.js", Kind::Script, true),
        ("||ads.test^", "https://notads.test/a.js", Kind::Script, false),
        ("||ads.test^", "https://ads.test.other/a.js", Kind::Script, false),
        // Patterns.
        ("/banner/*/img^", "https://a.test/banner/x/img?1", Kind::Image, true),
        ("|https://a.test/ad", "https://a.test/ad.png", Kind::Image, true),
        ("|https://a.test/ad", "https://b.test/?u=https://a.test/ad", Kind::Image, false),
        ("/ad.png|", "https://a.test/ad.png", Kind::Image, true),
        ("/ad.png|", "https://a.test/ad.png?x", Kind::Image, false),
        ("/ad[0-9]+\\.js/", "https://a.test/ad42.js", Kind::Script, true),
        // Kinds.
        ("||a.test^$script", "https://a.test/x", Kind::Script, true),
        ("||a.test^$script", "https://a.test/x", Kind::Image, false),
        ("||a.test^$~script", "https://a.test/x", Kind::Image, true),
        ("||a.test^$image,stylesheet", "https://a.test/x", Kind::Style, true),
        ("||a.test^$subdocument", "https://a.test/x", Kind::Frame, true),
        ("||a.test^$xmlhttprequest", "https://a.test/x", Kind::Fetch, true),
        ("||a.test^$font", "https://a.test/x", Kind::Font, true),
        ("||a.test^$media", "https://a.test/x", Kind::Media, true),
        ("||a.test^$ping", "https://a.test/x", Kind::Ping, true),
        // Parties.
        ("||a.test^$third-party", "https://a.test/x", Kind::Image, true),
        ("||news.example^$third-party", "https://img.news.example/x", Kind::Image, false),
        ("||news.example^$~third-party", "https://img.news.example/x", Kind::Image, true),
        // Pages.
        ("||a.test^$domain=news.example", "https://a.test/x", Kind::Image, true),
        ("||a.test^$domain=other.example", "https://a.test/x", Kind::Image, false),
        ("||a.test^$domain=~news.example", "https://a.test/x", Kind::Image, false),
    ];
    for &(rule, url, kind, expected) in cases {
        assert_eq!(blocks(&with(&[rule]), url, kind), expected, "{rule} on {url} as {kind:?}");
    }
}

#[test]
fn exceptions_let_through_and_important_overrules_them() {
    let shield = with(&["||a.test^", "@@||a.test/ok^"]);
    assert!(blocks(&shield, "https://a.test/bad", Kind::Script));
    assert!(!blocks(&shield, "https://a.test/ok/x.js", Kind::Script));
    let shield = with(&["||a.test^$important", "@@||a.test^"]);
    assert!(blocks(&shield, "https://a.test/x", Kind::Script));
    // One's own exception reaches into the lists too.
    let shield = with(&["@@||doubleclick.net^"]);
    assert!(!blocks(&shield, "https://doubleclick.net/x.js", Kind::Script));
    assert!(blocks(&with(&[]), "https://doubleclick.net/x.js", Kind::Script));
}

#[test]
fn only_a_list_of_trackers_makes_a_tracker() {
    let shield = with(&["||own.test^"]);
    let why = |url| shield.filter().check(url, PAGE, Kind::Script);
    assert_eq!(why("https://www.google-analytics.com/analytics.js"), Some(Reason::Tracker));
    assert_eq!(why("https://ad.doubleclick.net/x.js"), Some(Reason::Ad));
    assert_eq!(why("https://own.test/x.js"), Some(Reason::Own));
    assert_eq!(why("https://cdn.example/x.js"), None);
}

#[test]
fn levels_and_parts() {
    let shield = with(&[]);
    let (ad, tracker) = ("https://doubleclick.net/x.js", "https://hotjar.com/x.js");
    let frame = |s: &Shield| s.filter().check("https://video.test/embed", PAGE, Kind::Frame);
    assert_eq!(frame(&shield), None);
    shield.set_aggressive(true);
    assert_eq!(frame(&shield), Some(Reason::Aggressive));
    assert!(shield.filter().check("https://news.example/frame", PAGE, Kind::Frame).is_none(), "its own frames stay");
    shield.add_rule("@@||video.test^").unwrap();
    assert_eq!(frame(&shield), None, "an exception holds here too");
    shield.set_level(Level::Off);
    assert!(shield.filter().idle() && !blocks(&shield, ad, Kind::Script));
    shield.set_level(Level::Custom);
    shield.set_custom(Parts { ads: false, ..Parts::STANDARD });
    assert!(!blocks(&shield, ad, Kind::Script) && blocks(&shield, tracker, Kind::Script));
}

#[test]
fn a_site_can_be_left_alone_for_good_or_for_now() {
    let shield = with(&["###promo"]);
    let ad = "https://doubleclick.net/x.js";
    shield.set_site("news.example", true);
    assert!(!blocks(&shield, ad, Kind::Script));
    assert!(shield.filter().check(ad, "https://m.news.example/", Kind::Script).is_none(), "and so are its subdomains");
    assert!(shield.filter().check(ad, "https://notnews.example/", Kind::Script).is_some());
    assert!(shield.filter().sheet_for(PAGE, &[], &["promo".into()]).is_empty());
    shield.set_site("news.example", false);
    assert!(blocks(&shield, ad, Kind::Script));
    shield.pause("news.example", true);
    assert!(!blocks(&shield, ad, Kind::Script));
    assert!(shield.look().settings.sites.is_empty(), "a pause is not kept");
    shield.pause("news.example", false);
    assert!(blocks(&shield, ad, Kind::Script));
}

/// A frame asks for itself, but whether its site is left alone matters only when it is the page.
#[test]
fn a_frame_asks_for_itself_and_the_page_decides() {
    let shield = with(&["||ads.test^", "/own.gif$domain=frame.test"]);
    let within = |asker: &str, page: &str, url: &str| {
        let (asker, page) = (format!("https://{asker}/"), format!("https://{page}/"));
        shield.filter().check_within(url, &asker, &page, Kind::Image).is_some()
    };
    assert!(within("frame.test", "news.test", "https://cdn.test/own.gif"));
    assert!(!within("news.test", "news.test", "https://cdn.test/own.gif"));
    shield.set_site("frame.test", true);
    assert!(within("frame.test", "news.test", "https://ads.test/a.gif"));
    assert!(!within("frame.test", "frame.test", "https://ads.test/a.gif"));
    shield.set_site("news.test", true);
    assert!(!within("frame.test", "news.test", "https://ads.test/a.gif"));
}

#[test]
fn hiding_goes_by_site_and_can_be_excepted() {
    let shield =
        with(&["news.example##.box > a", "other.example##.other", "##.ad-slot", "###promo", "news.example#@##promo"]);
    let filter = shield.filter();
    let sheet = filter.sheet(PAGE);
    assert!(sheet.contains(".box > a{display:none!important}"), "{sheet}");
    assert!(!sheet.contains(".other"));
    let named = |classes: &[&str], ids: &[&str]| {
        let own = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        filter.sheet_for(PAGE, &own(classes), &own(ids))
    };
    assert_eq!(named(&["ad-slot", "text"], &["promo"]), ".ad-slot{display:none!important}\n");
    assert_eq!(named(&["text"], &[]), "");
}

#[test]
fn rules_that_are_not_carried_out_say_so() {
    for (rule, why) in [
        ("example.com##+js(nowebrtc)", Refused::Script),
        ("example.com#@#+js(nowebrtc)", Refused::Script),
        ("example.com##div:has-text(Ad)", Refused::Unsupported),
        ("example.com##div:style(color: red)", Refused::Unsupported),
        ("example.com#$#body { color: red }", Refused::Unsupported),
        ("||a.test^$csp=script-src 'none'", Refused::Unsupported),
        ("*$removeparam=utm_source", Refused::Unsupported),
        ("! a comment", Refused::Empty),
        ("  ", Refused::Empty),
        ("a\nb", Refused::Empty),
        ("example.com##div{} body{background:url(https://x.test)}", Refused::Unreadable),
        ("example.com##[", Refused::Unreadable),
        ("||a.test^$nonsense", Refused::Unreadable),
    ] {
        assert_eq!(check_rule(rule), Err(why), "{rule}");
    }
    assert_eq!(check_rule(&"a".repeat(5000)), Err(Refused::Long));
    assert_eq!(check_rule("example.com##div:has(> .ad)"), Ok(()), "the engine knows :has");
}

/// Nothing a list says can leave its own rule in the style sheet.
#[test]
fn a_style_sheet_holds_nothing_but_hiding() {
    let shield = with(&[]);
    let nasty = "##.a{}body{background:url(//x.test)}\n##.b\\7d x\n##.c/*\n##*/x\n##a[href=\"}{\"]\n##.fine";
    shield.add_rules(nasty);
    let sheet = shield.filter().sheet_for(PAGE, &["a".into(), "b".into(), "c".into(), "fine".into()], &[])
        + &shield.filter().sheet(PAGE);
    for line in sheet.lines() {
        assert!(line.ends_with("{display:none!important}"), "{line}");
        assert!(!line.contains("url("), "{line}");
    }
    assert!(sheet.contains(".fine{"));
}

#[test]
fn sites_are_registrable_domains() {
    for (url, site) in [
        ("https://www.shop.co.uk/a?b#c", Some("shop.co.uk")),
        ("https://user:pass@News.Example.com:8443/", Some("example.com")),
        ("http://localhost:8080/", Some("localhost")),
        ("http://127.0.0.1:8080/", Some("127.0.0.1")),
        ("http://[::1]:80/", Some("::1")),
        ("https://me.github.io/", Some("me.github.io")),
        ("auren://newtab", None),
        ("file:///C:/a.html", None),
    ] {
        assert_eq!(site_of(url).as_deref(), site, "{url}");
    }
}

// Lists from a server.

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("auren-shield-{}-{name}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What the pretended server answers next, and what it was asked.
static ANSWER: Mutex<Option<Result<Vec<u8>, String>>> = Mutex::new(None);
static ASKED: Mutex<Vec<(String, Option<String>)>> = Mutex::new(Vec::new());

fn server(url: &str, etag: Option<&str>, _: usize) -> Result<Fetched, String> {
    ASKED.lock().unwrap().push((url.to_owned(), etag.map(str::to_owned)));
    match ANSWER.lock().unwrap().clone() {
        None => Ok(Fetched::Same),
        Some(Ok(text)) => Ok(Fetched::New { text, etag: Some("\"one\"".into()) }),
        Some(Err(error)) => Err(error),
    }
}

fn wait(shield: &Shield, until: impl Fn(&Shield) -> bool) {
    let start = Instant::now();
    while !until(shield) {
        assert!(start.elapsed() < Duration::from_secs(20), "{:?}", shield.look());
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn list(rules: usize) -> Vec<u8> {
    let rules: String = (0..rules).map(|i| format!("||ad{i}.test^\n")).collect();
    format!("[Adblock Plus 2.0]\n! Title: Test\n{rules}").into_bytes()
}

#[test]
fn a_list_is_fetched_checked_kept_and_survives_bad_versions() {
    let dir = scratch("list");
    let shield = Shield::open(Some(dir.clone()), Some(server));
    shield.settle(Duration::from_secs(20));
    let idle = |s: &Shield| s.look().fetching.is_empty();
    let state = |s: &Shield| s.look().settings.list("easylist").cloned().unwrap();

    *ANSWER.lock().unwrap() = Some(Ok(list(200)));
    shield.set_list("easylist", true);
    wait(&shield, |s| idle(s) && blocks(s, "https://ad7.test/x", Kind::Image));
    assert_eq!((state(&shield).rules, state(&shield).error), (200, None));
    assert_eq!(ASKED.lock().unwrap()[0], ("https://easylist.to/easylist/easylist.txt".to_owned(), None));

    // Each of these fails, says why, and changes nothing.
    let bad: [Result<Vec<u8>, String>; 5] = [
        Ok(b"<!doctype html><title>Sign in to this network</title>".to_vec()),
        Ok(list(3)),
        Ok(list(49)),
        Ok(vec![0xff, 0xfe, 0x00]),
        Err("The server could not be reached.".to_owned()),
    ];
    for answer in bad {
        *ANSWER.lock().unwrap() = Some(answer.clone());
        shield.update();
        wait(&shield, |s| idle(s) && state(s).error.is_some());
        assert!(blocks(&shield, "https://ad7.test/x", Kind::Image), "still in use after {answer:?}");
        assert_eq!(state(&shield).rules, 200);
        *ANSWER.lock().unwrap() = None;
        shield.update();
        wait(&shield, |s| idle(s) && state(s).error.is_none());
    }
    assert_eq!(ASKED.lock().unwrap().last().unwrap().1.as_deref(), Some("\"one\""), "it says which version it has");

    // Everything is there the next time, without a word to the server.
    shield.set_site("quiet.example", true);
    shield.count(Reason::Tracker);
    shield.save_now().unwrap();
    let asked = ASKED.lock().unwrap().len();
    let again = Shield::open(Some(dir.clone()), Some(server));
    again.settle(Duration::from_secs(20));
    assert!(blocks(&again, "https://ad7.test/x", Kind::Image));
    assert!(again.look().settings.sites.contains("quiet.example"));
    assert_eq!(again.look().counts, Counts { blocked: 1, trackers: 1 });
    again.tend();
    assert_eq!(ASKED.lock().unwrap().len(), asked);

    // What was compiled is taken as it is, but not if it is damaged or the list is another.
    let compiled = dir.join("ads.compiled");
    let start = |change: &dyn Fn()| {
        change();
        let shield = Shield::open(Some(dir.clone()), Some(server));
        shield.settle(Duration::from_secs(20));
        shield
    };
    wait(&again, |_| compiled.exists());
    let whole = std::fs::read(&compiled).unwrap();
    assert!(blocks(&start(&|| ()), "https://ad7.test/x", Kind::Image));
    assert_eq!(std::fs::read(&compiled).unwrap(), whole);
    let damaged = start(&|| std::fs::write(&compiled, &whole[..whole.len() - 9]).unwrap());
    assert!(blocks(&damaged, "https://ad7.test/x", Kind::Image));
    wait(&damaged, |_| std::fs::read(&compiled).is_ok_and(|now| now == whole));
    let other = start(&|| std::fs::write(dir.join("easylist.txt"), "[Adblock]\n||other.test^\n").unwrap());
    assert!(!blocks(&other, "https://ad7.test/x", Kind::Image) && blocks(&other, "https://other.test/", Kind::Image));
    std::fs::write(dir.join("easylist.txt"), list(200)).unwrap();

    // Turned off it blocks nothing, and turning it on again fetches nothing.
    again.set_list("easylist", false);
    wait(&again, |s| !blocks(s, "https://ad7.test/x", Kind::Image));
    again.set_list("easylist", true);
    wait(&again, |s| blocks(s, "https://ad7.test/x", Kind::Image));
    assert_eq!(ASKED.lock().unwrap().len(), asked);
    // Settings are written on threads of their own, so the last of them may still be at it.
    again.save_now().unwrap();
    wait(&again, |_| !dir.join("shield.new").exists());
    let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert!(!kept.iter().any(|name| name.to_string_lossy().ends_with(".new")), "{kept:?}");
    std::fs::remove_dir_all(dir).ok();
}

/// Before 1.0 there was a level called Strict. Whoever chose it keeps what it did.
#[test]
fn an_earlier_level_becomes_the_choice_it_stood_for() {
    let dir = scratch("strict");
    let opened = |text: &str| {
        std::fs::write(dir.join("shield.json"), text).unwrap();
        let settings = Shield::open(Some(dir.clone()), None).look().settings;
        (settings.level, settings.aggressive)
    };
    assert_eq!(opened(r#"{"version":1,"level":"Strict"}"#), (Level::Standard, true));
    assert_eq!(opened(r#"{"version":1,"level":"Custom","custom":{"frames":true}}"#), (Level::Custom, true));
    assert_eq!(opened(r#"{"version":1,"level":"Standard","custom":{"frames":true}}"#), (Level::Standard, false));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn damaged_settings_are_put_aside() {
    let dir = scratch("damaged");
    std::fs::write(dir.join("shield.json"), b"{ not json").unwrap();
    let shield = Shield::open(Some(dir.clone()), None);
    shield.settle(Duration::from_secs(20));
    assert!(shield.look().ready && shield.look().lost);
    assert!(blocks(&shield, "https://doubleclick.net/x.js", Kind::Script), "it still works");
    assert_eq!(std::fs::read(dir.join("shield.damaged.json")).unwrap(), b"{ not json");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn settings_somebody_holds_are_waited_for_and_never_replaced() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = scratch("held");
    let path = dir.join("shield.json");
    let kept = br#"{"version":1,"level":"Off"}"#;
    std::fs::write(&path, kept).unwrap();
    let hold = || std::fs::File::options().read(true).share_mode(0).open(&path).unwrap();
    let held = hold();
    let shield = Shield::open(Some(dir.clone()), None);
    drop(held);
    assert!(shield.look().held, "the person is told");
    shield.save_now().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), kept);
    let held = hold();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    let shield = Shield::open(Some(dir.clone()), None);
    release.join().unwrap();
    assert!(shield.look().settings.level == Level::Off && !shield.look().held);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn rules_come_in_and_go_out_as_text() {
    let shield = with(&[]);
    assert_eq!(shield.add_rules("! mine\n||one.test^\n||one.test^\nx.test##+js(a)\n\n##.two"), (2, 1));
    assert_eq!(shield.look().settings.rules, ["||one.test^", "##.two"]);
    shield.remove_rule("||one.test^");
    assert!(!blocks(&shield, "https://one.test/", Kind::Image));
}

/// Filters are swapped whole while others ask, and nobody waits or sees half of one.
#[test]
fn asking_goes_on_while_rules_change() {
    let shield = with(&[]);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                for _ in 0..3000 {
                    assert!(blocks(&shield, "https://doubleclick.net/x.js", Kind::Script));
                }
            });
        }
        for i in 0..60 {
            shield.add_rule(&format!("||t{i}.test^")).unwrap();
        }
    });
    assert!(blocks(&shield, "https://t59.test/", Kind::Image));
}
