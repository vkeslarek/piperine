//! Look-ahead (ABI §8.5, Annex D): `advance` runs the instants before a target and
//! stops before the first one that touches the analog side, restoring that
//! instant whole; `HORIZON` and `TICK`; times that round to one tick.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::engine_binding::EngineBinding;
use piperine_device_fixtures::digital::{And2, ClockWatch, DataFlipFlop, LaterDelayed, Inverter, Lagged, Odd, Sampler, Setter, Settler, Stub, Timer};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_abi::layout::{HIGH, LOW};
use piperine_abi::shape::index::EventPinIndex;
use piperine_abi::shape::view::ShapeView;
use piperine_digital_solver::pin_tables::PinPlace;
use piperine_digital_solver::plan::DigitalBinding;
use piperine_digital_solver::advance::{AdvanceStep, DigitalAdvance};
use piperine_digital_solver::host_watch::{HostWatch, WatchCondition};
use piperine_digital_solver::landing::{DigitalLandingCause, LandingTest, TimePointRule};
use piperine_digital_solver::run::{Firing, Phase};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::limits::DigitalLimits;

const NS: i64 = 1_000_000;

#[test]
fn advance_stops_before_the_first_time_point_and_leaves_it_untouched() {
    // C32: a host write to an analog-read net at 5 and a clock-free design before it
    let mut d = EngineBinding::started(Landings::engine_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], &["y"]));
    d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(5)).unwrap();
    d.host_commit(EngineBinding::net(&d, "a"), 0, &LOW, DigitalTick(9)).unwrap();
    let before = d.checkpoint();
    let observed = d.observations().to_vec();
    assert_eq!(d.advance(DigitalTick(20)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::AnalogReadChanged });
    assert_eq!(d.checkpoint(), before, "store, queue and bookkeeping are those before the instant");
    assert_eq!(d.observations(), observed.as_slice());
    // the owner then runs the instant whole
    let out = d.run_instant(DigitalTick(5), &[], EngineHorizon::uniform(DigitalTick(20)), EngineMode::default()).unwrap();
    assert_eq!(out.boundary, [(EngineBinding::net(&d, "y"), LOW.to_vec())]);
    assert_eq!(d.advance(DigitalTick(20)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(9), cause: DigitalLandingCause::AnalogReadChanged }, "the next one is a landing too");
}

#[test]
fn the_instants_of_an_advance_are_the_steps_of_advance_instant() {
    // DP-08: `advance` is the loop over `advance_instant`; a free-running clock gives one `Ran` per due instant, then `Reached`
    let clocked = || {
        EngineBinding::started(Landings::engine_with(
            vec![
                ("clock", Timer::handle(), vec![("out", "clk")]),
                ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "dn"), ("q", "q")]),
                ("inv", Inverter::handle(), vec![("a", "q"), ("y", "dn")]),
            ],
            &[],
        ))
    };
    let to = DigitalTick(100 * NS + 5 * NS);
    let mut stepped = clocked();
    let mut ran = Vec::new();
    while let AdvanceStep::Ran(tick) = stepped.advance_instant(to).unwrap() {
        ran.push(tick);
    }
    assert!(ran.len() >= 10, "an edge every 10 ns up to 100 ns, one step each");
    assert!(ran.windows(2).all(|pair| pair[0] < pair[1]), "the instants come in order");
    assert_eq!(stepped.advance_instant(to).unwrap(), AdvanceStep::Reached);
    let mut whole = clocked();
    assert_eq!(whole.advance(to).unwrap(), DigitalAdvance::Reached);
    assert_eq!(whole.checkpoint(), stepped.checkpoint(), "the loop over the steps is the advance");
    assert_eq!(whole.observations(), stepped.observations());
}

#[test]
fn a_digital_only_instant_leaves_no_journal_entry() {
    // DP-09 AC 5: with no mark of the owner above it, each instant's own mark closes at depth 0 and empties both journals
    let mut d = EngineBinding::started(Landings::engine_with(
        vec![
            ("clock", Timer::handle(), vec![("out", "clk")]),
            ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "dn"), ("q", "q")]),
            ("inv", Inverter::handle(), vec![("a", "q"), ("y", "dn")]),
        ],
        &[],
    ));
    let to = DigitalTick(100 * NS + 5 * NS);
    let mut instants = 0;
    while let AdvanceStep::Ran(_) = d.advance_instant(to).unwrap() {
        instants += 1;
        assert_eq!((d.journaled_nets(), d.journaled_commits()), (0, 0), "instant {instants} left a journal entry");
    }
    assert!(instants >= 10, "the clock ran {instants} instants");
}

