//! What a sink reads (DP-P3 AC 6, OQ2(a)): a sink that states nothing reads everything, and one that selects reads its
//! nets and streams, in the order of the whole run.

use piperine_device_fixtures::digital;
use piperine_device_fixtures::mixed_design;
use piperine_device_fixtures::solver_devices::digital_settle_subscriber::InitialLowSetter;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{CircuitBuilder, Solver, TransientAnalysisOptions};
use piperine_solver::protocol::{ObservationKind, SideObservation, Sink, SinkInterest};
use std::cell::RefCell;
use std::rc::Rc;

const FLIP_AT: f64 = 1.0e-7;

/// A sink that keeps what it sees, and reads what it was made to read.
struct Reader {
    seen: Rc<RefCell<Vec<SideObservation>>>,
    interest: Option<SinkInterest>,
}

impl Sink for Reader {
    fn observe(&mut self, o: &SideObservation) {
        self.seen.borrow_mut().push(o.clone());
    }

    fn interest(&self) -> SinkInterest {
        self.interest.clone().unwrap_or_default()
    }
}

/// The run of a chain `a` to `b` to `c` of two inverters, the input flipped at `FLIP_AT`.
struct InverterChain;

impl InverterChain {
    /// The observations a sink of `interest` reads (`None`: a sink that states nothing).
    fn run(interest: Option<SinkInterest>) -> Vec<SideObservation> {
        let net = |name: &str| BindPort::Net(name.to_string());
        let mut builder = CircuitBuilder::new("chain");
        builder.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(FLIP_AT))], &[net("go")]);
        builder.device(InitialLowSetter::module(), "driver", &[], &[net("a"), net("go")]);
        builder.device(digital::Inverter::module(), "first", &[], &[net("a"), net("b")]);
        builder.device(digital::Inverter::module(), "second", &[], &[net("b"), net("c")]);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut solver = Solver::new(builder.build().expect("build"))
            .with_tran_opts(TransientAnalysisOptions::new(2.0 * FLIP_AT, 1.0e-8))
            .with_sink(Box::new(Reader { seen: Rc::clone(&seen), interest: interest.clone() }))
            .build();
        solver.tran().expect("transient").solve().expect("runs");
        let seen = seen.borrow().clone();
        seen
    }

    /// The paths the observations are of, in order, each once.
    fn paths(observations: &[SideObservation]) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        for observation in observations {
            if !paths.contains(&observation.path) {
                paths.push(observation.path.clone());
            }
        }
        paths
    }
}

#[test]
fn a_sink_that_states_nothing_reads_everything() {
    assert_eq!(Reader { seen: Rc::default(), interest: None }.interest(), SinkInterest::Everything, "the default interest");
    let whole = InverterChain::run(None);
    let paths = InverterChain::paths(&whole);
    for net in ["a", "b", "c"] {
        assert!(paths.iter().any(|path| path == net), "the net `{net}` is observed: {paths:?}");
    }
    assert!(whole.iter().any(|o| matches!(&o.kind, ObservationKind::Commit { .. })), "and so are the commits");
    let stated = InverterChain::run(Some(SinkInterest::Everything));
    assert_eq!(stated, whole, "stating everything is stating nothing");
}

#[test]
fn a_sink_that_selects_reads_its_nets_and_streams_in_the_order_of_the_whole() {
    let whole = InverterChain::run(None);
    assert!(InverterChain::paths(&whole).iter().any(|path| path == "a"), "the whole run observes `a`");
    let selected = InverterChain::run(Some(SinkInterest::Selected { nets: vec!["c".into(), "b".into()], streams: vec![], traces: false, commits: false }));
    let wanted: Vec<SideObservation> = whole
        .into_iter()
        .filter(|o| (o.path == "c" || o.path == "b") && !matches!(o.kind, ObservationKind::Commit { .. } | ObservationKind::Trace { .. }))
        .collect();
    assert!(!selected.is_empty());
    assert!(InverterChain::paths(&selected).iter().all(|path| path == "b" || path == "c"), "no other net is read");
    assert_eq!(selected, wanted, "the nets it names, in the order of the whole");
}
