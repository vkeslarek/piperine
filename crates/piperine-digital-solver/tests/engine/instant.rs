//! The microstep loop, the start and the settle phase (`docs/spec/part_v_execution.md` §15 and §15.1; ABI §6, §9): apply, functions, reactions, repeat; the bound;
//! `QUIET`; `START`; `SETTLE`; what an instant reports to the owner.

use super::engine_binding::EngineBinding;
use piperine_device_fixtures::digital::{And2, CallCounts, Counter, DataFlipFlop, Inverter, MultiRecorder, Odd, PulseGenerator, Sampler, Setter, SettleEvent, SettleRecorder, Settler, Timer};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_abi::device::{DeviceFactory, DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, ShapeLayout};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;

const NS: i64 = 1_000_000;

#[test]
fn start_commits_initializers_and_fires_start() {
    // C28
    let mut d = EngineBinding::engine(vec![
        ("clock", Timer::handle(), vec![("out", "clk")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
    ]);
    // garbage before the start is dropped by it
    d.host_commit(EngineBinding::net(&d, "d"), 0, &HIGH, DigitalTick(3)).unwrap();
    d.start().unwrap();
    assert_eq!(d.read(EngineBinding::net(&d, "q")), [0], "the store is zeroed until the first instant applies the inits");
    assert_eq!(d.next_due(), Some(DigitalTick(0)), "inits and START are due at (0, 0); d's commit was dropped");
    let out = EngineBinding::instant(&mut d, DigitalTick(0));
    assert_eq!(d.read(EngineBinding::net(&d, "q")), LOW, "q's init");
    assert_eq!(d.read(EngineBinding::net(&d, "clk")), LOW, "the timer's out init");
    assert_eq!(d.read(EngineBinding::net(&d, "clock.half")), 1e-8f64.to_le_bytes(), "the param's default");
    assert!(out.fired.contains(&EngineBinding::net(&d, "global:11")), "START fired");
    assert_eq!(d.read(EngineBinding::net(&d, "d")), [0], "the dropped commit never applied");
    // the timer reacted to START: its edge and its tick are due at 10 ns
    assert_eq!(d.next_due(), Some(DigitalTick(10 * NS)));
}

#[test]
fn start_at_commits_initial_value_at_its_tick() {
    // HYG-12 AC 2: the inits and START are due at the start tick, not at 0; the timer's reaction
    // (half = 10 ns) lands at the start plus its delay.
    let start = DigitalTick(5 * NS);
    let mut d = EngineBinding::engine(vec![
        ("clock", Timer::handle(), vec![("out", "clk")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
    ]);
    d.start_at(start).unwrap();
    assert_eq!(d.next_due(), Some(start), "inits and START are due at the start tick");
    let out = EngineBinding::instant(&mut d, start);
    assert_eq!(d.read(EngineBinding::net(&d, "q")), LOW, "q's init");
    assert!(out.fired.contains(&EngineBinding::net(&d, "global:11")), "START fired");
    assert_eq!(d.next_due(), Some(DigitalTick(15 * NS)), "the timer commits at start plus its half period");
}

#[test]
fn a_plan_with_no_code_applies_host_commits_only() {
    let plan = piperine_digital_solver::plan::DigitalPlan::bind(
        vec![DigitalNetSpec::discrete("n", 1, 1)],
        vec![],
        TickResolution::default(),
    )
    .unwrap();
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    assert_eq!(d.next_due(), None, "nothing to run");
    d.host_commit(DigitalNetId(0), 0, &HIGH, DigitalTick(7)).unwrap();
    assert_eq!(d.next_due(), Some(DigitalTick(7)));
    let out = EngineBinding::instant(&mut d, DigitalTick(7));
    assert_eq!(d.read(DigitalNetId(0)), HIGH);
    assert_eq!(out.microsteps, 1);
    assert_eq!(d.next_due(), None);
}

/// DP-P2 AC 8: the commits due at one microstep each find the slot of their net (or element) with one lookup,
/// however many other nets are settled with them; two commits to one net still settle to one value, the later one.
#[test]
fn the_commits_due_at_a_microstep_settle_with_one_lookup_each() {
    for count in [10u32, 1000] {
        let mut nets: Vec<DigitalNetSpec> = (0..count).map(|k| DigitalNetSpec::discrete(&format!("n{k}"), 1, 1)).collect();
        nets.push(DigitalNetSpec::array("a", 1, 1, 4));
        let array = DigitalNetId(count);
        let plan = piperine_digital_solver::plan::DigitalPlan::bind(nets, vec![], TickResolution::default()).unwrap();
        let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        d.start().unwrap();
        for k in 0..count {
            d.host_commit(DigitalNetId(k), 0, &HIGH, DigitalTick(7)).unwrap();
        }
        d.host_commit(DigitalNetId(0), 0, &LOW, DigitalTick(7)).unwrap(); // a second commit to n0: the later wins
        d.host_commit_element(array, 2, 0, &HIGH, DigitalTick(7)).unwrap();
        d.host_commit_element(array, 3, 0, &HIGH, DigitalTick(7)).unwrap();
        let before = d.settle_lookups();
        let out = EngineBinding::instant(&mut d, DigitalTick(7));
        assert_eq!(d.settle_lookups() - before, u64::from(count) + 3, "one lookup per commit ({count} nets)");
        assert_eq!(out.microsteps, 1);
        assert_eq!(d.read(DigitalNetId(0)), LOW, "two commits to one net settle to the later");
        assert!((1..count).all(|k| d.read(DigitalNetId(k)) == HIGH), "every other net took its commit");
        assert_eq!((d.read_element(array, 2), d.read_element(array, 3), d.read_element(array, 1)), (&HIGH[..], &HIGH[..], &[0u8][..]));
    }
}

#[test]
fn the_traced_instant_of_section_15_1() {
    // C23: `Front` with vin crossing the upper threshold at 10 ns, exactly when clk rises
    let mut d = EngineBinding::engine(vec![
        ("clock", Timer::handle(), vec![("out", "clk")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
        ("buf", And2::handle(), vec![("a", "above"), ("b", "above"), ("y", "d")]),
        ("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")]),
    ]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.drain_observations();
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(10 * NS)).unwrap(); // the located crossing
    assert_eq!(d.next_due(), Some(DigitalTick(10 * NS)));
    let out = EngineBinding::instant(&mut d, DigitalTick(10 * NS));

    let t = DigitalTick(10 * NS);
    let seen = d.drain_observations();
    let at = |n: u32| (t, n);
    // microstep 0: applied, events fired, commits made
    let step0: Vec<&ObserveObservation> = seen
        .iter()
        .filter(|o| match o {
            ObserveObservation::Change { at: a, .. } | ObserveObservation::Fire { at: a, .. } => *a == at(0),
            ObserveObservation::Commit { made, .. } => *made == at(0),
            _ => false,
        })
        .collect();
    assert_eq!(
        step0,
        [
            &ObserveObservation::Change { net: "clk".into(), at: at(0), bytes: HIGH.to_vec() },
            &ObserveObservation::Fire { net: "clock.tick".into(), at: at(0) },
            &ObserveObservation::Fire { net: "cross".into(), at: at(0) },
            &ObserveObservation::Fire { net: "ff.rise".into(), at: at(0) },
            &ObserveObservation::Commit { instance: "clock".into(), reaction: 0, statement: 0, made: at(0), due: Some((DigitalTick(20 * NS), 0)) },
            &ObserveObservation::Commit { instance: "clock".into(), reaction: 0, statement: 1, made: at(0), due: Some((DigitalTick(20 * NS), 0)) },
            &ObserveObservation::Commit { instance: "cmp".into(), reaction: 0, statement: 0, made: at(0), due: Some(at(1)) },
            &ObserveObservation::Commit { instance: "ff".into(), reaction: 0, statement: 0, made: at(0), due: Some(at(1)) },
        ]
    );
    // microstep 1: q and above applied, then d defined; no event; nothing listens to d
    let step1: Vec<&ObserveObservation> = seen
        .iter()
        .filter(|o| matches!(o, ObserveObservation::Change { at: a, .. } | ObserveObservation::Fire { at: a, .. } if *a == at(1)))
        .collect();
    assert_eq!(
        step1,
        [
            &ObserveObservation::Change { net: "above".into(), at: at(1), bytes: HIGH.to_vec() },
            &ObserveObservation::Change { net: "d".into(), at: at(1), bytes: HIGH.to_vec() },
        ],
        "q took d from before the edge (still zero): no change; above and d changed after it"
    );
    assert!(seen.iter().all(|o| !matches!(o, ObserveObservation::Change { at: a, .. } | ObserveObservation::Fire { at: a, .. } if a.1 >= 2)));
    assert_eq!(out.microsteps, 2, "(10 ns, 2) has nothing pending: the loop exits");
}

#[test]
fn an_instant_that_never_goes_quiet_is_e0501_naming_the_nets() {
    // C24: a timer with a half period of zero toggles its own trigger forever
    let plan = PlanBinding::bind_by_name_with(vec![("t", Timer::handle(), vec![("out", "clk")])], TickResolution::default(), |nets| {
        let half = nets.iter_mut().find(|n| n.name == "t.half").unwrap();
        half.initial_value = 0.0f64.to_le_bytes().to_vec();
    })
    .unwrap();
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    match d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(1000)), EngineMode::default()) {
        Err(DigitalError::NotQuiet { code, tick, nets }) => {
            assert_eq!((code, tick), ("E0501", 0));
            assert_eq!(nets, ["clk", "t.tick"]);
        }
        other => panic!("expected E0501, got {other:?}"),
    }
}

#[test]
fn a_quiet_commit_does_not_start_a_microstep() {
    // C27: the counter's state is QUIET; a flip-flop's q is not
    let mut d = EngineBinding::engine(vec![
        ("c", Counter::handle(), vec![("clk", "clk"), ("n", "n")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
    ]);
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2)).unwrap();
    let first = EngineBinding::instant(&mut d, DigitalTick(1));
    assert_eq!(first.microsteps, 1, "a low clock: no edge, nothing pending");
    let out = EngineBinding::instant(&mut d, DigitalTick(2));
    assert_eq!(d.read(EngineBinding::net(&d, "n")), 1u32.to_le_bytes(), "the count applied as the instant exited");
    assert_eq!(out.microsteps, 2, "the flip-flop's q is a commit to a live net: microstep 1 ran, and the quiet n rode along");
    // the counter alone
    let mut d = EngineBinding::engine(vec![("c", Counter::handle(), vec![("clk", "clk"), ("n", "n")])]);
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(1));
    let out = EngineBinding::instant(&mut d, DigitalTick(2));
    assert_eq!(d.read(EngineBinding::net(&d, "n")), 1u32.to_le_bytes());
    assert_eq!(out.microsteps, 1, "a quiet commit starts no microstep");
}

const SETTLING: EngineMode = EngineMode { is_static: false, settle: true };

#[test]
fn a_settle_commit_is_held_until_it_is_landed() {
    // §15 S1: a commit from the settle phase with no advancing delay is held, not queued and not
    // refused; the instant reports what the analog side will read (S2)
    let mut d = SettlerRuns::settler_engine(0.0);
    d.start().unwrap();
    let out = d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), SETTLING).expect("a settle commit is held");
    assert!(d.holds_settle_commits(), "held");
    assert_eq!(d.next_due(), None, "it is due at no instant until it lands");
    assert_eq!(d.read(EngineBinding::net(&d, "out")), [0], "the net keeps its unset value (S4)");
    assert_eq!(out.settle_boundary, vec![(EngineBinding::net(&d, "out"), HIGH.to_vec())], "the boundary the next solve reads (S2)");
    // without a settle phase no reaction runs and nothing is held
    let mut d = SettlerRuns::settler_engine(0.0);
    d.start().unwrap();
    d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()).expect("SETTLE never fired");
    assert!(!d.holds_settle_commits());
}