#[test]
fn a_landing_instant_is_rewound_and_reported_once() {
    // DP-08: a landing is one `Landing` step, the engine as before it, and the same step again until the owner runs it
    let mut d = EngineBinding::started(Landings::engine_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], &["y"]));
    d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(5)).unwrap();
    let before = d.checkpoint();
    let step = AdvanceStep::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::AnalogReadChanged };
    assert_eq!(d.advance_instant(DigitalTick(20)).unwrap(), step);
    assert_eq!(d.checkpoint(), before, "the landing instant is untouched");
    d.run_instant(DigitalTick(5), &[], EngineHorizon::uniform(DigitalTick(20)), EngineMode::default()).unwrap();
    assert_eq!(d.advance_instant(DigitalTick(20)).unwrap(), AdvanceStep::Reached, "once run, the landing is not reported again");
}

#[test]
fn a_cancel_lands_the_next_instant_and_a_time_point_stays_one() {
    let flag = Arc::new(AtomicBool::new(false));
    let mut d = EngineBinding::started(Landings::engine_with(vec![("clock", Timer::handle(), vec![("out", "clk")])], &[]));
    d.heed_cancel(Some(Arc::from([Arc::new(AtomicBool::new(false)), Arc::clone(&flag)])));
    let to = DigitalTick(100 * NS);
    assert_eq!(d.advance_instant(to).unwrap(), AdvanceStep::Ran(DigitalTick(10 * NS)));
    flag.store(true, Ordering::Relaxed);
    let before = d.checkpoint();
    let landing = AdvanceStep::Landing { tick: DigitalTick(20 * NS), cause: DigitalLandingCause::HostCancel };
    assert_eq!(d.advance_instant(to).unwrap(), landing);
    assert_eq!(d.checkpoint(), before, "the landing instant is untouched");
    assert!(!DigitalLandingCause::HostCancel.is_time_point());
    d.heed_cancel(None);
    assert_eq!(d.advance_instant(to).unwrap(), AdvanceStep::Ran(DigitalTick(20 * NS)), "without the flag the run goes on");

    // an instant that is a landing of its own keeps its cause
    let mut d = EngineBinding::started(Landings::engine_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], &["y"]));
    d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(5)).unwrap();
    d.heed_cancel(Some(Arc::from([flag])));
    let own = AdvanceStep::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::AnalogReadChanged };
    assert_eq!(d.advance_instant(DigitalTick(20)).unwrap(), own);
}

#[test]
fn each_clause_of_the_time_point_test_stops_advance() {
    // C34, first half: one case per clause of ABI Annex D (and the irreversible reaction of §8.5)
    // 1. a net the analog side reads changes
    let mut d = EngineBinding::started(Landings::engine_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], &["y"]));
    d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(4)).unwrap();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::AnalogReadChanged });

    // 2. a reaction that reads a continuous pin fires
    let mut d = EngineBinding::started(Landings::engine_with(vec![("sm", Sampler::handle(), vec![("v", "node"), ("go", "g"), ("s", "out")])], &[]));
    d.fire(EngineBinding::net(&d, "g"), DigitalTick(4)).unwrap();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::ContinuousRead });

    // 3. a reaction with a statement without LATER whose net reaches an analog-read net fires
    let mut d = EngineBinding::started(Landings::engine_with(
        vec![
            ("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")]),
            ("buf", And2::handle(), vec![("a", "above"), ("b", "above"), ("y", "d")]),
        ],
        &["d"],
    ));
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::DeclaredReach });
    assert!(d.read(EngineBinding::net(&d, "above")) != HIGH, "the reaction did not run ahead");

    // 4. an IRREVERSIBLE reaction fires: a landing that is not a time point
    let mut d = EngineBinding::started(Landings::engine_with(vec![("st", Stub::handle(), vec![("go", "g"), ("out", "out")])], &[]));
    d.fire(EngineBinding::net(&d, "g"), DigitalTick(4)).unwrap();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::Irreversible });
}

#[test]
fn a_free_running_clock_does_not_stop_advance() {
    // C34, second half: nothing on the analog side reads the clock, 1000 edges in one advance
    let mut d = EngineBinding::started(Landings::engine_with(
        vec![
            ("clock", Timer::handle(), vec![("out", "clk")]),
            ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "dn"), ("q", "q")]),
            ("inv", Inverter::handle(), vec![("a", "q"), ("y", "dn")]),
        ],
        &[],
    ));
    assert_eq!(d.advance(DigitalTick(10_000 * NS + 5 * NS)).unwrap(), DigitalAdvance::Reached);
    let edges = d
        .observations()
        .iter()
        .filter(|o| matches!(o, ObserveObservation::Change { net, at, .. } if net == "clk" && at.0 > DigitalTick(0)))
        .count();
    assert_eq!(edges, 1000, "an edge every 10 ns up to 10 us");
    assert_eq!(d.next_due(), Some(DigitalTick(10_010 * NS)));
}

