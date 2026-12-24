//! `LiveDefaults`: the body whose defaults read params no elaboration fixes (§8.1.16), placed alone as the design.

use crate::devices::ExpressionBuilder;
use piperine_ir::{BinaryOp, BodyParam, BodySpec, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, LiveDefault, TypeConstant, ValueType};

/// `R { r: f64 = 2.0; g: f64 = 1.0 / r; g2: f64 = 2.0 * g; }`, whose one instance binds nothing.
pub struct LiveDefaults;

impl LiveDefaults {
    /// The file every node of `LiveDefaults` is attributed to.
    pub const FILE: &'static str = "live_defaults.msl";

    /// The origin of the param declared at `line`.
    fn at(line: u32) -> IrOrigin {
        IrOrigin { file: Self::FILE.into(), line, column: 5 }
    }

    /// The real param `name` with its default folded to `folded`.
    fn param(name: &str, folded: f64, line: u32) -> BodyParam {
        BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(folded))), check: None, check_label: None, structural: false, origin: Self::at(line) }
    }

    /// The design: `g` and `g2` are live defaults of `R`, and its one instance holds both.
    pub fn ir() -> Ir {
        let mut b = IrBuilder::new();
        let params = vec![Self::param("r", 2.0, 2), Self::param("g", 0.5, 3), Self::param("g2", 1.0, 4)];
        let origin = Self::at(1);
        let body = b.body(BodySpec { name: "R".into(), origin: origin.clone(), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        for (param, operator, factor) in [(1, BinaryOp::Div, 1.0), (2, BinaryOp::Mul, 2.0)] {
            let mut e = ExpressionBuilder::new(&mut b, Self::FILE, param + 2, 14);
            let (factor, read) = (e.real(factor), e.param(param - 1));
            let expression = e.binary(operator, factor, read);
            b.live_default(body, LiveDefault { param, expression }).expect("a body this builder handed out");
        }
        let params = [2.0, 0.5, 1.0].map(|value| TypeConstant::Real(IrReal::new(value))).to_vec();
        let top = b.instance(InstanceSpec { path: "R".into(), name: "R".into(), body, parent: None, nodes: vec![], params, origin });
        b.set_live_defaults(top, vec![1, 2]).expect("an instance this builder handed out");
        let ir = b.finish(top);
        assert_eq!(ir.check(), vec![], "the fixture passes check(): {ir}");
        ir
    }
}
