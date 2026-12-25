//! Whether the commits of a settle phase continue a motion or make a jump (`docs/spec` part V §15 S3): a reaction that
//! commits at every time point changes its carrier by about as much each time, and the step that reads it is an ordinary one; a
//! commit that sets a value apart from the ones before it is a jump, and the integrator restarts.

use std::collections::HashMap;

use crate::net::DigitalNetId;
use crate::tick::DigitalTick;

/// What the commits of a settle phase will change of one net the analog side reads.
pub(crate) struct SettledChange {
    /// The net.
    pub(crate) net: DigitalNetId,
    /// How much its value changes (`ChangeMeasures::change`); `None` when that is not finite.
    pub(crate) size: Option<f64>,
}

/// What the last settle phase of a transient changed of the nets the analog side reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SettleMotion {
    /// The instant of the last settle phase, and the ticks to it from the one before.
    last: Option<(DigitalTick, i64)>,
    /// How much that phase changed each net it changed.
    changes: HashMap<DigitalNetId, f64>,
    /// The commits held continue a motion.
    continues: bool,
}

impl SettleMotion {
    /// A change is a jump when it is more than this many times the one before it: the inverse of the fraction the
    /// step that reads a jump is cut to, so the change a cut step leaves is no jump.
    const JUMP_RATIO: f64 = 10.0;

    /// Whether the held commits continue a motion.
    pub(crate) fn continues(&self) -> bool {
        self.continues
    }

    /// The held commits landed or were dropped: none is left to say it of.
    pub(crate) fn end_commits(&mut self) {
        self.continues = false;
    }

    /// Forgets what the phase before changed, at the settle phase of an equilibrium at `at`: time did not pass between the
    /// two, so no change there is a motion.
    pub(crate) fn restart(&mut self, at: DigitalTick) {
        *self = SettleMotion { last: Some((at, 0)), ..SettleMotion::default() };
    }

