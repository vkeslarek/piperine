//! The shape of each `analog-structure` form: switch branches and conditional contributions, derivative sites and their `abstol` pins, guarded `limit` and
//! `bound_step` sites, param events and reached carriers. Each test builds
//! a small body by hand and reads its shape entry by entry; every expected entry is written from
//! the design (mechanisms 1 to 3) and the ABI, and every shape passes the validator. A body `check()` refuses is a
//! plan error, not a panic.

use super::shape_entry::ShapeEntry;
use piperine_abi::raw::{GROUND, RawRead, RawShape, SESSION_DEFAULT, aspect, linkage_kind, term_operator};
use piperine_abi::validate::Validator;
use piperine_ir::{
    BodySpec, BranchKind, Carrier, CarrierRole, Child, Expression, InstanceSpec, Ir, IrBuilder, BuildNetSpec, Operator, IrOrigin, QuantityRole, Reach, ReachedItem, AnalogSite, IrReal, Statement, ValueType, WholeDerivative, HistoryOperator, HistoryRole,
};
use piperine_plan::{BodyPlan, PlanMode, PlanSource, PlanTarget, PlanTerm};

use piperine_ir_fixtures::structure;

use structure::{ParamEvents, Switching, SwitchingWrites};

/// Entries of a shape the structure tests read: the plan, pin names, terms and the terms function.
struct Find;

impl Find {
    /// The plan of the only body of `ir`.
    fn plan(ir: &Ir) -> BodyPlan {
        BodyPlan::build(ir.bodies().next().expect("a body")).expect("the body plans")
    }

    /// The read of a continuous pin's value.
    fn continuous(pin: u32) -> RawRead {
        ShapeEntry::read(aspect::CONTINUOUS_PIN_VALUE, pin)
    }

    /// The read of a discrete pin's value.
    fn discrete(pin: u32) -> RawRead {
        ShapeEntry::read(aspect::DISCRETE_PIN_VALUE, pin)
    }

    /// The terms of a shape as `(name, operator, positive, negative)`.
    fn terms(shape: &RawShape<'_>) -> Vec<(String, u32, u32, u32)> {
        shape.terms.iter().map(|t| (t.name.as_str().to_string(), t.operator, t.positive, t.negative)).collect()
    }

    /// The names of the continuous pins and of the discrete pins of a shape, each in table order.
    fn pin_names<'s>(shape: &'s RawShape<'_>) -> (Vec<&'s str>, Vec<&'s str>) {
        (shape.continuous_pins.iter().map(|p| p.name.as_str()).collect(), shape.discrete_pins.iter().map(|p| p.name.as_str()).collect())
    }

    /// The plan of the `terms` function.
    fn terms_plan(plan: &BodyPlan) -> &piperine_plan::FunctionPlan {
        plan.functions().iter().find(|f| f.mode == PlanMode::Terms).expect("a terms function")
    }
}

