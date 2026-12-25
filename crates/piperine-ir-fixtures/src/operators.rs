//! The body `Op(a)` the analog-operator tests of `piperine-ir`, `piperine-plan` and
//! `piperine-transpile` build by hand: one flow branch `(a, gnd)`, the param `td`, and the sites a test writes
//! (derivative sites, delays, convolution sites, noise sources, `limit` sites, session parameters, trace sites).

use crate::devices::{Devices, ExpressionBuilder};
use piperine_ir::{
    Addend, AnalogSite, BinaryOp, BodyNode, Derivative, BodySpec, Branch, BranchKind, Carrier, ConvolutionSite, Local, TypeConstant, HistoryInterpolation, DelaySite, EmitField, Event, Expression, ExpressionId, InstanceSpec, Ir, IrBuilder, BuildNetSpec, NodeRef, NodeRole, NoiseSource, Operator, IrOrigin, BodyParam, QuantityRole, DigitalReaction, IrReal,
    SessionParameter, Statement, StatementId, Stream, StreamField, Terminal, TraceSite, ValueEnvironment, ValueType,
};

/// What a test writes into the body `Operators` builds.
#[derive(Default)]
pub struct OperatorWrites {
    /// The statements of the `analog` block.
    pub analog: Vec<StatementId>,
    /// The locals of the `analog` block.
    pub locals: Vec<Local>,
    /// The `limit` sites of the body.
    pub limits: Vec<AnalogSite>,
    /// The derivative sites of the body.
    pub derivatives: Vec<Derivative>,
    /// The delay sites of the body.
    pub delays: Vec<DelaySite>,
    /// The convolution sites of the body.
    pub convolutions: Vec<ConvolutionSite>,
    /// The noise sources of the body.
    pub noise_sources: Vec<NoiseSource>,
    /// The session parameters of the body.
    pub session_parameters: Vec<SessionParameter>,
    /// The streams of the body.
    pub streams: Vec<Stream>,
    /// The trace sites of the body.
    pub traces: Vec<TraceSite>,
    /// The carriers of the body.
    pub carriers: Vec<Carrier>,
    /// The events of the body.
    pub events: Vec<Event>,
    /// The reactions of the body.
    pub reactions: Vec<DigitalReaction>,
}

/// The one body `Op(a)` with the flow branch `(a, gnd)` and the param `td: f64` (index 0), whose
/// `analog` block the test writes; placed alone as the design.
pub struct Operators;

impl Operators {
    /// The file every node of `Operators` is attributed to.
    pub const FILE: &'static str = "operators.msl";

