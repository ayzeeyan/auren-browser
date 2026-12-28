//! Carrying tabs and groups to another place.
//!
//! Rune hands what is carried to whatever it is let go over. Nothing moves before that: on the way there is only a
//! line where it would go, so giving up needs nothing put back.

use std::rc::Rc;

use auren_core::{
    Browser, Cargo, Group, GroupId, Location, Place, Row, Section, SidebarMode, Tab, TabId, Workspace, WorkspaceId,
};
use rune::{
    Align, DragPayload, El, Key, KeyEvent, Mods, PayloadDragOutcome, PayloadHover, PointerEvent, Side, Transition, Tx,
    WakeKey, el, row, text,
};

use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::overlay::MenuKind;
use crate::sidebar::{self, FOOT, INDENT, site_icon};
use crate::theme::{INSET, LABEL, RADIUS, ROW_GAP, ROW_H, SMALL, STRONG, TILE_GAP, TILE_H, Theme};
use crate::widgets::overlay;
use crate::{CarriedLink, SELECT, Shell};

/// Strength of what is being carried, where it still stands.
pub const GONE: f32 = 0.4;

/// What is on its way, and where it would go.
#[derive(Default)]
pub struct Carry {
    cargo: Option<Cargo>,
    /// A link that is dragged over Auren's own controls, by a page or another program.
    link: Option<CarriedLink>,
    /// It has been let go or taken away. What takes it hears of that a moment later than the engine.
    fades: Option<f64>,
    grip: Grip,
    aim: Option<Aim>,
    /// What it is held over that opens after a while, and since when.
    waits: Option<(Opens, f64)>,
    /// Groups that opened to let it in. They fold again once it is let go.
    opened: Vec<GroupId>,
    /// The workspace whose tabs the sidebar shows meanwhile. The page stays.
    visits: Option<WorkspaceId>,
}

/// Where something was taken hold of: on itself, and in the window until it has gone anywhere.
#[derive(Clone, Copy, Default)]
pub struct Grip {
    pub at: [f32; 2],
    rests: Option<[f32; 2]>,
}

impl Grip {
    /// How far a finger that rests may stray.
    const STRAY: f32 = 8.0;

    pub fn taken(tx: &Tx) -> Self {
        let drag = tx.active_app_drag();
        Self { at: drag.as_ref().map_or([0.0; 2], |drag| drag.grab_offset()), rests: drag.and_then(|d| d.pointer()) }
    }

    pub fn follow(&mut self, hover: &PayloadHover) {
        let near =
            |[x, y]: &[f32; 2]| hover.point().is_some_and(|at| (at.window_x - x).hypot(at.window_y - y) <= Self::STRAY);
        self.rests = self.rests.filter(near);
    }

    /// Where to open the menu, if it is let go by a finger that only rested on it. A mouse has a button for that.
    pub fn asks(self, s: &Shell) -> Option<[f32; 2]> {
        self.rests.filter(|_| s.by_finger.get())
    }
}

/// What becomes of something that is let go now.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    Put(Place),
    /// Shown on the left side of the page in view, or on its right.
    Beside {
        left: bool,
    },
    /// Kept as it is, while the tabs stay where they are.
    Bookmark,
    Workset,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Opens {
    Group(GroupId),
    Workspace(WorkspaceId),
}

/// Seconds until a folded group or a workspace opens under what is held over it.
const OPENS: f64 = 0.55;

impl Carry {
    pub fn under_way(&self) -> bool {
        self.cargo.is_some() || self.link.is_some()
    }

    /// Whether a tab is among what is carried.
    pub fn has(&self, tab: &Tab) -> bool {
        match &self.cargo {
            Some(Cargo::Tabs(ids)) => ids.contains(&tab.id()),
            Some(Cargo::Group(id)) => tab.group() == Some(*id),
            None => false,
        }
    }

    /// The same, but not for the tabs of a group that is carried by its name.
    pub fn has_tab(&self, tab: &Tab) -> bool {
        matches!(&self.cargo, Some(Cargo::Tabs(ids)) if ids.contains(&tab.id()))
    }

