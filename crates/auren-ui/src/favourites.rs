//! Favourites: the first bookmarks, which a new tab shows as tiles. They can be put in another order.

use auren_core::{Beside, Bookmark, Browser, Location, site};
use rune::{
    Align, DragPayload, El, Key, KeyEvent, PayloadDragOutcome, PayloadHover, PointerEvent, PointerPress, SurfaceFit,
    Tx, col, el, row, text,
};

use crate::carry::{self, Grip};
use crate::command::Command;
use crate::glyph::Glyph;
use crate::overlay::MenuKind;
use crate::pages::site_mark;
use crate::theme::{MONOGRAM, SMALL, Theme};
use crate::widgets::runs;
use crate::{Shell, SiteIcon};

/// How many there are at most.
const MOST: usize = 5;
const GAP: f32 = 12.0;

/// One that is carried, by its address.
struct Favourite(String);

/// The one on its way, and the gap between two of them it would go to.
pub struct Sorting {
    url: String,
    grip: Grip,
    gap: Option<usize>,
}

/// Bookmarks that can be opened, as far as there is room.
pub fn list(b: &Browser) -> impl Iterator<Item = (&Bookmark, Location)> {
    let bookmarks = b.library.bookmarks().iter();
    bookmarks.filter_map(|b| Some((b, Location::from_url(&b.url)?))).take(MOST)
}

/// What puts one in the gap in front of the tile `gap`, or behind the last. Nothing if it is there already.
fn sort(b: &Browser, url: &str, gap: usize) -> Option<Command> {
    let all: Vec<&str> = list(b).map(|(b, _)| b.url.as_str()).collect();
    let from = all.iter().position(|other| *other == url)?;
    let beside = match all.get(gap) {
        _ if gap == from || gap == from + 1 => return None,
        Some(next) => Beside::Before((*next).to_owned()),
        None => Beside::Behind((*all.last()?).to_owned()),
    };
    Some(Command::MoveBookmark(url.to_owned(), beside))
}

/// The same a step to the left or right.
pub fn step(b: &Browser, url: &str, right: bool) -> Option<Command> {
    let at = list(b).position(|(b, _)| b.url == url)?;
    let gap = if right { at + 2 } else { at.checked_sub(1)? };
    if gap > list(b).count() { None } else { sort(b, url, gap) }
}

pub fn tiles(s: &Shell, t: &Theme) -> Option<El> {
    let tiles: Vec<El> = list(&s.browser)
        .enumerate()
        .map(|(i, (b, location))| {
            let gone = s.sorting.as_ref().is_some_and(|sorting| sorting.url == b.url);
            let tile = movable(tile(b, location, s.site_icon(&b.url), t), i, &b.url, t);
            if gone { tile.opacity(carry::GONE) } else { tile }
        })
        .collect();
    let count = tiles.len();
    if count == 0 {
        return None;
    }
    // Half a gap at either end makes every tile, with what is free around it, the same part of the whole.
    let tiles = row().key("favourites").px(GAP / 2.0).gap(GAP).children(tiles);
    let gap = move |s: &Shell, load: &Favourite, at: PointerEvent| {
        let gap = ((at.x / at.w).clamp(0.0, 1.0) * count as f32).round() as usize;
        sort(&s.browser, &load.0, gap).map(|command| (gap, command))
    };
    let over = el()
        .key("favourites-over")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .accepts_payload(|_: &Shell, load: &DragPayload| load.downcast_ref::<Favourite>().is_some())
        .on_payload_hover(move |s: &mut Shell, hover: &PayloadHover, tx: &mut Tx| {
            let to = hover.downcast_ref().zip(hover.point()).and_then(|(load, at)| gap(s, load, at));
            let to = to.map(|(gap, _)| gap);
            if let Some(sorting) = &mut s.sorting {
                sorting.grip.follow(hover);
            }
            match &mut s.sorting {
                Some(sorting) if sorting.gap != to => sorting.gap = to,
                _ => tx.live_only(),
            }
        })
        .on_payload_drop_as(move |s: &mut Shell, load: &Favourite, at: PointerEvent, tx: &mut Tx| {
            let asks = s.sorting.as_ref().and_then(|sorting| sorting.grip.asks(s));
            let i = list(&s.browser).position(|(b, _)| b.url == load.0);
            if let Some((spot, i)) = asks.zip(i) {
                return s.open_menu(MenuKind::Favourite(i), spot, tx);
            }
            if let Some((_, command)) = gap(s, load, at) {
                s.run(command, tx);
                tx.animated();
            }
        });
    let line = s.sorting.as_ref().and_then(|sorting| sorting.gap).map(|gap| {
        let part = |tiles: usize| el().grow(tiles as f32).flex_basis(0.0);
        let line = el().key("favourites-line").w(2.0).h(52.0).mt(10.0).radius(1.0).fill(t.accent).shrink_by(0.0);
        row().absolute(0.0, 0.0).w_full().h_full().inert().child(part(gap)).child(line).child(part(count - gap))
    });
    Some(row().w_full().justify_center().mt(28.0).child(tiles.child(over).children(line)))
}

