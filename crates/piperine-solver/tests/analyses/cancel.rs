//! The cancel flag of the analyses context (SMO-19): a periodic steady state ends at the next accepted step of
//! whichever of its transients is running, an operating point before its next Newton attempt, and a flag never
//! set changes nothing.

use piperine_analog_solver::convergence::SourceStepping;
use piperine_analog_solver::error::Result;
use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::failure_rules::Oscillator;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    AnalogError, AnalysisContext, CircuitBuilder, CircuitInstance, ConvergencePlan, HomotopyDriver, HomotopyStrategy, PssAnalysisOptions,
    Schedules, TraceFlags,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const PERIOD: f64 = 1.0e-3;

/// A sine-driven RC with a trip wire across its capacitor.
struct WiredRc;

impl WiredRc {
    /// The circuit.
    fn build() -> CircuitInstance {
        let mut b = CircuitBuilder::new("wired rc");
        let gnd = b.ground();
        let top = b.node("top");
        let out = b.node("out");
        let ports = [BindPort::Node(top.clone()), BindPort::Node(gnd.clone())];
        let params = [("amp", ParamValue::Real(5.0)), ("freq", ParamValue::Real(1.0 / PERIOD))];
        b.device(circuit::SineSource::module(), "v1", &params, &ports);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &out);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-6, &out, &gnd);
        b.device(circuit::TripWire::module(), "wire", &[], &[BindPort::Node(out), BindPort::Node(gnd)]);
        b.build().expect("build")
    }

    /// The time at which a steady state with a pre-roll of `tstab` is cancelled, its flag raised at `trip`.
    fn cancelled_at(tstab: f64, trip: f64) -> f64 {
        let flag = Arc::new(AtomicBool::new(false));
        circuit::TripWire::arm(Arc::clone(&flag), trip);
        let context = AnalysisContext { cancel: Some(flag.into()), ..AnalysisContext::default() };
        let mut circuit = Self::build();
        let options = PssAnalysisOptions::new(PERIOD).with_tstab(tstab);
        match circuit.pss(options, context).expect("pss").solve() {
            Err(AnalogError::Cancelled { time }) => time,
            other => panic!("the steady state is cancelled: {other:?}"),
        }
    }
}

#[test]
fn smo19_a_pss_cancelled_in_its_pre_roll_ends_there() {
    let time = WiredRc::cancelled_at(5.0 * PERIOD, 2.0 * PERIOD);
    assert!(time > PERIOD && time < 5.0 * PERIOD, "cancelled at {time:e} s, inside the pre-roll");
}

#[test]
fn smo19_a_pss_cancelled_in_its_shooting_ends_there() {
    let time = WiredRc::cancelled_at(2.0 * PERIOD, 2.5 * PERIOD);
    assert!(time > 2.0 * PERIOD && time <= 3.0 * PERIOD, "cancelled at {time:e} s, inside a shot");
}

#[test]
fn smo19_a_pss_with_a_flag_never_set_is_the_same_orbit() {
    let orbit = |cancel: Option<Arc<AtomicBool>>| {
        let context = AnalysisContext { cancel: cancel.map(Into::into), ..AnalysisContext::default() };
        let mut circuit = WiredRc::build();
        let result = circuit.pss(PssAnalysisOptions::new(PERIOD), context).expect("pss").solve().expect("orbit");
        (result.stats.shoot_iterations, result.stats.residual.to_bits(), result.trace.len())
    };
    assert_eq!(orbit(Some(Arc::new(AtomicBool::new(false)))), orbit(None));
}

/// Source stepping that raises `flag` in its second solve and keeps, for every solve, whether it was refused.
struct CancelledRamp {
    flag: Arc<AtomicBool>,
    refused: Arc<Mutex<Vec<bool>>>,
}

impl HomotopyStrategy for CancelledRamp {
    fn name(&self) -> &'static str {
        "cancelled-source-stepping"
    }

    fn converge(&self, driver: &mut dyn HomotopyDriver, schedules: &Schedules, trace: TraceFlags) -> Result<ndarray::Array1<f64>> {
        let mut watched = WatchedDriver { driver, ramp: self };
        SourceStepping.converge(&mut watched, schedules, trace)
    }
}

/// The driver as the ramp sees it.
struct WatchedDriver<'a> {
    driver: &'a mut dyn HomotopyDriver,
    ramp: &'a CancelledRamp,
}

impl HomotopyDriver for WatchedDriver<'_> {
    fn newton(&mut self) -> Result<ndarray::Array1<f64>> {
        let outcome = self.driver.newton();
        let mut refused = self.ramp.refused.lock().expect("the list of solves");
        refused.push(matches!(outcome, Err(AnalogError::Cancelled { .. })));
        if refused.len() == 2 {
            self.ramp.flag.store(true, Ordering::Relaxed);
        }
        outcome
    }

    fn set_gmin_extra(&mut self, g: f64) {
        self.driver.set_gmin_extra(g);
    }

    fn set_source_scale(&mut self, s: f64) {
        self.driver.set_source_scale(s);
    }

    fn gmin_floor(&self) -> f64 {
        self.driver.gmin_floor()
    }

    fn checkpoint_devices(&mut self) {
        self.driver.checkpoint_devices();
    }

    fn restore_devices(&mut self) {
        self.driver.restore_devices();
    }
}

#[test]
fn smo19_an_operating_point_cancelled_during_source_stepping_solves_no_more() {
    let mut b = CircuitBuilder::new("osc");
    let gnd = b.ground();
    let a = b.node("a");
    CircuitBuilding::add_resistor(&mut b, "r", 1e6, &a, &gnd);
    b.device(Oscillator::module(), "osc", &[], &[BindPort::Node(a), BindPort::Node(gnd)]);
    let mut circuit = b.build().expect("build");

    let flag = Arc::new(AtomicBool::new(false));
    let refused = Arc::new(Mutex::new(Vec::new()));
    let ramp = CancelledRamp { flag: Arc::clone(&flag), refused: Arc::clone(&refused) };
    let context = AnalysisContext { cancel: Some(flag.into()), ..AnalysisContext::default() };
    let mut dc = circuit.dc(context).expect("dc").with_plan(ConvergencePlan::new(vec![Box::new(ramp)]));
    let outcome = dc.solve().map(|_| ());

    assert!(matches!(outcome, Err(AnalogError::Cancelled { time }) if time == 0.0), "{outcome:?}");
    let refused = refused.lock().expect("the list of solves");
    assert!(refused.len() > 2, "the ramp asked again after the flag: {}", refused.len());
    assert_eq!(&refused[..2], [false, false]);
    assert!(refused[2..].iter().all(|r| *r), "no solve runs once the flag is set");
}