#[test]
fn a_landed_settle_commit_fires_changed_at_microstep_0() {
    // §15 S1: landed at the next time point the commit is due at (t_next, 0), where it changes the net
    let mut d = SettlerRuns::settler_engine(0.0);
    d.start().unwrap();
    d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), SETTLING).unwrap();
    d.land_settle_commits(DigitalTick(5));
    assert!(!d.holds_settle_commits(), "landed commits are no longer held");
    assert_eq!(d.next_due(), Some(DigitalTick(5)), "due at the time point");
    d.drain_observations();
    d.run_instant(DigitalTick(5), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()).unwrap();
    assert_eq!(d.read(EngineBinding::net(&d, "out")), HIGH, "the commit applied");
    let seen = d.drain_observations();
    assert!(seen.contains(&ObserveObservation::Change { net: "out".into(), at: (DigitalTick(5), 0), bytes: HIGH.to_vec() }), "changed at (t_next, 0): {seen:?}");
}

#[test]
fn a_dropped_settle_commit_never_applies() {
    // §15 S6: at the stop time the held commits are dropped
    let mut d = SettlerRuns::settler_engine(0.0);
    d.start().unwrap();
    d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), SETTLING).unwrap();
    d.drop_settle_commits();
    assert!(!d.holds_settle_commits());
    d.land_settle_commits(DigitalTick(5));
    assert_eq!(d.next_due(), None, "nothing to land");
    assert_eq!(d.read(EngineBinding::net(&d, "out")), [0], "it never applied");
}

