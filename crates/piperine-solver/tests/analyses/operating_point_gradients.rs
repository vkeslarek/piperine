//! Gradients at an operating point: one transpose solve per output, a param read only through a derived one, a real carrier a reaction writes, and
//! the points of a sweep.

use piperine_device_fixtures::circuit::OptionalResistor;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital::Sampler;
use piperine_device_fixtures::mixed_design::Delay;
use piperine_device_fixtures::solver_devices::sensitivity_fallback::FallbackConductance;
use piperine_solver::prelude::{
    AdjointOptions, AdjointParam, AnalogReference, AnalysisContext, BindPort, CircuitBuilder, CircuitInstance, CircuitNet, GradientParam, GradientRequest, MissingGradient, NetId, ObservedReal,
    ParamTangent, ParamValue, RoundedPlace, RoundedRead, TangentCounts,
};

/// The supply, in volts.
const SUPPLY: f64 = 10.0;

/// A source `v` through the resistor `r1` into the node `mid`.
struct Divider {
    /// The circuit so far.
    builder: CircuitBuilder,
    /// The node between.
    mid: AnalogReference,
}

impl Divider {
    /// The divider whose upper resistor has `ohms`; nothing pulls `mid` down yet.
    fn through(ohms: f64) -> Divider {
        let mut builder = CircuitBuilder::new("divider");
        let (ground, top, mid) = (builder.ground(), builder.node("top"), builder.node("mid"));
        CircuitBuilding::add_voltage_source(&mut builder, "v", SUPPLY, &top, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", ohms, &top, &mid);
        Divider { builder, mid }
    }

    /// Adds the resistor `name` of `ohms` from `mid` to the ground.
    fn load(mut self, name: &str, ohms: f64) -> Divider {
        let ground = self.builder.ground();
        CircuitBuilding::add_resistor(&mut self.builder, name, ohms, &self.mid, &ground);
        self
    }

    /// The circuit, its node `mid` and the net of that node.
    fn built(self) -> (CircuitInstance, AnalogReference, CircuitNet) {
        let circuit = self.builder.build().expect("build");
        let is_mid = |net: &CircuitNet| net.analog_variable().is_some_and(|variable| **variable == **self.mid.variable());
        let net = circuit.nets().into_iter().find(is_mid).expect("the net of `mid`");
        (circuit, self.mid, net)
    }

    /// How the param `param` of `label` moves, by `value` for each unit of the param asked.
    fn moved(label: &str, param: &str, value: f64) -> ParamTangent {
        ParamTangent { label: label.into(), param: param.into(), leaf: 0, value }
    }

    /// The param `param` of `label` at `value`, which moves alone.
    fn param(label: &str, param: &str, value: f64) -> GradientParam {
        GradientParam { name: format!("{label}.{param}"), value, moves: vec![Divider::moved(label, param, 1.0)] }
    }

    /// The derivative of `mid` by each of `params` at the operating point, and the solves it took.
    fn gradients(circuit: &mut CircuitInstance, mid: &AnalogReference, params: &[GradientParam]) -> (Vec<f64>, TangentCounts) {
        let request = GradientRequest { params: params.to_vec(), observed: Vec::new(), rounded: Vec::new(), described: Vec::new(), immediate: Vec::new() };
        let mut solver = circuit.dc(AnalysisContext::default()).expect("dc").with_gradients(request).expect("the request");
        solver.solve().expect("the operating point");
        let view = solver.gradients().expect("a solve asked for derivatives gives them");
        let index = mid.index().expect("a solved node");
        let gradients = (0..params.len()).map(|param| view.unknown(param, index).expect("given").expect("not missing")).collect();
        (gradients, solver.sensitivity().expect("carried").counts())
    }

    /// `given` is `expected`, to the last places of a linear solve.
    fn assert_agrees(what: &str, given: f64, expected: f64) {
        assert!((given - expected).abs() <= 1.0e-9 * expected.abs(), "{what}: {given} against {expected}");
    }
}

#[test]
fn one_transpose_solve_for_eight_params() {
    // v(mid) = V g1 / G, with G the sum of the conductances: by r1 it moves by -(V g1^2 (G - g1)) / G^2, by a load r by V g1 g^2 / G^2, by V by
    // g1 / G
    let loads: Vec<(String, f64)> = (2..=7).map(|index| (format!("r{index}"), f64::from(index) * 1.0e3)).collect();
    let build = || loads.iter().fold(Divider::through(1.0e3), |divider, (name, ohms)| divider.load(name, *ohms)).built();
    let first = 1.0e-3;
    let total = first + loads.iter().map(|(_, ohms)| 1.0 / ohms).sum::<f64>();
    let mut params = vec![Divider::param("r1", "r", 1.0e3)];
    let mut expected = vec![-SUPPLY * first * first * (total - first) / (total * total)];
    for (name, ohms) in &loads {
        params.push(Divider::param(name, "r", *ohms));
        expected.push(SUPPLY * first / (ohms * ohms) / (total * total));
    }
    params.push(Divider::param("v", "dc", SUPPLY));
    expected.push(first / total);
    assert_eq!(params.len(), 8);

    for count in [1, 8] {
        let (mut circuit, mid, net) = build();
        let asked = params[..count].iter().map(|param| AdjointParam::alone(&param.moves[0].label, &param.moves[0].param)).collect();
        let adjoint = circuit.adjoint(AdjointOptions::new(net.clone(), asked), AnalysisContext::default()).expect("adjoint").solve().expect("the adjoint solve");
        assert_eq!(adjoint.transpose_solves, 1, "{count} params, one output, one transpose solve");
        let (gradients, counts) = Divider::gradients(&mut circuit, &mid, &params[..count]);
        // every one of the three unknowns is an output of the run, which takes the fewer solves: one by param, or one by unknown
        let solves = if count == 1 { (1, 0) } else { (0, 3) };
        assert_eq!(counts, TangentCounts { factorizations: 1, solves: solves.0, transposed_solves: solves.1 });
        for ((param, gradient), expected) in params.iter().zip(gradients).zip(&expected) {
            let ParamTangent { label, param: name, .. } = &param.moves[0];
            Divider::assert_agrees(&param.name, gradient, *expected);
            Divider::assert_agrees(&param.name, adjoint.get(net.label(), label, name).expect("asked"), *expected);
        }
    }
}

#[test]
fn a_param_read_only_through_a_derived_param_is_not_zero() {
    // `spare.r` is read by no function of its device. The loads derive from it as `r2.r = 3 spare.r` and `g3.g = 1e-3 / spare.r` at
    // `spare.r = 1e3`, so with v = V g1 / G and G = g1 + 1/r2 + g3 + 1 mS (that of `spare` itself):
    // dv/d(spare.r) = V g1 / G^2 (3 / r2^2 + 1e-3 / spare.r^2).
    let (spare, r2) = (1.0e3, 3.0e3);
    let build = || {
        let mut divider = Divider::through(1.0e3).load("r2", r2);
        let ports = [BindPort::Node(divider.mid.clone()), BindPort::Node(divider.builder.ground())];
        divider.builder.device(OptionalResistor::module(), "spare", &[("r", ParamValue::Real(spare))], &ports);
        // this one declares no partial against its param, so what it gives is a difference
        divider.builder.device(FallbackConductance::module(), "g3", &[("g", ParamValue::Real(1.0e-3 / spare))], &ports);
        divider.built()
    };
    let total = 1.0e-3 + 1.0 / r2 + 1.0e-3 / spare + 1.0e-3;
    let expected = SUPPLY * 1.0e-3 / (total * total) * (3.0 / (r2 * r2) + 1.0e-3 / (spare * spare));
    let derived = GradientParam {
        moves: vec![Divider::moved("spare", "r", 1.0), Divider::moved("r2", "r", 3.0), Divider::moved("g3", "g", -1.0e-3 / (spare * spare))],
        ..Divider::param("spare", "r", spare)
    };

    let (mut circuit, mid, net) = build();
    let (gradients, _) = Divider::gradients(&mut circuit, &mid, std::slice::from_ref(&derived));
    let mut adjoint = |param: AdjointParam| {
        let result = circuit.adjoint(AdjointOptions::new(net.clone(), vec![param]), AnalysisContext::default()).expect("adjoint").solve().expect("the adjoint solve");
        (result.get(net.label(), "spare", "r").expect("asked"), result.transpose_solves)
    };
    assert_eq!(adjoint(AdjointParam::alone("spare", "r")).0, 0.0, "said to move alone, it reaches nothing");
    let (through, solves) = adjoint(AdjointParam::moving("spare", "r", derived.moves));
    assert_eq!(solves, 1);
    // the difference of the conductance is of a step of 1e-6 of its value, exact but for the rounding of what it subtracts
    for (what, given) in [("the run", gradients[0]), ("the adjoint", through)] {
        assert!((given / expected - 1.0).abs() < 1.0e-6, "{what}: {given} against {expected}");
    }
}

#[test]
fn a_real_a_reaction_writes_at_the_operating_point_moves_with_what_it_sampled() {
    // `go` fires in the operating point and the sampler writes v(mid) = V r2 / (r1 + r2) into a real net
    let (r1, r2) = (1.0e3, 3.0e3);
    let mut divider = Divider::through(r1).load("r2", r2);
    divider.builder.device(Delay::module(), "kick", &[("at", ParamValue::Real(0.0))], &[BindPort::Net("go".into())]);
    let ports = [BindPort::Node(divider.mid.clone()), BindPort::Net("go".into()), BindPort::Net("sample".into())];
    divider.builder.device(Sampler::module(), "sampler", &[], &ports);
    let (mut circuit, _, _) = divider.built();
    let sample = circuit.bound().names.nets["net:sample"];
    let request = GradientRequest {
        params: vec![Divider::param("r1", "r", r1), Divider::param("v", "dc", SUPPLY)],
        observed: vec![ObservedReal::Net { net: NetId(sample.0), leaf: 0 }],
        rounded: Vec::new(),
        described: Vec::new(),
        immediate: Vec::new(),
    };
    let mut solver = circuit.dc(AnalysisContext::default()).expect("dc").with_gradients(request).expect("the request");
    solver.solve().expect("the operating point");
    let view = solver.gradients().expect("carried");
    let given = [0, 1].map(|param| view.observed(param, 0).expect("asked").expect("not missing"));
    Divider::assert_agrees("by r1.r", given[0], -SUPPLY * r2 / ((r1 + r2) * (r1 + r2)));
    Divider::assert_agrees("by v.dc", given[1], r2 / (r1 + r2));
    drop(solver);
    let held = f64::from_le_bytes(circuit.bound().digital.read(sample).try_into().expect("one real"));
    Divider::assert_agrees("the sample itself", held, SUPPLY * r2 / (r1 + r2));
}

#[test]
fn a_sweep_takes_the_motion_of_each_point_and_keeps_that_of_a_carrier() {
    // The lower resistance derives from the swept one as r2 = r1^2 / 1 kOhm, so v(mid) = V r1 / (1 kOhm + r1) and
    // dv/d(r1) = V 1 kOhm / (1 kOhm + r1)^2, with r2 moving by 2 r1 / 1 kOhm: another number at each point. The sampler fires at the
    // first point alone, so its net keeps the value of that point and the derivative it had there.
    let base = 1.0e3;
    let mut divider = Divider::through(base).load("r2", base);
    divider.builder.device(Delay::module(), "kick", &[("at", ParamValue::Real(0.0))], &[BindPort::Net("go".into())]);
    let ports = [BindPort::Node(divider.mid.clone()), BindPort::Net("go".into()), BindPort::Net("sample".into())];
    divider.builder.device(Sampler::module(), "sampler", &[], &ports);
    let (mut circuit, mid, _) = divider.built();
    let sample = circuit.bound().names.nets["net:sample"];
    let points = [1.0e3, 2.0e3, 4.0e3];
    let by_hand = |upper: f64| SUPPLY * base / ((base + upper) * (base + upper));
    for (index, upper) in points.into_iter().enumerate() {
        circuit.set("r1", "r", ParamValue::Real(upper)).expect("set");
        circuit.set("r2", "r", ParamValue::Real(upper * upper / base)).expect("set");
        let swept = GradientParam { moves: vec![Divider::moved("r1", "r", 1.0), Divider::moved("r2", "r", 2.0 * upper / base)], ..Divider::param("r1", "r", upper) };
        let request = GradientRequest { params: vec![swept], observed: vec![ObservedReal::Net { net: NetId(sample.0), leaf: 0 }], rounded: Vec::new(), described: Vec::new(), immediate: Vec::new() };
        let solver = circuit.dc(AnalysisContext::default()).expect("dc").as_a_sweep_point();
        let solver = solver.followed_by_another_point(index + 1 < points.len()).after_another_point(index > 0);
        let mut solver = solver.with_gradients(request).expect("the request");
        solver.solve().expect("the point");
        let view = solver.gradients().expect("carried");
        let solved = view.unknown(0, mid.index().expect("a solved node")).expect("given").expect("not missing");
        Divider::assert_agrees(&format!("v(mid) at {upper} ohms"), solved, by_hand(upper));
        let kept = view.observed(0, 0).expect("asked").expect("not missing");
        Divider::assert_agrees(&format!("the sample at {upper} ohms"), kept, by_hand(base));
        drop(solver);
        let held = f64::from_le_bytes(circuit.bound().digital.read(sample).try_into().expect("one real"));
        Divider::assert_agrees("the value of the sample", held, 0.5 * SUPPLY);
    }
}

#[test]
fn a_read_a_cast_rounds_refuses_only_the_params_that_move_it() {
    // The host says that a cast rounds what the reaction of `sampler` reads, and the value of `r3.r`. By `r3.r` the node has no derivative,
    // nor has the sample of it; by the source the node has 1/2, for the loads are 1 kOhm in parallel, and the sample has none; and what is of another
    // circuit, `apart.dc`, moves neither, which is a number for both.
    let mut divider = Divider::through(1.0e3).load("r2", 2.0e3).load("r3", 2.0e3);
    let (ground, elsewhere) = (divider.builder.ground(), divider.builder.node("elsewhere"));
    CircuitBuilding::add_voltage_source(&mut divider.builder, "apart", 1.0, &elsewhere, &ground);
    CircuitBuilding::add_resistor(&mut divider.builder, "r4", 1.0e3, &elsewhere, &ground);
    divider.builder.device(Delay::module(), "kick", &[("at", ParamValue::Real(0.0))], &[BindPort::Net("go".into())]);
    let ports = [BindPort::Node(divider.mid.clone()), BindPort::Net("go".into()), BindPort::Net("sample".into())];
    divider.builder.device(Sampler::module(), "sampler", &[], &ports);
    let (mut circuit, mid, _) = divider.built();
    let sample = circuit.bound().names.nets["net:sample"];
    let rounded = |label: &str, place: RoundedPlace, read: &str| RoundedRead { label: label.into(), place, read: read.into(), written: "a float".into() };
    // `r` is the first discrete pin of a resistor
    let request = GradientRequest {
        params: vec![Divider::param("r3", "r", 2.0e3), Divider::param("v", "dc", SUPPLY), Divider::param("apart", "dc", 1.0)],
        observed: vec![ObservedReal::Net { net: NetId(sample.0), leaf: 0 }],
        rounded: vec![rounded("sampler", RoundedPlace::Reaction { reaction: 0, read: 0, write: 0, delay: false }, "the sampled node"), rounded("r3", RoundedPlace::Pin(0), "param `r`")],
        described: vec!["sampler".into()],
        immediate: Vec::new(),
    };
    let mut solver = circuit.dc(AnalysisContext::default()).expect("dc").with_gradients(request).expect("the request");
    solver.solve().expect("the operating point");
    let view = solver.gradients().expect("carried");
    let index = mid.index().expect("a solved node");
    let missing = |given: Result<f64, &MissingGradient>, expected: &str| match given {
        Err(MissingGradient::Rounded { read, .. }) => assert_eq!(read, expected),
        other => panic!("{expected}: {other:?}"),
    };
    missing(view.unknown(0, index).expect("given"), "param `r`");
    let sampled = view.observed(0, 0).expect("asked");
    assert!(matches!(sampled, Err(MissingGradient::Rounded { .. })), "for either of the two casts on its way: {sampled:?}");
    Divider::assert_agrees("the node by the source", view.unknown(1, index).expect("given").expect("not missing"), 0.5);
    missing(view.observed(1, 0).expect("asked"), "the sampled node");
    assert_eq!((view.unknown(2, index), view.observed(2, 0)), (Some(Ok(0.0)), Some(Ok(0.0))));
}

#[test]
fn a_potential_a_cast_rounds_takes_the_derivative_of_what_its_instance_writes() {
    // `r4` rounds the node of its own circuit: the param that moves the node loses what `r4` writes, and the divider keeps its numbers
    let mut divider = Divider::through(1.0e3).load("r2", 1.0e3);
    let (ground, elsewhere) = (divider.builder.ground(), divider.builder.node("elsewhere"));
    CircuitBuilding::add_voltage_source(&mut divider.builder, "apart", 1.0, &elsewhere, &ground);
    CircuitBuilding::add_resistor(&mut divider.builder, "r4", 1.0e3, &elsewhere, &ground);
    let (mut circuit, mid, _) = divider.built();
    let request = GradientRequest {
        params: vec![Divider::param("v", "dc", SUPPLY), Divider::param("apart", "dc", 1.0)],
        observed: Vec::new(),
        rounded: vec![RoundedRead { label: "r4".into(), place: RoundedPlace::Probes, read: "a potential".into(), written: "the flow".into() }],
        described: Vec::new(),
        immediate: Vec::new(),
    };
    let mut solver = circuit.dc(AnalysisContext::default()).expect("dc").with_gradients(request).expect("the request");
    solver.solve().expect("the operating point");
    let view = solver.gradients().expect("carried");
    let (mid, elsewhere) = (mid.index().expect("a solved node"), elsewhere.index().expect("a solved node"));
    Divider::assert_agrees("the divider by its source", view.unknown(0, mid).expect("given").expect("not missing"), 0.5);
    assert!(matches!(view.unknown(1, elsewhere), Some(Err(MissingGradient::Rounded { read, .. })) if read == "a potential"));
    assert_eq!((view.unknown(1, mid), view.unknown(0, elsewhere)), (Some(Ok(0.0)), Some(Ok(0.0))));
}