#[test]
fn a_later_statement_does_not_make_its_instant_a_time_point() {
    // the LATER commit of `out` would reach the analog side, but it is due at another instant,
    // which is tested on its own
    let mut d = EngineBinding::started(Landings::engine_with(
        vec![
            ("dl", LaterDelayed::handle(), vec![("go", "go"), ("out", "x")]),
            ("buf", Inverter::handle(), vec![("a", "x"), ("y", "y")]),
        ],
        &["y"],
    ));
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(NS)).unwrap();
    let advanced = d.advance(DigitalTick(10 * NS)).unwrap();
    assert_eq!(advanced, DigitalAdvance::Landing { tick: DigitalTick(3 * NS), cause: DigitalLandingCause::AnalogReadChanged }, "the commit's own instant is the landing");
    assert!(
        d.observations().iter().any(|o| matches!(o, ObserveObservation::Commit { instance, .. } if instance == "dl")),
        "the instant that made the commit ran inside advance"
    );
    assert_eq!(d.next_due(), Some(DigitalTick(3 * NS)), "and the commit waits for its instant");
}

#[test]
fn a_landing_found_at_a_later_microstep_restores_the_whole_instant() {
    // ABI §8.5, Annex D: the setter's reaction (microstep 0) is harmless; its commit raises ff's clk at
    // microstep 1, the edge fires an event the irreversible stub listens to
    let mut d = EngineBinding::started(Landings::engine_with(
        vec![
            ("set", Setter::handle(), vec![("up", "up"), ("out", "clk")]),
            ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
            ("st", Stub::handle(), vec![("go", "ff.rise"), ("out", "sout")]),
        ],
        &[],
    ));
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    assert_eq!(d.advance(DigitalTick(3)).unwrap(), DigitalAdvance::Reached);
    d.fire(EngineBinding::net(&d, "up"), DigitalTick(5)).unwrap();
    let before = d.checkpoint();
    let observed = d.observations().to_vec();
    assert_eq!(d.advance(DigitalTick(9)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(5), cause: DigitalLandingCause::Irreversible });
    assert_eq!(d.checkpoint(), before, "microstep 0 ran and was undone with the rest");
    assert_eq!(d.observations(), observed.as_slice());
    assert_eq!(d.next_due(), Some(DigitalTick(5)), "the fire is pending again");
}

#[test]
fn horizon_is_before_the_earliest_pending_commit_and_the_limit() {
    // C35
    let mut d = EngineBinding::started(Landings::engine_with(vec![("w", ClockWatch::handle(), vec![("go", "go"), ("seen", "seen")])], &[]));
    let seen = |d: &EngineDigital| {
        let b = d.read(EngineBinding::net(d, "seen"));
        (i64::from_le_bytes(b[..8].try_into().unwrap()), i64::from_le_bytes(b[8..].try_into().unwrap()))
    };
    // a commit pending at 500 and a limit of 1000: before the commit
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(100)).unwrap();
    d.host_commit(EngineBinding::net(&d, "seen"), 0, &[0; 16], DigitalTick(500)).unwrap();
    d.run_instant(DigitalTick(100), &[], EngineHorizon::uniform(DigitalTick(1000)), EngineMode::default()).unwrap();
    assert_eq!(seen(&d), (100, 499));

    // a limit below the pending commit wins
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(200)).unwrap();
    d.run_instant(DigitalTick(200), &[], EngineHorizon::uniform(DigitalTick(300)), EngineMode::default()).unwrap();
    assert_eq!(seen(&d), (200, 299));

    // nothing pending: the tick before the limit, and never before the instant itself
    let mut d = EngineBinding::started(Landings::engine_with(vec![("w", ClockWatch::handle(), vec![("go", "go"), ("seen", "seen")])], &[]));
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(50)).unwrap();
    d.run_instant(DigitalTick(50), &[], EngineHorizon::uniform(DigitalTick(80)), EngineMode::default()).unwrap();
    assert_eq!(seen(&d), (50, 79));
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(90)).unwrap();
    d.run_instant(DigitalTick(90), &[], EngineHorizon::uniform(DigitalTick(90)), EngineMode::default()).unwrap();
    assert_eq!(seen(&d), (90, 90));
}

#[test]
fn a_look_ahead_bounds_the_horizon_at_what_the_host_waits_for() {
    // the host acts where a wait fires, so nothing is issued past it: the time waited for, and with a watch, which may
    // fire at any instant, the instant itself
    let horizon = |watched: bool, stop: Option<i64>| {
        let mut d = EngineBinding::started(Landings::engine_with(vec![("w", ClockWatch::handle(), vec![("go", "go"), ("seen", "seen")])], &[]));
        let place = (EngineBinding::net(&d, "seen"), None);
        let watches = watched.then(|| (0, HostWatch { place, condition: WatchCondition::Equals(vec![0xff; 16]) }));
        d.watch_host(watches.into_iter().collect(), stop.map(DigitalTick));
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(10)).unwrap();
        assert_eq!(d.advance_instant(DigitalTick(1000)).unwrap(), AdvanceStep::Ran(DigitalTick(10)));
        i64::from_le_bytes(d.read(place.0)[8..].try_into().unwrap())
    };
    assert_eq!(horizon(false, None), 999, "the end of the look-ahead");
    assert_eq!(horizon(false, Some(300)), 299, "the time waited for");
    assert_eq!(horizon(true, None), 10, "a watch may fire at any instant");
}