#[test]
fn a_settle_commit_with_an_advancing_delay_is_an_ordinary_commit() {
    // §15 S7: a delay that advances time is queued at its time, never held
    let mut d = SettlerRuns::settler_engine(1e-9);
    d.start().unwrap();
    let out = d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), SETTLING).expect("a delayed settle commit");
    assert!(!d.holds_settle_commits());
    assert!(out.settle_boundary.is_empty());
    assert_eq!(d.next_due(), Some(DigitalTick(NS)));
}

#[test]
fn a_guarded_settle_event_fires_in_the_settle_phase() {
    // §15 step 4 and §13 rules 1, 14, 17: the settle phase fires `SETTLE`, runs the discrete
    // functions of its cone (V2), so `settle && en.high()` fires its event pin, and its reaction
    // runs; the guard decides
    let settle = EngineMode { is_static: false, settle: true };
    let run = |en: &[u8], mode: EngineMode| {
        let mut d = SettlerRuns::settle_event_engine(1e-9, vec![]);
        d.start().unwrap();
        d.host_commit(EngineBinding::net(&d, "en"), 0, en, DigitalTick(0)).unwrap();
        d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), mode).expect("the instant runs");
        (d.next_due(), CallCounts::of("settle_event").1)
    };
    CallCounts::reset();
    assert_eq!(run(&HIGH, settle), (Some(DigitalTick(NS)), 1), "the guard holds: the event fired and its commit is due 1 ns on");
    CallCounts::reset();
    assert_eq!(run(&LOW, settle), (None, 0), "the guard is false: the event did not fire");
    CallCounts::reset();
    assert_eq!(run(&HIGH, EngineMode::default()), (None, 0), "no settle phase: SETTLE never fired");
}

#[test]
fn a_reaction_in_the_settle_phase_is_on_settle_whatever_its_head() {
    // §13 rule 14, D4: the reaction listens to the private event pin `seen`, not to `SETTLE`, yet it
    // runs in the settle phase, so a commit with no advancing delay is a settle commit (S1): held
    let mut d = SettlerRuns::settle_event_engine(0.0, vec![]);
    d.start().unwrap();
    d.host_commit(EngineBinding::net(&d, "en"), 0, &HIGH, DigitalTick(0)).unwrap();
    d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), SETTLING).expect("the commit is held");
    assert!(d.holds_settle_commits(), "held, not applied and not refused");
    assert_eq!(d.next_due(), None);
}

#[test]
fn settle_records_carry_the_last_microstep_index() {
    // §19 Resolution, V1, D3: the settle phase records under (t, n), n the last microstep the
    // instant ran. A rising clock makes the flip-flop commit `q` into microstep 1, so n = 1
    let mut d = SettlerRuns::settle_event_engine(1e-9, vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0)); // the inits, `delay` included, apply at (0, 0)
    d.host_commit(EngineBinding::net(&d, "en"), 0, &HIGH, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(1));
    d.drain_observations();
    let out = d.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), EngineMode { is_static: false, settle: true }).expect("runs");
    assert_eq!(out.microsteps, 2, "the loop ran microsteps 0 and 1");
    let seen = d.drain_observations();
    let at = (DigitalTick(2), 1);
    assert!(seen.contains(&ObserveObservation::Fire { net: "global:12".into(), at }), "SETTLE fires at (t, n): {seen:?}");
    assert!(seen.contains(&ObserveObservation::Fire { net: "s.seen".into(), at }), "the settle event fires at (t, n): {seen:?}");
    assert!(
        seen.iter().any(|o| matches!(o, ObserveObservation::Commit { instance, made, .. } if instance == "s" && *made == at)),
        "its commit is made at (t, n): {seen:?}"
    );
    assert!(seen.iter().all(|o| !matches!(o, ObserveObservation::Fire { at: (_, n), .. } if *n > 1)), "nothing is stamped past n: {seen:?}");
}

#[test]
fn a_record_from_the_settle_phase_is_stamped_with_the_last_microstep() {
    // §19 rules 7 and 8: a record from the settle phase carries the time point's `t` and the index
    // of its last microstep. It is observed where it is made and is no settle commit (§15 S1), so
    // `on settle() { emit(..) }` neither fails nor waits for the next time point. A rising clock makes
    // the instant run microsteps 0 and 1, so the record is at `(t, 1)`.
    let mut d = EngineBinding::engine(vec![
        ("sr", SettleRecorder::handle(), vec![("log", "log")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
    ]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(1));
    d.drain_observations();
    d.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), EngineMode { is_static: false, settle: true }).expect("a record is no settle commit");
    let seen = d.drain_observations();
    let records: Vec<&ObserveObservation> = seen.iter().filter(|o| matches!(o, ObserveObservation::Record { .. })).collect();
    assert_eq!(records, [&ObserveObservation::Record { stream: "sr.log".into(), reaction: 0, statement: 0, at: (DigitalTick(2), 1), bytes: vec![7] }], "{seen:?}");
    assert_eq!(d.next_due(), None, "the record applied as the instant exited: nothing stays due at this tick");
}

#[test]
fn an_instant_reports_boundary_fired_and_final() {
    // C33: the sampler reads its sample; `out` is read by the analog side; the stub finishes
    let plan = PlanBinding::bind_by_name_with(
        vec![
            ("sm", Sampler::handle(), vec![("v", "node"), ("go", "g"), ("s", "out")]),
            ("o", Odd::handle(), vec![("e1", "fin")]),
        ],
        TickResolution::default(),
        |nets| nets.iter_mut().find(|n| n.name == "out").unwrap().analog_reads = true,
    )
    .unwrap();
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    d.fire(EngineBinding::net(&d, "g"), DigitalTick(7)).unwrap();
    d.fire(EngineBinding::net(&d, "fin"), DigitalTick(7)).unwrap();
    let out = d.run_instant(DigitalTick(7), &[2.5], EngineHorizon::uniform(DigitalTick(100)), EngineMode::default()).unwrap();
    assert_eq!(out.boundary, [(EngineBinding::net(&d, "out"), MicrostepReading::real(2.5).to_vec())], "the sample went through the reaction");
    let mut want = vec![EngineBinding::net(&d, "g"), EngineBinding::net(&d, "fin")];
    want.sort();
    assert_eq!(out.fired, want);
    assert!(out.finish, "the Odd reaction on e1 returned FINISH");
    assert!(!out.host_param_write);
    // a host write to a PARAM net is reported
    let mut d = EngineBinding::engine(vec![("s", Settler::handle(), vec![("out", "out")])]);
    d.host_commit(EngineBinding::net(&d, "s.delay"), 0, &2e-9f64.to_le_bytes(), DigitalTick(3)).unwrap();
    assert!(EngineBinding::instant(&mut d, DigitalTick(3)).host_param_write);
}

