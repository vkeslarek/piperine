//! A hand-built mixed design (placed under a `TopDesign`), compiled once, and run on the solver with a
//! sink that keeps what the solver observed: the value changes of each net with their instants,
//! and nothing the printed source says.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use piperine_ir::Ir;
use piperine_solver::prelude::{AnalysisContext, Solver, TransientAnalysisOptions, TransientAnalysisResult};
use piperine_solver::protocol::{SideAnalysisKind, SideObservation, ObservationKind, Sink};
use piperine_transpile::{Compiled, Transpiler};

use crate::compile_cache::CompileCache;

/// What the sink kept.
#[derive(Clone, Default)]
pub struct Seen(Rc<RefCell<Vec<SideObservation>>>);

/// The sink the solver reports to: it appends every observation to what a `Seen` holds.
struct SeenSink(Seen);

impl Sink for SeenSink {
    fn observe(&mut self, o: &SideObservation) {
        (self.0).0.borrow_mut().push(o.clone());
    }
}

impl Seen {
    /// A sink that appends what it observes to this `Seen`.
    pub fn sink(&self) -> Box<dyn Sink> {
        Box::new(SeenSink(self.clone()))
    }

    /// The value changes of the net `Top.<name>`: instant in seconds and bytes, in order.
    pub fn changes(&self, name: &str) -> Vec<(f64, Vec<u8>)> {
        let path = format!("Top.{name}");
        self.0
            .borrow()
            .iter()
            .filter(|o| o.path == path)
            .filter_map(|o| match &o.kind {
                ObservationKind::Change { bytes } => Some((o.time, bytes.clone())),
                _ => None,
            })
            .collect()
    }

    /// The value changes of the net `Top.<name>` during the transient (the operating point's
    /// initial values left out): instant in solver ticks (one femtosecond) and bytes, in order.
    pub fn transient(&self, name: &str) -> Vec<(i64, Vec<u8>)> {
        let path = format!("Top.{name}");
        self.0
            .borrow()
            .iter()
            .filter(|o| o.path == path && o.analysis == SideAnalysisKind::Transient)
            .filter_map(|o| match &o.kind {
                ObservationKind::Change { bytes } => Some(((o.time * 1e15).round() as i64, bytes.clone())),
                _ => None,
            })
            .collect()
    }

    /// Every change of the net, the operating point's initial value first: instant in ticks and
    /// bytes. The value at an instant is the last entry at or before it.
    pub fn series(&self, name: &str) -> Vec<(i64, Vec<u8>)> {
        self.series_of(&format!("Top.{name}"))
    }

    /// The same for a private pin of an instance, by `<instance>.<pin>`.
    pub fn series_of(&self, path: &str) -> Vec<(i64, Vec<u8>)> {
        self.0
            .borrow()
            .iter()
            .filter(|o| o.path == path)
            .filter_map(|o| match &o.kind {
                ObservationKind::Change { bytes } => Some(((o.time * 1e15).round() as i64, bytes.clone())),
                _ => None,
            })
            .collect()
    }

    /// The instants, in ticks, at which the instance at `path` made a commit during the
    /// transient.
    pub fn commits(&self, path: &str) -> Vec<i64> {
        self.0
            .borrow()
            .iter()
            .filter(|o| o.path == path && o.analysis == SideAnalysisKind::Transient)
            .filter_map(|o| match &o.kind {
                ObservationKind::Commit { made, .. } => Some(*made),
                _ => None,
            })
            .collect()
    }

    /// The observations of a run already made.
    pub fn from_observations(observations: Vec<SideObservation>) -> Seen {
        Seen(Rc::new(RefCell::new(observations)))
    }

    /// Every observation, in the order the sink saw them.
    pub fn all(&self) -> Vec<SideObservation> {
        self.0.borrow().clone()
    }
}

/// A design compiled once.
pub struct BuiltDesign {
    /// The design that was compiled.
    pub ir: Arc<Ir>,
    /// The compiled library and its circuit.
    pub compiled: Compiled,
}

impl BuiltDesign {
    /// `top` of `project`, elaborated and compiled once.
    pub fn of(project: &crate::project::ParityProject, top: &str) -> BuiltDesign {
        let ir = project.elaborate(top).unwrap_or_else(|r| panic!("{r}"));
        BuiltDesign::new(ir)
    }

    /// Compiles `ir` into the cache the tests share; a warning in the generated source fails the build, whether
    /// this call built the library or found it (an entry keeps the warnings of its build).
    pub fn new(ir: Ir) -> BuiltDesign {
        let ir = Arc::new(ir);
        let compiled = Transpiler::new(ir.clone())
            .unwrap_or_else(|e| panic!("{e}"))
            .compile(&CompileCache::shared().settings())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(compiled.report().warnings, "", "the generated source compiles with no warning");
        BuiltDesign { ir, compiled }
    }

    /// Runs a transient to `stop` seconds, at most `step` between points, and returns what the
    /// solver observed. The analog result, which nobody reads here, holds the last step alone: a run of the buck takes
    /// hundreds of thousands of steps, and each one kept holds every unknown.
    pub fn run(&self, stop: f64, step: f64) -> Seen {
        self.solve(AnalysisContext::default(), TransientAnalysisOptions::new(stop, step).with_record_from(stop), step).0
    }

    /// The same, with the analog result of the transient.
    pub fn run_with(&self, stop: f64, step: f64) -> (Seen, TransientAnalysisResult) {
        self.run_in(AnalysisContext::default(), stop, step)
    }

    /// The same, in the session `context` (its temperature, its `gmin`, ...).
    pub fn run_in(&self, context: AnalysisContext, stop: f64, step: f64) -> (Seen, TransientAnalysisResult) {
        self.solve(context, TransientAnalysisOptions::new(stop, step), step)
    }

    /// Runs the transient `options` states, at most `step` between points.
    fn solve(&self, context: AnalysisContext, mut options: TransientAnalysisOptions, step: f64) -> (Seen, TransientAnalysisResult) {
        let circuit = self.compiled.circuit().unwrap_or_else(|e| panic!("{e}"));
        let seen = Seen::default();
        options.max_time_step = step;
        let mut solver = Solver::new(circuit)
            .with_context(context)
            .with_tran_opts(options)
            .with_sink(seen.sink())
            .build();
        let result = solver.tran().unwrap_or_else(|e| panic!("{e}")).solve().unwrap_or_else(|e| panic!("{e}"));
        (seen, result)
    }
}
