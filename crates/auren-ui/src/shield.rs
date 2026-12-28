//! What Shield did on the page being shown, and everything there is to set about it.

use auren_shield::{CATALOGUE, Level, List, Look, Parts, Reason, site_of};
use chrono::{DateTime, Local};
use rune::{Align, ChromeInsets, El, ScrollSpec, Side, Tx, col, el, row, spacer, text};

use crate::command::Command;
use crate::engine::{Pick, Tally};
use crate::glyph::{Glyph, glyph};
use crate::overlay::dismiss;
use crate::pages::{chip, empty, heading, page as frame, section, setting};
use crate::theme::{BODY, FIGURE, LABEL, SMALL, STRONG, Theme};
use crate::widgets::{button, field, hairline, overlay, row_button, segmented, toggle};
use crate::{InternalPage, Shell};

/// How Shield stands on the page being shown.
pub struct Here {
    pub site: String,
    pub look: Look,
    /// Left alone for good, or until Auren closes.
    pub excepted: bool,
    pub paused: bool,
    pub private: bool,
}

impl Here {
    pub fn of(s: &Shell) -> Option<Self> {
        let tab = s.browser.active_tab();
        let site = tab.location().is_web().then(|| site_of(tab.location().url())).flatten()?;
        let look = s.shield.look();
        let excepted = look.settings.sites.contains(&site);
        Some(Self { paused: s.shield.is_paused(&site), private: tab.private(), site, look, excepted })
    }

    pub fn works(&self) -> bool {
        self.look.settings.level != Level::Off && !self.excepted && !self.paused
    }
}

fn tally(s: &Shell) -> Option<&Tally> {
    s.pages.get(&s.browser.active()).map(|page| &page.tally)
}

/// Beside the address: whether Shield is at work, and how much it stopped.
pub fn sign(s: &Shell, key: &'static str, t: &Theme) -> Option<El> {
    let here = Here::of(s)?;
    let blocked = tally(s).map_or(0, |tally| tally.blocked);
    let (icon, ink, label) = match (here.works(), blocked) {
        (false, _) => (Glyph::ShieldOff, t.muted, "Shield is off on this site".to_owned()),
        (true, 0) => (Glyph::Shield, t.muted, "Shield. Nothing blocked on this page".to_owned()),
        (true, n) => (Glyph::Shield, t.accent, format!("Shield. {} blocked on this page", requests(n.into()))),
    };
    Some(row_button(key, label, icon, ink, Command::ShowShield, t).size(24.0, 24.0).help("Shield"))
}

fn requests(n: u64) -> String {
    if n == 1 { "1 request".to_owned() } else { format!("{} requests", grouped(n)) }
}

/// A number with its thousands apart.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(digit);
    }
    out
}

/// Which lists are at work, and how old the oldest is.
fn lists_in_use(look: &Look) -> String {
    let used = |list: &&List| look.settings.list(list.id).is_some_and(|state| state.enabled && state.updated > 0);
    let names: Vec<_> = CATALOGUE.iter().filter(used).map(|list| list.name).collect();
    let Some((last, rest)) = names.split_last() else {
        return "Goes by the few rules that come with Auren.".to_owned();
    };
    let names = if rest.is_empty() { (*last).to_owned() } else { format!("{} and {last}", rest.join(", ")) };
    let states = CATALOGUE.iter().filter(used).filter_map(|list| look.settings.list(list.id));
    let oldest = states.map(|state| state.updated).min().and_then(|at| DateTime::from_timestamp(at as i64, 0));
    let since = oldest.map(|at| format!(", from {}", at.with_timezone(&Local).format("%-d %B")));
    format!("Goes by {names}{}.", since.unwrap_or_default())
}

/// Why a list could not be fetched or brought up to date.
fn late_list(look: &Look) -> Option<String> {
    CATALOGUE.iter().find_map(|list| {
        let state = look.settings.list(list.id).filter(|state| state.enabled)?;
        let error = state.error.as_ref()?;
        let what = if state.updated > 0 { "is not up to date" } else { "is not here yet" };
        Some(format!("{} {what}. {error}", list.name))
    })
}

/// Whether any list that was fetched is in use, rather than only the few rules Auren brings.
fn has_lists(look: &Look) -> bool {
    look.settings.lists.values().any(|state| state.enabled && state.updated > 0)
}

const PANEL_W: f32 = 340.0;

