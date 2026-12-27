//! Evaluating analog functions: a function whose read bytes did not change is
//! not called (F3, C11); setting a discrete slot makes its readers run again
//! (C21); a non-finite value or seeded partial fails the solve naming
//! instance, cell and origin (A4, C12); ambient inputs carry the solve's
//! coordinates (C20); partials against params are not seeded in a Newton
//! solve; a device fault reaches the caller with its code and the instance.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, LimitSpecification, Linkage, Read, TermEnd, TermOperator, Write,
};
use piperine_device_fixtures::analog::{RecordedCall, FixtureModules};
use piperine_device_fixtures::assembly::Circuits;
use piperine_device_fixtures::examples::ShapeParts;
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{SolveEnvironment, AnalogPlan, Assembly};

#[test]
fn a_clean_function_is_not_called() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 101, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(0)]);
    let res = Circuits::tagged("r1", m.counted, 102, vec![Circuits::at(&n[0]), Ground], vec![Discrete(1), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res], &mut net).expect("bind"));
    assembly.set_discrete(1, &Circuits::real_bytes(1e-3));
    assembly.set_discrete(2, &Circuits::real_bytes(1e3));

    let mut x = vec![0.5];
    for _ in 0..10 {
        assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    }
    assert_eq!(RecordedCall::recorded(101).len(), 1, "the source reads only its param: one call across ten iterations");
    assert_eq!(RecordedCall::recorded(102).len(), 1, "the resistor's pins did not move");

    x[0] = 0.75;
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(101).len(), 1, "the source does not read the pin that moved");
    let r = RecordedCall::recorded(102);
    assert_eq!(r.len(), 2, "the resistor runs again when a pin it reads moves");
    assert_eq!(Circuits::real_of(&r[1].reads[0]), 0.75);
}

#[test]
fn a_function_reads_the_slots_as_they_stand_after_a_mark_is_put_back() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 203, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(1e-3));
    let x = [0.5];
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");

    // the slot changes, no solve reads it yet, and a mark keeps that state through one that does
    assembly.set_discrete(0, &Circuits::real_bytes(2e-3));
    let mark = assembly.set_aside();
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assembly.put_back(mark);
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    let calls = RecordedCall::recorded(203);
    assert_eq!(calls.len(), 3, "the call put back read the old value, so the function runs again");
    assert_eq!(Circuits::real_of(&calls[2].reads[0]), 2e-3);

    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(203).len(), 3, "nothing changed since");
}

#[test]
fn setting_a_discrete_slot_makes_its_readers_dirty() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 201, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(0)]);
    let res = Circuits::tagged("r1", m.counted, 202, vec![Circuits::at(&n[0]), Ground], vec![Discrete(1), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(1e-3));
    assembly.set_discrete(2, &Circuits::real_bytes(1e3));
    let x = [0.5];
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(201).len(), 1);

    assembly.set_discrete(0, &Circuits::real_bytes(1e-3));
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(201).len(), 1, "the same bytes are no change (P2)");

    assembly.set_discrete(0, &Circuits::real_bytes(2e-3));
    assembly.evaluate(&x, EvalCircuits::dc()).expect("evaluate");
    let s = RecordedCall::recorded(201);
    assert_eq!(s.len(), 2, "a reader of the slot runs again in the next solve");
    assert_eq!(Circuits::real_of(&s[1].reads[0]), 2e-3, "and reads the new bytes");
    assert_eq!(RecordedCall::recorded(202).len(), 1, "a function that does not read the slot stays clean");
}