#[test]
fn two_commits_to_one_net_settle_to_one_write() {
    // DSV-01 AC 1 (§12.1.1, §12.1.2): the commits of a microstep apply together, the later one
    // winning each byte it writes. `d` holds [0]; LOW ([0]) then HIGH ([1]) settle to HIGH: one
    // write, one change
    let mut d = EngineBinding::engine(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    assert_eq!(d.read(EngineBinding::net(&d, "d")), [0]);
    d.drain_observations();
    let t = DigitalTick(5 * NS);
    d.host_commit(EngineBinding::net(&d, "d"), 0, &LOW, t).unwrap();
    d.host_commit(EngineBinding::net(&d, "d"), 0, &HIGH, t).unwrap();
    EngineBinding::instant(&mut d, t);
    assert_eq!(d.read(EngineBinding::net(&d, "d")), HIGH, "the later commit wins its byte");
    let seen = d.drain_observations();
    assert_eq!(MicrostepReading::changes(&seen, "d", t, 0), vec![HIGH.to_vec()], "one change, to the settled value: {seen:?}");
}

#[test]
fn a_commit_undone_in_its_microstep_is_no_change() {
    // DSV-01 AC 2 (§8.2.3, §12.1.18): clk holds HIGH; LOW then HIGH in one microstep settle to
    // HIGH, the value it had: no change, CHANGED reads false, so the flip-flop's rising edge (it
    // reads VALUE, PREVIOUS and CHANGED) does not fire and q keeps the d sampled before
    CallCounts::reset();
    let mut d = EngineBinding::engine(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.host_commit(EngineBinding::net(&d, "d"), 0, &LOW, DigitalTick(NS)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(NS)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(NS));
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2 * NS)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(2 * NS));
    assert_eq!(d.read(EngineBinding::net(&d, "q")), LOW, "the edge at 2 ns sampled d = LOW");
    let sampled = CallCounts::of("dff").1;
    assert_eq!(sampled, 1, "one rising edge so far");
    d.host_commit(EngineBinding::net(&d, "d"), 0, &HIGH, DigitalTick(3 * NS)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(3 * NS));
    d.drain_observations();

    let t = DigitalTick(4 * NS);
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, t).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, t).unwrap();
    EngineBinding::instant(&mut d, t);
    let seen = d.drain_observations();
    assert_eq!(d.read(EngineBinding::net(&d, "clk")), HIGH);
    assert!(MicrostepReading::changes(&seen, "clk", t, 0).is_empty(), "the settled clk is the one before: no change: {seen:?}");
    assert!(
        !seen.iter().any(|o| matches!(o, ObserveObservation::Fire { net, .. } if net == "ff.rise")),
        "no edge fired: {seen:?}"
    );
    assert_eq!(CallCounts::of("dff").1, sampled, "the flip-flop did not sample again");
    assert_eq!(d.read(EngineBinding::net(&d, "q")), LOW, "q did not take d = HIGH");
}