/// The panel that opens from the sign.
pub fn panel(s: &Shell, at: [f32; 2], height: f32, insets: ChromeInsets, t: &Theme) -> Option<El> {
    let here = Here::of(s)?;
    let none = Tally::default();
    let tally = tally(s).unwrap_or(&none);
    let hidden = s.pages.get(&s.browser.active()).and_then(|page| page.hidden).unwrap_or_default();
    let works = here.works();
    let _ = insets;
    let state = match (works, here.look.settings.level) {
        (true, level) if here.look.settings.aggressive => format!("{} and aggressive protection", level.name()),
        (true, level) => format!("{} protection", level.name()),
        (false, Level::Off) => "Off everywhere".to_owned(),
        (false, _) if here.excepted => "Off on this site".to_owned(),
        _ => "Paused here until Auren closes".to_owned(),
    };
    let on = Command::SetShieldHere(!works);
    let head = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            el().size(36.0, 36.0)
                .center()
                .shrink_by(0.0)
                .radius(10.0)
                .fill(if works { t.accent.alpha(0.16) } else { t.field })
                .child(glyph(
                    if works { Glyph::Shield } else { Glyph::ShieldOff },
                    if works { t.accent } else { t.muted },
                )),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(here.site.clone()).key("shield-site").font(STRONG).color(t.text).truncate())
                .child(text(state).font(SMALL).color(t.muted).truncate()),
        )
        .children(
            (here.look.settings.level != Level::Off)
                .then(|| toggle("Shield on this site", works, on, t).shrink_by(0.0)),
        );
    let mut card = overlay(t)
        .key("shield-panel")
        .role("dialog")
        .label("Shield")
        .w(PANEL_W)
        .padding(16.0)
        .max_h(height - at[1] - 14.0)
        .scroll(ScrollSpec::default())
        .modal_tx(true, dismiss)
        .anchored_rect([at[0], at[1], 0.0, 0.0], Side::Bottom, Align::Start, 2.0)
        .child(head);

    let figure = |key: &'static str, n: u32, what: &str| {
        col()
            .key(key)
            .role("group")
            .label(format!("{n} {what}"))
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .px(10.0)
            .py(10.0)
            .radius(10.0)
            .fill(t.field)
            .child(text(grouped(n.into())).font(FIGURE).color(if n > 0 && works { t.text } else { t.muted }))
            .child(text(what.to_owned()).font(SMALL).color(t.muted))
    };
    card = card.child(
        row()
            .w_full()
            .shrink_by(0.0)
            .gap(8.0)
            .mt(14.0)
            .child(figure("blocked", tally.blocked, "blocked"))
            .child(figure("trackers", tally.trackers, if tally.trackers == 1 { "tracker" } else { "trackers" }))
            .child(figure("hidden", hidden, if hidden == 1 { "part hidden" } else { "parts hidden" })),
    );
    if !tally.hosts.is_empty() {
        let mut hosts: Vec<_> = tally.hosts.iter().collect();
        hosts.sort_by_key(|stopped| std::cmp::Reverse(stopped.times));
        let more = hosts.len().saturating_sub(HOSTS);
        let mut list = col().key("blocked-hosts").w_full().shrink_by(0.0).mt(10.0).gap(1.0);
        for stopped in hosts.into_iter().take(HOSTS) {
            list = list.child(
                row()
                    .w_full()
                    .h(22.0)
                    .gap(10.0)
                    .center_y()
                    .child(text(stopped.host.clone()).font(SMALL).color(t.text).grow(1.0).min_w(0.0).truncate())
                    .child(text(because(stopped.why)).font(SMALL).color(t.muted))
                    .child(
                        row()
                            .min_w(18.0)
                            .shrink_by(0.0)
                            .justify_end()
                            .child(text(stopped.times.to_string()).font(SMALL).color(t.muted)),
                    ),
            );
        }
        if more > 0 {
            list = list.child(text(format!("and {more} more")).font(SMALL).color(t.muted).h(22.0));
        }
        card = card.child(list);
    }
    let parts = here.look.settings.parts();
    let lists = if works { lists_in_use(&here.look) } else { "Pages of this site load as they are.".to_owned() };
    card = card.child(text(lists).font(SMALL).color(t.muted).wrap().mt(10.0)).children(
        late_list(&here.look)
            .filter(|_| works)
            .map(|late| text(late).key("shield-late").role("status").font(SMALL).color(t.danger).wrap().mt(4.0)),
    );
    if s.stale_shield == Some(s.browser.active()) {
        card = card.child(
            row()
                .key("shield-stale")
                .role("status")
                .w_full()
                .shrink_by(0.0)
                .mt(12.0)
                .pl(12.0)
                .pr(6.0)
                .h(40.0)
                .gap(8.0)
                .center_y()
                .radius(10.0)
                .border(1.0, t.accent)
                .child(
                    text("Reload to load the page this way").font(LABEL).color(t.text).grow(1.0).min_w(0.0).truncate(),
                )
                .child(button("shield-reload", "Reload", t.accent, Command::Reload, t).h(28.0)),
        );
    }
    if works && !has_lists(&here.look) {
        card = card.child(
            col()
                .key("shield-lists-offer")
                .w_full()
                .shrink_by(0.0)
                .mt(12.0)
                .padding(12.0)
                .gap(8.0)
                .radius(10.0)
                .fill(t.field)
                .child(
                    text("Only the few rules that come with Auren are in use. EasyList and EasyPrivacy know far more.")
                        .font(SMALL)
                        .color(t.muted)
                        .wrap(),
                )
                .child(if here.look.fetching.is_empty() {
                    button("shield-get-lists", "Get both lists", t.text, Command::GetShieldLists, t)
                } else {
                    text("Fetching…").role("status").font(LABEL).color(t.muted)
                }),
        );
    }
    card = card.child(el().w_full().shrink_by(0.0).py(12.0).child(hairline(t)));
    let line = |key: &'static str, icon, label: &str, command| {
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .w_full()
            .h(32.0)
            .shrink_by(0.0)
            .px(8.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .hover(t.hover)
            .press(t.press)
            .on_press(crate::widgets::runs(command))
            .child(glyph(icon, t.muted))
            .child(text(label.to_owned()).font(LABEL).color(t.text).truncate())
    };
    if here.paused && !here.excepted {
        card = card.child(line("shield-restore", Glyph::Shield, "Protect this site again", Command::FixSite(false)));
    } else if works {
        card = card.child(line("shield-fix", Glyph::Reload, "Something broken? Fix this site", Command::FixSite(true)));
    }
    if works && parts.hiding && !here.private {
        card = card.child(line("shield-pick", Glyph::Picker, "Hide something on this page", Command::PickElement));
    }
    if here.private {
        let why = "In a private tab, changes here last until Auren closes and nothing is written down.";
        card = card.child(text(why).font(SMALL).color(t.muted).wrap().px(8.0).py(4.0));
    }
    Some(card.child(line(
        "shield-settings",
        Glyph::Settings,
        "Shield settings",
        Command::ShowPage(InternalPage::Shield),
    )))
}

