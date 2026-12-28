//! Which rows of the sidebar's list are built.
//!
//! A row out of sight costs as much layout as one in sight. So only those in view and some around them are built, and
//! empty room stands for the others. Rune's own long lists would do the same, but there rows no longer glide to
//! their place when a tab is closed.

use std::ops::Range;

use auren_core::{Row, WorkspaceId};
use rune::ScrollPos;

use crate::closing::Line;
use crate::theme::ROW_GAP;
use crate::{Named, Shell};

/// Rows come and go this many at a time, so most of scrolling builds nothing.
const STEP: usize = 8;
/// So many times that are ready on either side, about a view's height. Rune tells of scrolling a frame late, so only a
/// scroll bar that is dragged further than this in one frame shows empty room for the next.
const READY: usize = 2;

/// The part of the list that shows.
#[derive(Debug, Default)]
pub struct Sight {
    list: Option<WorkspaceId>,
    top: f32,
    height: f32,
    /// The row with the keyboard, which would lose it if it were gone.
    pub focus: Option<Line>,
}

impl Sight {
    /// More than a window shows, until the list has told its height.
    const UNKNOWN: f32 = 1600.0;

    fn span(&self, list: WorkspaceId, tops: &[f32]) -> Range<usize> {
        let (top, height) = if self.list == Some(list) { (self.top, self.height) } else { (0.0, Self::UNKNOWN) };
        let first = tops.partition_point(|row| *row <= top).saturating_sub(1);
        let end = tops.partition_point(|row| *row < top + height);
        (first / STEP).saturating_sub(READY) * STEP..(end.div_ceil(STEP) + READY) * STEP
    }

    /// Follows the list as it scrolls. Returns whether other rows are to be built.
    pub fn follow(&mut self, list: WorkspaceId, at: &ScrollPos, tops: &[f32]) -> bool {
        let before = self.span(list, tops);
        (self.list, self.top, self.height) = (Some(list), at.offset[1], at.viewport[1]);
        self.span(list, tops) != before
    }
}

/// The rows to build, each with the room to leave above it, and at last the room below them all.
pub fn rows<'a>(s: &Shell, rows: &[Row<'a>], tops: &[f32]) -> (Vec<(usize, Row<'a>, f32)>, f32) {
    let workspace = s.here();
    let span = s.sight.span(workspace.id(), tops);
    let renamed = s.rename.as_ref().map(|(what, _)| *what);
    let needed = |row: &Row| {
        let used = match row {
            Row::Tab(tab) => tab.id() == workspace.active() || s.carry.has_tab(tab),
            Row::Group(group) => s.carry.has_group(group.id()) || renamed == Some(Named::Group(group.id())),
        };
        used || s.sight.focus == Some(Line::of(row))
    };
    let mut next = 0;
    // Between two rows that are built there is one gap more than between a row and the room beside it.
    let room = |from: usize, to: usize| {
        let start = if from == 0 { 0.0 } else { tops[from] };
        if from < to { tops[to] - start - ROW_GAP } else { 0.0 }
    };
    let mut built = Vec::new();
    for (i, row) in rows.iter().enumerate().filter(|(i, row)| span.contains(i) || needed(row)) {
        built.push((i, *row, room(next, i)));
        next = i + 1;
    }
    (built, room(next, rows.len()))
}
