//! The oracle of fused evaluation (design.md §8.7): one compiled design run twice on the solver, once with each fused
//! domain placed as one device (`FusionChoice::Units`, what a default run of the host library does) and once with
//! every instance its own device (`FusionChoice::Members`), under a sink that states the host's interest. What the
//! two runs observed (every change and firing of a net, every record, in order), the records decoded, the accepted
//! steps and the error compared byte for byte: a difference is a defect of fusion.
//!
//! The same runs hold the modes of a domain to each other (design.md §9, spec DP-P6 AC 3): every domain in its rule's
//! mode, every domain `Full`, every domain `Tracked` (`ModeRuns`).

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{Record, Streams};
use piperine_plan::{FusionChoice, FusionModeRequest, FusionReport, PlanNetlist};
use piperine_solver::prelude::{AnalysisContext, Solver, TransientAnalysisOptions};
use piperine_solver::protocol::{ObservationKind, SideObservation, Sink, SinkInterest};

use crate::mixed_design::BuiltDesign;

/// The sink of one run: it keeps every observation it is given, in order, and says what it reads.
struct Tape {
    kept: Rc<RefCell<Vec<SideObservation>>>,
    interest: SinkInterest,
}

impl Sink for Tape {
    fn observe(&mut self, o: &SideObservation) {
        self.kept.borrow_mut().push(o.clone());
    }

    fn interest(&self) -> SinkInterest {
        self.interest.clone()
    }
}

/// What a run observed.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    /// Every observation the sink was given, in the order it was given.
    pub observations: Vec<SideObservation>,
    /// The records among them, decoded as the host decodes them.
    pub records: Vec<Record>,
    /// The accepted steps of the transient, in ticks of one femtosecond.
    pub steps: Vec<i64>,
    /// How many attempts of a step the analog side rejected and retook.
    pub rejected: usize,
    /// The error the run ended with, as its text; `None` for a run that ended at its stop or at a `finish`.
    pub error: Option<String>,
}

impl Observed {
    /// The first part this run and `other` differ in, as text naming this run `mine` and the other `theirs`; `None`
    /// when they observed the same.
    pub fn difference_from(&self, other: &Observed, (mine, theirs): (&str, &str)) -> Option<String> {
        if self.error != other.error {
            return Some(format!("the error: {mine} {:?}, {theirs} {:?}", self.error, other.error));
        }
        if self.steps != other.steps {
            return Some(format!("the accepted steps: {mine} {:?}, {theirs} {:?}", self.steps, other.steps));
        }
        if self.rejected != other.rejected {
            return Some(format!("the rejected steps: {mine} {}, {theirs} {}", self.rejected, other.rejected));
        }
        if self.records != other.records {
            return Some(format!("the records: {mine} {:?}, {theirs} {:?}", self.records, other.records));
        }
        let at = self.observations.iter().zip(&other.observations).position(|(one, two)| one != two);
        match at {
            Some(at) => Some(format!("observation {at}: {mine} {:?}, {theirs} {:?}", self.observations[at], other.observations[at])),
            None if self.observations.len() != other.observations.len() => {
                Some(format!("{} observations {mine}, {} {theirs}", self.observations.len(), other.observations.len()))
            }
            None => None,
        }
    }

    /// The changes of the net at `path`: instant in ticks and bytes, in order, the operating point's included.
    pub fn changes(&self, path: &str) -> Vec<(i64, Vec<u8>)> {
        self.observations
            .iter()
            .filter(|o| o.path == path)
            .filter_map(|o| match &o.kind {
                ObservationKind::Change { bytes } => Some(((o.time * 1e15).round() as i64, bytes.clone())),
                _ => None,
            })
            .collect()
    }

    /// The decoded records of the stream named `stream`, in order.
    pub fn stream(&self, stream: &str) -> Vec<&Record> {
        self.records.iter().filter(|record| record.stream == stream).collect()
    }
}

/// What a run is watched for: the nets and the record streams the reference run saw, so that both runs state the same
/// interest and neither reads a commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// The names of the nets whose changes are read.
    pub nets: Vec<String>,
    /// The paths of the record streams whose records are read.
    pub streams: Vec<String>,
}

impl Watch {
    /// The interest of a sink that reads this watch and no trace.
    pub fn interest(&self) -> SinkInterest {
        SinkInterest::Selected { nets: self.nets.clone(), streams: self.streams.clone(), traces: false, commits: false }
    }
}

/// The two runs of one design and how many domains the plan fused.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    /// The run with each fused domain placed as one device.
    pub fused: Observed,
    /// The run with every instance its own device.
    pub unfused: Observed,
    /// What the two runs watched.
    pub watch: Watch,
    /// How many domains the fusion plan of the design holds.
    pub domains: usize,
}

impl Comparison {
    /// Whether the two runs observed the same, in every part.
    pub fn is_identical(&self) -> bool {
        self.fused == self.unfused
    }