    /// The origin every form of the fixture shares.
    pub fn at() -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line: 3, column: 5 }
    }

    /// The expression helper at the fixed position.
    pub fn expression_builder(b: &mut IrBuilder) -> ExpressionBuilder<'_> {
        ExpressionBuilder::new(b, Self::FILE, 3, 5)
    }

    /// `i(a, gnd) +> value;`
    pub fn contribute(b: &mut IrBuilder, value: ExpressionId) -> StatementId {
        b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] })
    }

    /// The design `Op` with everything `write` returns.
    pub fn ir(write: impl FnOnce(&mut IrBuilder) -> OperatorWrites) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let origin = IrOrigin { file: Self::FILE.into(), line: 1, column: 1 };
        let OperatorWrites { analog, locals, limits, derivatives, delays, convolutions, noise_sources, session_parameters, streams, traces, carriers, events, reactions } = write(&mut b);
        let delay_time = BodyParam { name: "td".into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1e-9))), check: None, check_label: None, structural: false, source: Default::default(), origin: origin.clone() };
        let body = b.body(BodySpec {
            name: "Op".into(),
            origin: origin.clone(),
            params: vec![delay_time],
            nodes: vec![BodyNode { name: "a".into(), nature: el, role: NodeRole::Port, initial_value: None, origin: origin.clone() }],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Ground, kind: BranchKind::Flow }],
            limits,
            stimuli: vec![],
            locals,
            analog: Some(analog),
            children: vec![],
        });
        for site in derivatives {
            b.derivative(body, site).expect("a body this builder handed out");
        }
        for site in delays {
            b.delay(body, site).expect("a body this builder handed out");
        }
        for site in convolutions {
            b.convolution(body, site).expect("a body this builder handed out");
        }
        for source in noise_sources {
            b.noise_source(body, source).expect("a body this builder handed out");
        }
        for parameter in session_parameters {
            b.session_parameter(body, parameter).expect("a body this builder handed out");
        }
        for stream in streams {
            b.stream(body, stream).expect("a body this builder handed out");
        }
        for trace in traces {
            b.trace(body, trace).expect("a body this builder handed out");
        }
        let top = b.next_instance_id();
        let nets: Vec<_> = carriers.iter().map(|c| BuildNetSpec { path: format!("Op.{}", c.name), value_type: c.value_type.clone(), declared_by: top, initial_value: None, origin: origin.clone() }).collect();
        for carrier in carriers {
            b.carrier(body, carrier).expect("a body this builder handed out");
        }
        for event in events {
            b.event(body, event).expect("a body this builder handed out");
        }
        for reaction in reactions {
            b.reaction(body, reaction).expect("a body this builder handed out");
        }
        let nets: Vec<_> = nets.into_iter().map(|net| b.net(net)).collect();
        let params = vec![TypeConstant::Real(IrReal::new(1e-9))];
        let top = b.instance(InstanceSpec { path: "Op".into(), name: "Op".into(), body, parent: None, nodes: vec![NodeRef::Ground], params, origin });
        b.bind_nets(top, nets).unwrap();
        b.finish(top)
    }

    /// Whether any entry of `broken` says `what`.
    pub fn names(broken: &[piperine_ir::Broken], what: &str) -> bool {
        broken.iter().any(|entry| entry.what.contains(what))
    }


    /// `i(a, gnd) +> 0.5 * delay<k>.value;`
    pub fn contribute_half_the_delay(b: &mut IrBuilder, k: u32) -> StatementId {
        let read = b.expression(Expression::Delay(k), ValueType::F64, Self::at());
        let mut e = Self::expression_builder(b);
        let half = e.real(0.5);
        let value = e.binary(piperine_ir::BinaryOp::Mul, half, read);
        Self::contribute(b, value)
    }

    /// The site of `delay(a, td)`, or of `delay_within(a, td, <maximum>)`, named `d`.
    pub fn delay_site(b: &mut IrBuilder, maximum: Option<f64>) -> DelaySite {
        let input = Self::expression_builder(b).probe(Terminal::Node(0), Terminal::Ground);
        let time = b.expression(Expression::Param(0), ValueType::F64, Self::at());
        let maximum = maximum.map(|m| Self::expression_builder(b).real(m));
        DelaySite { name: "d".into(), input, time, maximum, locals: vec![], interpolation: HistoryInterpolation::Linear, origin: Self::at() }
    }
}

/// Sites whose inputs read locals of the block.
impl Operators {
    /// A real local named `name`, bound once.
    fn real_local(name: String) -> Local {
        Local { name, value_type: ValueType::F64, mutable: false }
    }

    /// The chain `let x0 = v(a); let x<i> = x<i-1> * x<i-1> + x<i-1>;` of `links` locals, then per site `k` of `sites` the
    /// local `let d<k>_state = x<links-1> * td;` its state reads, and `i(a, gnd) +> D<k>` for each: the shape the elaborator
    /// gives `sites` `ddt`s of a value the block computes.
    pub fn states_over_a_chain(links: u32, sites: u32) -> Ir {
        Self::ir(|b| {
            let first = Self::expression_builder(b).probe(Terminal::Node(0), Terminal::Ground);
            let mut writes = OperatorWrites { analog: vec![b.statement(Statement::Let { local: 0, initial_value: first })], locals: vec![Self::real_local("x0".into())], ..OperatorWrites::default() };
            for link in 1..links {
                let mut e = Self::expression_builder(b);
                let (left, right, added) = (e.local(link - 1), e.local(link - 1), e.local(link - 1));
                let product = e.binary(BinaryOp::Mul, left, right);
                let initial_value = e.binary(BinaryOp::Add, product, added);
                writes.analog.push(b.statement(Statement::Let { local: link, initial_value }));
                writes.locals.push(Self::real_local(format!("x{link}")));
            }
            for site in 0..sites {
                let mut e = Self::expression_builder(b);
                let (last, scale) = (e.local(links - 1), e.param(0));
                let initial_value = e.binary(BinaryOp::Mul, last, scale);
                let state = e.local(links + site);
                writes.analog.push(b.statement(Statement::Let { local: links + site, initial_value }));
                writes.locals.push(Self::real_local(format!("d{site}_state")));
                writes.derivatives.push(Derivative { name: format!("d{site}"), state, abstol: None, origin: Self::at() });
                let rate = b.expression(Expression::Derivative(site), ValueType::F64, Self::at());
                writes.analog.push(Self::contribute(b, rate));
            }
            writes
        })
    }