#[test]
fn a_reaction_a_crossing_can_reach_gets_the_crossing_horizon() {
    // ABI §7.1, Annex D: `crossing` bounds a reaction a CROSS watch can reach, `stop` the others
    let horizon = |crossing_net: bool| {
        let plan = PlanBinding::bind_by_name_with(
            vec![("w", ClockWatch::handle(), vec![("go", "go"), ("seen", "seen")])],
            TickResolution::default(),
            |nets| nets.iter_mut().find(|n| n.name == "go").unwrap().crossing = crossing_net,
        )
        .unwrap();
        let mut d = EngineBinding::started(EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default()));
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(10)).unwrap();
        let limit = EngineHorizon { stop: DigitalTick(1000), crossing: DigitalTick(10) };
        d.run_instant(DigitalTick(10), &[], limit, EngineMode::default()).unwrap();
        let b = d.read(EngineBinding::net(&d, "seen"));
        i64::from_le_bytes(b[8..].try_into().unwrap())
    };
    assert_eq!(horizon(true), 10, "reachable by a crossing: the current instant");
    assert_eq!(horizon(false), 999, "not reachable: the stop time");
}

#[test]
fn tick_is_the_instants_tick() {
    let mut d = EngineBinding::started(Landings::engine_with(vec![("w", ClockWatch::handle(), vec![("go", "go"), ("seen", "seen")])], &[]));
    for t in [7, 123_456_789] {
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(t)).unwrap();
        d.run_instant(DigitalTick(t), &[], EngineHorizon::uniform(DigitalTick(i64::MAX)), EngineMode::default()).unwrap();
        let b = d.read(EngineBinding::net(&d, "seen"));
        assert_eq!(i64::from_le_bytes(b[..8].try_into().unwrap()), t);
    }
}

#[test]
fn a_commit_due_after_the_target_stays_pending() {
    // C36
    let mut d = EngineBinding::started(Landings::engine_with(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], &[]));
    for (t, bytes) in [(5, HIGH), (10, LOW), (20, HIGH)] {
        d.host_commit(EngineBinding::net(&d, "a"), 0, &bytes, DigitalTick(t)).unwrap();
    }
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Reached);
    assert_eq!(d.read(EngineBinding::net(&d, "a")), HIGH, "the commit at 5 ran");
    assert_eq!(d.next_due(), Some(DigitalTick(10)), "the one due at the target did not");
    assert_eq!(d.advance(DigitalTick(15)).unwrap(), DigitalAdvance::Reached);
    assert_eq!(d.read(EngineBinding::net(&d, "a")), LOW);
    assert_eq!(d.next_due(), Some(DigitalTick(20)));
}

#[test]
fn times_that_round_to_one_tick_are_one_instant() {
    // two clocks whose first edges are due 10.2 fs and 9.9 fs after the start: both are tick 10
    let plan = PlanBinding::bind_by_name_with(
        vec![("a", Timer::handle(), vec![("out", "ca")]), ("b", Timer::handle(), vec![("out", "cb")])],
        TickResolution::default(),
        |nets| {
            nets.iter_mut().find(|n| n.name == "a.half").unwrap().initial_value = 10.2e-15f64.to_le_bytes().to_vec();
            nets.iter_mut().find(|n| n.name == "b.half").unwrap().initial_value = 9.9e-15f64.to_le_bytes().to_vec();
        },
    )
    .unwrap();
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    assert_eq!(d.advance(DigitalTick(11)).unwrap(), DigitalAdvance::Reached);
    let edges: Vec<_> = d
        .observations()
        .iter()
        .filter_map(|o| match o {
            ObserveObservation::Change { net, at, .. } if at.0 > DigitalTick(0) => Some((net.clone(), *at)),
            _ => None,
        })
        .collect();
    assert_eq!(edges, [("ca".to_string(), (DigitalTick(10), 0)), ("cb".to_string(), (DigitalTick(10), 0))], "one instant, tick 10, microstep 0");
}

#[test]
fn a_reaction_reaching_the_analog_side_lands_by_declared_reach() {
    let cause = Landings::landing_cause(
        vec![
            ("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")]),
            ("buf", And2::handle(), vec![("a", "above"), ("b", "above"), ("y", "d")]),
        ],
        &["d"],
        "cross",
    );
    assert_eq!(cause, DigitalLandingCause::DeclaredReach, "the reach flag alone: the reaction reads no continuous pin");
}