    pub fn has_group(&self, id: GroupId) -> bool {
        self.cargo == Some(Cargo::Group(id))
    }

    /// The place in a list it would go to.
    fn place(&self) -> Option<Place> {
        match self.aim? {
            Aim::Put(place) => Some(place),
            _ => None,
        }
    }

    /// Whether it would go into this group while that is folded.
    pub fn enters(&self, group: &Group) -> bool {
        self.place().is_some_and(|aim| aim.section == Section::Group(group.id())) && self.folded(group)
    }

    /// Whether a group hides its tabs. One that opened for what is carried does not.
    pub fn folded(&self, group: &Group) -> bool {
        group.collapsed() && !self.opened.contains(&group.id())
    }

    /// The lines of the list, with the groups open that opened for what is carried.
    pub fn rows<'a>(&self, workspace: &'a Workspace) -> Vec<Row<'a>> {
        workspace.rows_with(&self.opened)
    }

    fn take_aim(&mut self, aim: Option<Aim>, workspace: &Workspace, tx: &mut Tx) {
        self.aim = aim;
        let elsewhere = self.place().map(|aim| aim.workspace).filter(|id| *id != workspace.id()).map(Opens::Workspace);
        let group = || workspace.groups().iter().find(|group| self.enters(group)).map(|group| Opens::Group(group.id()));
        let over = elsewhere.or_else(group);
        if self.waits.map(|(what, _)| what) != over {
            self.waits = over.map(|what| (what, tx.clock()));
        }
        match self.waits {
            Some((_, since)) => tx.wake_at_key(TIMER, since + OPENS),
            None => tx.cancel_wake(TIMER),
        }
    }
}

const TIMER: WakeKey = WakeKey::new(4);

/// Nothing of Auren's: a place takes a link as it would take a tab that is in no list yet.
const OUTSIDE: Cargo = Cargo::Tabs(Vec::new());

/// The link that is dragged over Auren's own controls now.
pub fn link(s: &Shell) -> Option<CarriedLink> {
    let link = s.engine.as_ref()?.carried()?;
    (s.carry.cargo.is_none() && Location::from_outside(&link.url).is_some()).then_some(link)
}

/// Follows a link that is dragged in. Returns whether that changed anything.
pub fn follow_link(s: &mut Shell, now: f64, tx: &mut Tx) -> bool {
    const FADES: WakeKey = WakeKey::new(5);
    let link = link(s);
    if link.is_none() {
        if s.carry.link.is_none() {
            return false;
        }
        let until = *s.carry.fades.get_or_insert(now + 0.1);
        if now < until {
            tx.wake_at_key(FADES, until);
            return false;
        }
        s.carry = Carry::default();
    } else if link == s.carry.link {
        s.carry.fades = None;
        return false;
    } else {
        s.carry = Carry { link, ..Carry::default() };
    }
    tx.animated();
    true
}

/// Opens what something has been held over for long enough.
pub fn step(s: &mut Shell, now: f64, tx: &mut Tx) -> bool {
    match s.carry.waits.take_if(|(_, since)| now >= *since + OPENS) {
        Some((Opens::Group(id), _)) => s.carry.opened.push(id),
        Some((Opens::Workspace(id), _)) => s.carry.visits = Some(id).filter(|id| *id != s.browser.workspace().id()),
        None => return false,
    }
    tx.animated();
    true
}

/// Lets a tab be carried, and all that are chosen with it.
pub fn tab(item: El, id: TabId, t: &Theme) -> El {
    source(item, t, move |s| with(s, id))
}

/// A tab, and all that are chosen if it is one of them.
pub fn with(s: &Shell, id: TabId) -> Cargo {
    let several = s.chosen.contains(&id) && s.chosen.len() > 1;
    Cargo::Tabs(if several { s.chosen.iter().copied().collect() } else { vec![id] })
}