#[test]
fn a_non_finite_value_names_instance_cell_and_origin() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let mut run = |mode: f64| {
        let f = Circuits::instance("top.x1", m.faulty, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![f], &mut net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(mode));
        assembly.evaluate(&[0.3, 0.1], EvalCircuits::dc()).map_err(|e| e.to_string())
    };
    assert!(run(0.0).is_ok());

    let err = run(1.0).expect_err("a NaN value");
    for part in ["top.x1", "term `i`", "fixture:faulty:T0", "NaN"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
    let err = run(2.0).expect_err("an infinite seeded partial");
    for part in ["top.x1", "partial 0 of term `i`", "fixture:faulty:T0", "inf"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
    assert!(run(3.0).is_ok(), "a partial against a param is not seeded, hence not read, in a Newton solve");
}

#[test]
fn a_delay_and_a_limit_that_are_not_finite_name_instance_entry_and_origin() {
    // ABI §9.5. The term of the owner reads its pins and not the limit, so the limit alone is not finite
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let ends = || vec![Circuits::at(&n[0]), Circuits::at(&n[1])];
    let mut run = |device, slots: Vec<f64>| {
        let bound = Circuits::instance("top.x3", device, ends(), (0..slots.len() as u32).map(Discrete).collect());
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![bound], &mut net).expect("bind"));
        for (slot, value) in slots.iter().enumerate() {
            assembly.set_discrete(slot as u32, &Circuits::real_bytes(*value));
        }
        assembly.evaluate(&[0.3, 0.1], EvalCircuits::dc()).map_err(|e| e.to_string())
    };
    for value in [f64::NAN, f64::INFINITY] {
        let shown = value.to_string();
        let delay = run(m.delay_line, vec![value, 1e-6]).expect_err("a delay that is not finite");
        for part in ["top.x3", "term `d`", "fixture:delay:T0", &shown] {
            assert!(delay.contains(part), "`{delay}` does not name {part}");
        }
        let limit = run(m.owner, vec![value]).expect_err("a limit that is not finite");
        for part in ["top.x3", "input `x`", "fixture:owner:I0", &shown] {
            assert!(limit.contains(part), "`{limit}` does not name {part}");
        }
    }
    assert!(run(m.delay_line, vec![1e-7, 1e-6]).is_ok() && run(m.owner, vec![-0.1]).is_ok());
}

/// A limit whose proposed value is the parameter `proposed`; its limited value and the term of the one function are the voltage of `p`.
struct ProposedValueDevice;

impl ProposedValueDevice {
    /// The shape of `ProposedValueDevice`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let proposed = builder.discrete_pin(DiscretePinSpecification::new("proposed", &F64, Linkage::parameter()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let limit = builder.limit(LimitSpecification::new("x").origin("proposed:I0"));
        let i = builder.term(ShapeParts::term_between("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let mut all = FunctionSpecification::new("all");
        all.owns_limit_correction();
        let voltage = all.read::<f64>(Read::continuous_pin_value(p));
        all.read::<f64>(Read::discrete_pin_value(proposed));
        all.write::<f64>(Write::limit_proposed(limit));
        all.write::<f64>(Write::limit_value(limit));
        let current = all.write::<f64>(Write::term_value(i));
        all.partial(current, voltage);
        builder.function(all);
        builder.freeze().expect("the shape of the device freezes")
    }

    /// The module of the device.
    fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<ProposedValueDevice>(&MODULE, "proposed_value_device")
    }
}

impl DeviceImplementation for ProposedValueDevice {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ProposedValueDevice::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ProposedValueDevice, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let voltage = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &ShapeParts::real(frame, 1)?)?;
        frame.write(WritePosition::at(1), &voltage)?;
        frame.write(WritePosition::at(2), &voltage)?;
        frame.partials(&[1.0])
    }
}

