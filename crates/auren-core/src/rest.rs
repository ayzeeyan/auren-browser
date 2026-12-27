//! When a page that is out of sight should pause, and when its memory should be given back.

use crate::Memory;

/// How a hidden page stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Idle {
    /// Seconds out of sight.
    pub hidden: f64,
    /// Whether it is paused, with nothing typed in it.
    pub paused: bool,
    /// In a workspace that is not on screen.
    pub elsewhere: bool,
    /// How often it was unloaded lately only to be wanted again soon.
    pub comebacks: u32,
    /// Power is being saved, so work out of sight stops sooner.
    pub saving: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rest {
    Pause,
    Unload,
    /// Nothing yet; look again in so many seconds.
    Wait(f64),
    Never,
}

/// A page out of sight for less than this is left alone even when memory is short.
const SETTLED: f64 = 60.0;

impl Memory {
    /// What is due for a hidden page while there is memory enough.
    pub fn rest(self, idle: Idle) -> Rest {
        let after = if idle.paused {
            self.unload_after()
        } else if idle.saving {
            Some(self.pause_after().unwrap_or(SETTLED).min(SETTLED))
        } else {
            self.pause_after()
        };
        let Some(mut after) = after else { return Rest::Never };
        if idle.paused {
            if idle.elsewhere {
                after /= 2.0;
            }
            // One that keeps coming back costs more to load again than it saves.
            after *= f64::from(1_u32 << idle.comebacks.min(3));
        }
        match after - idle.hidden {
            left if left > 0.0 => Rest::Wait(left),
            _ if idle.paused => Rest::Unload,
            _ => Rest::Pause,
        }
    }

    /// The share of the computer's memory that has to be free. With less, pages rest early.
    pub fn reserve(self) -> f64 {
        match self {
            Self::Performance => 0.06,
            Self::Balanced => 0.12,
            Self::Saver => 0.20,
        }
    }

    /// Which of these pages gives way next when memory is short: the one unseen the longest, and one
    /// at a time, because the next look may find enough.
    pub fn give_way(pages: &[Idle]) -> Option<usize> {
        let ready = pages.iter().enumerate().filter(|(_, idle)| idle.hidden >= SETTLED);
        // Paused ones first: they can go now.
        ready.max_by(|(_, a), (_, b)| (a.paused, a.hidden).partial_cmp(&(b.paused, b.hidden)).unwrap()).map(|(i, _)| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIDDEN: Idle = Idle { hidden: 0.0, paused: false, elsewhere: false, comebacks: 0, saving: false };

    #[test]
    fn pages_pause_then_unload() {
        assert_eq!(Memory::Balanced.rest(HIDDEN), Rest::Wait(600.0));
        assert_eq!(Memory::Balanced.rest(Idle { hidden: 600.0, ..HIDDEN }), Rest::Pause);
        assert_eq!(Memory::Balanced.rest(Idle { hidden: 600.0, paused: true, ..HIDDEN }), Rest::Wait(6600.0));
        assert_eq!(Memory::Balanced.rest(Idle { hidden: 7200.0, paused: true, ..HIDDEN }), Rest::Unload);
        assert_eq!(Memory::Performance.rest(Idle { hidden: 1e6, ..HIDDEN }), Rest::Never);
    }

    #[test]
    fn other_workspaces_unload_sooner_and_returning_pages_later() {
        let paused = Idle { hidden: 500.0, paused: true, ..HIDDEN };
        assert_eq!(Memory::Saver.rest(paused), Rest::Wait(400.0));
        assert_eq!(Memory::Saver.rest(Idle { elsewhere: true, ..paused }), Rest::Unload);
        assert_eq!(Memory::Saver.rest(Idle { comebacks: 1, ..paused }), Rest::Wait(1300.0));
        assert_eq!(Memory::Saver.rest(Idle { comebacks: 40, ..paused }), Rest::Wait(6700.0));
    }

    #[test]
    fn saving_power_pauses_within_a_minute_and_unloads_no_sooner() {
        let saving = Idle { hidden: 60.0, saving: true, ..HIDDEN };
        for memory in Memory::ALL {
            assert_eq!(memory.rest(saving), Rest::Pause, "{memory:?}");
            let paused = Idle { hidden: 800.0, paused: true, ..HIDDEN };
            assert_eq!(memory.rest(Idle { saving: true, ..paused }), memory.rest(paused));
        }
    }

    #[test]
    fn the_longest_unseen_paused_page_gives_way_first() {
        let running = Idle { hidden: 900.0, ..HIDDEN };
        let paused = |hidden| Idle { hidden, paused: true, ..HIDDEN };
        assert_eq!(Memory::give_way(&[running, paused(100.0), paused(300.0)]), Some(2));
        assert_eq!(Memory::give_way(&[running, paused(20.0)]), Some(0));
        assert_eq!(Memory::give_way(&[paused(20.0)]), None);
    }
}