/// Alt, Shift and an arrow move it a step, and Ctrl Z takes the last move back.
pub fn key(s: &mut Shell, cargo: Cargo, event: &KeyEvent, tx: &mut Tx) -> bool {
    let down = match event.key {
        Key::Up | Key::Left => false,
        Key::Down | Key::Right => true,
        _ => return takes_back(s, event, tx),
    };
    if !(event.mods.alt && event.mods.shift) {
        return false;
    }
    if let Some(place) = s.browser.workspace().nudge(&cargo, down) {
        let lead = match &cargo {
            Cargo::Tabs(ids) => ids.first().map(|id| format!("tab-{}", id.get())),
            Cargo::Group(id) => Some(format!("group-{}", id.get())),
        };
        s.run(Command::Put(cargo, place), tx);
        lead.into_iter().for_each(|key| tx.scroll_into_view(key));
        tx.animated();
    }
    true
}

pub fn takes_back(s: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    const CTRL: Mods = Mods { cmd: true, ..Mods::NONE };
    let asked = matches!(&event.key, Key::Text(z) if event.mods == CTRL && z.eq_ignore_ascii_case("z"));
    let can = asked && s.undo.is_some();
    if can {
        s.run(Command::Undo, tx);
    }
    can
}

pub fn group(item: El, id: GroupId, t: &Theme) -> El {
    source(item, t, move |_| Cargo::Group(id))
}

fn source(item: El, t: &Theme, what: impl Fn(&Shell) -> Cargo + 'static) -> El {
    let t = *t;
    item.on_drag_payload(move |s: &Shell| Some(DragPayload::new(what(s))))
        .on_payload_drag_start(|s: &mut Shell, load: &DragPayload, tx: &mut Tx| {
            s.carry = Carry { cargo: load.downcast_ref().cloned(), grip: Grip::taken(tx), ..Carry::default() };
        })
        .on_payload_drag_end(|s: &mut Shell, _: PayloadDragOutcome, _: &mut Tx| {
            s.carry = Carry::default();
            // The press that began it took the keyboard from the page.
            s.give_back_caret();
        })
        .drag_preview(move |s: &Shell| preview(s, &t))
}

/// Lies over the whole list and takes what is let go there. It lets ordinary presses through.
pub fn over_list(height: f32) -> El {
    target("carry-list", |_| true, |s, cargo, at| place(s, cargo, at.y)).h(height)
}

/// What is free below the list takes things to its end.
pub fn below_list() -> El {
    let end = |s: &Shell, _: &Cargo, _| Place { workspace: s.here().id(), section: Section::Loose, before: None };
    el().key("below-list").grow(1.0).w_full().child(target("carry-below", |_| true, end).h_full())
}

/// Lies over the pinned tabs, `across` of them to a line. A folded sidebar has them above each other.
pub fn over_tiles(open: bool, across: usize, lines: usize) -> El {
    let aim = move |s: &Shell, at: PointerEvent| {
        let part = |along: f32, size: f32| ((along + TILE_GAP / 2.0) / size).max(0.0);
        let line = part(at.y, TILE_H + TILE_GAP);
        // Past the middle of a tile is behind it.
        let slot = if open {
            line.floor() as usize * across + (part(at.x, (at.w + TILE_GAP) / across as f32) + 0.5) as usize
        } else {
            (line + 0.5) as usize
        };
        let workspace = s.here();
        let before = workspace.tabs().iter().filter(|tab| tab.pinned()).nth(slot).map(Tab::id);
        Place { workspace: workspace.id(), section: Section::Pinned, before }
    };
    target("carry-tiles", |cargo| matches!(cargo, Cargo::Tabs(_)), move |s, _, at| aim(s, at))
        .h(lines as f32 * (TILE_H + TILE_GAP))
}

