//! The M1 circuits of this feature's tests, built by hand over `devices.rs`: the divider, a
//! diode behind a source and 1 ohm, an RC low-pass with an AC source, and an RC with `out` held
//! at 0. Each is a top body with signal nodes and child placements, as the `.msl` twins read.

use piperine_ir::{
    Addend, AnalogSite, BinaryOp, BodyId, BodyNode, BodySpec, Branch, BranchKind, Child, TypeConstant, InstanceSpec, Ir, IrBuilder, Local, NodeRef,
    NodeRole, NodeSpec, IrOrigin, IrReal, Operator, QuantityRole, Statement, Terminal, ValueType,
};

use crate::devices::{Devices, ExpressionBuilder};

/// One child placement: its name, body, terminals (`None` is ground) and bound params.
pub struct ChildPlacement {
    /// The instance name.
    pub name: &'static str,
    /// The body placed.
    pub body: BodyId,
    /// The signal each terminal is on, by index; `None` is ground.
    pub nodes: Vec<Option<usize>>,
    /// The bound params, in the body's order.
    pub params: Vec<f64>,
}

/// The hand-built circuits themselves, one constructor each.
pub struct HandCircuits;

impl HandCircuits {
    fn at(line: u32) -> IrOrigin {
        IrOrigin { file: "circuits.msl".into(), line, column: 1 }
    }

    /// A top `name` with `signals` (name, initial potential) and the placements, as an `Ir`.
    fn top(mut b: IrBuilder, name: &str, signals: &[(&str, Option<f64>)], places: Vec<ChildPlacement>) -> Ir {
        let el = Devices::electrical(&mut b);
        let terminal = |n: &Option<usize>| n.map_or(Terminal::Ground, |i| Terminal::Node(i as u32));
        let body = b.body(BodySpec {
            name: name.to_string(),
            origin: Self::at(1),
            params: vec![],
            nodes: signals
                .iter()
                .enumerate()
                .map(|(i, (n, init))| BodyNode {
                    name: n.to_string(),
                    nature: el,
                    role: NodeRole::Signal,
                    initial_value: init.map(IrReal::new),
                    origin: Self::at(2 + i as u32),
                })
                .collect(),
            branches: Vec::<Branch>::new(),
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: places
                .iter()
                .enumerate()
                .map(|(i, p)| Child {
                    name: p.name.to_string(),
                    body: p.body,
                    nodes: p.nodes.iter().map(terminal).collect(),
                    params: p.params.iter().enumerate().map(|(k, v)| (k as u32, TypeConstant::Real(IrReal::new(*v)))).collect(),
                    origin: Self::at(10 + i as u32),
                })
                .collect(),
        });
        let top = b.next_instance_id();
        let ids: Vec<_> = signals
            .iter()
            .enumerate()
            .map(|(i, (n, init))| {
                b.node(NodeSpec {
                    path: format!("{name}.{n}"),
                    nature: el,
                    declared_by: top,
                    initial_value: init.map(IrReal::new),
                    origin: Self::at(2 + i as u32),
                })
            })
            .collect();
        let top = b.instance(InstanceSpec {
            path: name.to_string(),
            name: name.to_string(),
            body,
            parent: None,
            nodes: ids.iter().map(|id| NodeRef::Node(*id)).collect(),
            params: vec![],
            origin: Self::at(1),
        });
        for (i, p) in places.iter().enumerate() {
            b.instance(InstanceSpec {
                path: format!("{name}.{}", p.name),
                name: p.name.to_string(),
                body: p.body,
                parent: Some(top),
                nodes: p.nodes.iter().map(|n| n.map_or(NodeRef::Ground, |k| NodeRef::Node(ids[k]))).collect(),
                params: p.params.iter().map(|v| TypeConstant::Real(IrReal::new(*v))).collect(),
                origin: Self::at(10 + i as u32),
            });
        }
        b.finish(top)
    }

    /// The low-pass capacitor: with 1 k, its corner is 100 kHz.
    pub const FARADS: f64 = 1.5915494309189535e-9;

    /// `Divider`: 10 V across 1 k and 3 k; `mid` reads 7.5 V.
    pub fn divider() -> Ir {
        let mut b = IrBuilder::new();
        let top = Devices::divider(&mut b);
        b.finish(top)
    }

    /// `DiodeCircuit`: a 0.8 V source, 1 ohm, a default diode to ground.
    pub fn diode() -> Ir {
        let mut b = IrBuilder::new();
        let (v, r, d) = (Devices::voltage_source(&mut b), Devices::resistor(&mut b), Devices::diode(&mut b));
        let places = vec![
            ChildPlacement { name: "v1", body: v, nodes: vec![Some(0), None], params: vec![0.8, 0.0] },
            ChildPlacement { name: "r1", body: r, nodes: vec![Some(0), Some(1)], params: vec![1.0] },
            ChildPlacement { name: "d1", body: d, nodes: vec![Some(1), None], params: vec![1e-14, 1.0, 0.0] },
        ];
        Self::top(b, "DiodeCircuit", &[("vin", None), ("a", None)], places)
    }