/// Why a request was blocked, in the fewest words.
fn because(why: Reason) -> &'static str {
    match why {
        Reason::Ad => "advertising list",
        Reason::Tracker => "tracker list",
        Reason::Own => "your rule",
        Reason::Aggressive => "aggressive",
    }
}

const HOSTS: usize = 5;

/// Shown while something to hide is being pointed at, and while what was chosen is being considered.
pub fn picking(s: &Shell, window: (f32, f32), t: &Theme) -> Option<El> {
    let width = 460.0_f32.min(window.0 - 32.0);
    let card = |key: &'static str, line: String, about: String| {
        overlay(t).key(key).absolute((window.0 - width) / 2.0, window.1 - 84.0).w(width).child(
            row().role("status").label(line.clone()).w_full().h(60.0).pl(16.0).pr(10.0).gap(8.0).center_y().child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(text(line).font(LABEL).color(t.text).truncate())
                    .child(text(about).font(SMALL).color(t.muted).truncate()),
            ),
        )
    };
    match &s.picked {
        Some((_, Pick { selector, count })) => {
            let line = if *count == 1 { "Hide this?".to_owned() } else { format!("Hide these {count}?") };
            Some(
                card("picked", line, selector.clone()).child(
                    row()
                        .absolute(width - 170.0, 14.0)
                        .w(160.0)
                        .gap(8.0)
                        .justify_end()
                        .child(button("pick-cancel", "Cancel", t.text, Command::DropPick, t))
                        .child(button("pick-keep", "Hide", t.accent, Command::KeepPick, t)),
                ),
            )
        }
        None if s.picking.is_some() => Some(
            card("picking", "Click what you want hidden".to_owned(), "Esc or a right click calls it off.".to_owned())
                .child(row().absolute(width - 90.0, 14.0).w(80.0).justify_end().child(button(
                    "pick-cancel",
                    "Cancel",
                    t.text,
                    Command::DropPick,
                    t,
                ))),
        ),
        None => None,
    }
}