    /// Records the settle phase of the transient's time point `at`, whose commits will make `changes`, and with it whether they
    /// continue a motion: none is more than `JUMP_RATIO` times the change the
    /// settle phase before made to its net, stretched to the ticks of this step when it took fewer.
    pub(crate) fn record(&mut self, at: DigitalTick, changes: Vec<SettledChange>) {
        let (span, before) = self.last.map_or((0, 0), |(last, before)| (at.0 - last.0, before));
        let stretch = (span as f64 / before.max(1) as f64).max(1.0);
        let moves = |change: &SettledChange| {
            let past = self.changes.get(&change.net).copied().unwrap_or(0.0);
            change.size.is_some_and(|size| size <= Self::JUMP_RATIO * past * stretch)
        };
        self.continues = !changes.is_empty() && changes.iter().all(moves);
        self.last = Some((at, span));
        self.changes = changes.into_iter().filter_map(|change| Some((change.net, change.size?))).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::{SettleMotion, SettledChange};
    use crate::net::DigitalNetId;
    use crate::tick::DigitalTick;

    /// The settle phases of a transient that change one net, each a span and a size.
    struct Phases;

    impl Phases {
        /// Whether each phase continues a motion, the first `span` ticks after an equilibrium at tick 0. A size of 0 commits nothing.
        fn verdicts(phases: &[(i64, f64)]) -> Vec<bool> {
            let mut motion = SettleMotion::default();
            motion.restart(DigitalTick(0));
            let mut at = 0;
            let mut verdicts = Vec::new();
            for &(span, size) in phases {
                at += span;
                let change = (size != 0.0).then(|| SettledChange { net: DigitalNetId(3), size: Some(size) });
                motion.record(DigitalTick(at), change.into_iter().collect());
                verdicts.push(motion.continues());
            }
            verdicts
        }
    }

    #[test]
    fn a_sample_of_a_moving_quantity_jumps_once_and_then_continues() {
        // the first change follows none, so it is a jump; the next ones are as large
        assert_eq!(Phases::verdicts(&[(10, 0.2), (10, 0.2), (10, 0.18), (10, 0.16)]), [false, true, true, true]);
        // a tenfold change is the last that continues: 0.5 then 5 does, 5 then 50.5 does not
        assert_eq!(Phases::verdicts(&[(10, 0.5), (10, 5.0), (10, 50.5)]), [false, true, false]);
    }

    #[test]
    fn a_change_is_measured_against_the_length_of_its_step() {
        // the step after a landing is 1000 times the one before it, and so is the change: a motion
        assert_eq!(Phases::verdicts(&[(1, 0.001), (1000, 1.0)]), [false, true]);
        // a shorter step does not ask for a smaller change: a cut step reads what is left of a jump
        assert_eq!(Phases::verdicts(&[(1000, 1.0), (1, 1.0)]), [false, true]);
    }

    #[test]
    fn a_change_is_measured_against_the_phase_before_it_alone() {
        // one phase with no change is enough rest: the next change is a jump
        assert_eq!(Phases::verdicts(&[(10, 1.0), (10, 1.0), (10, 0.0), (10, 1.0), (10, 1.0)]), [false, true, false, false, true]);
        // and so a flag that toggles at every second phase is a jump each time
        assert_eq!(Phases::verdicts(&[(10, 1.0), (10, 0.0)].repeat(4)), [false; 8]);
    }

    #[test]
    fn a_counter_and_a_toggle_are_motions_and_an_event_is_a_jump() {
        let quiet = |phases: usize| vec![(10, 0.0); phases];
        // a flag that flips once after rest, and one that flips back long after
        assert_eq!(Phases::verdicts(&[quiet(3), vec![(10, 1.0)], quiet(8), vec![(10, 1.0)]].concat()).iter().filter(|&&motion| motion).count(), 0);
        // a counter of steps of 1, or a flag that toggles: the first is a jump, the others a motion
        assert_eq!(Phases::verdicts(&[(10, 1.0); 5]), [false, true, true, true, true]);
        // the counter goes on by 1000 instead of 1, then by 1 again
        assert_eq!(Phases::verdicts(&[(10, 1.0), (10, 1.0), (10, 1000.0), (10, 1.0)]), [false, true, false, true]);
        // steps of 1 and 100 in turn: each long one is a jump
        assert_eq!(Phases::verdicts(&[(10, 1.0), (10, 100.0), (10, 1.0), (10, 100.0)]), [false, false, true, false]);
    }

    #[test]
    fn a_change_that_is_not_finite_is_a_jump_and_forgets_the_motion() {
        let mut motion = SettleMotion::default();
        for (at, size, continues) in [(1, Some(1.0), false), (2, Some(1.0), true), (3, None, false), (4, Some(1.0), false)] {
            motion.record(DigitalTick(at), vec![SettledChange { net: DigitalNetId(0), size }]);
            assert_eq!(motion.continues(), continues, "phase at {at}");
        }
    }

    #[test]
    fn one_jump_among_the_changes_of_a_phase_makes_the_phase_a_jump() {
        let mut motion = SettleMotion::default();
        let change = |net: u32, size: f64| SettledChange { net: DigitalNetId(net), size: Some(size) };
        motion.record(DigitalTick(1), vec![change(0, 1.0)]);
        motion.record(DigitalTick(2), vec![change(0, 1.0), change(1, 1e-9)]);
        assert!(!motion.continues(), "net 1 starts to change");
        motion.record(DigitalTick(3), vec![change(0, 1.0), change(1, 1e-9)]);
        assert!(motion.continues(), "both go on");
        motion.end_commits();
        assert!(!motion.continues(), "landed: no commit is held");
    }

    #[test]
    fn an_equilibrium_starts_the_record_again() {
        let mut motion = SettleMotion::default();
        let change = || vec![SettledChange { net: DigitalNetId(0), size: Some(1.0) }];
        motion.record(DigitalTick(1), change());
        motion.restart(DigitalTick(1));
        motion.record(DigitalTick(2), change());
        assert!(!motion.continues());
    }
}