/// The workspaces side by side while something is carried. Let go over one it goes there, held over it for a while
/// the sidebar shows what is in it.
pub fn workspaces(s: &Shell, t: &Theme) -> Option<El> {
    let all = s.browser.workspaces();
    if !s.carry.under_way() || all.len() < 2 {
        return None;
    }
    let named = s.browser.prefs.sidebar() != SidebarMode::Compact;
    let chips = all.iter().map(|workspace| {
        let id = workspace.id();
        let ink = t.workspace(workspace.accent());
        let shown = s.here().id() == id;
        let lit = !shown && s.carry.place().is_some_and(|aim| aim.workspace == id);
        let dot = row().w(ROW_H).min_w(0.0).center().child(el().size(10.0, 10.0).radius(5.0).fill(ink));
        let chip = row()
            .key(format!("carry-workspace-{}", id.get()))
            .role("group")
            .label(format!("Workspace: {}", workspace.name()))
            .h(ROW_H)
            .min_w(0.0)
            .center_y()
            .radius(RADIUS)
            .child(dot);
        let chip = if lit { chip.fill(ink.alpha(0.18)).border(1.0, ink) } else { chip.fill(t.hover) };
        let end = move |_: &Shell, _: &Cargo, _| Place { workspace: id, section: Section::Loose, before: None };
        let over = target(&format!("carry-to-{}", id.get()), |_| true, end).h_full();
        if !(shown && named) {
            return chip.child(over);
        }
        let name = text(workspace.name()).font(STRONG).color(t.text).grow(1.0).truncate();
        chip.grow(1.0).pr(10.0).child(name).child(over)
    });
    Some(row().key("carry-workspaces").h(ROW_H).gap(4.0).shrink_by(0.0).children(chips))
}

/// What keeps a copy. The tabs stay where they are.
pub fn shelf(s: &Shell, t: &Theme) -> Option<El> {
    if !s.carry.under_way() {
        return None;
    }
    let place = |key: &str, name: &str, icon: Glyph, aim: Aim, can: bool| {
        let lit = s.carry.aim == Some(aim);
        let ink = if lit { t.accent } else { t.muted };
        let (ink, words) = if can { (ink, t.text) } else { (t.disabled, t.disabled) };
        let place = row().key(key).role("group").label(name).grow(1.0).flex_basis(0.0).h(32.0).px(10.0).gap(8.0);
        let place = place.center_y().radius(RADIUS);
        let place = if lit { place.fill(t.accent.alpha(0.14)).border(1.0, t.accent) } else { place.fill(t.hover) };
        place
            .child(glyph(icon, ink))
            .child(text(name).font(LABEL).color(words).shrink().truncate())
            .child(area(&format!("{key}-area"), move |_, _, _| can.then_some(aim)).h_full())
    };
    // Neither private tabs nor Auren's own pages are ever kept.
    let (new, web) = match (&s.carry.cargo, &s.carry.link) {
        (Some(cargo), _) => {
            let web = s.browser.workset_tabs().any(|tab| s.carry.has(tab));
            (!s.browser.as_bookmarks(cargo).is_empty(), web)
        }
        (None, Some(link)) => {
            let web = !private(s, link);
            (web && !s.browser.library.is_bookmarked(&link.url), web)
        }
        (None, None) => (false, false),
    };
    let (name, icon) = if web && !new { ("Bookmarked", Glyph::Bookmarked) } else { ("Bookmark", Glyph::Bookmark) };
    let bookmark = place("carry-bookmark", name, icon, Aim::Bookmark, new);
    let workset = place("carry-workset", "Workset", Glyph::Stack, Aim::Workset, web);
    Some(row().key("carry-shelf").gap(6.0).shrink_by(0.0).child(bookmark).child(workset))
}

/// Compact has no room for these, so there they lie next to the rail.
pub fn beside_rail(s: &Shell, t: &Theme) -> Vec<El> {
    if s.browser.prefs.sidebar() != SidebarMode::Compact {
        return Vec::new();
    }
    let beside = |what: El, key: &str, to: &str| {
        let card = overlay(t).key(key).radius(RADIUS + 4.0).padding(4.0).child(what);
        card.anchored(to, Side::Right, Align::Center, 8.0)
    };
    let shelf = shelf(s, t).map(|shelf| beside(shelf.w(236.0), "carry-beside-foot", "Settings"));
    workspaces(s, t).map(|chips| beside(chips, "carry-beside", "workspace")).into_iter().chain(shelf).collect()
}