#[test]
fn a_settled_change_is_one_observation() {
    // DSV-01 AC 3: clk holds LOW; HIGH, LOW, HIGH in one microstep settle to HIGH: one change,
    // to HIGH, with PREVIOUS = LOW (the value before the microstep), so the rising edge fires
    // once and q samples d
    CallCounts::reset();
    let mut d = EngineBinding::engine(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.host_commit(EngineBinding::net(&d, "d"), 0, &HIGH, DigitalTick(NS)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(NS)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(NS));
    d.drain_observations();

    let t = DigitalTick(2 * NS);
    for bytes in [HIGH, LOW, HIGH] {
        d.host_commit(EngineBinding::net(&d, "clk"), 0, &bytes, t).unwrap();
    }
    EngineBinding::instant(&mut d, t);
    let seen = d.drain_observations();
    assert_eq!(MicrostepReading::changes(&seen, "clk", t, 0), vec![HIGH.to_vec()], "one change, to HIGH: {seen:?}");
    let rises = seen.iter().filter(|o| matches!(o, ObserveObservation::Fire { net, .. } if net == "ff.rise")).count();
    assert_eq!(rises, 1, "PREVIOUS is LOW, VALUE HIGH: one rising edge");
    assert_eq!(CallCounts::of("dff").1, 1);
    assert_eq!(d.read(EngineBinding::net(&d, "q")), HIGH, "q sampled d");
}

/// Copies the `PREVIOUS` of its input `x` to `p`.
/// pins: x=0, p=1 (PORT F64);  fn 0 "prev": reads [x.VALUE, x.PREVIOUS] writes [p]
struct Previous;
static PREVIOUS_MODULE: std::sync::OnceLock<piperine_abi::raw::RawDeviceType> = std::sync::OnceLock::new();

impl DeviceImplementation for Previous {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: std::sync::OnceLock<SharedShape> = std::sync::OnceLock::new();
        ShapeParts::shape_of(&SHAPE, MicrostepReading::previous_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Previous, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let previous = frame.read::<f64>(ReadPosition::at(1))?;
        frame.write(WritePosition::at(0), &previous)
    }
}

#[test]
fn previous_is_the_value_before_the_microstep() {
    // DSV-01 AC 3 (§8.2.3): x holds 1.0; 2.0 then 3.0 in one microstep settle to 3.0, and
    // PREVIOUS reads 1.0, the value before the microstep, not 2.0, the commit before the last
    let handle = piperine_abi::caller::DeviceHandle::create(ShapeParts::module_of::<Previous>(&PREVIOUS_MODULE, "Previous"), &[]).expect("creates");
    let mut d = EngineBinding::engine(vec![("pv", handle, vec![("x", "x"), ("p", "p")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    let f = |d: &EngineDigital, name: &str| f64::from_le_bytes(d.read(EngineBinding::net(d, name)).try_into().expect("an F64"));
    d.host_commit(EngineBinding::net(&d, "x"), 0, &1.0f64.to_le_bytes(), DigitalTick(NS)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(NS));
    assert_eq!(f(&d, "p"), 0.0, "x went from 0.0 to 1.0");
    d.drain_observations();
    let t = DigitalTick(2 * NS);
    for v in [2.0f64, 3.0] {
        d.host_commit(EngineBinding::net(&d, "x"), 0, &v.to_le_bytes(), t).unwrap();
    }
    EngineBinding::instant(&mut d, t);
    assert_eq!(f(&d, "x"), 3.0, "the later commit wins");
    assert_eq!(f(&d, "p"), 1.0, "PREVIOUS is the value before the microstep");
    let seen = d.drain_observations();
    assert_eq!(MicrostepReading::changes(&seen, "x", t, 0), vec![3.0f64.to_le_bytes().to_vec()], "one change, to 3.0: {seen:?}");
}

/// Commits when `go` fires: statement `i` does `out <- value` one microstep later with a plain
/// `commit`. One device, so the commits are the statements of one reaction (a net has one
/// writer, P1) and C2 orders them by statement.
/// pins: go=0 (PORT event); out=1 (PORT BIT)   reaction 0: on [go] writes [S0 {out}, S1 {out}, ..]
struct Driver {
    commits: Vec<Vec<u8>>,
    shape: SharedShape,
}

impl Driver {
    /// A driver of `commits` to a `BIT`, leaked so its module can borrow it.
    fn handle(commits: &[[u8; 1]]) -> piperine_abi::caller::DeviceHandle {
        Driver::on(&BIT, commits.iter().map(|value| value.to_vec()).collect())
    }

    /// A driver of `commits` to a pin of `layout`.
    fn on(layout: &'static ShapeLayout<'static>, commits: Vec<Vec<u8>>) -> piperine_abi::caller::DeviceHandle {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", layout, Linkage::port(1)));
        let mut drive = ReactionSpecification::new("drive");
        drive.triggered_by(go);
        for value in &commits {
            drive.commit_site(CommitSiteSpecification::discrete_pin(out, 0, value.len() as u32));
        }
        builder.reaction(drive);
        let driver: &'static Driver = Box::leak(Box::new(Driver { commits, shape: builder.freeze().expect("the driver freezes") }));
        let module: &'static piperine_abi::raw::RawDeviceType = Box::leak(Box::new(RawDeviceType::made_by("Driver", driver)));
        piperine_abi::caller::DeviceHandle::create(module, &[]).expect("creates")
    }
}

impl DeviceFactory for Driver {
    type Instance = Vec<Vec<u8>>;

    fn default_shape(&self) -> &SharedShape {
        &self.shape
    }

    fn create(&self, _: &ParameterValues<'_>) -> Result<(Self::Instance, SharedShape), Fault> {
        Ok((self.commits.clone(), self.shape.clone()))
    }

    fn evaluate(_: &Self::Instance, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(commits: &Self::Instance, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        for (statement, value) in commits.iter().enumerate() {
            frame.commit_site(CommitSiteIndex::at(statement as u32)).commit_bytes_at(0, value, 0.0)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn the_last_plain_commit_of_a_microstep_is_the_value() {
    // ABI §9.2: the commits of one microstep apply in statement order and the later one wins
    assert_eq!(MicrostepReading::driven(HIGH, &[LOW]).0, LOW);
    assert_eq!(MicrostepReading::driven(LOW, &[LOW, HIGH]).0, HIGH, "the later commit wins");
    assert_eq!(MicrostepReading::driven(LOW, &[HIGH, LOW]).0, LOW, "the later commit wins");
}

#[test]
fn a_commit_equal_to_the_value_fires_no_change() {
    // §8.2.3: a commit equal to the net's value is no change, so `changed()` stays false and no
    // change is observed; one that differs is one change
    let (value, seen) = MicrostepReading::driven(HIGH, &[HIGH]);
    assert_eq!(value, HIGH);
    assert!(MicrostepReading::changes(&seen, "q", DigitalTick(2 * NS), 1).is_empty(), "no change observed: {seen:?}");
    let (value, seen) = MicrostepReading::driven(HIGH, &[LOW]);
    assert_eq!(value, LOW);
    assert_eq!(MicrostepReading::changes(&seen, "q", DigitalTick(2 * NS), 1), vec![LOW.to_vec()], "{seen:?}");
}

#[test]
fn a_plain_commit_to_a_layout_without_a_known_byte_writes_its_bytes() {
    // ABI §3.1: an `F64` pin holds the value only; a commit writes its eight bytes, as every
    // commit does
    let value = 1.0f64.to_le_bytes().to_vec();
    let handle = Driver::on(&F64, vec![value.clone()]);
    let mut d = EngineBinding::engine(vec![("d", handle, vec![("go", "go"), ("out", "q")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    let t = DigitalTick(NS);
    d.host_commit(EngineBinding::net(&d, "go"), 0, &[], t).unwrap();
    EngineBinding::instant(&mut d, t);
    assert_eq!(d.read(EngineBinding::net(&d, "q")).to_vec(), value);
}

#[test]
fn a_reopened_instant_settles_at_its_last_microstep() {
    // §19 Resolution, §15.2 rule 4: the owner may run an instant without its settle phase and run the
    // phase afterwards. `reopen(at, false)` resumes at the last microstep the instant ran, so the
    // record of the settle phase is stamped `(t, 1)` as in one run, not `(t, 0)` of a fresh loop.
    let mut d = EngineBinding::engine(vec![
        ("sr", SettleRecorder::handle(), vec![("log", "log")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
    ]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(1));
    d.drain_observations();
    let quiet = d.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), EngineMode { is_static: false, settle: false }).expect("runs");
    assert_eq!(quiet.microsteps, 2, "microsteps 0 and 1");
    d.reopen(DigitalTick(2), false);
    d.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), EngineMode { is_static: false, settle: true }).expect("the settle phase");
    let seen = d.drain_observations();
    let records: Vec<&ObserveObservation> = seen.iter().filter(|o| matches!(o, ObserveObservation::Record { .. })).collect();
    assert_eq!(records, [&ObserveObservation::Record { stream: "sr.log".into(), reaction: 0, statement: 0, at: (DigitalTick(2), 1), bytes: vec![7] }], "{seen:?}");
}

#[test]
fn a_firing_after_a_reopened_instant_is_due_at_the_next_microstep() {
    // §15.2 rule 4: a crossing only a retaken solution makes fires at the next microstep of `t`. The
    // first crossing fires at (t, 0) and its commit applies at (t, 1), so the next one fires at (t, 2).
    let mut d = EngineBinding::engine(vec![("cmp", Setter::handle(), vec![("up", "cross"), ("out", "above")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(2)).unwrap();
    let first = EngineBinding::instant(&mut d, DigitalTick(2));
    assert_eq!(first.microsteps, 2, "microsteps 0 and 1");
    d.drain_observations();
    d.reopen(DigitalTick(2), true);
    d.fire(EngineBinding::net(&d, "cross"), DigitalTick(2)).unwrap();
    d.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), EngineMode { is_static: false, settle: false }).expect("the next round");
    let seen = d.drain_observations();
    assert!(seen.contains(&ObserveObservation::Fire { net: "cross".into(), at: (DigitalTick(2), 2) }), "{seen:?}");
    assert!(!seen.iter().any(|o| matches!(o, ObserveObservation::Fire { at: (_, 0), .. })), "nothing restarts at microstep 0: {seen:?}");
}

#[test]
fn a_reopened_instant_with_nothing_due_keeps_its_last_microstep() {
    // §15 step 3.4, §19 rule 1: the loop goes on only while something is pending, so a round that fires nothing has no
    // microstep of its own: the settle phase after it is stamped with the last one the instant ran, 1
    let mut d = EngineBinding::engine(vec![
        ("sr", SettleRecorder::handle(), vec![("log", "log")]),
        ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
    ]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &LOW, DigitalTick(1)).unwrap();
    d.host_commit(EngineBinding::net(&d, "clk"), 0, &HIGH, DigitalTick(2)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(1));
    d.drain_observations();
    let round = |d: &mut EngineDigital, settle: bool| {
        d.run_instant(DigitalTick(2), &[], EngineHorizon::uniform(DigitalTick(10 * NS)), EngineMode { is_static: true, settle }).expect("runs")
    };
    assert_eq!(round(&mut d, false).microsteps, 2, "microsteps 0 and 1");
    d.reopen(DigitalTick(2), true);
    let quiet = round(&mut d, false);
    assert_eq!((quiet.microsteps, quiet.boundary.len()), (2, 0), "nothing was due at microstep 2");
    d.reopen(DigitalTick(2), false);
    round(&mut d, true);
    let seen = d.drain_observations();
    let stamps: Vec<_> = seen.iter().filter_map(|o| if let ObserveObservation::Record { at, .. } = o { Some(*at) } else { None }).collect();
    assert_eq!(stamps, [(DigitalTick(2), 1)], "{seen:?}");
}

/// A pulser on `seat` (read by the analog side) and a settler on `late`, for the passing values of
/// an instant.
struct PulseBench;

impl PulseBench {
    /// The engine, started and past its first instant; `go` fires the pulse at tick 7.
    fn engine() -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(
            vec![("p", PulseGenerator::handle(), vec![("up", "go"), ("out", "seat")]), ("s", Settler::handle(), vec![("out", "late")])],
            TickResolution::default(),
            |nets| nets.iter_mut().find(|n| n.name == "seat").unwrap().analog_reads = true,
        )
        .expect("binds");
        let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(7)).unwrap();
        d
    }
}

#[test]
fn a_pulse_of_a_net_the_analog_side_reads_is_reported_as_passing() {
    // docs/spec §15.2 rule 4: `seat` is high at the end of microstep 1 and low again at microstep
    // 2. The instant leaves it where it began, so the high it passed through is reported for the
    // owner to retake the step on, and the settle phase is left to follow that retake
    let mut d = PulseBench::engine();
    let out = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), SETTLING).expect("the pulse runs");
    let seat = EngineBinding::net(&d, "seat");
    assert_eq!(d.read(seat), LOW, "the pulse ends where it began");
    assert_eq!(out.microsteps, 3, "fire, high, low");
    assert_eq!(out.boundary, [(seat, LOW.to_vec())], "what the instant leaves behind");
    assert_eq!(out.passing, [(seat, HIGH.to_vec())], "the value it passed through");
    assert!(!d.holds_settle_commits(), "the settle phase has not run");
    // in an equilibrium nothing is retaken: nothing passes and the settle phase runs
    let mut d = PulseBench::engine();
    let out = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), EngineMode { is_static: true, settle: true }).unwrap();
    assert!(out.passing.is_empty(), "{:?}", out.passing);
    assert!(d.holds_settle_commits(), "the settle phase ran");
}

#[test]
fn a_pulse_of_an_element_of_an_array_net_is_passing_as_its_windows() {
    // docs/spec §15.2 rule 4 on an array net: `p` pulses element 1 of `lines` (4 elements). The analog side reads the
    // net as its windows, so the value passed through is those windows with element 1 high, and an element outside
    // every window passes nothing the analog side sees.
    let run = |windows: Vec<(u64, u64)>| {
        let lines = DigitalNetSpec { analog_reads: true, analog_windows: windows, ..DigitalNetSpec::array("lines", 1, 1, 4) };
        let nets = vec![lines, DigitalNetSpec::event("go"), DigitalNetSpec::event("p.rise")];
        let (lines, go, rise) = (DigitalNetId(0), DigitalNetId(1), DigitalNetId(2));
        let pulser = piperine_digital_solver::plan::DigitalInstancePlan {
            path: "p".into(),
            handle: PulseGenerator::handle(),
            pins: piperine_digital_solver::pin_tables::PinTables {
                continuous: Vec::new(),
                discrete: vec![piperine_digital_solver::plan::DigitalBinding::ArrayElement { net: lines, element: 1 }],
                event: vec![piperine_digital_solver::plan::DigitalBinding::Net(go), piperine_digital_solver::plan::DigitalBinding::Net(rise)],
            },
        };
        let plan = piperine_digital_solver::plan::DigitalPlan::bind(nets, vec![pulser], TickResolution::default()).expect("binds");
        let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d.fire(go, DigitalTick(7)).unwrap();
        let out = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), SETTLING).expect("the pulse runs");
        assert_eq!(d.read_element(lines, 1), LOW, "the pulse ends where it began");
        (lines, out)
    };
    // the windows' bytes with element 1 at `value`: one byte per element of each window, in window order
    let windows_with = |windows: &[(u64, u64)], value: u8| -> Vec<u8> {
        windows.iter().flat_map(|&(first, length)| (first..first + length).map(move |element| if element == 1 { value } else { LOW[0] })).collect()
    };
    for windows in [vec![(0, 4)], vec![(1, 1)], vec![(2, 2), (0, 2)]] {
        let (lines, out) = run(windows.clone());
        assert_eq!(out.boundary, [(lines, windows_with(&windows, LOW[0]))], "what the instant leaves behind, windows {windows:?}");
        assert_eq!(out.passing, [(lines, windows_with(&windows, HIGH[0]))], "the high element 1 passed through, windows {windows:?}");
    }
    let (_, out) = run(vec![(2, 2)]);
    assert!(out.passing.is_empty(), "element 1 is in no window: {:?}", out.passing);
}

#[test]
fn a_net_that_changes_once_passes_through_nothing() {
    // docs/spec §15.2 rule 4: a change the instant keeps is read by the first step after it, and
    // only that step; the settle phase runs in the instant
    let plan = PlanBinding::bind_by_name_with(
        vec![("u", Setter::handle(), vec![("up", "go"), ("out", "seat")]), ("s", Settler::handle(), vec![("out", "late")])],
        TickResolution::default(),
        |nets| nets.iter_mut().find(|n| n.name == "seat").unwrap().analog_reads = true,
    )
    .expect("binds");
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(7)).unwrap();
    let out = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), SETTLING).unwrap();
    assert_eq!(out.boundary, [(EngineBinding::net(&d, "seat"), HIGH.to_vec())]);
    assert!(out.passing.is_empty(), "{:?}", out.passing);
    assert!(d.holds_settle_commits(), "the settle phase ran");
}

/// Two pulsers whose instant a host waiter suspends, for the passing record of a whole instant.
struct SuspendedPulse;

impl SuspendedPulse {
    /// `p` pulses `seat` (read by the analog side) from `go`, `q` pulses `seat2` from `go2`, and a
    /// settler holds a commit when the settle phase runs. `q_up` is the net `q` rises from.
    fn engine(q_up: &str) -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(
            vec![
                ("p", PulseGenerator::handle(), vec![("up", "go"), ("out", "seat")]),
                ("q", PulseGenerator::handle(), vec![("up", q_up), ("out", "seat2")]),
                ("s", Settler::handle(), vec![("out", "late")]),
            ],
            TickResolution::default(),
            |nets| nets.iter_mut().find(|n| n.name == "seat").unwrap().analog_reads = true,
        )
        .expect("binds");
        let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d
    }

    /// Runs one part of the instant at tick 7.
    fn part(d: &mut EngineDigital) -> piperine_digital_solver::engine::EngineOutcome {
        d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), SETTLING).expect("the part runs")
    }
}

