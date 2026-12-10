//! The five M1 device bodies of `devices.rs` in one checked `Ir`, behind an `Interpreter`, and
//! small readers of a shape: the module of a body by name, its pins, terms, inputs and functions
//! as plain values a test compares.

use std::sync::Arc;

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::RawDeviceType;
use piperine_interpreter::Interpreter;
use piperine_ir::{
    Addend, BinaryOp, BodyId, BodyNode, BodySpec, Branch, BranchKind, Ir, IrBuilder, Local, NodeRole, Operator, IrOrigin,
    QuantityRole, AnalogSite, Statement, Terminal, ValueType,
};

use piperine_ir_fixtures::devices::{Devices, ExpressionBuilder};

/// An `Interpreter` over a design that holds every M1 device body.
pub struct Models {
    pub interpreter: Interpreter,
}

impl Models {
    /// `Resistor`, `Capacitor`, `Vsource`, `Isource`, `Diode`; the top is a resistor alone.
    pub fn all() -> Models {
        Models::of(Devices::design_of_every_device())
    }

    /// `Quiet`: one held signal and an `analog` block that contributes nothing.
    pub fn quiet() -> Models {
        Models::of(piperine_ir_fixtures::circuits::HandCircuits::quiet())
    }

    /// An `Interpreter` over `ir`, which must pass `check()`.
    pub fn of(ir: Ir) -> Models {
        let interpreter = Interpreter::new(Arc::new(ir)).unwrap_or_else(|r| panic!("the fixture fails check(): {:?}", r.entries));
        Models { interpreter }
    }

    pub fn body(&self, name: &str) -> BodyId {
        let ir = self.interpreter.ir();
        ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body `{name}`")).id()
    }

    pub fn module(&self, name: &str) -> &'static RawDeviceType {
        self.interpreter.module(self.body(name)).unwrap_or_else(|| panic!("body `{name}` has no module"))
    }

    /// `Hold(p, n)`: `i(p, n) +> limit(x, |new, old| old, seed)`, the closure returning `old`
    /// so `LIMITED` shows which `old` was taken. `x` is `v(p, n)`; with `guarded` it is
    /// `if c == c { v(p, n) } else { v(p, n) }` over a closure `c`, which passes `check()` and
    /// faults when evaluated (two closures do not compare). Locals: new 0, old 1.
    pub fn hold(seed: Option<f64>, guarded: bool) -> Models {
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
        Models::of(b.finish(top))
    }

    /// An instance of `name` at its defaults.
    pub fn instance(&self, name: &str) -> DeviceHandle {
        DeviceHandle::create(self.module(name), &[]).unwrap_or_else(|e| panic!("create `{name}`: {e}"))
    }
}

/// What one call wrote: each write as an `F64`, and the partials.
#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    pub values: Vec<f64>,
    pub jacobian: Vec<f64>,
}

/// One read cell's bytes.
pub enum In {
    F64(f64),
    Byte(u8),
}

impl Models {
    /// Runs function `k` of `h` on `input`, every partial seeded unless `seed` is given. Every
    /// write is one or more `F64`s (terms, `PROPOSED`/`LIMITED`, a strength's `RE` then `IM`), read
    /// out in write order.
    pub fn eval(h: &DeviceHandle, k: u32, input: &[In], seed: Option<&[u8]>) -> Result<Out, CallError> {
        let f = h.shape().functions.get(k as usize).unwrap_or_else(|| panic!("no function {k}"));
        let view = piperine_abi::shape::view::ShapeView::of(h.shape()).unwrap_or_else(|refused| panic!("{refused}"));
        let frames = piperine_abi::shape::frame_lengths::FrameLengths::of(&view);
        let lengths = frames.write_lengths_of(piperine_abi::shape::index::FunctionIndex::at(k)).expect("the function has writes");
        assert!(lengths.iter().all(|length| *length > 0 && *length % 8 == 0), "every write of these bodies is a whole number of f64s");
        let partials = f.partials.len();
        let bytes: Vec<Vec<u8>> = input
            .iter()
            .map(|x| match x {
                In::F64(v) => v.to_le_bytes().to_vec(),
                In::Byte(b) => vec![*b],
            })
            .collect();
        let input: Vec<&[u8]> = bytes.iter().map(|b| b.as_slice()).collect();
        let mut out: Vec<Vec<u8>> = lengths.iter().map(|length| vec![0u8; *length]).collect();
        let mut output: Vec<&mut [u8]> = out.iter_mut().map(Vec::as_mut_slice).collect();
        let all = vec![1u8; partials];
        let seed = seed.unwrap_or(&all);
        let mut jac = vec![0.0; partials];
        h.evaluate(k, &input, &mut output, seed, &mut jac)?;
        let values = out.iter().flat_map(|write| write.chunks_exact(8).map(|real| f64::from_le_bytes(real.try_into().expect("eight bytes")))).collect();
        Ok(Out { values, jacobian: jac })
    }

    /// The bytes of `eval`'s writes and partials, for bit-for-bit comparison.
    pub fn bits(out: &Out) -> (Vec<u64>, Vec<u64>) {
        (out.values.iter().map(|v| v.to_bits()).collect(), out.jacobian.iter().map(|v| v.to_bits()).collect())
    }
}