#[test]
fn a_switch_branch_has_a_flow_pin_and_an_equation_term() {
    // Design mechanism 2: a switch branch has the shape of a potential branch: the private flow
    // pin `b0.flow`, the term `b0.flow` = DIRECT {a, gnd}, and the term `b0.eq` = DIRECT {b0.flow, gnd}.
    let ir = Switching::ir(BranchKind::Switch, Switching::on_the_carrier);
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    let flow = ShapeEntry::continuous_pin(shape, "b0.flow");
    let a = ShapeEntry::continuous_pin(shape, "a");
    let pin = shape.continuous_pins.get(flow as usize).expect("the pin");
    assert_eq!(pin.linkage.linkage_kind, linkage_kind::PRIVATE, "a private continuous pin");
    assert_eq!(Find::terms(shape), [("b0.flow".into(), term_operator::DIRECT, a, GROUND), ("b0.eq".into(), term_operator::DIRECT, flow, GROUND)]);
    let terms = Find::terms_plan(&plan);
    assert_eq!(terms.writes, [PlanTarget::Term(PlanTerm::Current(0)), PlanTarget::Term(PlanTerm::Eq(0))]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_conditional_flow_contribution_reads_its_condition() {
    // `if en.high() { i(a, gnd) +> v(a, gnd); }` on a flow branch: the `b0.flow` term reads the
    // carrier the condition reads (`terms` reads the sources of every enclosing condition).
    let ir = Switching::ir(BranchKind::Flow, |b| {
        let (cond, probe) = (Switching::carrier_high(b), Switching::probe(b));
        let taken = Switching::contribute_expression(b, QuantityRole::Flow, Operator::Direct, probe);
        SwitchingWrites { analog: vec![Switching::branch_on(b, cond, vec![taken], vec![])], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::terms(shape), [("b0.flow".into(), term_operator::DIRECT, ShapeEntry::continuous_pin(shape, "a"), GROUND)]);
    let terms = Find::terms_plan(&plan);
    assert_eq!(terms.reads, [PlanSource::Node(0), PlanSource::Carrier(0)], "the node it probes, then the carrier its condition reads");
    assert_eq!(terms.slots, 1, "only the node is a differentiable read");
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_switch_equation_is_not_affine() {
    // The condition reads a carrier only (Constant in the potentials), yet the equation a switch
    // branch selects per solve is never affine (design mechanism 2). A potential branch with an
    // unconditional constant contribution stays affine, as today.
    let switch = Switching::ir(BranchKind::Switch, Switching::on_the_carrier);
    assert_eq!(Find::terms_plan(&Find::plan(&switch)).affine, [true, false], "b0.flow is linear in the potential, b0.eq is not");
    let potential = Switching::ir(BranchKind::Potential, |b| SwitchingWrites { analog: vec![Switching::contribute(b, QuantityRole::Potential, 1.0)], ..SwitchingWrites::default() });
    assert_eq!(Find::terms_plan(&Find::plan(&potential)).affine, [true, true]);
}

#[test]
fn a_body_without_new_forms_keeps_its_shape() {
    // A potential branch with a `ddt` addend: the pins and the terms are those of ABI §6.1, in
    // the order they had before this feature (`b0.flow`, `b0.eq`, `b0.charge`).
    let ir = Switching::ir(BranchKind::Potential, |b| {
        let (potential, charge) = (Switching::contribute(b, QuantityRole::Potential, 1.0), Switching::probe(b));
        let charge = Switching::contribute_expression(b, QuantityRole::Potential, Operator::Ddt, charge);
        SwitchingWrites { analog: vec![potential, charge], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    let (a, flow) = (ShapeEntry::continuous_pin(shape, "a"), ShapeEntry::continuous_pin(shape, "b0.flow"));
    assert_eq!(Find::pin_names(shape), (vec!["a", "b0.flow"], vec!["tol", "en"]));
    assert_eq!(
        Find::terms(shape),
        [("b0.flow".into(), term_operator::DIRECT, a, GROUND), ("b0.eq".into(), term_operator::DIRECT, flow, GROUND), ("b0.charge".into(), term_operator::TIME_DERIVATIVE, flow, GROUND)]
    );
    assert_eq!(Find::terms_plan(&plan).affine, [true, true, false]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_derivative_site_has_a_rate_pin_and_two_terms() {
    // `v(a, gnd) +> 2.0 * ddt(a, gnd)` on a potential branch (design mechanism 3): the pin
    // `d0.rate` follows the branch flow pin, and its two terms follow the branch terms.
    let ir = Switching::ir(BranchKind::Potential, |b| {
        let site = Switching::site(b, None);
        SwitchingWrites { analog: vec![Switching::contribute_twice_the_rate(b, QuantityRole::Potential, 0)], histories: vec![site], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::pin_names(shape), (vec!["a", "b0.flow", "d0.rate"], vec!["tol", "en"]));
    let (a, flow, rate) = (ShapeEntry::continuous_pin(shape, "a"), ShapeEntry::continuous_pin(shape, "b0.flow"), ShapeEntry::continuous_pin(shape, "d0.rate"));
    let pin = shape.continuous_pins.get(rate as usize).expect("the rate pin");
    assert_eq!(pin.linkage.linkage_kind, linkage_kind::PRIVATE, "a private continuous pin");
    assert_eq!(
        Find::terms(shape),
        [
            ("b0.flow".into(), term_operator::DIRECT, a, GROUND),
            ("b0.eq".into(), term_operator::DIRECT, flow, GROUND),
            ("d0.rate".into(), term_operator::DIRECT, rate, GROUND),
            ("d0.state".into(), term_operator::TIME_DERIVATIVE, rate, GROUND),
        ]
    );
    assert_eq!(shape.terms.iter().map(|t| t.state_tolerance).collect::<Vec<_>>(), [SESSION_DEFAULT; 4], "no site tolerance: every term has the default");
    let terms = Find::terms_plan(&plan);
    assert_eq!(terms.writes[2..], [PlanTarget::Term(PlanTerm::HistoryOutput(HistoryOperator::Derivative.site(0))), PlanTarget::Term(PlanTerm::History(HistoryOperator::Derivative.site(0)))]);
    assert_eq!(terms.affine, [true, true, true, false], "the rate term is linear in its pin, the state term is a charge");
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_derivative_abstol_names_its_pin() {
    // `ddt(v(a, gnd), tol)`: a private discrete `F64` pin `d0.abstol` after the event pins, written
    // by the function `d0.abstol` from the param cone, and named by the `d0.state` term.
    let ir = Switching::ir(BranchKind::Flow, |b| {
        let tolerance = b.expression(Expression::Param(0), ValueType::F64, Switching::at());
        let site = Switching::site(b, Some(tolerance));
        SwitchingWrites { analog: vec![Switching::contribute_twice_the_rate(b, QuantityRole::Flow, 0)], histories: vec![site], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::pin_names(shape), (vec!["a", "d0.rate"], vec!["tol", "en", "d0.abstol"]));
    let abstol = ShapeEntry::discrete_pin(shape, "d0.abstol");
    let pin = shape.discrete_pins.get(abstol as usize).expect("the abstol pin");
    assert_eq!(pin.linkage.linkage_kind, linkage_kind::PRIVATE, "a private discrete pin");
    let state = shape.terms.iter().find(|t| t.name.as_str() == "d0.state").expect("the state term");
    assert_eq!(state.state_tolerance, abstol, "the time-derivative term names the pin");
    let rate = shape.terms.iter().find(|t| t.name.as_str() == "d0.rate").expect("the rate term");
    assert_eq!(rate.state_tolerance, SESSION_DEFAULT, "only the time-derivative term has a tolerance");
    let (reads, writes, partials) = ShapeEntry::function(shape, "d0.abstol");
    let tol = ShapeEntry::discrete_pin(shape, "tol");
    assert_eq!(
        (reads, writes, partials),
        (vec![Find::discrete(tol)], vec![ShapeEntry::write(aspect::DISCRETE_PIN_VALUE, abstol)], vec![]),
        "it reads the param `tol` alone and has no partial"
    );
    let function = plan.functions().iter().find(|f| f.mode.history().is_some_and(|(site, function)| site == HistoryOperator::Derivative.site(0) && function.name == "abstol")).expect("the abstol function");
    assert_eq!((function.reads.clone(), function.writes.clone()), (vec![PlanSource::Param(0)], vec![PlanTarget::HistoryArgument(HistoryOperator::Derivative.site(0), HistoryRole::AbsoluteTolerance)]));
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_charge_term_names_the_smallest_tolerance_of_its_states() {
    // Part IV §14.5.2: `i(a, gnd) +> ddt(q); i(a, gnd) +> ddt(r);` with tolerances 1e-6 and 1e-9 is one `TIME_DERIVATIVE` term, whose
    // state has the smaller one: the private discrete pin `b0.charge.abstol` holds 1e-9 from the start and no function
    // writes it. One state with the session's tolerance (`None`) leaves the term to the session.
    let of = |tolerances: [Option<f64>; 2]| {
        Switching::ir(BranchKind::Flow, |b| {
            let mut writes = SwitchingWrites::default();
            for abstol in tolerances {
                let value = Switching::probe(b);
                writes.analog.push(Switching::contribute_expression(b, QuantityRole::Flow, Operator::Ddt, value));
                writes.whole_derivatives.push(WholeDerivative { value, abstol: abstol.map(IrReal::new), origin: Switching::at() });
            }
            writes
        })
    };
    let ir = of([Some(1e-6), Some(1e-9)]);
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::pin_names(shape), (vec!["a"], vec!["tol", "en", "b0.charge.abstol"]));
    let abstol = ShapeEntry::discrete_pin(shape, "b0.charge.abstol");
    let pin = shape.discrete_pins.get(abstol as usize).expect("the tolerance pin");
    assert_eq!((pin.linkage.linkage_kind, pin.initial_value.as_slice()), (linkage_kind::PRIVATE, 1e-9f64.to_le_bytes().as_slice()));
    assert_eq!(shape.terms.iter().filter(|t| t.operator == term_operator::TIME_DERIVATIVE).map(|t| t.state_tolerance).collect::<Vec<_>>(), [abstol]);
    assert!(plan.functions().iter().all(|f| f.mode == PlanMode::Terms), "nothing writes the tolerance");
    assert_eq!(Validator::check(shape), Ok(()));
    let ir = of([Some(1e-6), None]);
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(Find::pin_names(shape).1, vec!["tol", "en"]);
    assert_eq!(shape.terms.iter().map(|t| t.state_tolerance).collect::<Vec<_>>(), vec![SESSION_DEFAULT; shape.terms.iter().count()]);
}

#[test]
fn a_derivative_read_is_a_differentiable_pin_read() {
    // `i(a, gnd) +> 2.0 * derivative0.value`: `terms` reads the node `a` (the state's) and the rate pin; both
    // are tangent slots, and the contribution has a partial against the rate (ABI §6.1: the
    // rate is an unknown like a flow).
    let ir = Switching::ir(BranchKind::Flow, |b| {
        let site = Switching::site(b, None);
        SwitchingWrites { analog: vec![Switching::contribute_twice_the_rate(b, QuantityRole::Flow, 0)], histories: vec![site], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert!(PlanSource::History(HistoryOperator::Derivative.site(0)).is_differentiable() && PlanSource::History(HistoryOperator::Derivative.site(0)).is_pin());
    let terms = Find::terms_plan(&plan);
    assert_eq!(terms.reads, [PlanSource::Node(0), PlanSource::History(HistoryOperator::Derivative.site(0))]);
    assert_eq!(terms.slots, 2);
    // Writes: b0.flow, d0.rate, d0.state. Partials as (write, slot): the flow reads the rate, the
    // rate term is the rate itself, the state term reads the node the site differentiates.
    assert_eq!(terms.partials, [(0, 1), (1, 1), (2, 0)]);
    let (reads, _, partials) = ShapeEntry::function(shape, "terms");
    assert_eq!(reads, [Find::continuous(ShapeEntry::continuous_pin(shape, "a")), Find::continuous(ShapeEntry::continuous_pin(shape, "d0.rate"))]);
    assert_eq!(partials, [(0, 1), (1, 1), (2, 0)]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_guarded_limit_reads_its_enabled_sources() {
    // `if en.high() { i(a, gnd) +> limit(a, .., b: gnd); }` with `enabled = en.high()`: the
    // function `limit:lim` reads the carrier `en` its `enabled` reads, after what the site reads
    // itself and before its own `LAST`, `AGE` and the ambient `STATIC`.
    let ir = Switching::ir(BranchKind::Flow, |b| {
        let (read, cond, enabled) = (Switching::limit_read(b), Switching::carrier_high(b), Switching::carrier_high(b));
        let taken = Switching::contribute_expression(b, QuantityRole::Flow, Operator::Direct, read);
        let site = AnalogSite { name: "lim".into(), origin: Switching::at(), enabled: Some(enabled) };
        SwitchingWrites { analog: vec![Switching::branch_on(b, cond, vec![taken], vec![])], limits: vec![site], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    let function = plan.functions().iter().find(|f| f.mode == PlanMode::Limit(0)).expect("the limit function");
    assert_eq!(function.reads, [PlanSource::Node(0), PlanSource::Carrier(0), PlanSource::LimitLast(0), PlanSource::LimitAge(0), PlanSource::Static]);
    let (reads, _, _) = ShapeEntry::function(shape, "limit:lim");
    assert_eq!(reads[1], Find::discrete(ShapeEntry::discrete_pin(shape, "en")), "the carrier's pin value");
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_guarded_cap_reads_its_when_sources() {
    // `bound_step(1n) when en.high();`: the step bound's function `cap:0` reads the carrier.
    let ir = Switching::ir(BranchKind::Flow, |b| {
        let (step, when) = (Switching::expression_builder(b).real(1e-9), Switching::carrier_high(b));
        let cap = b.statement(Statement::BoundStep { site: 0, value: step, when: Some(when) });
        SwitchingWrites { analog: vec![cap, Switching::contribute(b, QuantityRole::Flow, 1.0)], ..SwitchingWrites::default() }
    });
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    let function = plan.functions().iter().find(|f| f.mode == PlanMode::Cap(0)).expect("the cap function");
    assert_eq!((function.reads.clone(), function.writes.clone()), (vec![PlanSource::Carrier(0)], vec![PlanTarget::Cap(0)]));
    let (reads, _, _) = ShapeEntry::function(shape, "cap:0");
    assert_eq!(reads, [Find::discrete(ShapeEntry::discrete_pin(shape, "en"))]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_param_changed_event_reads_the_params_changed_byte() {
    // `on tol.changed() { seen <- fired(E0); }`: the event function `event:0` reads the param's
    // value and its changed byte (ABI §7.1) and fires the event pin.
    let ir = ParamEvents::ir(ValueType::Bool, |b| b.expression(Expression::Fired(0), ValueType::Bool, ParamEvents::at()));
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    let function = plan.functions().iter().find(|f| f.mode == PlanMode::Event(0)).expect("the event function");
    assert_eq!((function.reads.clone(), function.writes.clone()), (vec![PlanSource::Param(0), PlanSource::ParamChanged(0)], vec![PlanTarget::EventPin(0)]));
    let (reads, writes, _) = ShapeEntry::function(shape, "event:0");
    let (event, tol) = (ShapeEntry::event_pin(shape, "event:0"), ShapeEntry::discrete_pin(shape, "tol"));
    assert_eq!(reads, [Find::discrete(tol), ShapeEntry::read(aspect::DISCRETE_PIN_CHANGED, tol)]);
    assert_eq!(writes, [ShapeEntry::write(aspect::EVENT_PIN_FIRED, event)]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_param_previous_reads_its_previous_part() {
    // `on tol.changed() { seen <- tol.prev(); }`: the reaction reads the `PREVIOUS` of the pin.
    let ir = ParamEvents::ir(ValueType::F64, |b| b.expression(Expression::ParamPrevious(0), ValueType::F64, ParamEvents::at()));
    let plan = Find::plan(&ir);
    let shape = plan.shape();
    assert_eq!(plan.reactions()[0].reads, [PlanSource::ParamPrevious(0)]);
    let reaction = shape.reactions.iter().find(|r| r.name.as_str() == "reaction:0").expect("the reaction");
    let reads: Vec<RawRead> = reaction.reads.iter().copied().collect();
    assert_eq!(reads, [ShapeEntry::read(aspect::DISCRETE_PIN_PREVIOUS, ShapeEntry::discrete_pin(shape, "tol"))]);
    assert_eq!(Validator::check(shape), Ok(()));
}

#[test]
fn a_reached_carrier_is_a_port_pin() {
    // `Top` reads the `signal q` of its child `leaf` as `seen` (a reached carrier, read only like
    // an `in` port): a port discrete pin the netlist binds to the child's net.
    let at = |line| IrOrigin { file: "reach.msl".into(), line, column: 1 };
    let mut b = IrBuilder::new();
    let spec = |name: &str, children| BodySpec { name: name.into(), origin: at(1), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children };
    let leaf = b.body(spec("Leaf", vec![]));
    let leaf_q = b.carrier(leaf, Carrier { name: "q".into(), value_type: ValueType::Bool, role: CarrierRole::Signal, initial_value: None, origin: at(2), count: None }).expect("a body this builder handed out");
    let top_body = b.body(spec("Top", vec![Child { name: "leaf".into(), body: leaf, nodes: vec![], params: vec![], origin: at(5) }]));
    let seen = b.carrier(top_body, Carrier { name: "seen".into(), value_type: ValueType::Bool, role: CarrierRole::Reached, initial_value: None, origin: at(4), count: None }).expect("a body this builder handed out");
    b.reach(top_body, Reach { child: 0, item: ReachedItem::Carrier { carrier: seen, child_carrier: leaf_q } }).expect("a body this builder handed out");
    let top = b.next_instance_id();
    let top_net = b.net(BuildNetSpec { path: "Top.seen".into(), value_type: ValueType::Bool, declared_by: top, initial_value: None, origin: at(4) });
    let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top_body, parent: None, nodes: vec![], params: vec![], origin: at(4) });
    b.bind_nets(top, vec![top_net]).unwrap();
    let leaf_id = b.next_instance_id();
    let q = b.net(BuildNetSpec { path: "Top.leaf.q".into(), value_type: ValueType::Bool, declared_by: leaf_id, initial_value: None, origin: at(2) });
    let leaf_instance = b.instance(InstanceSpec { path: "Top.leaf".into(), name: "leaf".into(), body: leaf, parent: Some(top), nodes: vec![], params: vec![], origin: at(5) });
    b.bind_nets(leaf_instance, vec![q]).unwrap();
    b.bind_reached_net(top, seen, q).unwrap();
    let ir = b.finish(top);
    assert_eq!(ir.check(), vec![], "{ir}");
    let top_body = ir.top().body();
    let plan = BodyPlan::build(top_body).expect("the body plans");
    let shape = plan.shape();
    let pin = shape.discrete_pins.get(ShapeEntry::discrete_pin(shape, "seen") as usize).expect("the pin");
    assert_eq!(pin.linkage.linkage_kind, linkage_kind::PORT);
    assert!(BodyPlan::carrier_is_port(top_body, seen));
    assert_eq!(Validator::check(shape), Ok(()));
}

/// A body that `Ir::check` refuses, planned without being checked: the plan's error names the body, where the plan used to panic.
mod unchecked_body {
    use piperine_ir::{BodySpec, Branch, BranchKind, TypeConstant, InstanceSpec, Ir, IrBuilder, IrOrigin, Terminal};
    use piperine_plan::BodyPlan;

    /// A body whose one branch ends on an own terminal, which belongs in a child's node slot only.
    struct OwnTerminalBody;

    impl OwnTerminalBody {
        /// The IR of `Top`, which `check()` refuses.
        fn ir() -> Ir {
            let origin = IrOrigin { file: "unchecked.msl".into(), line: 1, column: 1 };
            let mut builder = IrBuilder::new();
            let body = builder.body(BodySpec {
                name: "Top".into(),
                origin: origin.clone(),
                params: vec![],
                nodes: vec![],
                branches: vec![Branch { plus: Terminal::Own(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
                limits: vec![],
                stimuli: vec![],
                locals: vec![],
                analog: None,
                children: vec![],
            });
            let top = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: Vec::<TypeConstant>::new(), origin });
            builder.finish(top)
        }
    }

    #[test]
    fn an_own_terminal_on_a_branch_is_a_plan_error_not_a_panic() {
        let ir = OwnTerminalBody::ir();
        assert!(!ir.check().is_empty(), "the body is one check() refuses");
        let refused = BodyPlan::build(ir.bodies().next().expect("a body")).expect_err("an own terminal has no pin");
        assert_eq!(refused.body, "Top");
        assert!(refused.to_string().contains("own terminal"), "{refused}");
    }
}
