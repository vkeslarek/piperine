//! Checkpoint, restore and the observation buffer (ABI §8.5, Annex D, §4.2, §8.2, §8.3): restore
//! returns store, queue and observations byte for byte with no device call, a
//! design runs the same whatever order it was assembled in, and every change,
//! commit and record is delivered in order.

use super::engine_binding::EngineBinding;
use piperine_device_fixtures::digital::{CallCounts, Counter, DataFlipFlop, Inverter, MultiRecorder, Settler, Timer};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_digital_solver::observe::{ObservationBuffer, ObservationNames, ObservedEvent, ObserveObservation};
use piperine_digital_solver::pin_tables::{PinPlace, PinTables};
use std::sync::Arc;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;

const NS: i64 = 1_000_000;

#[test]
fn restore_returns_store_queue_and_observations_byte_for_byte() {
    // C30
    let mut d = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    EngineBinding::instant(&mut d, DigitalTick(10 * NS));
    let cp = d.checkpoint();
    let observed = d.observations().to_vec();
    let q = EngineBinding::net(&d, "q");
    let q_then = d.read(q).to_vec();
    assert!(!observed.is_empty());

    EngineBinding::instant(&mut d, DigitalTick(20 * NS));
    EngineBinding::instant(&mut d, DigitalTick(30 * NS));
    assert_ne!(d.checkpoint(), cp, "the run moved on");
    CallCounts::reset();
    d.restore(&cp);
    for device in ["timer", "dff", "inverter", "counter"] {
        assert_eq!(CallCounts::of(device), (0, 0), "restore called {device}");
    }
    assert_eq!(d.checkpoint(), cp, "store, queue and bookkeeping are as they were");
    assert_eq!(d.observations(), observed.as_slice(), "and so are the observations");
    assert_eq!(d.read(q), q_then.as_slice());

    // the run from the restored state is the run it was
    let mut fresh = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    fresh.start().unwrap();
    EngineBinding::instant(&mut fresh, DigitalTick(0));
    EngineBinding::instant(&mut fresh, DigitalTick(10 * NS));
    EngineBinding::instant(&mut d, DigitalTick(20 * NS));
    EngineBinding::instant(&mut fresh, DigitalTick(20 * NS));
    assert_eq!(d.observations(), fresh.observations());
}

#[test]
fn two_runs_give_identical_observations() {
    // C31: five instances assembled in two different insertion orders
    let mut a = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    let mut b = DividerEngine::divider(&[4, 3, 2, 1, 0]);
    DividerEngine::run_to_60nanoseconds(&mut a);
    DividerEngine::run_to_60nanoseconds(&mut b);
    let (oa, ob) = (a.drain_observations(), b.drain_observations());
    assert!(oa.len() > 50, "a real run: {} observations", oa.len());
    assert_eq!(oa, ob);
    // and the same plan twice
    let mut c = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    DividerEngine::run_to_60nanoseconds(&mut c);
    assert_eq!(c.drain_observations(), oa);
}

/// DP-P2 AC 7: while the engine runs an observation holds net ids and instance positions; it is named only where it
/// leaves the engine. The instants name nothing, `drain_events` hands the ids, and naming them gives what the named drain
/// of a twin engine gives, in the same order.
#[test]
fn an_observation_is_named_only_when_it_is_drained() {
    let run = || {
        let mut d = EngineBinding::engine(vec![
            ("r", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")]),
            ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ]);
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(3)).unwrap();
        d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(3)).unwrap();
        EngineBinding::instant(&mut d, DigitalTick(3));
        d
    };
    let mut d = run();
    let names = Arc::clone(d.plan().observation_names());
    assert_eq!(names.named_count(), 0, "two instants ran and named nothing");
    let (go, y) = (EngineBinding::net(&d, "go"), EngineBinding::net(&d, "y"));
    let events = d.drain_events();
    assert!(events.contains(&ObservedEvent::Fire { net: go, at: (DigitalTick(3), 0) }), "a firing by the net's id");
    assert!(events.contains(&ObservedEvent::Change { net: y, element: None, at: (DigitalTick(3), 0), bytes: LOW.to_vec() }), "a change by the net's id");
    assert_eq!(events.iter().filter(|e| matches!(e, ObservedEvent::Record { .. })).count(), 8, "the records by instance and pin");
    assert_eq!(names.named_count(), 0, "the drain by id names nothing either");
    let named: Vec<ObserveObservation> = events.into_iter().map(|e| names.name(e)).collect();
    assert_eq!(names.named_count(), named.len() as u64, "each observation is named once, where it is handed out");
    assert!(named.contains(&ObserveObservation::Record { stream: "r.log".into(), reaction: 0, statement: 0, at: (DigitalTick(3), 0), bytes: vec![1] }));
    assert!(named.contains(&ObserveObservation::Change { net: "y".into(), at: (DigitalTick(3), 0), bytes: LOW.to_vec() }));
    assert_eq!(run().drain_observations(), named, "the names and the order of the named drain");
}