#[test]
fn a_host_waiter_lands_by_host_waiter() {
    let mut d = EngineBinding::started(Landings::engine_with(vec![("set", Setter::handle(), vec![("up", "up"), ("out", "out")])], &[]));
    let up = EngineBinding::net(&d, "up");
    d.wait(up);
    d.fire(up, DigitalTick(4)).unwrap();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::HostWaiter });
}

#[test]
fn only_an_irreversible_reaction_and_a_host_waiter_are_not_time_points() {
    use DigitalLandingCause::*;
    for (cause, time_point) in [
        (AnalogReadChanged, true),
        (ContinuousRead, true),
        (DeclaredReach, true),
        (Irreversible, false),
        (HostWaiter, false),
    ] {
        assert_eq!(cause.is_time_point(), time_point, "{cause:?}");
    }
}

#[test]
fn a_reaction_that_reads_a_continuous_pin_samples_and_probes() {
    let d = Landings::engine_with(vec![("sm", Sampler::handle(), vec![("v", "node"), ("go", "g"), ("s", "out")])], &[]);
    assert_eq!(Landings::flags(&d, 0), (true, true));
}

#[test]
fn a_reaction_that_only_writes_a_reaching_net_probes_and_does_not_sample() {
    let d = Landings::engine_with(
        vec![
            ("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")]),
            ("buf", And2::handle(), vec![("a", "above"), ("b", "above"), ("y", "d")]),
        ],
        &["d"],
    );
    assert_eq!(Landings::flags(&d, 0), (true, false));
}

#[test]
fn a_reaction_that_reaches_nothing_neither_probes_nor_samples() {
    let d = Landings::engine_with(vec![("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")])], &[]);
    assert_eq!(Landings::flags(&d, 0), (false, false));
}

#[test]
fn the_landing_test_names_the_first_cause_that_holds() {
    let sampler_design = || vec![("sm", Sampler::handle(), vec![("v", "node"), ("go", "g"), ("s", "out")])];
    assert_eq!(Landings::cause_after_functions(sampler_design(), &[], "g", &[], true), Some(DigitalLandingCause::AnalogReadChanged), "a changed carrier outranks a continuous read");
    assert_eq!(Landings::cause_after_functions(sampler_design(), &[], "g", &[], false), Some(DigitalLandingCause::ContinuousRead));
    let stub_design = || vec![("st", Stub::handle(), vec![("go", "g"), ("out", "out")])];
    assert_eq!(Landings::cause_after_functions(stub_design(), &[], "g", &["g"], false), Some(DigitalLandingCause::Irreversible), "an irreversible reaction outranks a host waiter");
}

#[test]
fn the_reactions_listed_from_the_fired_nets_are_those_a_scan_of_every_reaction_finds() {
    // two nets fire, the later instance's first: the listing is in (instance, reaction) order, each reaction once,
    // and holds no reaction whose event net did not fire
    let design = vec![
        ("first", Setter::handle(), vec![("up", "cross"), ("out", "a")]),
        ("stub", Stub::handle(), vec![("go", "go"), ("out", "b")]),
        ("quiet", Setter::handle(), vec![("up", "other"), ("out", "c")]),
        ("last", Setter::handle(), vec![("up", "cross"), ("out", "e")]),
    ];
    let d = Landings::engine_with(design, &[]);
    let mut store = Store::new(&d.plan().nets);
    store.begin_microstep();
    store.fire(EngineBinding::net(&d, "go"));
    store.fire(EngineBinding::net(&d, "cross"));
    let listed = Firing::fired(d.plan(), Phase::Microstep, &store);
    assert_eq!(listed, Landings::reactions_on_fired_nets(&d, &store));
    assert_eq!(listed.iter().map(|firing| firing.instance).collect::<Vec<_>>(), [0, 1, 3], "the setter on the quiet net is not listed");
}

#[test]
fn the_landing_test_gives_no_cause_when_nothing_observable_fires() {
    let design = || vec![("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")])];
    assert_eq!(Landings::cause_after_functions(design(), &[], "cross", &[], false), None);
    assert_eq!(Landings::cause_after_functions(design(), &[], "cross", &["cross"], false), Some(DigitalLandingCause::HostWaiter));
}

const BOTH_RULES: [TimePointRule; 2] = [TimePointRule::Observable, TimePointRule::Declared];

