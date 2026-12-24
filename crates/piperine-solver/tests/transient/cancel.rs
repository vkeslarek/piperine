//! The cancel flag of a transient: a flag set while the run goes ends it after the step accepted
//! last with `AnalogError::Cancelled`, and a flag never set changes no step.

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital;
use piperine_device_fixtures::mixed_design;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalogError, CircuitBuilder, CircuitInstance, Solver, TransientAnalysisOptions, TransientAnalysisResult};
use piperine_solver::protocol::{StepObserver, StepView};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const HALF: f64 = 1.0e-4;
const STOP: f64 = 1.0e-3;

/// An observer that counts its calls and sets the flag in the call numbered `at`.
struct SetAt {
    flag: Arc<AtomicBool>,
    calls: Rc<RefCell<usize>>,
    at: usize,
}

impl StepObserver for SetAt {
    fn step(&mut self, _: &StepView<'_>) {
        *self.calls.borrow_mut() += 1;
        if *self.calls.borrow() == self.at {
            self.flag.store(true, Ordering::Relaxed);
        }
    }
}

/// A clock that drives a DAC into an RC.
struct ClockedRc;

impl ClockedRc {
    /// The circuit.
    fn build() -> CircuitInstance {
        let net = |name: &str| BindPort::Net(name.to_string());
        let mut b = CircuitBuilder::new("clock -> dac -> rc");
        let gnd = b.ground();
        let o = b.node("o");
        let c = b.node("c");
        b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(HALF))], &[net("code")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[net("code"), BindPort::Node(o.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &o, &c);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-7, &c, &gnd);
        b.build().expect("build")
    }

    /// The transient to `STOP`.
    fn options() -> TransientAnalysisOptions {
        TransientAnalysisOptions::new(STOP, 1.0e-5)
    }

    /// The run with `options`.
    fn run(options: TransientAnalysisOptions) -> TransientAnalysisResult {
        let mut solver = Solver::new(Self::build()).with_tran_opts(options);
        let mut tran = solver.tran().expect("tran");
        tran.solve().expect("solve")
    }

    /// The bits of every unknown of the last step of `result`, by index.
    fn last_solution(result: &TransientAnalysisResult) -> Vec<(usize, u64)> {
        let step = result.last().expect("a step");
        let mut solution: Vec<(usize, u64)> = Self::build()
            .netlist()
            .all_references()
            .into_iter()
            .filter_map(|r| Some((r.index()?, step.get(r.variable().clone())?.to_bits())))
            .collect();
        solution.sort_unstable();
        solution
    }
}

#[test]
fn smo19_a_flag_set_at_the_third_step_ends_the_run_there() {
    let flag = Arc::new(AtomicBool::new(false));
    let calls = Rc::new(RefCell::new(0));
    let observer = SetAt { flag: Arc::clone(&flag), calls: Rc::clone(&calls), at: 3 };
    let mut solver = Solver::new(ClockedRc::build())
        .with_tran_opts(ClockedRc::options().with_cancel(flag))
        .with_step_observer(Box::new(observer));
    let outcome = solver.tran().expect("tran").solve();
    assert!(matches!(outcome, Err(AnalogError::Cancelled { .. })), "the run is cancelled");
    assert_eq!(*calls.borrow(), 3);
}

#[test]
fn smo19_a_flag_never_set_changes_no_step() {
    let plain = ClockedRc::run(ClockedRc::options());
    let flagged = ClockedRc::run(ClockedRc::options().with_cancel(Arc::new(AtomicBool::new(false))));
    assert!(plain.stats.steps_accepted > 3, "{} steps", plain.stats.steps_accepted);
    assert_eq!(flagged.stats.steps_accepted, plain.stats.steps_accepted);
    assert_eq!(ClockedRc::last_solution(&flagged), ClockedRc::last_solution(&plain));
}