#[test]
fn a_proposed_value_that_is_not_finite_names_instance_entry_and_origin() {
    // ABI §9.5. The limited value and the term are finite, so the proposed value alone is not
    let (mut net, n) = Circuits::netlist(1, &[]);
    let mut run = |proposed: f64| {
        let bound = Circuits::instance("top.x4", ProposedValueDevice::module(), vec![Circuits::at(&n[0])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![bound], &mut net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(proposed));
        assembly.evaluate(&[0.3], EvalCircuits::dc()).map_err(|e| e.to_string())
    };
    for value in [f64::NAN, f64::INFINITY] {
        let refused = run(value).expect_err("a proposed value that is not finite");
        for part in ["top.x4", "input `x`.PROPOSED", "proposed:I0", &value.to_string()] {
            assert!(refused.contains(part), "`{refused}` does not name {part}");
        }
    }
    assert!(run(0.3).is_ok());
}

#[test]
fn a_device_fault_names_the_instance() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let f = Circuits::instance("top.x2", m.faulty, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![f], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(4.0));
    let err = assembly.evaluate(&[0.3, 0.1], EvalCircuits::dc()).expect_err("a fault").to_string();
    for part in ["top.x2", "function `i`", "code 7", "mode four"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
}

#[test]
fn ambient_inputs_carry_the_solve_coordinates() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let p = Circuits::tagged("p1", m.probe, 301, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![p], &mut net).expect("bind"));
    let x = [0.2];

    let stepping = SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: 1e-6, source_scale: 0.25 };
    let at_rest = SolveEnvironment { gmin: 1e-12, source_scale: 1.0, ..stepping };
    let tran = SolveEnvironment { time: 2.5e-6, frequency: 0.0, is_static: false, equilibrium: false, gmin: 1e-12, source_scale: 1.0 };
    let sweep = SolveEnvironment { time: 0.0, frequency: 1.0e3, is_static: false, equilibrium: false, gmin: 1e-12, source_scale: 1.0 };
    for ambient in [stepping, at_rest, tran, sweep] {
        assembly.evaluate(&x, ambient).expect("evaluate");
    }
    let c = RecordedCall::recorded(301);
    assert_eq!(c.len(), 4, "each new coordinate is a changed input");
    let read = |i: usize| {
        let r = &c[i].reads;
        (Circuits::real_of(&r[1]), Circuits::real_of(&r[2]), r[3].clone(), Circuits::real_of(&r[4]), Circuits::real_of(&r[5]))
    };
    assert_eq!(read(0), (0.0, 0.0, vec![1], 1e-6, 0.25), "TIME 0 and STATIC 1 in an equilibrium solve");
    assert_eq!(read(1), (0.0, 0.0, vec![1], 1e-12, 1.0), "GMIN and SOURCE_SCALE at rest");
    assert_eq!(read(2), (2.5e-6, 0.0, vec![0], 1e-12, 1.0), "TIME is the solve's time");
    assert_eq!(read(3), (0.0, 1.0e3, vec![0], 1e-12, 1.0), "FREQ is the sweep point's frequency");
}

#[test]
fn params_are_not_seeded_in_a_newton_solve() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let src = Circuits::tagged("i1", m.source, 401, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(1)]);
    let res = Circuits::tagged("r1", m.counted, 402, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res], &mut net).expect("bind"));
    assembly.set_discrete(2, &Circuits::real_bytes(1e3));
    assembly.evaluate(&[0.5], EvalCircuits::dc()).expect("evaluate");
    assert_eq!(RecordedCall::recorded(401)[0].seed, vec![false], "d(i)/d(idc) is against a param");
    assert_eq!(RecordedCall::recorded(402)[0].seed, vec![true, true, false], "seeded against p and n, not against r");
}

/// The circuits the eval tests build.
pub struct EvalCircuits;

impl EvalCircuits {
    /// The dc helper `dc`.
    fn dc() -> SolveEnvironment {
        SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: 1e-12, source_scale: 1.0 }
    }
}

/// A current source over a resistor and a diode, assembled at each iterate by one assembly, which reuses a function whose reads did not move, or
/// by a new one, which reuses nothing.
struct Reusing<'a> {
    /// The assembly kept between iterates; none builds one for each.
    kept: Option<Assembly>,
    /// The recording tags of the source and the resistor.
    tags: [u64; 2],
    /// The unknowns.
    net: &'a piperine_analog_solver::netlist::AnalogNetlist,
    /// The bits of every iterate the solve assembled at.
    iterates: Vec<u64>,
}