    /// `let vd = limit(v(a), |new, old| old); i(a, gnd) +> noise(vd * vd);`: a density that reads a limited value.
    pub fn noise_of_a_limited_value() -> Ir {
        Self::ir(|b| {
            let mut e = Self::expression_builder(b);
            let (input, held) = (e.probe(Terminal::Node(0), Terminal::Ground), e.local(2));
            let limiter = e.closure(vec![1, 2], held);
            let limited = e.limit(0, input, limiter, None);
            let (left, right) = (e.local(0), e.local(0));
            let density = e.binary(BinaryOp::Mul, left, right);
            let bound = b.statement(Statement::Let { local: 0, initial_value: limited });
            let source = NoiseSource { name: "n".into(), group: None, density, origin: Self::at() };
            OperatorWrites {
                analog: vec![bound, Self::contribute_the_noise(b, 0)],
                locals: ["vd", "new", "old"].map(|name| Self::real_local(name.into())).to_vec(),
                limits: vec![AnalogSite { name: "vd".into(), origin: Self::at(), enabled: None }],
                noise_sources: vec![source],
                ..OperatorWrites::default()
            }
        })
    }
}

/// Convolution sites.
impl Operators {
    /// `i(a, gnd) +> convolution<k>.value;`
    pub fn contribute_the_convolution(b: &mut IrBuilder, k: u32) -> StatementId {
        let read = b.expression(Expression::Convolution(k), ValueType::F64, Self::at());
        Self::contribute(b, read)
    }

    /// The site `convolve(a, |lag| lag * td, 1.0, |f| (1.0, f * td), <relative_tolerance>)` named `c`: its two
    /// closures bind the site's own locals `lag` (0) and `f` (1).
    pub fn convolution_site(b: &mut IrBuilder, relative_tolerance: Option<f64>) -> ConvolutionSite {
        let mut e = Self::expression_builder(b);
        let input = e.probe(Terminal::Node(0), Terminal::Ground);
        let (lag, td) = (e.local(0), e.param(0));
        let kernel = e.binary(piperine_ir::BinaryOp::Mul, lag, td);
        let second_integral = e.closure(vec![0], kernel);
        let steady = e.real(1.0);
        let (one, f, td) = (e.real(1.0), e.local(1), e.param(0));
        let imaginary = e.binary(piperine_ir::BinaryOp::Mul, f, td);
        let relative_tolerance = relative_tolerance.map(|r| e.real(r));
        let pair = ValueType::Tuple(vec![ValueType::F64, ValueType::F64]);
        let value = b.expression(Expression::Tuple(vec![one, imaginary]), pair.clone(), Self::at());
        let response = b.expression(Expression::Closure { params: vec![1], body: value }, ValueType::Fn(vec![ValueType::F64], Box::new(pair)), Self::at());
        let locals = ["lag", "f"].map(|name| Local { name: name.into(), value_type: ValueType::F64, mutable: false }).to_vec();
        ConvolutionSite { name: "c".into(), input, second_integral, steady, response, relative_tolerance, absolute_tolerance: None, locals, origin: Self::at() }
    }
}

/// Noise sources.
impl Operators {
    /// `i(a, gnd) +> noise<k>.value;`
    pub fn contribute_the_noise(b: &mut IrBuilder, k: u32) -> StatementId {
        let read = b.expression(Expression::Noise(k), ValueType::F64, Self::at());
        Self::contribute(b, read)
    }

