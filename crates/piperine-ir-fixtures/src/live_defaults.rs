//! `LiveDefaults`: the bodies whose defaults read params no elaboration fixes (§8.1.16), one placed alone as the design
//! and one placed twice under a top, with its param given and with nothing given.

use crate::devices::ExpressionBuilder;
use piperine_ir::{
    BinaryOp, BodyId, BodyParam, BodySpec, Child, ChildValue, ExpressionId, InstanceId, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, LiveDefault, TypeConstant, ValueType,
};

/// Designs over the params `r: f64 = 2.0; g: f64 = 1.0 / r; g2: f64 = 2.0 * g;`.
pub struct LiveDefaults;

impl LiveDefaults {
    /// The file every node of `LiveDefaults` is attributed to.
    pub const FILE: &'static str = "live_defaults.msl";

    /// The origin of what is written at `line`.
    fn at(line: u32) -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line, column: 5 }
    }

    /// The real param `name` with its default folded to `folded`.
    fn param(name: &str, folded: f64, line: u32) -> BodyParam {
        BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(folded))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: Self::at(line) }
    }

    /// `factor <operator> p`, `p` the param at index `param`, written at `line`.
    fn scaled(b: &mut IrBuilder, line: u32, operator: BinaryOp, factor: f64, param: u32) -> ExpressionId {
        let mut e = ExpressionBuilder::new(b, Self::FILE, line, 14);
        let (factor, read) = (e.real(factor), e.param(param));
        e.binary(operator, factor, read)
    }

    /// The body `name` with `params` and `children`, and nothing else.
    fn body(b: &mut IrBuilder, name: &str, line: u32, params: Vec<BodyParam>, children: Vec<Child>) -> BodyId {
        b.body(BodySpec { name: name.into(), origin: Self::at(line), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children })
    }

    /// The body `name` with the params `r`, `g` and `g2`, the last two live defaults, and `children`.
    fn defaulted(b: &mut IrBuilder, name: &str, children: Vec<Child>) -> BodyId {
        let body = Self::body(b, name, 1, vec![Self::param("r", 2.0, 2), Self::param("g", 0.5, 3), Self::param("g2", 1.0, 4)], children);
        for (param, operator, factor) in [(1, BinaryOp::Div, 1.0), (2, BinaryOp::Mul, 2.0)] {
            let expression = Self::scaled(b, param + 2, operator, factor, param - 1);
            b.live_default(body, LiveDefault { param, expression }).expect("a body this builder handed out");
        }
        body
    }

    /// The placement of `body` as the child `name`.
    fn child(name: &str, body: BodyId) -> Child {
        Child { name: name.into(), body, nodes: vec![], params: vec![], origin: Self::at(5) }
    }

    /// The instance `path` of `body` under `parent`, its params `values`, of which it holds the defaults `held`.
    fn instance(b: &mut IrBuilder, (path, body, parent): (&str, BodyId, Option<InstanceId>), values: &[f64], held: &[u32]) -> InstanceId {
        let name = path.rsplit('.').next().unwrap_or(path).to_string();
        let params = values.iter().map(|value| TypeConstant::Real(IrReal::new(*value))).collect();
        let instance = b.instance(InstanceSpec { path: path.into(), name, body, parent, nodes: vec![], params, origin: Self::at(5) });
        b.set_live_defaults(instance, held.to_vec()).expect("an instance this builder handed out");
        instance
    }

    /// The design of `b` under `top`, which must pass `check()`.
    fn checked(b: IrBuilder, top: InstanceId) -> Ir {
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check(): {ir}");
        ir
    }

    /// `R` alone as the design: its one instance holds the defaults of `g` and `g2`.
    pub fn ir() -> Ir {
        let mut b = IrBuilder::new();
        let body = Self::defaulted(&mut b, "R", vec![]);
        let top = Self::instance(&mut b, ("R", body, None), &[2.0, 0.5, 1.0], &[1, 2]);
        Self::checked(b, top)
    }

    /// `Top { t: f64 = 1.0 }` places `m: Mid { r: 4.0 * t }` and `n: Mid`, and `Mid { r, g, g2 }` places `l: Leaf { x: 3.0 * g }`:
    /// both hold the defaults of `g` and `g2`, and `Top.m.r` and each `x` are derived by their placement.
    pub fn placed() -> Ir {
        let mut b = IrBuilder::new();
        let leaf = Self::body(&mut b, "Leaf", 6, vec![Self::param("x", 0.0, 7)], vec![]);
        let mid = Self::defaulted(&mut b, "Mid", vec![Self::child("l", leaf)]);
        let top = Self::body(&mut b, "Top", 8, vec![Self::param("t", 1.0, 9)], vec![Self::child("m", mid), Self::child("n", mid)]);
        let below = Self::scaled(&mut b, 5, BinaryOp::Mul, 3.0, 1);
        b.child_param(mid, 0, 0, ChildValue::Expression(below)).expect("a body this builder handed out");
        let given = Self::scaled(&mut b, 10, BinaryOp::Mul, 4.0, 0);
        b.child_param(top, 0, 0, ChildValue::Expression(given)).expect("a body this builder handed out");
        let root = Self::instance(&mut b, ("Top", top, None), &[1.0], &[]);
        for (path, below, values, x) in [("Top.m", "Top.m.l", [4.0, 0.25, 0.5], 0.75), ("Top.n", "Top.n.l", [2.0, 0.5, 1.0], 1.5)] {
            let placed = Self::instance(&mut b, (path, mid, Some(root)), &values, &[1, 2]);
            Self::instance(&mut b, (below, leaf, Some(placed)), &[x], &[]);
        }
        Self::checked(b, root)
    }
}
