//! When a hidden sidebar comes out over the page, and when it goes away again.
//!
//! The machine is told what is so ([`Signals`]) and what time it is, and asks for nothing else. It
//! keeps no copy of either, so it cannot disagree with the window about who has the pointer.

/// What is true of the window at this moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// The pointer rests on the window's left edge.
    pub edge: bool,
    /// The pointer is on the sidebar, or in the gap between it and the edge.
    pub panel: bool,
    /// Something the sidebar owns is in use: a menu, a field, a drag.
    pub held: bool,
    /// The edge does nothing for now: a dialog is open, or a page has the whole screen.
    pub blocked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Hidden,
    /// The pointer has reached the edge and has to stay until this time.
    Pending(f64),
    /// Coming out, and there at this time.
    Opening(f64),
    Open,
    /// The pointer has left, and may come back until this time.
    Leaving(f64),
    /// Going, and gone at this time.
    Closing(f64),
}

/// A sidebar that is out of sight until it is asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reveal {
    phase: Phase,
    /// Asked for by a key or a button, so it stays without the pointer.
    called: bool,
    /// The pointer has been on it since it was called.
    visited: bool,
    /// Sent away with the pointer still there, which must not bring it straight back.
    spent: bool,
}

impl Reveal {
    /// Seconds it takes to come out and to go.
    pub const IN: f64 = 0.22;
    pub const OUT: f64 = 0.165;
    /// Seconds it is drawn for before it comes out when called: a frame.
    pub const MOUNT: f64 = 0.016;
    /// Seconds the pointer may be off it before it goes.
    pub const GRACE: f64 = 0.28;

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether it is out, or on its way out into the window.
    pub fn shown(&self) -> bool {
        matches!(self.phase, Phase::Opening(_) | Phase::Open | Phase::Leaving(_))
    }

    /// Whether it exists at all. While it is pending it waits just outside the window.
    pub fn mounted(&self) -> bool {
        self.phase != Phase::Hidden
    }

    /// When to call [`Reveal::step`] next, if nothing happens before.
    pub fn due(&self) -> Option<f64> {
        match self.phase {
            Phase::Pending(at) | Phase::Opening(at) | Phase::Leaving(at) | Phase::Closing(at) => Some(at),
            Phase::Hidden | Phase::Open => None,
        }
    }

    /// Brings it out without the pointer. It then stays until dismissed, or until the pointer has
    /// been on it and left.
    pub fn call(&mut self, now: f64) {
        (self.called, self.visited, self.spent) = (true, false, false);
        match self.phase {
            // It is drawn just outside the window first, so that it has somewhere to come from.
            Phase::Hidden | Phase::Pending(_) => self.phase = Phase::Pending(now + Self::MOUNT),
            Phase::Closing(_) => self.phase = Phase::Opening(now + Self::IN),
            Phase::Leaving(_) => self.phase = Phase::Open,
            Phase::Opening(_) | Phase::Open => {}
        }
    }

    /// Lets go of a sidebar that was beside the page: it is out, and goes as if just left.
    pub fn release(&mut self) {
        *self = Self { phase: Phase::Open, spent: true, ..Self::default() };
    }

    /// Sends it away at once. A pointer that stays where it is does not bring it back.
    pub fn dismiss(&mut self, now: f64) {
        (self.called, self.spent) = (false, true);
        match self.phase {
            Phase::Pending(_) => self.phase = Phase::Hidden,
            Phase::Opening(_) | Phase::Open | Phase::Leaving(_) => self.phase = Phase::Closing(now + Self::OUT),
            Phase::Hidden | Phase::Closing(_) => {}
        }
    }

    /// Moves on to what `signals` and the time call for. `dwell` is how long the pointer has to
    /// rest at the edge. Returns whether the phase changed.
    pub fn step(&mut self, now: f64, signals: Signals, dwell: f64) -> bool {
        self.step_with(now, signals, dwell, Self::GRACE)
    }

    /// The same, with `grace` seconds for the pointer to come back in.
    pub fn step_with(&mut self, now: f64, signals: Signals, dwell: f64, grace: f64) -> bool {
        let before = self.phase;
        let over = signals.edge || signals.panel;
        if !over {
            self.spent = false;
        }
        if self.called && self.shown() {
            if signals.panel {
                self.visited = true;
            } else if self.visited && !signals.held {
                self.called = false;
            }
        }
        let wanted = self.called || (!self.spent && (over || signals.held));
        self.phase = match self.phase {
            Phase::Hidden if signals.edge && !signals.blocked && !self.spent => Phase::Pending(now + dwell),
            Phase::Pending(_) if !self.called && (!signals.edge || signals.blocked) => Phase::Hidden,
            Phase::Pending(at) if now >= at => Phase::Opening(now + Self::IN),
            Phase::Opening(_) | Phase::Open if !wanted => Phase::Leaving(now + grace),
            Phase::Opening(at) if now >= at => Phase::Open,
            Phase::Leaving(_) if wanted => Phase::Open,
            Phase::Leaving(at) if now >= at => Phase::Closing(now + Self::OUT),
            Phase::Closing(_) if wanted && !signals.blocked => Phase::Opening(now + Self::IN),
            Phase::Closing(at) if now >= at => Phase::Hidden,
            same => same,
        };
        self.phase != before
    }
}