#[test]
fn a_falling_clock_heard_only_by_a_rising_edge_reaction_makes_no_landing() {
    // TP-02 AC 1: the flip-flop's `q` reaches the analog side but `d` never moves it; its reaction
    // hears only rising edges, so the falling edges at 20 and 40 land under neither rule
    let design = || vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])];
    let drive = |d: &mut EngineDigital| {
        Landings::settle_inputs(d, &["clk", "d"]);
        for (tick, level) in [(10, HIGH), (20, LOW), (30, HIGH), (40, LOW)] {
            d.host_commit(EngineBinding::net(d, "clk"), 0, &level, DigitalTick(tick)).unwrap();
        }
    };
    let mut declared = EngineBinding::started(Landings::engine_under(design(), &["q"], TimePointRule::Declared));
    drive(&mut declared);
    assert_eq!(Landings::landing_ticks(&mut declared, DigitalTick(45)), [DigitalTick(10), DigitalTick(30)], "the rising edges only, under the declared rule");
    let mut observable = EngineBinding::started(Landings::engine_under(design(), &["q"], TimePointRule::Observable));
    drive(&mut observable);
    assert_eq!(Landings::landing_ticks(&mut observable, DigitalTick(45)), [], "q never changes, so nothing is observable");
}

#[test]
fn a_clock_whose_own_reaction_reaches_the_analog_side_lands_every_edge_only_when_declared() {
    // the buck's `Osc`: the timer's reaction commits `out` without LATER, `out` reaches the analog
    // side through the flip-flop, so the declared rule lands on every instant the timer runs
    let design = || vec![("clock", Timer::handle(), vec![("out", "clk")]), ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])];
    let mut declared = EngineBinding::started(Landings::engine_under(design(), &["q"], TimePointRule::Declared));
    Landings::settle_inputs(&mut declared, &["d"]);
    assert_eq!(Landings::landing_ticks(&mut declared, DigitalTick(45 * NS)).len(), 4);
    let mut observable = EngineBinding::started(Landings::engine_under(design(), &["q"], TimePointRule::Observable));
    Landings::settle_inputs(&mut observable, &["d"]);
    assert_eq!(Landings::landing_ticks(&mut observable, DigitalTick(45 * NS)), []);
}

#[test]
fn a_commit_that_changes_a_carrier_the_analog_side_reads_lands_in_both_rules() {
    // TP-02 AC 2
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(vec![("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")])], &["y"], rule));
        d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(4)).unwrap();
        assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::AnalogReadChanged }, "{rule:?}");
    }
}

#[test]
fn a_reaction_that_reads_a_continuous_pin_lands_in_both_rules() {
    // TP-02 AC 3
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(vec![("sm", Sampler::handle(), vec![("v", "node"), ("go", "g"), ("s", "out")])], &[], rule));
        d.fire(EngineBinding::net(&d, "g"), DigitalTick(4)).unwrap();
        assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::ContinuousRead }, "{rule:?}");
    }
}

#[test]
fn a_net_no_reaction_that_reaches_the_analog_side_reads_makes_no_landing_in_both_rules() {
    // TP-02 AC 4: the setter's `above` feeds nothing the analog side reads
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(vec![("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")])], &[], rule));
        d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
        assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Reached, "{rule:?}");
        assert_eq!(d.read(EngineBinding::net(&d, "above")), HIGH, "the instant ran ahead");
    }
}

#[test]
fn a_write_to_a_reaching_net_that_changes_nothing_lands_only_under_the_declared_rule() {
    // TP-03 AC 1: the second firing commits the value `above` already holds
    let run = |rule| {
        let mut d = EngineBinding::started(Landings::engine_under(Landings::setter_into_analog(), &["d"], rule));
        d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
        d.fire(EngineBinding::net(&d, "cross"), DigitalTick(8)).unwrap();
        (Landings::landing_ticks(&mut d, DigitalTick(10)), d)
    };
    assert_eq!(run(TimePointRule::Declared).0, [DigitalTick(4), DigitalTick(8)]);
    assert_eq!(run(TimePointRule::Observable).0, [DigitalTick(4)], "only the first firing changes d");
}

#[test]
fn a_reaction_on_settle_keeps_every_declared_landing() {
    // TP-03 AC 2: a pin bound to SETTLE (here a settler's) puts the design under the declared rule
    let mut design = Landings::setter_into_analog();
    design.push(("st", Settler::handle(), vec![("out", "settled")]));
    let mut d = EngineBinding::started(Landings::engine_under(design, &["d"], TimePointRule::Observable));
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
    d.run_instant(DigitalTick(4), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()).unwrap();
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(8)).unwrap();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(8), cause: DigitalLandingCause::DeclaredReach });
}

#[test]
fn a_host_waiter_keeps_every_declared_landing() {
    // TP-03 AC 3: the waiter listens to another net; its presence is what keeps the rule
    let mut d = EngineBinding::started(Landings::engine_under(Landings::setter_into_analog(), &["d"], TimePointRule::Observable));
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
    d.run_instant(DigitalTick(4), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()).unwrap();
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(8)).unwrap();
    let elsewhere = EngineBinding::net(&d, "above");
    d.wait(elsewhere);
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(8), cause: DigitalLandingCause::DeclaredReach });
}