/// The page with everything there is to set.
pub fn page(s: &Shell, t: &Theme) -> El {
    let look = s.shield.look();
    let settings = &look.settings;
    frame("Auren Shield", |mut column| {
        column = column.child(heading("Auren Shield", t)).child(
            text(
                "Keeps pages from loading advertisements and trackers, by lists of rules. It sees where requests go, never \
                 what is in them, and works on this PC alone. No list knows everything, so some will get through.",
            )
            .font(LABEL)
            .color(t.muted)
            .wrap()
            .mt(8.0),
        );
        if look.lost {
            column = column
                .child(notice("Shield’s settings could not be read and were put aside as shield.damaged.json.", t));
        }
        if look.held {
            column = column.child(notice(
                "Shield’s settings could not be read, perhaps because another program is using them. These are the usual \
                 ones, and nothing you change here is kept. Open Auren again to have yours back.",
                t,
            ));
        }
        column = column.child(section("Protection", t)).child(setting(
            "Level",
            match settings.level {
                Level::Off => "Nothing is blocked or hidden.",
                Level::Standard => "Blocks what the lists name, and hides the gaps it leaves.",
                Level::Custom => "Does what you choose below.",
            },
            segmented("Shield level", &Level::ALL, settings.level, Level::name, Command::SetShieldLevel, t),
            t,
        ));
        if settings.level == Level::Custom {
            let own = settings.custom;
            for (title, about, on, parts) in [
                (
                    "Advertisements",
                    "By EasyList and the rules for advertising.",
                    own.ads,
                    Parts { ads: !own.ads, ..own },
                ),
                (
                    "Trackers",
                    "By EasyPrivacy and the rules for tracking.",
                    own.trackers,
                    Parts { trackers: !own.trackers, ..own },
                ),
                (
                    "Hide parts of pages",
                    "Empty frames, and what your own rules name.",
                    own.hiding,
                    Parts { hiding: !own.hiding, ..own },
                ),
            ] {
                column = column.child(setting(title, about, toggle(title, on, Command::SetShieldParts(parts), t), t));
            }
        }

        if settings.level != Level::Off {
            let on = settings.aggressive;
            column = column.child(setting(
                "Aggressive: no frames of other sites",
                "Blocks every frame and ping that goes to another site, not only those the lists name. Breaks many pages.",
                toggle("Aggressive", on, Command::SetShieldAggressive(!on), t),
                t,
            ));
            column = column.children(on.then(|| {
                notice(
                    "Embedded videos and maps, payment forms and signing in with another account need frames of other sites. \
                     Where something is missing, open Shield beside the address and choose “Fix this site”.",
                    t,
                )
            }));
        }

        column = column.child(section("Lists", t)).child(
            text("Kept by volunteers at easylist.to, and fetched from there only when you turn one on. The request says nothing about you or what you visit.")
                .font(LABEL)
                .color(t.muted)
                .wrap(),
        );
        for list in &CATALOGUE {
            column = column.child(list_row(list, &look, t));
        }
        let any = settings.lists.values().any(|state| state.enabled);
        column = column
            .child(setting(
                "Keep lists up to date",
                "Looks for new versions about every four days, while Auren is in use.",
                toggle("Keep lists up to date", settings.refresh, Command::SetShieldRefresh(!settings.refresh), t),
                t,
            ))
            .children(any.then(|| {
                let going = !look.fetching.is_empty();
                row().w_full().mt(12.0).child(if going {
                    text("Looking for new versions…").role("status").font(LABEL).color(t.muted)
                } else {
                    button("update-lists", "Update now", t.text, Command::UpdateShieldLists, t)
                })
            }));

        column = column.child(section("Your own rules", t)).child(
            text("One rule at a time, in the form EasyList uses: ||ads.example^ blocks a host, example.com##.banner hides a part of a page, and @@ in front makes an exception.")
                .font(LABEL)
                .color(t.muted)
                .wrap(),
        );
        column = column.child(
            row()
                .w_full()
                .mt(12.0)
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .h(36.0)
                        .px(12.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .center_y()
                        .radius(10.0)
                        .fill(t.field)
                        .border(1.0, t.hairline)
                        .child(
                            field(&s.rule, "rule", "New rule", LABEL, t)
                                .grow(1.0)
                                .min_h(24.0)
                                .placeholder("||ads.example^", t.muted)
                                .on_submit(|s: &mut Shell, tx: &mut Tx| s.run(Command::AddShieldRule, tx))
                                .on_edit(|s: &mut Shell| &mut s.rule),
                        ),
                )
                .child(button("add-rule", "Add", t.text, Command::AddShieldRule, t))
                .child(button("import-rules", "Import", t.text, Command::ImportShieldRules, t))
                .children(
                    (!settings.rules.is_empty())
                        .then(|| button("export-rules", "Export", t.text, Command::ExportShieldRules, t)),
                ),
        );
        if !s.shield_says.is_empty() {
            column = column.child(text(s.shield_says.clone()).role("status").font(SMALL).color(t.muted).mt(8.0));
        }
        if settings.rules.is_empty() {
            column = column.child(empty("You have no rules of your own.", t));
        }
        let shown = settings.rules.iter().rev().take(MOST_SHOWN).enumerate();
        column = column.children(shown.map(|(i, rule)| {
            let remove = Command::RemoveShieldRule(rule.clone());
            thing_row(format!("rule-{i}"), rule, "Remove this rule", remove, t)
        }));
        if settings.rules.len() > MOST_SHOWN {
            let more = settings.rules.len() - MOST_SHOWN;
            column = column.child(empty(&format!("And {more} older ones. Export them to see all."), t));
        }

        column = column.child(section("Sites left alone", t));
        if settings.sites.is_empty() {
            column = column
                .child(empty("Shield works on every site. Turn it off for one from the shield beside the address.", t));
        }
        column = column.children(settings.sites.iter().take(MOST_SHOWN).enumerate().map(|(i, site)| {
            thing_row(
                format!("site-{i}"),
                site,
                "Turn Shield on again here",
                Command::SetShieldSite(site.clone(), false),
                t,
            )
        }));

        let counts = look.counts;
        let so_far = format!(
            "{} blocked outside private tabs, {} of them named by a list of trackers. Only these two numbers are kept, not what was blocked or where.",
            requests(counts.blocked),
            grouped(counts.trackers)
        );
        column.child(section("So far", t)).child(setting(
            "Blocked",
            &so_far,
            button("reset-counts", "Start again", t.text, Command::ResetShieldCounts, t),
            t,
        ))
    })
}

