//! `LiveStarts`: a body whose carriers start at values its params hold (§5.1.5), placed twice under a top with different params.

use crate::devices::ExpressionBuilder;
use piperine_ir::{
    BinaryOp, BodyId, BodyParam, BodySpec, BuildNetSpec, Carrier, CarrierRole, Child, InstanceId, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, LiveDefault, LiveStart, StartItem, TypeConstant, ValueType,
};

/// The design `Top { a: Holder { seed: 1.0 } b: Holder }` of
/// `Holder { seed: f64 = 2.0; signal held: Bit<f64> = seed; signal tripled: Bit<f64> = 3.0 * seed; }`: `held` starts at the param
/// itself, `tripled` at a param of its own whose default is the expression.
pub struct LiveStarts;

impl LiveStarts {
    /// The file every node of `LiveStarts` is attributed to.
    pub const FILE: &'static str = "live_starts.msl";

    /// The origin of what is written at `line`.
    fn at(line: u32) -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line, column: 5 }
    }

    /// The constant `value`.
    fn real(value: f64) -> TypeConstant {
        TypeConstant::Real(IrReal::new(value))
    }

    /// The real param `name` with its default folded to `folded`.
    fn param(name: &str, folded: f64, line: u32) -> BodyParam {
        BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(Self::real(folded)), check: None, check_label: None, structural: false, origin: Self::at(line) }
    }

    /// The body `Holder`: its carrier `held` starts at the param 0 and `tripled` at the param 1, `3.0 * seed`.
    fn holder(b: &mut IrBuilder) -> BodyId {
        let params = vec![Self::param("seed", 2.0, 2), Self::param(&BodyParam::start_name("tripled"), 6.0, 4)];
        let body = b.body(BodySpec { name: "Holder".into(), origin: Self::at(1), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        for (index, name) in ["held", "tripled"].into_iter().enumerate() {
            let carrier = Carrier { name: name.into(), value_type: ValueType::F64, role: CarrierRole::Signal, initial_value: None, origin: Self::at(3 + index as u32), count: None };
            b.carrier(body, carrier).expect("a body this builder handed out");
            let start = LiveStart { item: StartItem::Carrier(index as u32), param: index as u32 };
            b.live_start(body, start).expect("a body this builder handed out");
        }
        let expression = {
            let mut e = ExpressionBuilder::new(b, Self::FILE, 4, 14);
            let (factor, seed) = (e.real(3.0), e.param(0));
            e.binary(BinaryOp::Mul, factor, seed)
        };
        b.live_default(body, LiveDefault { param: 1, expression }).expect("a body this builder handed out");
        body
    }

    /// The instance `path` of `body` under `parent` with its `seed`, and its two nets, each at the value the seed gives.
    fn placed(b: &mut IrBuilder, path: &str, body: BodyId, parent: InstanceId, seed: f64) {
        let name = path.rsplit('.').next().unwrap_or(path).to_string();
        let instance = b.instance(InstanceSpec { path: path.into(), name, body, parent: Some(parent), nodes: vec![], params: vec![Self::real(seed), Self::real(3.0 * seed)], origin: Self::at(5) });
        b.set_live_defaults(instance, vec![1]).expect("an instance this builder handed out");
        let nets = [("held", seed), ("tripled", 3.0 * seed)]
            .map(|(name, value)| b.net(BuildNetSpec { path: format!("{path}.{name}"), value_type: ValueType::F64, declared_by: instance, initial_value: Some(Self::real(value)), origin: Self::at(5) }));
        b.bind_nets(instance, nets.to_vec()).expect("an instance this builder handed out");
    }

    /// The design: `Top.a` starts at 1 and 3, `Top.b` at 2 and 6, both of one body.
    pub fn ir() -> Ir {
        let mut b = IrBuilder::new();
        let holder = Self::holder(&mut b);
        let child = |name: &str, params: Vec<(u32, TypeConstant)>| Child { name: name.into(), body: holder, nodes: vec![], params, origin: Self::at(5) };
        let children = vec![child("a", vec![(0, Self::real(1.0))]), child("b", vec![])];
        let top = b.body(BodySpec { name: "Top".into(), origin: Self::at(5), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children });
        let root = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top, parent: None, nodes: vec![], params: vec![], origin: Self::at(5) });
        Self::placed(&mut b, "Top.a", holder, root, 1.0);
        Self::placed(&mut b, "Top.b", holder, root, 2.0);
        let ir = b.finish(root);
        assert_eq!(ir.check(), vec![], "the fixture passes check(): {ir}");
        ir
    }
}
