//! The five M1 device bodies of `devices.rs` in one checked `Ir`, behind an `Interpreter`, and
//! small readers of a shape: the module of a body by name, its pins, terms, inputs and functions
//! as plain values a test compares.

use std::sync::Arc;

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::RawDeviceType;
use piperine_interpreter::Interpreter;
use piperine_ir::{BodyId, Ir};

use piperine_ir_fixtures::circuits::HandCircuits;
use piperine_ir_fixtures::devices::Devices;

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
        Models::of(HandCircuits::quiet())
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

    /// `Hold` of `HandCircuits::hold`, behind an `Interpreter`.
    pub fn hold(seed: Option<f64>, guarded: bool) -> Models {
        Models::of(HandCircuits::hold(seed, guarded))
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