/// The place to pin the first tab, where there is no pinned one to put it beside.
pub fn pin(s: &Shell, open: bool, t: &Theme) -> Option<El> {
    let tabs = matches!(s.carry.cargo, Some(Cargo::Tabs(_)));
    if !tabs && s.carry.link.is_none() {
        return None;
    }
    let end = |s: &Shell, _: &Cargo, _| Place { workspace: s.here().id(), section: Section::Pinned, before: None };
    let lit = s.carry.place().is_some_and(|aim| aim.section == Section::Pinned);
    let place = row().key("carry-pin").w_full().h(ROW_H).px(10.0).gap(10.0).center_y().radius(RADIUS).shrink_by(0.0);
    let place =
        if lit { place.fill(t.accent.alpha(0.14)).border(1.0, t.accent) } else { place.border(1.0, t.hairline) };
    let place = place.child(glyph(Glyph::Pin, if lit { t.accent } else { t.muted }));
    let place = place.children(open.then(|| text("Pin").font(LABEL).color(t.text)));
    Some(place.child(target("carry-tiles", |cargo| matches!(cargo, Cargo::Tabs(_)), end).h_full()))
}

/// The workspace the sidebar shows: the one in use, or another that something is carried to.
fn here<'a>(b: &'a Browser, carry: &Carry) -> &'a Workspace {
    let visits = |w: &&Workspace| carry.visits == Some(w.id());
    b.workspaces().iter().find(visits).unwrap_or(b.workspace())
}

impl Shell {
    pub(crate) fn here(&self) -> &Workspace {
        here(&self.browser, &self.carry)
    }

    fn take_aim(&mut self, aim: Option<Aim>, tx: &mut Tx) {
        let here = here(&self.browser, &self.carry);
        self.carry.take_aim(aim, here, tx);
    }
}

/// Takes things to a place in a list.
fn target(key: &str, takes: fn(&Cargo) -> bool, to: impl Fn(&Shell, &Cargo, PointerEvent) -> Place + 'static) -> El {
    area(key, move |s, cargo, at| takes(cargo).then(|| Aim::Put(to(s, cargo, at))))
}

/// A part of the window that does something with what is let go over it. It lies over what is there and lets
/// ordinary presses through.
fn area(key: &str, aim: impl Fn(&Shell, &Cargo, PointerEvent) -> Option<Aim> + 'static) -> El {
    let aim = Rc::new(aim);
    let (to, passing, link) = (Rc::clone(&aim), Rc::clone(&aim), Rc::clone(&aim));
    el().key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .accepts_payload(|_: &Shell, load: &DragPayload| load.downcast_ref::<Cargo>().is_some())
        .on_payload_hover(move |s: &mut Shell, hover: &PayloadHover, tx: &mut Tx| {
            s.carry.grip.follow(hover);
            let aim = hover.downcast_ref().zip(hover.point()).and_then(|(cargo, at)| aim(s, cargo, at));
            if s.carry.aim == aim { tx.live_only() } else { s.take_aim(aim, tx) }
        })
        .on_payload_drop_as(move |s: &mut Shell, cargo: &Cargo, at: PointerEvent, tx: &mut Tx| {
            if let Some(spot) = s.carry.grip.asks(s) {
                let menu = match cargo {
                    Cargo::Tabs(ids) => ids.first().map(|id| MenuKind::Tab(*id)),
                    Cargo::Group(id) => Some(MenuKind::Group(*id)),
                };
                menu.into_iter().for_each(|menu| s.open_menu(menu, spot, tx));
                return;
            }
            if let Some(command) = to(s, cargo, at).and_then(|aim| command(s, cargo, aim)) {
                s.run(command, tx);
                tx.animated();
            }
        })
        .on_drop_move(move |s: &mut Shell, at: PointerEvent, tx: &mut Tx| {
            let aim = s.carry.link.as_ref().and_then(|_| passing(s, &OUTSIDE, at));
            if s.carry.aim == aim { tx.live_only() } else { s.take_aim(aim, tx) }
        })
        .on_drop_hover(|s: &mut Shell, over, tx: &mut Tx| {
            if !over {
                s.take_aim(None, tx);
            }
        })
        .on_drop_text(move |s: &mut Shell, _: &str, tx: &mut Tx| {
            // What counts is the address the engine has read and approved, not what the text says.
            let aim = tx.drop_point().and_then(|at| link(s, &OUTSIDE, at));
            if let Some(command) = aim.and_then(|aim| link_command(s, aim)) {
                s.run(command, tx);
                tx.animated();
            }
            s.carry = Carry::default();
        })
}

