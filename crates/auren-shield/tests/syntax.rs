//! The table in docs/SHIELD.md, row by row.

use auren_shield::{Kind, Refused, Settings, Shield, check_rule};

const PAGE: &str = "https://news.example/story";

fn with(rules: &[&str]) -> Shield {
    Shield::in_memory(Settings { rules: rules.iter().map(|r| (*r).to_owned()).collect(), ..Settings::default() })
}

fn blocks(rules: &[&str], url: &str) -> bool {
    with(rules).filter().check(url, PAGE, Kind::Script).is_some()
}

#[test]
fn addresses_are_matched_in_every_documented_way() {
    let url = "https://a.test/ads/banner.js";
    for rule in
        ["|https://a.test/", "banner.js|", "/ads/*.js", "/ads/banner", "a.test^ads^", "/ban+er\\.js/", "||a.test^$all"]
    {
        assert!(blocks(&[rule], url), "{rule}");
    }
    for rule in ["|a.test/", "banner|", "/ads/*.css", "b.test^ads^", "/bam+er\\.js/"] {
        assert!(!blocks(&[rule], url), "{rule}");
    }
}

#[test]
fn a_redirect_blocks_and_puts_nothing_in_place() {
    assert!(blocks(&["||a.test^$script,redirect=noop.js"], "https://a.test/x.js"));
}

#[test]
fn generic_hiding_can_be_switched_off_for_a_page() {
    let names = ["promo".to_owned()];
    assert!(with(&["##.promo"]).filter().sheet_for(PAGE, &names, &[]).contains(".promo"));
    let off = with(&["##.promo", "news.example##.own", "@@||news.example^$generichide"]);
    assert!(!off.filter().sheet_for(PAGE, &names, &[]).contains(".promo"));
    assert!(off.filter().sheet(PAGE).contains(".own"));
}

#[test]
fn what_would_run_or_rewrite_something_is_refused() {
    assert_eq!(check_rule("a.test##+js(set, x, 1)"), Err(Refused::Script));
    for rule in [
        "a.test##.x:has-text(ad)",
        "a.test##.x:upward(2)",
        "a.test##.x:xpath(//div)",
        "a.test##.x:style(color: red)",
        "a.test##.x:remove()",
        "||a.test^$csp=script-src 'none'",
        "||a.test^$removeparam=utm",
        "||a.test^$replace=/a/b/",
        "||a.test^$permissions=camera=()",
        "||a.test^$header=x",
    ] {
        assert_eq!(check_rule(rule), Err(Refused::Unsupported), "{rule}");
    }
}