    /// The source `noise(4e-21, "thermal")` named `n`; `group` is its literal name.
    pub fn noise_site(b: &mut IrBuilder, group: Option<&str>) -> NoiseSource {
        let density = Self::expression_builder(b).real(4e-21);
        NoiseSource { name: "n".into(), group: group.map(str::to_string), density, origin: Self::at() }
    }
}

/// Session parameters.
impl Operators {
    /// `i(a, gnd) +> simparam("gmin").unwrap_or_default();`: the value read of the session parameter, `0` when the run gave none.
    pub fn contribute_the_session_parameter(b: &mut IrBuilder, parameter: u32) -> StatementId {
        let value = b.expression(Expression::SessionParameter { parameter, part: piperine_ir::PresencePart::Value }, ValueType::F64, Self::at());
        Self::contribute(b, value)
    }

    /// The session parameter `gmin`.
    pub fn gmin() -> SessionParameter {
        SessionParameter { name: "gmin".into(), origin: Self::at() }
    }
}

/// Trace sites.
impl Operators {
    /// The stream `newton` with the field `x: f64`.
    pub fn newton() -> Stream {
        Stream { name: "newton".into(), operator: None, fields: vec![StreamField { name: "x".into(), value_type: ValueType::F64 }] }
    }

    /// `emit("newton", x: v(a), who: "diode")` as the trace of site `site`.
    pub fn trace_the_probe(b: &mut IrBuilder, site: u32) -> StatementId {
        let x = Self::expression_builder(b).probe(Terminal::Node(0), Terminal::Ground);
        b.statement(Statement::Trace { site, fields: vec![EmitField::Value { field: 0, value: x }, EmitField::Text { name: "who".into(), text: "diode".into() }] })
    }

    /// The trace site of stream 0.
    pub fn trace_site() -> TraceSite {
        TraceSite { stream: 0, origin: Self::at() }
    }

    /// A design tracing the probe, the trace being in the `analog` block.
    pub fn tracing() -> Ir {
        Self::ir(|b| OperatorWrites { analog: vec![Self::trace_the_probe(b, 0)], streams: vec![Self::newton()], traces: vec![Self::trace_site()], ..OperatorWrites::default() })
    }

    /// `if now() > 1.0 { emit("late" <fields>) }`: a trace of no value, with the text field `who` when `text` holds.
    pub fn tracing_no_value(text: bool) -> Ir {
        Self::ir(|b| {
            let time = b.expression(Expression::Environment(ValueEnvironment::Time), ValueType::F64, Self::at());
            let one = Self::expression_builder(b).real(1.0);
            let condition = b.expression(Expression::Binary { operator: BinaryOp::GreaterThan, left: time, right: one }, ValueType::Bool, Self::at());
            let fields = if text { vec![EmitField::Text { name: "who".into(), text: "diode".into() }] } else { vec![] };
            let trace = b.statement(Statement::Trace { site: 0, fields });
            let then = b.expression(Expression::Block { statements: vec![trace], value: None }, ValueType::Unit, Self::at());
            let otherwise = b.expression(Expression::Block { statements: vec![], value: None }, ValueType::Unit, Self::at());
            let branch = b.expression(Expression::If { condition, then, otherwise }, ValueType::Unit, Self::at());
            let stream = Stream { name: "late".into(), operator: None, fields: vec![] };
            OperatorWrites { analog: vec![b.statement(Statement::Expression(branch))], streams: vec![stream], traces: vec![Self::trace_site()], ..OperatorWrites::default() }
        })
    }

    /// The same trace in a `loop` that a `break` leaves: one site whose record one evaluation may write several times.
    pub fn tracing_in_a_loop() -> Ir {
        Self::ir(|b| {
            let leave = b.expression(Expression::Break(None), ValueType::Unit, Self::at());
            let body = vec![Self::trace_the_probe(b, 0), b.statement(Statement::Expression(leave))];
            let looped = b.expression(Expression::Loop { body }, ValueType::Unit, Self::at());
            OperatorWrites { analog: vec![b.statement(Statement::Expression(looped))], streams: vec![Self::newton()], traces: vec![Self::trace_site()], ..OperatorWrites::default() }
        })
    }
}
