//! Whether the commits of a settle phase continue a motion or make a jump (`docs/spec` part V §15 S3): a reaction that
//! samples a moving quantity at every time point commits a small change each time, and the step that reads it is an
//! ordinary one; a commit that sets a value apart from the ones before it is a jump, and the integrator restarts.

use std::collections::HashMap;

use crate::net::DigitalNetId;
use crate::plan::DigitalPlan;
use crate::tangent::leaves::RealLeaves;
use crate::tick::DigitalTick;

/// The reals of the nets a settle phase has committed to, each found once: a net's layout never changes.
#[derive(Debug, Default)]
pub(crate) struct SettledReals {
    nets: HashMap<DigitalNetId, RealLeaves>,
}

impl SettledReals {
    /// By how much each real of `net` differs between `held`, what the analog side reads, and `next`, what it will read; `None`
    /// when anything but a real of it differs. The bytes of an array net are those of its elements, one after the other.
    pub(crate) fn moved(&mut self, plan: &DigitalPlan, net: DigitalNetId, held: &[u8], next: &[u8]) -> Option<Vec<f64>> {
        let reals = self.nets.entry(net).or_insert_with(|| RealLeaves::of_net(plan, net));
        let spec = &plan.nets[net.0 as usize];
        let element = if spec.count > 0 { spec.size as usize } else { held.len() };
        if held.len() != next.len() || element == 0 {
            return None;
        }
        let elements = held.chunks(element).zip(next.chunks(element)).map(|(held, next)| reals.moved(held, next));
        elements.collect::<Option<Vec<Vec<f64>>>>().map(|sizes| sizes.concat())
    }
}

/// What the commits of a settle phase will change of one net the analog side reads.
pub(crate) struct SettledChange {
    /// The net.
    pub(crate) net: DigitalNetId,
    /// The size of the change of each of its reals; `None` when anything but a real changes (`SettledReals::moved`).
    pub(crate) sizes: Option<Vec<f64>>,
}

/// How much one settle phase changed the reals of one net.
#[derive(Clone, Debug, PartialEq)]
struct PastChange {
    /// The number of the settle phase.
    phase: u64,
    /// The ticks from the settle phase before it.
    span: i64,
    /// The size of the change of each real of the net.
    sizes: Vec<f64>,
}

/// What the last settle phases of a transient changed of the nets the analog side reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SettleMotion {
    /// The number of the last settle phase, and its instant.
    last: Option<(u64, DigitalTick)>,
    /// The changes of the last `PHASES` phases, by net, the oldest first.
    changes: HashMap<DigitalNetId, Vec<PastChange>>,
    /// The commits of the last settle phase continue a motion.
    continues: bool,
}

impl SettleMotion {
    /// A change is a jump when it is more than this many times the largest recent one: the inverse of the fraction the
    /// step that reads a jump is cut to, so the change a cut step leaves is no jump.
    const JUMP_RATIO: f64 = 10.0;

    /// How many settle phases a change is remembered for. The step after a jump grows by at most half at each time
    /// point, so it is back from a tenth in six; a change that comes back sooner than that is measured against the
    /// last one, and a carrier that changes now and then cannot cut the step again and again.
    const PHASES: u64 = 8;

    /// Whether the held commits continue a motion.
    pub(crate) fn continues(&self) -> bool {
        self.continues
    }

    /// The held commits landed or were dropped: none is left to say it of.
    pub(crate) fn end_commits(&mut self) {
        self.continues = false;
    }

    /// Forgets what the phases before changed, at the settle phase of an equilibrium at `at`: time did not pass between the
    /// two, so no change there is a motion.
    pub(crate) fn restart(&mut self, at: DigitalTick) {
        *self = SettleMotion { last: Some((0, at)), changes: HashMap::new(), continues: false };
    }

    /// Records the settle phase of the transient's time point `at`, whose commits will make `changes`, and with it whether they
    /// continue a motion: each change is one of reals alone, none more than `JUMP_RATIO` times its largest recent one.
    pub(crate) fn record(&mut self, at: DigitalTick, changes: Vec<SettledChange>) {
        let (phase, span) = match self.last {
            Some((phase, before)) => (phase + 1, at.0 - before.0),
            None => (0, 0),
        };
        self.last = Some((phase, at));
        self.changes.retain(|_, past| {
            past.retain(|change| change.phase + Self::PHASES >= phase);
            !past.is_empty()
        });
        self.continues = !changes.is_empty();
        for change in changes {
            let Some(sizes) = change.sizes else {
                self.changes.remove(&change.net);
                self.continues = false;
                continue;
            };
            let past = self.changes.entry(change.net).or_default();
            self.continues &= sizes.iter().enumerate().all(|(real, size)| *size <= Self::JUMP_RATIO * Self::largest(past, real, span));
            past.push(PastChange { phase, span, sizes });
        }
    }

    /// The largest of the changes `past` of the real number `real`, each stretched to `span` ticks when it took fewer: a motion goes as
    /// far as the step is long.
    fn largest(past: &[PastChange], real: usize, span: i64) -> f64 {
        let stretched = past.iter().map(|change| change.sizes.get(real).copied().unwrap_or(0.0) * (span as f64 / change.span.max(1) as f64).max(1.0));
        stretched.fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::{SettleMotion, SettledChange};
    use crate::net::DigitalNetId;
    use crate::tick::DigitalTick;

    /// The settle phases of a transient that change one real of one net, each a span and a size.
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
                let change = (size != 0.0).then(|| SettledChange { net: DigitalNetId(3), sizes: Some(vec![size]) });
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
    fn a_change_is_remembered_for_eight_phases() {
        // after 7 phases with no change the last one is still the measure, after 8 it is not
        let after = |quiet: usize| *Phases::verdicts(&[vec![(10, 1.0)], vec![(10, 0.0); quiet], vec![(10, 1.0)]].concat()).last().expect("a phase");
        assert!(after(7), "remembered");
        assert!(!after(8), "forgotten: the change is a jump");
    }

    #[test]
    fn a_change_of_anything_but_a_real_is_a_jump_and_forgets_the_motion() {
        let mut motion = SettleMotion::default();
        for (at, sizes, continues) in [(1, Some(vec![1.0]), false), (2, Some(vec![1.0]), true), (3, None, false), (4, Some(vec![1.0]), false)] {
            motion.record(DigitalTick(at), vec![SettledChange { net: DigitalNetId(0), sizes }]);
            assert_eq!(motion.continues(), continues, "phase at {at}");
        }
    }

    #[test]
    fn one_jump_among_the_changes_of_a_phase_makes_the_phase_a_jump() {
        let mut motion = SettleMotion::default();
        let change = |net: u32, size: f64| SettledChange { net: DigitalNetId(net), sizes: Some(vec![0.0, size]) };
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
        let change = || vec![SettledChange { net: DigitalNetId(0), sizes: Some(vec![1.0]) }];
        motion.record(DigitalTick(1), change());
        motion.restart(DigitalTick(1));
        motion.record(DigitalTick(2), change());
        assert!(!motion.continues());
    }
}