    /// The first part the two runs differ in, as text; `None` when they are identical.
    pub fn difference(&self) -> Option<String> {
        self.fused.difference_from(&self.unfused, ("fused", "unfused"))
    }
}

/// The three runs of one design under the modes of its domains (spec DP-P6 AC 3), each under the same watch.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeRuns {
    /// Every domain in the mode its rule chose.
    pub chosen: Observed,
    /// Every domain `Full`.
    pub full: Observed,
    /// Every domain `Tracked`.
    pub tracked: Observed,
    /// How many domains the fusion plan of the design holds.
    pub domains: usize,
}

impl ModeRuns {
    /// The first part a forced mode's run differs from the chosen one in, as text; `None` when the three are identical.
    pub fn difference(&self) -> Option<String> {
        self.full.difference_from(&self.chosen, ("full", "chosen")).or_else(|| self.tracked.difference_from(&self.chosen, ("tracked", "chosen")))
    }
}

/// One compiled design, ready to run under either choice.
pub struct FusedRun<'b> {
    built: &'b BuiltDesign,
    streams: Streams,
    microsteps: Option<usize>,
}

impl<'b> FusedRun<'b> {
    /// A run of `built`.
    pub fn of(built: &'b BuiltDesign) -> FusedRun<'b> {
        FusedRun { built, streams: Streams::of(built.ir.clone()), microsteps: None }
    }

    /// This run with the bound of microsteps an instant may take (`maxmicro`) set to `bound`.
    pub fn with_microsteps(mut self, bound: usize) -> FusedRun<'b> {
        self.microsteps = Some(bound);
        self
    }

    /// What the fusion plan of the design says: its domains and the instances it left out.
    pub fn report(&self) -> FusionReport {
        self.built.compiled.fusion().report(&self.built.ir)
    }

    /// The nets that took a value and the streams that made a record in the unfused run with the sink reading everything: the
    /// watch both runs then state. The firing of an event pin is not in it: no host names one.
    pub fn watch(&self, stop: f64, step: f64) -> Watch {
        let seen = self.run(FusionChoice::Members, SinkInterest::Everything, stop, step);
        let mut watch = Watch::default();
        for o in &seen.observations {
            let list = match &o.kind {
                // a change with no bytes is the firing of an event pin, which no host names and a unit keeps as one trigger
                ObservationKind::Change { bytes } if !bytes.is_empty() => &mut watch.nets,
                ObservationKind::Record { .. } => &mut watch.streams,
                _ => continue,
            };
            if !list.contains(&o.path) {
                list.push(o.path.clone());
            }
        }
        watch
    }

    /// A transient to `stop` seconds, at most `step` between points, with `choice` and a sink reading `interest`.
    pub fn run(&self, choice: FusionChoice, interest: SinkInterest, stop: f64, step: f64) -> Observed {
        let mut netlist = PlanNetlist::new(&self.built.ir).with_fusion(choice);
        if let Some(bound) = self.microsteps {
            netlist = netlist.with_microsteps(bound);
        }
        let circuit = netlist.circuit(&self.built.compiled).unwrap_or_else(|e| panic!("{e}"));
        let kept = Rc::new(RefCell::new(Vec::new()));
        let mut options = TransientAnalysisOptions::new(stop, step);
        options.max_time_step = step;
        let mut solver = Solver::new(circuit)
            .with_context(AnalysisContext::default())
            .with_tran_opts(options)
            .with_sink(Box::new(Tape { kept: kept.clone(), interest }))
            .build();
        let result = solver.tran().and_then(|mut tran| tran.solve());
        drop(solver);
        let observations = kept.borrow().clone();
        let records = observations.iter().filter_map(|o| self.streams.decode(o)).map(|decoded| decoded.unwrap_or_else(|f| panic!("{f}"))).collect();
        match result {
            Ok(result) => Observed { observations, records, steps: result.iter().map(|s| (s.time() * 1e15).round() as i64).collect(), rejected: result.stats.steps_rejected, error: None },
            Err(error) => Observed { observations, records, steps: Vec::new(), rejected: 0, error: Some(error.to_string()) },
        }
    }

    /// The design run in the three modes of its domains under the same watch, the one the unfused run sees.
    pub fn modes(&self, stop: f64, step: f64) -> ModeRuns {
        let interest = self.watch(stop, step).interest();
        let run = |request: FusionModeRequest| self.run(FusionChoice::Units(request), interest.clone(), stop, step);
        ModeRuns { chosen: run(FusionModeRequest::Chosen), full: run(FusionModeRequest::Full), tracked: run(FusionModeRequest::Tracked), domains: self.report().domains.len() }
    }

    /// The design run fused and unfused under the same watch.
    pub fn compare(&self, stop: f64, step: f64) -> Comparison {
        let watch = self.watch(stop, step);
        let fused = self.run(FusionChoice::Units(FusionModeRequest::Chosen), watch.interest(), stop, step);
        let unfused = self.run(FusionChoice::Members, watch.interest(), stop, step);
        let domains = self.report().domains.len();
        Comparison { fused, unfused, watch, domains }
    }
}