#[test]
fn a_pulse_split_by_a_host_suspension_is_still_passing() {
    // docs/spec §15.2 rule 4: the host waits on `go` and `go2`. The instant stops after microstep 0
    // (go fired), the host fires `go2` there, and it stops again after microstep 1, where `seat` is
    // high; `seat` falls in the third part. The record spans the parts, so the last one reports the
    // high it passed through, and the settle phase is left to the owner
    let mut d = SuspendedPulse::engine("go2");
    let (go, go2, seat) = (EngineBinding::net(&d, "go"), EngineBinding::net(&d, "go2"), EngineBinding::net(&d, "seat"));
    EngineBinding::watch(&mut d, &[go, go2]);
    d.fire(go, DigitalTick(7)).unwrap();
    let first = SuspendedPulse::part(&mut d);
    assert_eq!((EngineBinding::suspended(&first), first.passing.clone()), (vec![0], vec![]), "suspended after go");
    d.fire(go2, DigitalTick(7)).unwrap();
    let second = SuspendedPulse::part(&mut d);
    assert_eq!(EngineBinding::suspended(&second), [1], "suspended after go2");
    assert_eq!(second.boundary, [(seat, HIGH.to_vec())], "seat is high at the end of microstep 1");
    let third = SuspendedPulse::part(&mut d);
    assert!(third.host_stop.is_none());
    assert_eq!(third.boundary, [(seat, LOW.to_vec())], "seat falls in the last part");
    assert_eq!(third.passing, [(seat, HIGH.to_vec())], "the high it passed through, across the suspension");
    assert!(!d.holds_settle_commits(), "the settle phase has not run in any part");
}

