//! Favourites: the first bookmarks, which a new tab shows as tiles.

use auren_core::{Bookmark, Location, site};
use rune::{Align, El, SurfaceFit, col, el, row, text};

use crate::command::Command;
use crate::theme::{MONOGRAM, SMALL, Theme};
use crate::widgets::runs;
use crate::{Shell, SiteIcon};

/// How many there are at most.
const MOST: usize = 5;

/// Bookmarks that can be opened, as far as there is room.
fn list(s: &Shell) -> impl Iterator<Item = (&Bookmark, Location)> {
    let bookmarks = s.browser.library.bookmarks().iter();
    bookmarks.filter_map(|b| Some((b, Location::from_url(&b.url)?))).take(MOST)
}

pub fn tiles(s: &Shell, t: &Theme) -> Option<El> {
    let tiles: Vec<El> =
        list(s).enumerate().map(|(i, (b, location))| tile(i, b, location, s.site_icon(&b.url), t)).collect();
    let some = !tiles.is_empty();
    some.then(|| row().key("favourites").w_full().justify_center().gap(12.0).mt(28.0).children(tiles))
}

/// A bookmark as a tile: its site's icon, or the first letter of its name in a colour that stays the
/// site's own.
fn tile(i: usize, b: &Bookmark, location: Location, icon: Option<&SiteIcon>, t: &Theme) -> El {
    let here = site(&b.url);
    let name = here.strip_prefix("www.").unwrap_or(here);
    let title = if b.title.is_empty() { name } else { &b.title };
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
        .key(format!("favourite-{i}"))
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