#[test]
fn a_change_found_at_a_later_microstep_rewinds_the_instant_and_leaves_no_record() {
    // TP-03 AC 4: the setter's reaction runs ahead at microstep 0; `d` changes at microstep 1
    let mut d = EngineBinding::started(Landings::engine_under(Landings::setter_into_analog(), &["d"], TimePointRule::Observable));
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
    let before = d.checkpoint();
    let observed = d.observations().to_vec();
    assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::AnalogReadChanged });
    assert_eq!(d.checkpoint(), before, "microstep 0 ran and was undone");
    assert_eq!(d.observations(), observed.as_slice(), "the undone run leaves no observation");
}

#[test]
fn a_commit_delayed_by_an_expression_makes_no_landing_at_its_making() {
    // TP-03 AC 5: the statement carries no LATER, so the declared rule lands where the commit is made
    let design = || {
        vec![
            ("lag", Lagged::handle(), vec![("go", "go"), ("out", "x")]),
            ("buf", Inverter::handle(), vec![("a", "x"), ("y", "y")]),
        ]
    };
    let mut declared = EngineBinding::started(Landings::engine_under(design(), &["y"], TimePointRule::Declared));
    declared.fire(EngineBinding::net(&declared, "go"), DigitalTick(NS)).unwrap();
    assert_eq!(declared.advance(DigitalTick(10 * NS)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(NS), cause: DigitalLandingCause::DeclaredReach });
    let mut observable = EngineBinding::started(Landings::engine_under(design(), &["y"], TimePointRule::Observable));
    observable.fire(EngineBinding::net(&observable, "go"), DigitalTick(NS)).unwrap();
    assert_eq!(
        observable.advance(DigitalTick(10 * NS)).unwrap(),
        DigitalAdvance::Landing { tick: DigitalTick(3 * NS), cause: DigitalLandingCause::AnalogReadChanged },
        "the commit's own instant is the landing"
    );
}

#[test]
fn two_commits_on_one_tick_land_once() {
    // edge case: `above` changes at microstep 1 of tick 4 and `d` at microstep 2; one landing
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(Landings::setter_into_analog(), &["d"], rule));
        d.fire(EngineBinding::net(&d, "cross"), DigitalTick(4)).unwrap();
        assert_eq!(Landings::landing_ticks(&mut d, DigitalTick(10)), [DigitalTick(4)], "{rule:?}");
    }
}

#[test]
fn an_instant_due_at_the_stop_is_left_for_the_step_that_lands_on_it() {
    // edge case: the look-ahead runs instants strictly before the target, so the one due at the
    // stop is the instant of the step that ends there (§17.2: the stop is a time point)
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(vec![("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")])], &[], rule));
        d.fire(EngineBinding::net(&d, "cross"), DigitalTick(10)).unwrap();
        assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Reached, "{rule:?}");
        assert_eq!(d.next_due(), Some(DigitalTick(10)), "{rule:?}");
    }
}

#[test]
fn a_finish_at_an_instant_run_ahead_is_final_in_both_rules() {
    // edge case: the instant that returns FINISH is untouched and the step lands on it
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(vec![("o", Odd::handle(), vec![])], &[], rule));
        d.fire(EngineBinding::net(&d, "o.e1"), DigitalTick(6)).unwrap();
        let before = d.checkpoint();
        assert_eq!(d.advance(DigitalTick(50)).unwrap(), DigitalAdvance::Final(DigitalTick(6)), "{rule:?}");
        assert_eq!(d.checkpoint(), before, "the instant is untouched: the owner runs it at the accepted time ({rule:?})");
    }
}

#[test]
fn an_irreversible_reaction_lands_in_both_rules() {
    // edge case (ABI §8.5, Annex D)
    for rule in BOTH_RULES {
        let mut d = EngineBinding::started(Landings::engine_under(vec![("st", Stub::handle(), vec![("go", "g"), ("out", "out")])], &[], rule));
        d.fire(EngineBinding::net(&d, "g"), DigitalTick(4)).unwrap();
        assert_eq!(d.advance(DigitalTick(10)).unwrap(), DigitalAdvance::Landing { tick: DigitalTick(4), cause: DigitalLandingCause::Irreversible }, "{rule:?}");
    }
}

/// The landing the engine finds for a design: the engines built under a rule and what `advance` reads of them.
struct Landings;