/// Whether a link comes from a private page, which is then opened in private and never kept.
fn private(s: &Shell, link: &CarriedLink) -> bool {
    link.from.is_some_and(|id| s.browser.tab(id).is_none_or(Tab::private))
}

/// The one action that does it with a link.
fn link_command(s: &Shell, aim: Aim) -> Option<Command> {
    let link = s.carry.link.as_ref()?;
    let (url, private) = (link.url.clone(), private(s, link));
    match aim {
        Aim::Put(place) => Some(Command::OpenAt(url, place, private)),
        Aim::Bookmark if !private => Some(Command::BookmarkLink(url)),
        Aim::Workset if !private => Some(Command::KeepLink(url)),
        _ => None,
    }
}

/// The one action that does it.
fn command(s: &Shell, cargo: &Cargo, aim: Aim) -> Option<Command> {
    Some(match (aim, cargo) {
        (Aim::Put(place), _) if s.carry.visits.is_some() && place.workspace == s.here().id() => {
            Command::PutAndGo(cargo.clone(), place)
        }
        (Aim::Put(place), _) => Command::Put(cargo.clone(), place),
        (Aim::Beside { left }, Cargo::Tabs(ids)) => Command::SplitAt(*ids.first()?, left),
        (Aim::Beside { .. }, Cargo::Group(_)) => return None,
        (Aim::Bookmark, _) => Command::Bookmark(cargo.clone()),
        (Aim::Workset, _) => Command::KeepTabs(cargo.clone()),
    })
}

/// Lies over the page in view, which a tab can be opened beside. `middle` is where two of them meet.
pub fn over_page(s: &Shell, width: f32, middle: Option<f32>, t: &Theme) -> Option<El> {
    let Some(Cargo::Tabs(ids)) = &s.carry.cargo else { return None };
    let &[id] = &ids[..] else { return None };
    let workspace = s.browser.workspace();
    let active = workspace.active();
    let (left, right) = workspace.split().map_or((active, active), |split| (split.left, split.right));
    // The hidden sidebar lies over the page while something is carried from it.
    let from = if s.sleek() { s.browser.prefs.sidebar_width + 2.0 * INSET } else { 0.0 };
    let over = area("carry-page", move |_, _, at| {
        let near = (at.w - from) / 3.0;
        let side = match middle {
            _ if at.x < from => None,
            Some(middle) => Some(at.x < middle),
            None if at.x < from + near => Some(true),
            None => (at.x > at.w - near).then_some(false),
        };
        side.filter(|side| id != if *side { left } else { right }).map(|left| Aim::Beside { left })
    });
    let soft = |left: bool| {
        let middle = middle.unwrap_or(width / 2.0);
        let (x, w) = if left { (0.0, middle) } else { (middle, width - middle) };
        let pane = el().w_full().h_full().radius(RADIUS + 2.0).fill(t.accent.alpha(0.16)).border(1.5, t.accent);
        let pane = el().key(if left { "beside-left" } else { "beside-right" }).padding(8.0).child(pane).inert();
        pane.absolute(x, 0.0).w(w).h_full().transition(Transition::opacity())
    };
    let shown = match s.carry.aim {
        Some(Aim::Beside { left }) => Some(soft(left)),
        _ => None,
    };
    Some(el().key("carry-over-page").absolute(0.0, 0.0).w_full().h_full().children(shown).child(over.h_full()))
}