const MOST_SHOWN: usize = 100;

fn notice(words: &str, t: &Theme) -> El {
    row()
        .key("notice")
        .role("note")
        .label(words.to_owned())
        .w_full()
        .mt(12.0)
        .padding(12.0)
        .gap(10.0)
        .items_start()
        .radius(10.0)
        .border(1.0, t.accent.alpha(0.5))
        .child(glyph(Glyph::Warning, t.accent))
        .child(text(words.to_owned()).font(LABEL).color(t.text).grow(1.0).min_w(0.0).wrap())
}

fn list_row(list: &'static List, look: &Look, t: &Theme) -> El {
    let state = look.settings.list(list.id).cloned().unwrap_or_default();
    let mut facts = Vec::new();
    if look.fetching.contains(list.id) {
        facts.push("Fetching…".to_owned());
    } else if state.enabled && state.updated > 0 {
        facts.push(format!("{} rules", grouped(state.rules as u64)));
        if state.skipped > 0 {
            facts.push(format!("{} not carried out", grouped(state.skipped as u64)));
        }
        let when = DateTime::from_timestamp(state.updated as i64, 0).map(|at| at.with_timezone(&Local));
        facts.extend(when.map(|at| format!("changed {}", at.format("%-d %b, %H:%M"))));
    }
    facts.push(list.licence.to_owned());
    let home = auren_core::Location::from_url(list.home);
    let about = col()
        .grow(1.0)
        .min_w(0.0)
        .child(text(list.name).font(BODY).color(t.text))
        .child(text(list.about).font(LABEL).color(t.muted).wrap())
        .child(text(facts.join(" · ")).font(SMALL).color(t.muted).wrap().mt(2.0))
        .children(state.error.map(|error| {
            let kept = if state.updated > 0 { " The version from before is still in use." } else { "" };
            text(format!("{error}{kept}")).role("status").font(SMALL).color(t.danger).wrap().mt(2.0)
        }));
    col()
        .key(format!("list-{}", list.id))
        .w_full()
        .child(
            row()
                .w_full()
                .py(12.0)
                .gap(12.0)
                .center_y()
                .child(about)
                .children(home.map(|home| chip("about-list".to_owned(), "About", Command::OpenInNewTab(home), t)))
                .child(
                    toggle(list.name, state.enabled, Command::SetShieldList(list.id, !state.enabled), t).shrink_by(0.0),
                ),
        )
        .child(hairline(t))
}

fn thing_row(key: String, name: &str, label: &str, command: Command, t: &Theme) -> El {
    row()
        .key(key)
        .w_full()
        .h(36.0)
        .gap(10.0)
        .center_y()
        .child(text(name.to_owned()).font(LABEL).color(t.text).min_w(0.0).truncate())
        .child(spacer())
        .child(
            row_button("remove", format!("{label}: {name}"), Glyph::Close, t.muted, command, t).help(label.to_owned()),
        )
}