impl Landings {
    /// `engine_with` under `rule`.
    fn engine_under(devices: Vec<Placed<'_>>, analog: &[&str], rule: TimePointRule) -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(devices, TickResolution::default(), |nets: &mut Vec<DigitalNetSpec>| {
            for n in nets.iter_mut().filter(|n| analog.contains(&n.name.as_str())) {
                n.analog_reads = true;
            }
        })
        .expect("binds");
        EngineDigital::new(plan, DigitalLimits::default(), rule)
    }

     // ticks of 1 fs

    /// An engine over `devices` under the declared rule, in which each net of `analog` is read by the
    /// analog side.
    fn engine_with(devices: Vec<Placed<'_>>, analog: &[&str]) -> EngineDigital {
        Landings::engine_under(devices, analog, TimePointRule::Declared)
    }

    /// The landing `advance` finds for a design whose analog-read nets are `analog`, with `fire` fired at tick 4.
    fn landing_cause(devices: Vec<Placed<'_>>, analog: &[&str], fire: &str) -> DigitalLandingCause {
        let mut d = EngineBinding::started(Landings::engine_with(devices, analog));
        d.fire(EngineBinding::net(&d, fire), DigitalTick(4)).unwrap();
        match d.advance(DigitalTick(10)).unwrap() {
            DigitalAdvance::Landing { cause, .. } => cause,
            other => panic!("expected a landing, got {other:?}"),
        }
    }

    /// Whether reaction 0 of instance `instance` is flagged `(probes, samples)` by the plan of `engine`.
    fn flags(engine: &EngineDigital, instance: u32) -> (bool, bool) {
        let analysis = engine.plan().analysis();
        (analysis.probes(instance, 0), analysis.samples(instance, 0))
    }

    /// The cause `LandingTest` gives for `fire` fired in a fresh store of the design, with `waited`
    /// listened to by a host waiter and `analog_read_changed` as the caller says.
    fn cause_after_functions(devices: Vec<Placed<'_>>, analog: &[&str], fire: &str, waited: &[&str], analog_read_changed: bool) -> Option<DigitalLandingCause> {
        let d = Landings::engine_with(devices, analog);
        let waited: Vec<DigitalNetId> = waited.iter().map(|name| EngineBinding::net(&d, name)).collect();
        let mut store = Store::new(&d.plan().nets);
        store.begin_microstep();
        store.fire(EngineBinding::net(&d, fire));
        let firing = Firing::fired(d.plan(), Phase::Microstep, &store);
        assert_eq!(firing, Landings::reactions_on_fired_nets(&d, &store), "the engine's listing is the scan of every reaction");
        LandingTest::new(TimePointRule::Declared, d.plan(), &waited).after_functions(&store, &firing, analog_read_changed)
    }

    /// R1 as a scan written apart from the engine: every reaction of every instance of `d`, in (instance, reaction)
    /// order, that has a triggering event pin on a net that fired in this microstep of `store`. The engine lists the
    /// reactions from the fired nets instead (`Firing::fired`); this is the listing it is held to.
    fn reactions_on_fired_nets(d: &EngineDigital, store: &Store) -> Vec<Firing> {
        let mut fired = Vec::new();
        for (instance, placed) in d.plan().instances.iter().enumerate() {
            let view = ShapeView::of(placed.handle.shape()).expect("the shape reads");
            for (reaction, specification) in view.reactions() {
                let on_fired_net = |event: &EventPinIndex| matches!(placed.pins[PinPlace::Event(*event)], DigitalBinding::Net(net) if store.fired(net));
                if specification.triggering_events.iter().any(on_fired_net) {
                    fired.push(Firing { instance, reaction: reaction.position() as usize, on_settle: false });
                }
            }
        }
        fired
    }

    /// The ticks `advance` lands on before `to`, each instant then run whole as the owner does at the
    /// accepted time, so the walk goes on past it.
    fn landing_ticks(d: &mut EngineDigital, to: DigitalTick) -> Vec<DigitalTick> {
        let mut ticks = Vec::new();
        loop {
            match d.advance(to).unwrap() {
                DigitalAdvance::Landing { tick, .. } | DigitalAdvance::Final(tick) => {
                    ticks.push(tick);
                    d.run_instant(tick, &[], EngineHorizon::uniform(to), EngineMode::default()).unwrap();
                }
                DigitalAdvance::Reached => return ticks,
            }
        }
    }

    /// Drives each of `names` to a defined LOW at tick 1, so that no later edge or copy is a change
    /// out of the unwritten state (whose bytes are not LOW).
    fn settle_inputs(d: &mut EngineDigital, names: &[&str]) {
        for name in names {
            d.host_commit(EngineBinding::net(d, name), 0, &LOW, DigitalTick(1)).unwrap();
        }
        assert_eq!(d.advance(DigitalTick(2)).unwrap(), DigitalAdvance::Reached);
    }

    /// The setter that commits `above` HIGH, read by an `and2` whose output `d` the analog side reads.
    fn setter_into_analog() -> Vec<Placed<'static>> {
        vec![
            ("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")]),
            ("buf", And2::handle(), vec![("a", "above"), ("b", "above"), ("y", "d")]),
        ]
    }
}