/// The place `y` down the list.
fn place(s: &Shell, cargo: &Cargo, y: f32) -> Place {
    let workspace = s.here();
    let rows = s.carry.rows(workspace);
    let tops = sidebar::tops(s, &rows);
    let row = tops.iter().skip(1).take_while(|top| y >= **top).count();
    let down = y - tops[row.min(tops.len() - 1)];
    // The pane of a group reaches a little below its last row.
    let part = if down > ROW_H + FOOT { 2.0 } else { (down / ROW_H).clamp(0.0, 1.0) };
    workspace.landing(&rows, cargo, row, part)
}

/// The line where it would go, drawn in the list.
pub fn line(s: &Shell, rows: &[Row], tops: &[f32], t: &Theme) -> Option<El> {
    let workspace = s.here();
    let aim = s.carry.place().filter(|aim| aim.workspace == workspace.id())?;
    if workspace.groups().iter().any(|group| s.carry.enters(group)) {
        return None;
    }
    let (y, inset) = line_at(workspace, rows, tops, aim)?;
    // The list ends with its last row and shows nothing below that.
    let y = y.min(tops[rows.len()] - ROW_GAP - 1.0).max(1.0);
    let line = el().key("carry-mark").w_full().h(2.0).radius(1.0).fill(t.accent);
    let above = el().key("above").w_full().animated_height(y - 1.0, SELECT).shrink_by(0.0);
    let track = rune::col().key("carry-line").absolute(0.0, 0.0).w_full().px(inset);
    Some(track.child(above).child(line).inert())
}

/// The same between two pinned tabs, upright where they stand side by side.
pub fn tile_line(s: &Shell, open: bool, across: usize, width: f32, t: &Theme) -> Option<El> {
    let aim = s.carry.place().filter(|aim| aim.section == Section::Pinned)?;
    let pinned: Vec<TabId> = s.here().tabs().iter().filter(|tab| tab.pinned()).map(Tab::id).collect();
    let slot = aim.before.and_then(|id| pinned.iter().position(|other| *other == id)).unwrap_or(pinned.len());
    let line = el().key("carry-line").radius(1.0).fill(t.accent).inert();
    if !open {
        let y = (slot as f32 * (TILE_H + TILE_GAP) - TILE_GAP / 2.0 - 1.0).max(0.0);
        return Some(line.absolute(2.0, y).w_full().pr(4.0).h(2.0));
    }
    // Behind the last of a line rather than in front of the next.
    let (down, along) = if slot > 0 && slot.is_multiple_of(across) && slot == pinned.len() {
        (slot / across - 1, across)
    } else {
        (slot / across, slot % across)
    };
    let x = along as f32 * (width + TILE_GAP) / across as f32 - TILE_GAP / 2.0 - 1.0;
    let y = down as f32 * (TILE_H + TILE_GAP) + 6.0;
    Some(line.absolute(x.clamp(0.0, width - 2.0), y).w(2.0).h(TILE_H - 12.0))
}

/// How far down the list that line is, and how far in from its edges.
fn line_at(workspace: &Workspace, rows: &[Row], tops: &[f32], aim: Place) -> Option<(f32, f32)> {
    let of = |row: &Row| match row {
        Row::Group(group) => Some(group.id()),
        Row::Tab(tab) => tab.group(),
    };
    let row = aim.before.and_then(|id| rows.iter().position(|row| matches!(row, Row::Tab(tab) if tab.id() == id)));
    match aim.section {
        Section::Pinned => None,
        Section::Group(id) => {
            let last = rows.iter().rposition(|row| of(row) == Some(id))?;
            let y = row.map_or(tops[last] + ROW_H + ROW_GAP / 2.0, |row| tops[row] - ROW_GAP / 2.0);
            Some((y, INDENT + 4.0))
        }
        Section::Loose => {
            // In front of a tab in a group is in front of the group.
            let group = aim.before.and_then(|id| workspace.tabs().iter().find(|tab| tab.id() == id)?.group());
            let head = group.and_then(|id| rows.iter().position(|row| of(row) == Some(id)));
            let row = head.or(row).unwrap_or(rows.len());
            let gap = if row > 0 && of(&rows[row - 1]).is_some() { ROW_GAP + sidebar::APART } else { ROW_GAP };
            Some(((tops[row] - gap / 2.0).max(1.0), 2.0))
        }
    }
}