#[test]
fn a_part_after_the_pulse_leaves_the_settle_phase_to_the_owner() {
    // docs/spec §15.2 rule 4 ("the settle phase runs once"): `seat` rises and falls in the first
    // part, which stops after microstep 2 for the host's waiter on `q.rise`; the second part passes
    // nothing of its own. It still reports the pulse of the instant and does not run the settle
    // phase, which the owner runs once after reading it
    let mut d = SuspendedPulse::engine("p.rise");
    let (go, seat) = (EngineBinding::net(&d, "go"), EngineBinding::net(&d, "seat"));
    let q_rise = EngineBinding::net(&d, "q.rise");
    EngineBinding::watch(&mut d, &[q_rise]);
    d.fire(go, DigitalTick(7)).unwrap();
    let first = SuspendedPulse::part(&mut d);
    assert_eq!(EngineBinding::suspended(&first), [0], "suspended after microstep 2");
    assert_eq!(first.passing, [(seat, HIGH.to_vec())], "seat rose and fell in the first part");
    let second = SuspendedPulse::part(&mut d);
    assert!(second.host_stop.is_none());
    assert_eq!(second.passing, [(seat, HIGH.to_vec())], "the instant's pulse, reported by its last part");
    assert!(!d.holds_settle_commits(), "the settle phase did not run in the instant");
}

#[test]
fn a_reopened_instant_reports_only_what_passes_after_the_reading() {
    // docs/spec §15.2 rule 4: a Pulser on `go` clocks a Dff whose `d` is `!q`; both `clk` and `q`
    // are read by the analog side. Round 1 pulses `clk` (passed through high) and toggles `q` to 1.
    // The owner reads that and reopens the instant; in round 2 `go` fires again, `clk` pulses again
    // and `q` toggles back to 0, once. Round 2 reports `clk`'s high and `q` at 0: never `q` at 1,
    // which round 1's reading already read
    let plan = PlanBinding::bind_by_name_with(
        vec![
            ("p", PulseGenerator::handle(), vec![("up", "go"), ("out", "clk")]),
            ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")]),
            ("i", Inverter::handle(), vec![("a", "q"), ("y", "d")]),
        ],
        TickResolution::default(),
        |nets| {
            for name in ["clk", "q"] {
                nets.iter_mut().find(|n| n.name == name).unwrap().analog_reads = true;
            }
        },
    )
    .expect("binds");
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    let (go, clk, q) = (EngineBinding::net(&d, "go"), EngineBinding::net(&d, "clk"), EngineBinding::net(&d, "q"));
    d.fire(go, DigitalTick(7)).unwrap();
    let first = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), EngineMode::default()).unwrap();
    assert_eq!(d.read(q), HIGH, "q toggled to 1");
    assert_eq!(first.passing, [(clk, HIGH.to_vec()), (q, HIGH.to_vec())], "round 1: clk passed high, q at 1");
    d.reopen(DigitalTick(7), true);
    d.fire(go, DigitalTick(7)).unwrap();
    let second = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), EngineMode::default()).unwrap();
    assert_eq!(d.read(q), LOW, "q toggled back to 0");
    assert_eq!(second.passing, [(clk, HIGH.to_vec()), (q, LOW.to_vec())], "round 2: clk passed high again, q read at 0");
    // without the second pulse, round 2's single change of q passes through nothing
    d.reopen(DigitalTick(7), true);
    d.host_commit(q, 0, &HIGH, DigitalTick(7)).unwrap();
    let third = d.run_instant(DigitalTick(7), &[], EngineHorizon::uniform(DigitalTick(100)), EngineMode::default()).unwrap();
    assert!(third.passing.is_empty(), "a single change after a reading: {:?}", third.passing);
}

