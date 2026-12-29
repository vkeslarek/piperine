//! The stack a run works on: a device whose equations need more stack than the thread of the host has runs from it, whole and in
//! steps, and the sink of the host is called on that thread, on the stack the thread itself has.
#![cfg(unix)]

use std::thread::ThreadId;

use piperine_api::{At, HostValue, Progress, Project, RequestAnalysis, RequestOverrides, RunSink, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A HiSIM2 transistor in conduction, its drain behind 1 kOhm and a capacitor: its equations need about 768 KiB of stack.
const TRANSISTOR: &str = "use std::spice::hisim::Hisim2;
use std::spice::passive::{Capacitor, Resistor};
use std::spice::source::VoltageSource;
module Top() {
    signal supply: Electrical;
    signal d: Electrical;
    signal g: Electrical;
    let v1 = VoltageSource { dc: Some(1.0) }(supply, gnd);
    let v2 = VoltageSource { dc: Some(1.0) }(g, gnd);
    let r1 = Resistor { r: 1000.0 }(supply, d);
    let c1 = Capacitor(d, gnd) { c: 1p };
    let m1 = Hisim2(d, g, gnd, gnd) { l: 1e-7, w: 1e-5 };
}
";

/// The runs of `TRANSISTOR`.
struct Transistor;

impl Transistor {
    /// The stack of the small thread, in bytes: 512 KiB, less than one evaluation of the transistor needs.
    const SMALL: usize = 512 << 10;

    /// A session of a transient of 4 ns.
    fn session() -> Session {
        Transistor::printing("d")
    }

    /// A session of a transient of 4 ns that prints `print`.
    fn printing(print: &str) -> Session {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("transistor.msl");
        std::fs::write(&file, TRANSISTOR).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(4e-9), max_step: Some(1e-9), print: vec![print.into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }

    /// What `work` gives on a thread of [`SMALL`](Self::SMALL) bytes of stack.
    fn on_a_small_thread<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> R {
        let thread = std::thread::Builder::new().stack_size(Transistor::SMALL).spawn(work).expect("the system starts a thread");
        thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

    /// The table of the whole run.
    fn whole() -> Table {
        Transistor::session().run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }
}

/// A sink that keeps the thread of each call and the address of a local of it.
#[derive(Default)]
struct Placed(Vec<(ThreadId, usize)>);

impl Placed {
    /// The thread of the caller and an address in the frame of this call.
    #[inline(never)]
    fn here() -> (ThreadId, usize) {
        let local = 0_u8;
        (std::thread::current().id(), std::ptr::from_ref(std::hint::black_box(&local)).addr())
    }
}

impl RunSink for Placed {
    fn progress(&mut self, _: &Progress) {
        self.0.push(Placed::here());
    }
}

/// A sink that panics at the first step.
struct PanicAtStep;

impl RunSink for PanicAtStep {
    fn progress(&mut self, _: &Progress) {
        panic!("the sink's own");
    }
}

#[test]
fn the_current_that_holds_the_body_charge_of_the_default_card_is_refused_when_printed() {
    // with source and body on ground the current of the body charge enters no equation and the card runs; printed, it is the
    // derivative of the derivative of the channel noise (§17.2 Resolution "a derivative of a derivative")
    let failure = Transistor::printing("i(m1.source, m1.body)").run(&mut Ignore).err().expect("the chain is refused");
    assert_eq!(failure.code().map(piperine_api::Code::as_str), Some("E0512"), "{failure}");
}

#[test]
fn a_large_transistor_runs_from_a_small_thread() {
    let whole = Transistor::whole();
    let small = Transistor::on_a_small_thread(|| Transistor::whole());
    assert!(whole.rows.len() > 4, "a row for each step: {}", whole.rows.len());
    assert_eq!(small, whole);
}

#[test]
fn a_session_stepped_from_a_small_thread_evaluates_the_transistor_in_every_call() {
    let table = Transistor::on_a_small_thread(|| {
        let mut session = Transistor::session();
        let stepped = |session: &mut Session, stop: Option<f64>| session.run_until(&[], stop, &mut Ignore).map(drop).unwrap_or_else(|f| panic!("{f}"));
        stepped(&mut session, Some(1e-9));
        session.set("r1.r", HostValue::Real(2000.0), At::Now).unwrap_or_else(|f| panic!("{f}"));
        stepped(&mut session, Some(2e-9));
        stepped(&mut session, None);
        session.analyze_here(RequestAnalysis::Op, &[], &mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    });
    assert_eq!(table.rows.len(), 1, "the drain at the last instant");
}

#[test]
fn the_sink_is_called_on_the_thread_and_the_stack_of_the_host() {
    let (caller, calls) = Transistor::on_a_small_thread(|| {
        let mut sink = Placed::default();
        Transistor::session().run(&mut sink).unwrap_or_else(|f| panic!("{f}"));
        (Placed::here(), sink.0)
    });
    assert!(!calls.is_empty());
    for (thread, place) in calls {
        assert_eq!(thread, caller.0);
        assert!(place.abs_diff(caller.1) < Transistor::SMALL, "{place:#x} is on the stack of the thread, near {:#x}", caller.1);
    }
}

#[test]
fn a_panic_of_the_sink_reaches_a_small_thread() {
    let said = Transistor::on_a_small_thread(|| {
        let mut session = Transistor::session();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.run(&mut PanicAtStep).map(drop)));
        panicked.expect_err("the sink's panic").downcast_ref::<&str>().map(|said| said.to_string())
    });
    assert_eq!(said.as_deref(), Some("the sink's own"));
}