/// What follows the pointer. It hangs below it, clear of the line.
fn preview(s: &Shell, t: &Theme) -> El {
    let Some(cargo) = &s.carry.cargo else { return el() };
    let (icon, name, count) = match cargo {
        Cargo::Group(id) => {
            let Some(group) = s.browser.workspaces().iter().find_map(|w| w.group(*id)) else { return el() };
            let ink = t.workspace(group.accent());
            let count = s.browser.workspaces().iter().map(|w| w.members(*id).count()).sum();
            (glyph(Glyph::Folder, ink), group.name().to_owned(), count)
        }
        Cargo::Tabs(ids) => {
            let Some(tab) = ids.first().and_then(|id| s.browser.tab(*id)) else { return el() };
            (site_icon(tab, s, true, t), tab.title().to_owned(), ids.len())
        }
    };
    let what = s.carry.aim.map(|aim| verb(s, aim));
    let card = card(icon, name, count, what, t);
    let left = matches!(s.carry.aim, Some(Aim::Beside { left: false }));
    hang(card, s.carry.grip.at, left, matches!(s.carry.aim, Some(Aim::Bookmark | Aim::Workset)))
}

/// Hangs a card below the pointer and to its right. Where the window ends there it goes to the left, or above.
pub fn hang(card: El, [x, y]: [f32; 2], left: bool, above: bool) -> El {
    const WIDEST: f32 = 280.0;
    if !(left || above) {
        return row().pl(x + 14.0).pt(y + 12.0).child(card);
    }
    let place = row().w(WIDEST);
    let (place, along) = if left { (place.justify_end(), x - 14.0 - WIDEST) } else { (place, x + 14.0) };
    let down = if above { y - 46.0 } else { y + 12.0 };
    el().size(x + 1.0, y + 1.0).child(place.absolute(along, down).child(card))
}

/// What is carried, how many of them, and what letting go would do.
pub fn card(icon: El, name: String, count: usize, what: Option<String>, t: &Theme) -> El {
    let badge = (count > 1).then(|| {
        let number = text(count.to_string()).font(SMALL).color(t.stage);
        row().h(18.0).min_w(18.0).px(5.0).center().radius(9.0).fill(t.accent).shrink_by(0.0).child(number)
    });
    let what = what.map(|what| text(what).font(SMALL).color(t.accent).max_w(140.0).truncate());
    let card = row()
        .role("status")
        .h(32.0)
        .max_w(260.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(icon)
        .child(text(name).font(if count > 1 { STRONG } else { LABEL }).color(t.text).shrink().min_w(0.0).truncate())
        .children(badge)
        .children(what);
    overlay(t).key("carry-card").radius(10.0).child(card)
}

/// What letting go would do, in a word or two.
fn verb(s: &Shell, aim: Aim) -> String {
    let here = s.browser.workspace();
    let place = match aim {
        Aim::Put(place) => place,
        Aim::Bookmark | Aim::Workset => return "Save copy".to_owned(),
        Aim::Beside { .. } => {
            let there = |id: &TabId| here.split().is_some_and(|split| split.contains(*id));
            let swaps = matches!(&s.carry.cargo, Some(Cargo::Tabs(ids)) if ids.iter().any(there));
            return if swaps { "Change sides" } else { "Open beside" }.to_owned();
        }
    };
    let verb = if place.section == Section::Pinned { "Pin" } else { "Move" };
    match s.browser.workspaces().iter().find(|w| w.id() == place.workspace && w.id() != here.id()) {
        Some(to) if place.section == Section::Pinned => format!("{verb} in {}", to.name()),
        Some(to) => format!("{verb} to {}", to.name()),
        None => verb.to_owned(),
    }
}