/// A recorder on `go`, whose records are commits to a net that keeps nothing alive, a recorder of the settle phase and an
/// inverter of `a`, in an instant a host waiter on `go` may suspend.
struct WaitedRecorder;

impl WaitedRecorder {
    /// The engine at the end of the instant 0, its observations drained; with `waited` the host waits on `go`.
    fn engine(waited: bool) -> EngineDigital {
        let mut d = EngineBinding::engine(vec![
            ("r", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")]),
            ("sr", SettleRecorder::handle(), vec![("log", "settled")]),
            ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ]);
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d.drain_observations();
        if waited {
            let go = EngineBinding::net(&d, "go");
            EngineBinding::watch(&mut d, &[go]);
        }
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(7)).unwrap();
        d
    }

    /// The places of the records of `stream` in `seen`.
    fn places(seen: &[ObserveObservation], stream: &str) -> Vec<(DigitalTick, u32)> {
        seen.iter().filter_map(|o| if let ObserveObservation::Record { stream: of, at, .. } = o { (of == stream).then_some(*at) } else { None }).collect()
    }
}

#[test]
fn a_host_that_answers_with_nothing_leaves_the_microsteps_as_they_were() {
    // §15 step 3.4, §19 rule 1: `go` fires in microstep 0 and what the recorder commits keeps nothing alive, so the instant
    // has one microstep, whether or not a host waiter stops it there: its settle phase records at (7, 0)
    let mut alone = WaitedRecorder::engine(false);
    assert_eq!(SuspendedPulse::part(&mut alone).microsteps, 1);
    let unwatched = alone.drain_observations();
    assert_eq!(WaitedRecorder::places(&unwatched, "sr.log"), [(DigitalTick(7), 0)], "{unwatched:?}");

    let mut d = WaitedRecorder::engine(true);
    assert_eq!(EngineBinding::suspended(&SuspendedPulse::part(&mut d)), [0], "suspended after microstep 0");
    let rest = SuspendedPulse::part(&mut d);
    assert_eq!((rest.microsteps, rest.host_stop.is_some()), (1, false), "no microstep 1");
    assert_eq!(d.last_microstep(), 0);
    assert_eq!(d.drain_observations(), unwatched, "the records and their places are those of the run no host waits in");
    assert_eq!(d.next_due(), None, "what the recorder committed applied as the instant exited");

    // a write of the host's is due at the next microstep (ABI Annex D), which is then the last
    let mut written = WaitedRecorder::engine(true);
    SuspendedPulse::part(&mut written);
    written.host_commit(EngineBinding::net(&written, "a"), 0, &HIGH, DigitalTick(7)).unwrap();
    assert_eq!(SuspendedPulse::part(&mut written).microsteps, 2);
    let seen = written.drain_observations();
    assert_eq!(WaitedRecorder::places(&seen, "sr.log"), [(DigitalTick(7), 1)], "{seen:?}");
}

/// The settler engines the microstep tests run: one with an analog reader and one with a settle event.
struct SettlerRuns;

impl SettlerRuns {
    /// A `settler` design whose `out` the analog side reads, with its `delay` set to `delay` seconds.
    fn settler_engine(delay: f64) -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(vec![("s", Settler::handle(), vec![("out", "out")])], TickResolution::default(), |nets| {
            nets.iter_mut().find(|n| n.name == "s.delay").unwrap().initial_value = delay.to_le_bytes().to_vec();
            nets.iter_mut().find(|n| n.name == "out").unwrap().analog_reads = true;
        })
        .expect("binds");
        EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default())
    }

    /// The nets of a settle-event design whose delay is `delay` seconds (the shape's default is 0).
    fn settle_event_engine(delay: f64, extra: Vec<Placed<'_>>) -> EngineDigital {
        let mut devices = vec![("s", SettleEvent::handle(), vec![("en", "en"), ("out", "out")])];
        devices.extend(extra);
        let plan = PlanBinding::bind_by_name_with(devices, TickResolution::default(), |nets| {
            nets.iter_mut().find(|n| n.name == "s.delay").expect("the delay net").initial_value = delay.to_le_bytes().to_vec();
        })
        .expect("binds");
        EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default())
    }
}

/// What a microstep is read as: real bytes, the changes of a net, the previous shape and the nets driven.
struct MicrostepReading;

impl MicrostepReading {
    /// The real helper `real`.
    fn real(v: f64) -> [u8; 8] {
        v.to_le_bytes()
    }

    /// The `Change` observations of net `name` at instant `(t, n)`.
    fn changes(seen: &[ObserveObservation], name: &str, t: DigitalTick, n: u32) -> Vec<Vec<u8>> {
        seen.iter()
            .filter_map(|o| match o {
                ObserveObservation::Change { net, at, bytes } if net == name && *at == (t, n) => Some(bytes.clone()),
                _ => None,
            })
            .collect()
    }

    /// The previous shape helper `previous_shape`.
    fn previous_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let x = builder.discrete_pin(DiscretePinSpecification::new("x", &F64, Linkage::port(0)));
        let p = builder.discrete_pin(DiscretePinSpecification::new("p", &F64, Linkage::port(1)));
        let mut code = FunctionSpecification::new("prev").origin("instant.rs");
        code.read::<f64>(Read::discrete_pin_value(x));
        code.read::<f64>(Read::discrete_pin_previous(x));
        code.write::<f64>(Write::discrete_pin_value(p));
        builder.function(code);
        builder.freeze().expect("the previous device freezes")
    }

    /// The value of net `q` after one reaction made `commits` to it, in statement order, in one
    /// microstep, when `q` held `held` before; and what the run observed.
    fn driven(held: [u8; 1], commits: &[[u8; 1]]) -> (Vec<u8>, Vec<ObserveObservation>) {
        let mut d = EngineBinding::engine(vec![("d", Driver::handle(commits), vec![("go", "go"), ("out", "q")])]);
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d.host_commit(EngineBinding::net(&d, "q"), 0, &held, DigitalTick(NS)).unwrap();
        EngineBinding::instant(&mut d, DigitalTick(NS));
        d.drain_observations();
        let t = DigitalTick(2 * NS);
        d.host_commit(EngineBinding::net(&d, "go"), 0, &[], t).unwrap();
        EngineBinding::instant(&mut d, t);
        (d.read(EngineBinding::net(&d, "q")).to_vec(), d.drain_observations())
    }
}
