//! `CrossingMotion`: the slope and the curvature of a watched value along the solution, the motion of its time, and a crossing that only touches its level.

use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::assembly::{AssemblySolves, Circuits};
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{SlotMark, AnalogPlan, Assembly, CrossingMotion, CrossingSlope, PointTangent, ReadTangents};

/// Agreement of two exact expressions of one number.
const EXACT: f64 = 1e-9;

/// The parabola `e(t) = a * t^2 - excess`, which a comparator against ground watches: its extremum is at 0, `excess` below its
/// level, and it rises through the level at `sqrt(excess / a)`.
struct Parabola {
    a: f64,
    excess: f64,
}

impl Parabola {
    /// The time of the rising crossing.
    fn crossing(&self) -> f64 {
        (self.excess / self.a).sqrt()
    }

    /// The motion of the crossing against `excess`, the point before it one second earlier.
    fn motion(&self) -> CrossingMotion {
        let m = FixtureModules::all();
        let (mut net, n) = Circuits::netlist(1, &[]);
        let comparator = Circuits::instance("top.cmp", m.comparator, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![comparator], &mut net).expect("bind"));
        let time = self.crossing();
        let slope = |t: f64| 2.0 * self.a * t;
        let value = [self.a * time * time - self.excess];
        let at = PointTangent { solution: &value, ambient: AssemblySolves::at_time(time), time: 0.0, reads: ReadTangents { slots: &[], scale: 1.0 } };
        let before = CrossingSlope { time: time - 1.0, slope: slope(time - 1.0) };
        // At a fixed time `de/d(excess) = -1`.
        assembly.crossing_motion((0, 0), &at, &[-1.0], &[slope(time)], Some(before)).expect("the motion")
    }
}

#[test]
fn a_crossing_moves_against_the_slope_of_what_it_watches() {
    let parabola = Parabola { a: 2.0, excess: 0.5 };
    let motion = parabola.motion();
    // At t = 0.5: slope 2, curvature 4; `d sqrt(excess/a) / d excess = 1 / (2 * a * t) = 0.5`.
    AssemblySolves::close(motion.slope, 2.0, EXACT, "de/dt");
    AssemblySolves::close(motion.curvature, 4.0, EXACT, "d2e/dt2");
    AssemblySolves::close(motion.time_tangent(), 0.5, EXACT, "dt/dp");
    assert_eq!((motion.watch, motion.fixed), ((0, 0), -1.0));
}

#[test]
fn a_crossing_nearer_its_extremum_than_the_time_tolerance_grazes() {
    // It crosses `sqrt(excess / a)` after the extremum: just inside `ttol`, and just outside.
    let (a, ttol) = (2.0, 1e-3);
    let at = |distance: f64| Parabola { a, excess: a * distance * distance }.motion();
    assert!(at(0.99 * ttol).grazes(ttol));
    assert!(!at(1.01 * ttol).grazes(ttol));
}

#[test]
fn a_change_of_the_param_past_the_extremum_is_told() {
    // The extremum is `excess` below the level and moves by the change of the param: a change of 1e-6 reaches it or not.
    let reach = 1e-6;
    assert!(Parabola { a: 2.0, excess: 0.99 * reach }.motion().extremum_within(reach));
    assert!(!Parabola { a: 2.0, excess: 1.01 * reach }.motion().extremum_within(reach));
}

#[test]
fn a_crossing_that_is_not_there_is_an_error() {
    let (mut net, n) = Circuits::netlist(1, &[]);
    let m = FixtureModules::all();
    let comparator = Circuits::instance("top.cmp", m.comparator, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![comparator], &mut net).expect("bind"));
    let at = PointTangent { solution: &[0.0], ambient: AssemblySolves::at_time(0.0), time: 0.0, reads: ReadTangents { slots: &[], scale: 1.0 } };
    assert!(assembly.crossing_motion((0, 9), &at, &[0.0], &[0.0], None).is_err());
}

#[test]
fn a_crossing_tells_what_it_reads() {
    // `e = v(0) - v(1)`: with both marked a mask of numbers would cancel; what is read does not.
    let (mut net, n) = Circuits::netlist(3, &[]);
    let comparator = Circuits::instance("top.cmp", FixtureModules::all().comparator, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let assembly = Assembly::new(AnalogPlan::bind(vec![comparator], &mut net).expect("bind"));
    let reads = |unknowns: &[bool], slots: &[SlotMark]| assembly.crossing_reads((0, 0), unknowns, slots).expect("told");
    assert!(reads(&[true, true, false], &[]));
    assert!(reads(&[false, true, false], &[]));
    assert!(!reads(&[false, false, true], &[SlotMark::whole(0)]), "neither the third node nor the output it drives");
    assert!(assembly.crossing_reads((0, 9), &[false; 3], &[]).is_err());
    assert!(assembly.crossing_reads((0, 0), &[false; 3], &[SlotMark::whole(7)]).is_err());
}