/// Lets a tile be carried, moved by the keyboard, and asked what else can be done with it.
fn movable(tile: El, i: usize, url: &str, t: &Theme) -> El {
    let (t, url, mine) = (*t, url.to_owned(), url.to_owned());
    tile.on_drag_payload(move |_: &Shell| Some(DragPayload::new(Favourite(url.clone()))))
        .on_payload_drag_start(|s: &mut Shell, load: &DragPayload, tx: &mut Tx| {
            let grip = Grip::taken(tx);
            s.sorting = load.downcast_ref().map(|Favourite(url)| Sorting { url: url.clone(), grip, gap: None });
        })
        .on_payload_drag_end(|s: &mut Shell, _: PayloadDragOutcome, _: &mut Tx| s.sorting = None)
        .drag_preview(move |s: &Shell| {
            let Some(sorting) = &s.sorting else { return el() };
            let mut marks = s.browser.library.bookmarks().iter();
            let title = marks.find(|b| b.url == sorting.url).map_or("", title);
            let what = sorting.gap.map(|_| "Move".to_owned());
            let card = carry::card(site_mark(s, &sorting.url, Glyph::Bookmark, &t), title.to_owned(), 1, what, &t);
            carry::hang(card, sorting.grip.at, sorting.gap.is_some_and(|gap| gap * 2 > MOST), false)
        })
        .on_secondary_press(move |s: &mut Shell, at: PointerPress, tx: &mut Tx| {
            s.open_menu(MenuKind::Favourite(i), [at.x, at.y], tx);
        })
        .on_key(move |s: &mut Shell, event: &KeyEvent, tx: &mut Tx| {
            let right = match event.key {
                Key::Left => false,
                Key::Right => true,
                _ => return carry::takes_back(s, event, tx),
            };
            let moves = event.mods.alt && event.mods.shift;
            if let Some(command) = moves.then(|| step(&s.browser, &mine, right)).flatten() {
                s.run(command, tx);
                tx.animated();
            }
            moves
        })
}

/// What a bookmark is called: its title, or its site.
fn title(b: &Bookmark) -> &str {
    if b.title.is_empty() { name(b) } else { &b.title }
}

fn name(b: &Bookmark) -> &str {
    let here = site(&b.url);
    here.strip_prefix("www.").unwrap_or(here)
}

/// A bookmark as a tile: its site's icon, or the first letter of its name in a colour that stays the
/// site's own.
fn tile(b: &Bookmark, location: Location, icon: Option<&SiteIcon>, t: &Theme) -> El {
    let (name, title) = (name(b), title(b));
    let initial = title.chars().find(|c| c.is_alphanumeric()).unwrap_or('·').to_uppercase().to_string();
    let hue = name.bytes().fold(0u8, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte));
    let letter = el()
        .size(52.0, 52.0)
        .center()
        .radius(15.0)
        .fill(t.overlay)
        .border_gradient(1.0, t.edge.0, t.edge.1)
        .shadow(2.0, 8.0, t.shadow.alpha(0.2))
        .child(match icon.filter(|icon| icon.shows_on(t.dark)) {
            Some(SiteIcon { icon, pixels, .. }) => {
                // A small one looks worse the more it is enlarged.
                let side = if icon.width < 32 { 18.0 } else { 26.0 };
                el().size(side, side).radius(side * 0.19).pixels_fit(pixels, SurfaceFit::Fit)
            }
            None => text(initial).font(MONOGRAM).color(t.workspace(hue)),
        });
    col()
        // By its address, so that it keeps the keyboard and glides when it moves.
        .key(format!("favourite-{}", b.url.replace('/', " ")))
        .role("link")
        .label(title.to_owned())
        .focusable(true)
        .press_on_return()
        .w(104.0)
        .items_center()
        .gap(8.0)
        .px(6.0)
        .py(10.0)
        .radius(14.0)
        .hover(t.hover)
        .press(t.press)
        .on_middle_press(runs(Command::OpenInNewTab(location.clone())))
        .on_press(runs(Command::Open(location)))
        .child(letter)
        .child(text(title.to_owned()).font(SMALL).color(t.text).align(Align::Center).w_full().truncate())
}