    /// `RcLowpass`: a source with `ac = 1`, 1 k, 1.59 nF to ground.
    pub fn rc_lowpass() -> Ir {
        Self::rc("RcLowpass", None, vec![0.0, 1.0])
    }

    /// `Quiet`: a top body with one held signal `s = 0.25` and an `analog` block holding one `let` and no contribution.
    pub fn quiet() -> Ir {
        let at = |line: u32| IrOrigin { file: "odd.msl".into(), line, column: 3 };
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "odd.msl", 4, 9);
        let one = e.real(1.0);
        let let_x = b.statement(Statement::Let { local: 0, initial_value: one });
        let body = b.body(BodySpec {
            name: "Quiet".into(),
            origin: at(1),
            params: vec![],
            nodes: vec![BodyNode { name: "s".into(), nature: el, role: NodeRole::Signal, initial_value: Some(IrReal::new(0.25)), origin: at(2) }],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![piperine_ir::Local { name: "x".into(), value_type: piperine_ir::ValueType::F64, mutable: false }],
            analog: Some(vec![let_x]),
            children: vec![],
        });
        let top = b.next_instance_id();
        let s = b.node(NodeSpec { path: "Quiet.s".into(), nature: el, declared_by: top, initial_value: Some(IrReal::new(0.25)), origin: at(2) });
        let top = b.instance(InstanceSpec {
            path: "Quiet".into(),
            name: "Quiet".into(),
            body,
            parent: None,
            nodes: vec![NodeRef::Node(s)],
            params: vec![],
            origin: at(1),
        });
        b.finish(top)
    }

    /// `Hold(p, n)`: `i(p, n) +> limit(x, |new, old| old, seed)`, the closure returning `old` so the limited value shows
    /// which `old` was taken. `x` is `v(p, n)`; with `guarded` it is `if c == c { v(p, n) } else { v(p, n) }` over a
    /// closure `c`, which passes `check()` and faults when evaluated (two closures do not compare). Locals: new 0, old 1.
    pub fn hold(seed: Option<f64>, guarded: bool) -> Ir {
        let mut b = IrBuilder::new();
        let el = Devices::electrical(&mut b);
        let mut e = ExpressionBuilder::new(&mut b, "hold.msl", 3, 9);
        let v = e.probe(Terminal::Node(0), Terminal::Node(1));
        let x = if guarded {
            e.at(3, 14);
            let old = e.local(1);
            let c = e.closure(vec![0, 1], old);
            let same = e.binary(BinaryOp::Eq, c, c);
            let w = e.probe(Terminal::Node(0), Terminal::Node(1));
            e.if_f64(same, v, w)
        } else {
            v
        };
        e.at(3, 30);
        let old = e.local(1);
        let f = e.closure(vec![0, 1], old);
        let seed = seed.map(|s| e.real(s));
        let limited = e.limit(0, x, f, seed);
        let contribute = b.statement(Statement::Contribute {
            branch: 0,
            quantity: QuantityRole::Flow,
            addends: vec![Addend { operator: Operator::Direct, negated: false, value: limited }],
        });
        let at = |line: u32| IrOrigin { file: "hold.msl".into(), line, column: 1 };
        let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1) };
        let local = |name: &str| Local { name: name.into(), value_type: ValueType::F64, mutable: false };
        let body = b.body(BodySpec {
            name: "Hold".into(),
            origin: at(1),
            params: vec![],
            nodes: vec![port("p"), port("n")],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            limits: vec![AnalogSite { name: "y".into(), origin: at(3), enabled: None }],
            stimuli: vec![],
            locals: vec![local("new"), local("old")],
            analog: Some(vec![contribute]),
            children: vec![],
        });
        let top = Devices::alone(&mut b, body, "H", 1, vec![]);
        b.finish(top)
    }

    /// `RcHeld`: a 1 V source, 1 k, 1.59 nF, with `out` held at 0 V.
    pub fn rc_held() -> Ir {
        Self::rc("RcHeld", Some(0.0), vec![1.0, 0.0])
    }

    fn rc(name: &str, out_init: Option<f64>, source: Vec<f64>) -> Ir {
        let mut b = IrBuilder::new();
        let (v, r, c) = (Devices::voltage_source(&mut b), Devices::resistor(&mut b), Devices::capacitor(&mut b));
        let places = vec![
            ChildPlacement { name: "v1", body: v, nodes: vec![Some(0), None], params: source },
            ChildPlacement { name: "r1", body: r, nodes: vec![Some(0), Some(1)], params: vec![1000.0] },
            ChildPlacement { name: "c1", body: c, nodes: vec![Some(1), None], params: vec![Self::FARADS] },
        ];
        Self::top(b, name, &[("vin", None), ("out", out_init)], places)
    }
}
