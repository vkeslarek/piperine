//! What arms an `at` again beyond a carrier of the design (Part IV §13 rule 4): a param its time reads that the host sets during the
//! run (§23.1), its own, one a parent derives and those of `every`, and an element of an array of carriers. Every instant is worked
//! out from the source.
#![cfg(unix)]

use piperine_api::{At, Failure, HostValue, Project, RecordField, RequestOverrides, Session};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// One timer for each way a time reads what moves it, each with a record of its instants. `due` starts at 20 ns, `Child` waits for
/// twice `half`, which is 15 ns, `every` starts at 10 ns with a period of 10 ns, and `times` holds 15 ns and 40 ns, `sel` at the second.
const SOURCE: &str = "\
module Child() { wait: f64 = 1n; }
digital for Child { on at(wait) { emit(\"child\", t: now()); } }
module Top() {
    due: f64 = 20n;
    half: f64 = 15n;
    gap: f64 = 10n;
    late: bool = false;
    signal times: [Bit<f64>; 2] = [15n, 40n];
    signal sel: Bit<u1> = 1;
    let child = Child() { wait: 2.0 * half };
}
digital for Top {
    on at(due) { emit(\"due\", t: now()); }
    on at(due) && late { emit(\"guarded\", t: now()); }
    on every(10n, gap) { emit(\"beat\", t: now()); }
    on at(times[1]) { emit(\"element\", t: now()); }
    on at(times[sel]) { emit(\"chosen\", t: now()); }
    on at(5n) { times[1] <- 50n; }
}
";

/// A transient of 60 ns over [`SOURCE`].
struct TimerRun {
    /// The session, before its run.
    session: Session,
}

impl TimerRun {
    /// The session, with nothing set.
    fn open() -> TimerRun {
        TimerRun::with(TimerRun::overrides())
    }

    /// What the run asks for.
    fn overrides() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(60e-9), print: vec!["sel".into()], ..RequestOverrides::default() }
    }

    /// The session of a run that asks for `overrides`.
    fn with(overrides: RequestOverrides) -> TimerRun {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("timers.msl");
        std::fs::write(&file, SOURCE).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        TimerRun { session: Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report())) }
    }

    /// The run with `param` of the top set to `value` at `time`.
    fn setting(mut self, param: &str, value: f64, time: f64) -> TimerRun {
        self.session.set(param, HostValue::Real(value), At::Time(time)).unwrap_or_else(|f| panic!("{f}"));
        self
    }

    /// Asserts that a run writes `stream` at `wanted` seconds and at no other instant.
    fn assert_fires(mut self, stream: &str, wanted: &[f64]) {
        let mut kept = Kept::default();
        self.session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let of_stream = kept.0.iter().filter(|record| record.stream == stream);
        let found: Vec<f64> = of_stream
            .map(|record| match record.fields.iter().find(|(name, _)| name == "t") {
                Some((_, RecordField::Real(time))) => *time,
                other => panic!("a real `t`, found {other:?}"),
            })
            .collect();
        let same = found.len() == wanted.len() && found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-12);
        assert!(same, "`{stream}` at {found:?}, wanted {wanted:?}");
    }
}

#[test]
fn a_set_of_a_param_the_time_reads_arms_the_timer_again() {
    TimerRun::open().assert_fires("due", &[20e-9]);
    // before it fired: the old time does not fire
    TimerRun::open().setting("due", 35e-9, 12e-9).assert_fires("due", &[35e-9]);
    // after it fired: once more, at the new time
    TimerRun::open().setting("due", 35e-9, 25e-9).assert_fires("due", &[20e-9, 35e-9]);
}

#[test]
fn a_set_to_a_time_already_past_fires_nothing() {
    // §13 rule 4, step 3
    TimerRun::open().setting("due", 5e-9, 12e-9).assert_fires("due", &[]);
}

#[test]
fn a_set_of_a_param_of_the_guard_alone_moves_no_time() {
    TimerRun::open().assert_fires("guarded", &[]);
    let mut run = TimerRun::open();
    run.session.set("late", HostValue::Bool(true), At::Time(12e-9)).unwrap_or_else(|f| panic!("{f}"));
    run.assert_fires("guarded", &[20e-9]);
}

#[test]
fn a_set_of_a_param_a_child_derives_its_time_from_arms_the_timer_of_the_child_again() {
    TimerRun::open().assert_fires("child", &[30e-9]);
    TimerRun::open().setting("half", 22e-9, 12e-9).assert_fires("child", &[44e-9]);
}

#[test]
fn a_set_of_the_period_moves_the_next_firing_of_every() {
    // §22.1: the n-th firing is at t0 + n · period, and a change arms with the count reached: two firings by 25 ns
    TimerRun::open().setting("gap", 20e-9, 25e-9).assert_fires("beat", &[10e-9, 20e-9, 50e-9]);
}

#[test]
fn a_period_under_one_tick_is_refused_where_it_is_armed() {
    // §22.1.7: a hundredth of a femtosecond, from the start of the run and from the `set` at 12 ns
    for time in [0.0, 12e-9] {
        let mut run = TimerRun::open().setting("gap", 1e-17, time);
        match run.session.run(&mut Kept::default()) {
            Err(Failure::Host { code: "E0105", message }) => assert!(message.contains("under one tick"), "{message}"),
            other => panic!("expected E0105 for a period set at {time}, found {other:?}"),
        }
    }
    // the tick is the run's: 10 ns is two ticks of 5 ns, and under one of 20 ns
    let coarse = |resolution: f64| TimerRun::with(RequestOverrides { resolution: Some(resolution), ..TimerRun::overrides() }).session.run(&mut Kept::default());
    assert!(coarse(5e-9).is_ok());
    assert!(matches!(coarse(20e-9), Err(Failure::Host { code: "E0105", .. })));
}

#[test]
fn a_commit_of_the_element_the_time_reads_arms_the_timer_again() {
    // 40 ns becomes 50 ns at 5 ns, whether the index is a constant or a carrier
    TimerRun::open().assert_fires("element", &[50e-9]);
    TimerRun::open().assert_fires("chosen", &[50e-9]);
}