impl<'a> Reusing<'a> {
    /// A solve that reuses, or not, with these recording tags.
    fn new(net: &'a piperine_analog_solver::netlist::AnalogNetlist, reuse: bool, tags: [u64; 2]) -> Reusing<'a> {
        let kept = reuse.then(|| Reusing::assembly(tags));
        Reusing { kept, tags, net, iterates: Vec::new() }
    }

    /// 1 mA out of the ground into the node, 1 kohm and a diode from it to the ground.
    fn assembly(tags: [u64; 2]) -> Assembly {
        let m = FixtureModules::all();
        // the netlist of the test, built again: binding takes it mutably and the solves hold the test's
        let (mut net, _) = Circuits::netlist(1, &[]);
        let node = net.all_references().into_iter().find(|reference| reference.index().is_some()).expect("the node");
        let src = Circuits::tagged("i1", m.source, tags[0], vec![Ground, Circuits::at(&node)], vec![Discrete(0), Discrete(1)]);
        let res = Circuits::tagged("r1", m.counted, tags[1], vec![Circuits::at(&node), Ground], vec![Discrete(0), Discrete(2)]);
        let diode = Circuits::instance("d1", m.plain_diode, vec![Circuits::at(&node), Ground], vec![Discrete(3)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![src, res, diode], &mut net).expect("bind"));
        for (slot, value) in [(1, 1e-3), (2, 1e3), (3, 1e-14)] {
            assembly.set_discrete(slot, &Circuits::real_bytes(value));
        }
        assembly
    }

    /// The bits of the solution from 0 V under the default tolerances.
    fn solve(&mut self) -> u64 {
        let mut solver = piperine_device_fixtures::assembly::Solver::new(self, 1, 4).expect("a pattern");
        self.iterates.clear();
        let (tolerances, policy) = (piperine_analog_solver::tolerances::Tolerances::default(), piperine_analog_solver::tolerances::Policy::default());
        let tolerances = tolerances.of_unknowns(piperine_analog_solver::math::newton_raphson::NonLinearSystem::netlist(self));
        solver.solve_to_tolerances(self, &tolerances, &policy).expect("the solve converges")[0].to_bits()
    }
}

impl piperine_analog_solver::math::newton_raphson::NonLinearSystem<piperine_analog_solver::netlist::AnalogReference, f64> for Reusing<'_> {
    fn assemble(&mut self, state: &piperine_analog_solver::math::circular_array::CircularArrayBuffer2<f64>) -> piperine_analog_solver::error::Result<piperine_device_fixtures::assembly::Stamps> {
        let iterate = piperine_device_fixtures::assembly::AssemblySolves::iterate(state);
        self.iterates.push(iterate[0].to_bits());
        match &mut self.kept {
            Some(assembly) => assembly.assemble_dc(&iterate, EvalCircuits::dc()),
            None => Reusing::assembly(self.tags).assemble_dc(&iterate, EvalCircuits::dc()),
        }
    }

    fn netlist(&self) -> &piperine_analog_solver::netlist::AnalogNetlist {
        self.net
    }
}

#[test]
fn reusing_a_function_does_not_change_what_counts_as_converged() {
    // §17.1 rule 5: a Newton solve that reuses the outputs of a function whose reads did not move goes through the iterates of one that calls every
    // function every time, stops at the same one and gives the same bits. The source reads its param alone: the one solve calls it once
    let (net, _) = Circuits::netlist(1, &[]);
    let (mut reusing, mut calling) = (Reusing::new(&net, true, [311, 312]), Reusing::new(&net, false, [313, 314]));
    let (kept, fresh) = (reusing.solve(), calling.solve());
    assert_eq!(kept, fresh);
    assert_eq!(reusing.iterates, calling.iterates);
    assert!(reusing.iterates.len() > 4, "the diode takes several iterations: {}", reusing.iterates.len());
    assert_eq!(RecordedCall::recorded(311).len(), 1, "the outputs of the source are reused");
    assert!(RecordedCall::recorded(313).len() >= calling.iterates.len(), "and called at every iterate by the other");
}