/// DP-P3 AC 3: `drain_each` hands out, in the same order, the events `drain_events` gives, their bytes borrowed, and
/// `write_name` writes the name `name` gives; the buffer is empty after either drain.
#[test]
fn a_drain_by_visit_hands_out_the_events_and_names_of_the_drain_by_vector() {
    let run = || {
        let mut d = EngineBinding::engine(vec![
            ("r", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")]),
            ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ]);
        d.start().unwrap();
        EngineBinding::instant(&mut d, DigitalTick(0));
        d.fire(EngineBinding::net(&d, "go"), DigitalTick(3)).unwrap();
        d.host_commit(EngineBinding::net(&d, "a"), 0, &HIGH, DigitalTick(3)).unwrap();
        EngineBinding::instant(&mut d, DigitalTick(3));
        d
    };
    let mut by_vector = run();
    let mut by_visit = run();
    let names = Arc::clone(by_vector.plan().observation_names());
    let expected = by_vector.drain_events();
    let mut visited: Vec<(ObservedEvent, String)> = Vec::new();
    let mut name = String::new();
    by_visit.drain_each(|_, event| {
        names.write_name(&event, &mut name);
        let owned = match event {
            ObservedEvent::Change { net, element, at, bytes } => ObservedEvent::Change { net, element, at, bytes: bytes.to_vec() },
            ObservedEvent::Fire { net, at } => ObservedEvent::Fire { net, at },
            ObservedEvent::Commit { instance, reaction, statement, made, due } => ObservedEvent::Commit { instance, reaction, statement, made, due },
            ObservedEvent::Record { instance, pin, reaction, statement, at, bytes } => ObservedEvent::Record { instance, pin, reaction, statement, at, bytes: bytes.to_vec() },
            ObservedEvent::Force { net, element, at, bytes } => ObservedEvent::Force { net, element, at, bytes: bytes.to_vec() },
            ObservedEvent::Release { net, element, at } => ObservedEvent::Release { net, element, at },
        };
        visited.push((owned, name.clone()));
    });
    assert!(expected.len() > 8, "a real run: {} events", expected.len());
    let events: Vec<ObservedEvent> = visited.iter().map(|(event, _)| event.clone()).collect();
    assert_eq!(events, expected, "the same events in the same order");
    for (event, written) in visited {
        let named = match names.name(event) {
            ObserveObservation::Change { net, .. } | ObserveObservation::Fire { net, .. } | ObserveObservation::Force { net, .. } | ObserveObservation::Release { net, .. } => net,
            ObserveObservation::Commit { instance, .. } => instance,
            ObserveObservation::Record { stream, .. } => stream,
        };
        assert_eq!(written, named, "the name written is the name given");
    }
    assert!(by_visit.drain_events().is_empty(), "the visit emptied the buffer");
}

/// DP-P2 AC 7: a microstep's observations sort by the rank of their names, which is the order of their paths (§19 rule 8,
/// §4 rule 2: segment by segment, indexes as numbers): over names that interleave under text order (`a0`, `aB`, `a[10]`,
/// `a[2]`, `a_b`), elements of an array net, and instance paths equal to net names.
#[test]
fn the_order_by_rank_is_the_order_by_name() {
    let nets = ["a", "aB", "a_b", "a0", "x"].map(String::from).to_vec();
    let instances = ["aB", "a", "a_b"].map(String::from).to_vec();
    let pins = (0..3).map(|_| PinTables { continuous: vec![], discrete: vec!["log".to_string(), "q".to_string()], event: vec![] }).collect();
    let names = Arc::new(ObservationNames::new(nets, instances, pins));
    let at = (DigitalTick(1), 0);
    let net = DigitalNetId;
    let (log, q) = (PinPlace::Discrete(DiscretePinIndex::at(0)), PinPlace::Discrete(DiscretePinIndex::at(1)));
    let events = vec![
        ObservedEvent::Record { instance: 1, pin: q, reaction: 0, statement: 0, at, bytes: vec![1] },
        ObservedEvent::Change { net: net(4), element: None, at, bytes: vec![1] },
        ObservedEvent::Commit { instance: 2, reaction: 0, statement: 0, made: at, due: None },
        ObservedEvent::Change { net: net(0), element: Some(2), at, bytes: vec![1] },
        ObservedEvent::Fire { net: net(3), at },
        ObservedEvent::Change { net: net(2), element: None, at, bytes: vec![1] },
        ObservedEvent::Commit { instance: 0, reaction: 0, statement: 1, made: at, due: None },
        ObservedEvent::Record { instance: 0, pin: log, reaction: 0, statement: 0, at, bytes: vec![1] },
        ObservedEvent::Change { net: net(1), element: None, at, bytes: vec![1] },
        ObservedEvent::Fire { net: net(1), at },
        ObservedEvent::Commit { instance: 1, reaction: 0, statement: 0, made: at, due: None },
        ObservedEvent::Change { net: net(0), element: Some(10), at, bytes: vec![1] },
        ObservedEvent::Commit { instance: 0, reaction: 0, statement: 0, made: at, due: None },
        ObservedEvent::Change { net: net(3), element: None, at, bytes: vec![1] },
        ObservedEvent::Record { instance: 1, pin: log, reaction: 0, statement: 0, at, bytes: vec![1] },
    ];
    let mut buffer = ObservationBuffer::new();
    for event in events {
        buffer.push(&names, event);
    }
    buffer.flush();
    let sorted = buffer.list().to_vec();
    let mut by_text = sorted.clone();
    by_text.sort_by_key(|observation| {
        let (kind, mut name, statement) = TextOrder::key(observation);
        // a record goes by the path that writes it, and records of one path keep the order they were written in
        if let ObserveObservation::Record { .. } = observation {
            name = name.rsplit_once('.').map_or_else(|| name.clone(), |(path, _)| path.to_string());
        }
        (kind, TextOrder::path(&name), statement)
    });
    assert_eq!(sorted, by_text, "the order by rank is the order by (kind, name, statement)");
    let order: Vec<(u8, String, u32)> = sorted.iter().map(TextOrder::key).collect();
    let want = [
        (0, "a[2]", 0), (0, "a[10]", 0), (0, "a0", 0), (0, "aB", 0), (0, "a_b", 0), (0, "x", 0),
        (1, "a0", 0), (1, "aB", 0),
        (2, "a", 0), (2, "aB", 0), (2, "aB", 1), (2, "a_b", 0),
        (3, "a.q", 0), (3, "a.log", 0), (3, "aB.log", 0),
    ]
    .map(|(kind, name, statement)| (kind, name.to_string(), statement));
    assert_eq!(order, want);
}

/// The order of a named observation by its text, as the engine sorted before the ranks: (kind, name, statement).
struct TextOrder;

impl TextOrder {
    /// `name` as a hierarchical path: of each segment, its name and its indexes as numbers.
    fn path(name: &str) -> Vec<(String, Vec<u64>)> {
        name.split('.')
            .map(|segment| match segment.split_once('[') {
                Some((name, indexes)) => (name.to_string(), indexes.trim_end_matches(']').split("][").filter_map(|index| index.parse().ok()).collect()),
                None => (segment.to_string(), Vec::new()),
            })
            .collect()
    }

    /// The text key of `observation`.
    fn key(observation: &ObserveObservation) -> (u8, String, u32) {
        match observation {
            ObserveObservation::Change { net, .. } => (0, net.clone(), 0),
            ObserveObservation::Fire { net, .. } => (1, net.clone(), 0),
            ObserveObservation::Commit { instance, statement, .. } => (2, instance.clone(), *statement),
            ObserveObservation::Record { stream, .. } => (3, stream.clone(), 0),
            ObserveObservation::Force { net, .. } | ObserveObservation::Release { net, .. } => (4, net.clone(), 0),
        }
    }
}

#[test]
fn every_change_commit_and_record_is_observed_in_order() {
    // C37: eight records through one statement
    let mut d = EngineBinding::engine(vec![("r", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")])]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    d.drain_observations();
    d.fire(EngineBinding::net(&d, "go"), DigitalTick(3)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(3));
    let seen = d.drain_observations();
    let records: Vec<&ObserveObservation> = seen.iter().filter(|o| matches!(o, ObserveObservation::Record { .. })).collect();
    let want: Vec<ObserveObservation> = (1..=8u8)
        .map(|i| ObserveObservation::Record { stream: "r.log".into(), reaction: 0, statement: 0, at: (DigitalTick(3), 0), bytes: vec![i] })
        .collect();
    assert_eq!(records, want.iter().collect::<Vec<_>>(), "eight records, none lost to transport");
    let commits = seen.iter().filter(|o| matches!(o, ObserveObservation::Commit { instance, statement: 0, .. } if instance == "r")).count();
    assert_eq!(commits, 8);
    assert_eq!(d.read(EngineBinding::net(&d, "log")), [8], "transport leaves the last value in the pin");
    let changes: Vec<&ObserveObservation> = seen.iter().filter(|o| matches!(o, ObserveObservation::Change { net, .. } if net == "log")).collect();
    // the write of a record pin is delivered as its records alone: a stream may share its path with a signal of the same size, and a
    // change at that path would be read as the signal's (generics: `emit` of an `Option` carrier's own name)
    assert_eq!(changes.len(), 0, "the pin of a record stream reports no change of a net");
    assert_eq!(seen.first(), Some(&ObserveObservation::Fire { net: "go".into(), at: (DigitalTick(3), 0) }));

    // the whole stream of a longer run never goes back in time
    let mut d = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    DividerEngine::run_to_60nanoseconds(&mut d);
    let mut last = (DigitalTick(i64::MIN), 0);
    for o in d.drain_observations() {
        let at = match o {
            ObserveObservation::Change { at, .. } | ObserveObservation::Fire { at, .. } | ObserveObservation::Record { at, .. } => at,
            ObserveObservation::Force { at, .. } | ObserveObservation::Release { at, .. } => at,
            ObserveObservation::Commit { made, .. } => made,
        };
        assert!(at >= last, "{at:?} after {last:?}");
        last = at;
    }
}

#[test]
fn observations_after_a_checkpoint_are_gone_after_restore() {
    // C38
    let mut d = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    let cp = d.checkpoint();
    let before = d.observations().len();
    EngineBinding::instant(&mut d, DigitalTick(10 * NS));
    assert!(d.observations().len() > before);
    d.restore(&cp);
    assert_eq!(d.observations().len(), before);

    // what the host already drained cannot be taken back, and restore does not fail on it
    EngineBinding::instant(&mut d, DigitalTick(10 * NS));
    let drained = d.drain_observations();
    assert!(!drained.is_empty());
    d.restore(&cp);
    assert!(d.observations().is_empty(), "nothing is left to un-say beyond what was drained");
}

// ---- the journal (HYG-14) ---------------------------------------------------------------

use piperine_abi::layout::{HIGH, LOW};

/// A deterministic stream of small numbers (no dependency on a random crate).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % below
    }
}

#[test]
fn a_rewind_equals_the_checkpoint_taken_at_the_mark() {
    // HYG-14 AC 4: random commit and instant sequences, each rewound to a mark and compared with
    // the checkpoint taken at it (store, queue, observations, bookkeeping), no device called.
    let mut d = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    d.start().unwrap();
    let mut rng = Lcg(7);
    let mut moved = 0;
    for _ in 0..60 {
        let cp = d.checkpoint();
        let observed = d.observations().to_vec();
        let mark = d.mark();
        for _ in 0..1 + rng.next(6) {
            DividerEngine::random_step(&mut d, &mut rng);
        }
        moved += usize::from(d.checkpoint() != cp);
        CallCounts::reset();
        d.rewind(&mark);
        for device in ["timer", "dff", "inverter", "counter"] {
            assert_eq!(CallCounts::of(device), (0, 0), "rewind called {device}");
        }
        assert_eq!(d.checkpoint(), cp, "the rewound engine equals the checkpoint at the mark");
        assert_eq!(d.observations(), observed.as_slice(), "and so are the observations");
        d.release(mark);
        assert_eq!(d.journaled_nets(), 0, "the release empties the journal");
        // move the base on, so the next trial starts somewhere else
        DividerEngine::random_step(&mut d, &mut rng);
    }
    assert!(moved > 40, "the random steps moved the engine ({moved} of 60)");
}

#[test]
fn nested_marks_rewind_in_order() {
    let mut d = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    d.start().unwrap();
    EngineBinding::instant(&mut d, DigitalTick(0));
    let outer_cp = d.checkpoint();
    let outer = d.mark();
    EngineBinding::instant(&mut d, DigitalTick(10 * NS));
    let inner_cp = d.checkpoint();
    let inner = d.mark();
    EngineBinding::instant(&mut d, DigitalTick(20 * NS));
    EngineBinding::instant(&mut d, DigitalTick(30 * NS));
    assert_ne!(d.checkpoint(), inner_cp);
    d.rewind(&inner);
    assert_eq!(d.checkpoint(), inner_cp, "the inner rewind stops at the inner mark");
    d.release(inner);
    d.rewind(&outer);
    assert_eq!(d.checkpoint(), outer_cp, "the outer rewind goes on to the outer mark");
    d.release(outer);
    // and the run from there is the run it was
    let mut fresh = DividerEngine::divider(&[0, 1, 2, 3, 4]);
    fresh.start().unwrap();
    EngineBinding::instant(&mut fresh, DigitalTick(0));
    EngineBinding::instant(&mut d, DigitalTick(10 * NS));
    EngineBinding::instant(&mut fresh, DigitalTick(10 * NS));
    assert_eq!(d.observations(), fresh.observations());
}

#[test]
fn a_mark_journals_only_the_nets_that_changed() {
    // HYG-14 AC 5: 1 of 1 000 nets changes between the mark and the rewind: one entry.
    let nets: Vec<DigitalNetSpec> = (0..1000).map(|i| DigitalNetSpec::discrete(&format!("n{i}"), 1, 1)).collect();
    let plan = piperine_digital_solver::plan::DigitalPlan::bind(nets, vec![], TickResolution::default()).unwrap();
    let mut d = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default());
    d.start().unwrap();
    let mark = d.mark();
    d.host_commit(DigitalNetId(417), 0, &HIGH, DigitalTick(7)).unwrap();
    EngineBinding::instant(&mut d, DigitalTick(7));
    assert_eq!(d.read(DigitalNetId(417)), HIGH);
    assert_eq!(d.journaled_nets(), 1, "one net changed: one entry, not a thousand");
    d.rewind(&mark);
    assert_eq!(d.read(DigitalNetId(417)), [0]);
    assert_eq!(d.next_due(), None);
    d.release(mark);
}

#[test]
fn a_restore_brings_back_the_held_settle_commits() {
    // §15 S5: a step rejected after a settle commit was made restores the checkpoint taken after
    // it, which holds the commit for the retried time point; one taken before it holds none
    let mut d = SettlerEngine::settler_engine();
    d.start().unwrap();
    let before = d.checkpoint();
    SettlerEngine::settle_instant(&mut d);
    let held = d.checkpoint();
    assert!(d.holds_settle_commits());
    d.drop_settle_commits();
    assert!(!d.holds_settle_commits());
    d.restore(&held);
    assert!(d.holds_settle_commits(), "the commit is held again");
    d.land_settle_commits(DigitalTick(5));
    EngineBinding::instant(&mut d, DigitalTick(5));
    assert_eq!(d.read(EngineBinding::net(&d, "out")), HIGH, "and lands as it would have");
    d.restore(&before);
    assert!(!d.holds_settle_commits(), "a checkpoint from before the commit holds none");
    // the journal mark of the owner protocol does the same
    let mut d = SettlerEngine::settler_engine();
    d.start().unwrap();
    SettlerEngine::settle_instant(&mut d);
    let mark = d.mark();
    d.drop_settle_commits();
    d.rewind(&mark);
    assert!(d.holds_settle_commits(), "a rewind brings the held commits back");
    d.release(mark);
}

#[test]
fn a_restore_takes_back_a_landing() {
    // §15 S5: a step that landed the commits and was rejected takes the landing back: the commit is
    // held again and nothing is due at the time point
    let mut d = SettlerEngine::settler_engine();
    d.start().unwrap();
    SettlerEngine::settle_instant(&mut d);
    let cp = d.checkpoint();
    d.land_settle_commits(DigitalTick(5));
    assert_eq!(d.next_due(), Some(DigitalTick(5)));
    d.restore(&cp);
    assert!(d.holds_settle_commits(), "held again");
    assert_eq!(d.next_due(), None, "no commit is due at the time point");
    assert_eq!(d.checkpoint(), cp);
}

/// A divide-by-two engine, run from its start to 60 ns or a random step.
struct DividerEngine;

impl DividerEngine {
    /// A divide-by-two: a clock, a flip-flop and an inverter in a loop, and a counter on the clock.
    fn divider(order: &[usize]) -> EngineDigital {
        let mut parts: Vec<Option<Placed<'static>>> = vec![
            Some(("clock", Timer::handle(), vec![("out", "clk")])),
            Some(("ff0", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "dn"), ("q", "q")])),
            Some(("inv", Inverter::handle(), vec![("a", "q"), ("y", "dn")])),
            Some(("cnt", Counter::handle(), vec![("clk", "clk"), ("n", "n")])),
            Some(("ff1", DataFlipFlop::handle(), vec![("clk", "q"), ("d", "dn"), ("q", "q2")])),
        ];
        EngineBinding::engine(order.iter().map(|i| parts[*i].take().unwrap()).collect())
    }

    /// Runs the start and every instant up to 60 ns.
    fn run_to_60nanoseconds(d: &mut EngineDigital) {
        d.start().unwrap();
        while let Some(t) = d.next_due() {
            if t > DigitalTick(60 * NS) {
                break;
            }
            EngineBinding::instant(d, t);
        }
    }

    /// One random step: a host commit on a bit net a few ns ahead, a host firing of the clock's own
    /// `tick` event (the clock re-arms through a REPLACE commit and a transported commit, which remove
    /// the commits of their statements that are still pending: the queue's `Removed` undo), or the
    /// next due instant.
    fn random_step(d: &mut EngineDigital, rng: &mut Lcg) {
        match rng.next(4) {
            0 => {
                let net = EngineBinding::net(d, ["q2", "dn"][rng.next(2) as usize]);
                let value = if rng.next(2) == 0 { HIGH } else { LOW };
                let at = DigitalTick(d.next_due().map_or(0, |t| t.0) + rng.next(40) as i64 * NS / 4);
                d.host_commit(net, 0, &value, at).unwrap();
            }
            1 => {
                let at = DigitalTick(d.next_due().map_or(0, |t| t.0) + rng.next(40) as i64 * NS / 4);
                let tick = EngineBinding::net(d, "clock.tick");
                d.fire(tick, at).unwrap();
            }
            _ => {
                if let Some(t) = d.next_due() {
                    EngineBinding::instant(d, t);
                }
            }
        }
    }
}

/// A `settler` design whose `out` the analog side reads, and its settle phase.
struct SettlerEngine;

impl SettlerEngine {
    /// A `settler` design whose `out` the analog side reads and whose commit has no delay.
    fn settler_engine() -> EngineDigital {
        let plan = PlanBinding::bind_by_name_with(vec![("s", Settler::handle(), vec![("out", "out")])], TickResolution::default(), |nets| {
            nets.iter_mut().find(|n| n.name == "out").unwrap().analog_reads = true;
        })
        .expect("binds");
        EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::default())
    }

    /// The settle phase of the instant at tick 0, which makes the held commit.
    fn settle_instant(d: &mut EngineDigital) {
        d.run_instant(DigitalTick(0), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode { is_static: false, settle: true }).expect("the instant runs");
    }
}
