//! Demo tour: a pure state machine for the four guided steps and a simulated
//! batch timeline. Nothing here touches the UI, the disk or any process.

use std::time::Duration;

/// One step of the guided tour, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourStep {
    DropZone,
    Format,
    Destination,
    Menu,
}

/// Every tour step, in the order the user sees them.
pub const STEPS: [TourStep; 4] = [
    TourStep::DropZone,
    TourStep::Format,
    TourStep::Destination,
    TourStep::Menu,
];

/// A user action on the tour callout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourEvent {
    Next,
    Back,
    Skip,
}

/// What the caller must do after a [`TourEvent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourOutcome {
    /// The tour stays open (possibly on another step).
    Continue,
    /// The tour is over (finished or skipped): close it and mark it as seen.
    Finished,
}

/// Position of the user inside the tour.
#[derive(Clone, Debug, Default)]
pub struct Tour {
    /// Index into [`STEPS`]; always `< STEPS.len()`.
    index: usize,
}

impl Tour {
    /// The step currently shown.
    pub fn step(&self) -> TourStep {
        STEPS[self.index]
    }

    /// The current step as `(1-based position, total steps)`, e.g. `(2, 4)`.
    pub fn position(&self) -> (usize, usize) {
        (self.index + 1, STEPS.len())
    }

    /// Applies a user action. `Next` on the last step and `Skip` anywhere
    /// finish the tour; `Back` on the first step does nothing.
    pub fn handle(&mut self, event: TourEvent) -> TourOutcome {
        match event {
            TourEvent::Next if self.index + 1 < STEPS.len() => {
                self.index += 1;
                TourOutcome::Continue
            }
            TourEvent::Next | TourEvent::Skip => TourOutcome::Finished,
            TourEvent::Back => {
                self.index = self.index.saturating_sub(1);
                TourOutcome::Continue
            }
        }
    }
}

/// State of one row of the simulated batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimState {
    Waiting,
    Converting,
    Done,
}

/// File names shown in the simulated batch.
pub const SIM_FILES: [&str; 3] = ["report.pdf", "invoice.pdf", "scan.pdf"];

/// Length of one simulation cycle; the timeline restarts after it.
pub const SIM_CYCLE: Duration = Duration::from_millis(5000);

/// Per-file `(start, end)` of the Converting phase, in milliseconds within a
/// cycle (parallelism 2: the third file waits for the first slot to free up).
const SIM_TIMELINE_MS: [(u128, u128); 3] = [(0, 1500), (0, 2500), (1500, 3500)];

/// States of the three simulated rows `elapsed` after the simulation started.
pub fn simulated_states(elapsed: Duration) -> [SimState; 3] {
    let in_cycle = elapsed.as_millis() % SIM_CYCLE.as_millis();
    SIM_TIMELINE_MS.map(|(start, end)| {
        if in_cycle < start {
            SimState::Waiting
        } else if in_cycle < end {
            SimState::Converting
        } else {
            SimState::Done
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_forward_and_finishes() {
        let mut t = Tour::default();
        for _ in 0..3 {
            assert_eq!(t.handle(TourEvent::Next), TourOutcome::Continue);
        }
        assert_eq!(t.step(), TourStep::Menu);
        assert_eq!(t.handle(TourEvent::Next), TourOutcome::Finished);
    }

    #[test]
    fn back_stops_at_first_step() {
        let mut t = Tour::default();
        assert_eq!(t.handle(TourEvent::Back), TourOutcome::Continue);
        assert_eq!(t.position(), (1, 4));
    }

    #[test]
    fn skip_finishes_anywhere() {
        let mut t = Tour::default();
        assert_eq!(t.handle(TourEvent::Skip), TourOutcome::Finished);
    }

    #[test]
    fn simulation_timeline() {
        use SimState::*;
        let at = |ms| simulated_states(Duration::from_millis(ms));
        assert_eq!(at(0), [Converting, Converting, Waiting]);
        assert_eq!(at(2000), [Done, Converting, Converting]);
        assert_eq!(at(4000), [Done, Done, Done]);
        assert_eq!(at(5000), at(0));
    }

    #[test]
    fn starts_on_the_drop_zone_at_one_of_four() {
        let t = Tour::default();
        assert_eq!(t.step(), TourStep::DropZone);
        assert_eq!(t.position(), (1, 4));
    }

    #[test]
    fn steps_follow_the_spec_order() {
        let mut t = Tour::default();
        let mut seen = vec![t.step()];
        for _ in 0..3 {
            t.handle(TourEvent::Next);
            seen.push(t.step());
        }
        assert_eq!(seen, STEPS);
        assert_eq!(t.position(), (4, 4));
    }

    #[test]
    fn back_moves_to_the_previous_step() {
        let mut t = Tour::default();
        t.handle(TourEvent::Next);
        t.handle(TourEvent::Next);
        assert_eq!(t.step(), TourStep::Destination);
        assert_eq!(t.handle(TourEvent::Back), TourOutcome::Continue);
        assert_eq!(t.step(), TourStep::Format);
        assert_eq!(t.position(), (2, 4));
    }

    #[test]
    fn skip_finishes_from_the_last_step() {
        let mut t = Tour::default();
        for _ in 0..3 {
            t.handle(TourEvent::Next);
        }
        assert_eq!(t.handle(TourEvent::Skip), TourOutcome::Finished);
    }

    #[test]
    fn simulation_phase_boundaries() {
        use SimState::*;
        let at = |ms| simulated_states(Duration::from_millis(ms));
        assert_eq!(at(1499), [Converting, Converting, Waiting]);
        assert_eq!(at(1500), [Done, Converting, Converting]);
        assert_eq!(at(2499), [Done, Converting, Converting]);
        assert_eq!(at(2500), [Done, Done, Converting]);
        assert_eq!(at(3499), [Done, Done, Converting]);
        assert_eq!(at(3500), [Done, Done, Done]);
        assert_eq!(at(4999), [Done, Done, Done]);
    }

    #[test]
    fn simulated_batch_shows_three_named_pdfs() {
        assert_eq!(SIM_FILES, ["report.pdf", "invoice.pdf", "scan.pdf"]);
    }

    #[test]
    fn simulation_repeats_every_cycle() {
        let at = |ms| simulated_states(Duration::from_millis(ms));
        for cycle in 1..4 {
            for ms in [0, 1200, 2000, 3000, 4999] {
                assert_eq!(at(cycle * 5000 + ms), at(ms));
            }
        }
    }
}
