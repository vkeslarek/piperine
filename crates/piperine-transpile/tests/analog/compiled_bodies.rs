//! The five M1 device bodies built once, compiled, in a cache directory of the test's own, with
//! small readers that evaluate one function of a body and give back what it wrote, and the
//! fixed-seed generator the sweeps draw from.

use std::sync::Arc;

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::RawDeviceType;
use piperine_ir::{Ir, IrBuilder};
use piperine_plan::Modules;
use piperine_transpile::{Compiled, Transpiler};

use piperine_ir_fixtures::devices::Devices;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::compiled::PreparedReads;

/// The five bodies, compiled. The cache directory lives as long as this does.
pub struct CompiledBodies {
    pub compiled: Compiled,
}

/// What one call wrote: each written cell's bytes, and the partials.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub cells: Vec<Vec<u8>>,
    pub jacobian: Vec<f64>,
}

impl Written {
    /// Every written cell read as consecutive `f64`s, in write order.
    pub fn reals(&self) -> Vec<f64> {
        self.cells.iter().flat_map(|cell| cell.chunks_exact(8).map(|real| f64::from_le_bytes(real.try_into().expect("eight bytes")))).collect()
    }

    /// Write `i` read as an `f64`.
    pub fn real(&self, i: usize) -> f64 {
        f64::from_le_bytes(self.cells[i][..8].try_into().expect("an 8-byte cell"))
    }
}

impl CompiledBodies {
    /// `Resistor`, `Capacitor`, `Vsource`, `Isource`, `Diode`; the top is a resistor alone.
    pub fn five() -> CompiledBodies {
        let mut b = IrBuilder::new();
        let r = Devices::resistor(&mut b);
        Devices::capacitor(&mut b);
        Devices::voltage_source(&mut b);
        Devices::current_source(&mut b);
        Devices::diode(&mut b);
        let top = Devices::alone(&mut b, r, "R", 1, vec![1000.0]);
        CompiledBodies::of(b.finish(top))
    }

    /// `ir` compiled into the cache the tests share.
    pub fn of(ir: Ir) -> CompiledBodies {
        let settings = CompileCache::shared().settings();
        let ir = Arc::new(ir);
        let compiled = Transpiler::new(ir.clone())
            .unwrap_or_else(|e| panic!("{e}"))
            .compile(&settings)
            .unwrap_or_else(|e| panic!("{e}"));
        CompiledBodies { compiled }
    }

    /// The body names, in the design's order, that have a module.
    pub fn bodies(&self) -> Vec<String> {
        self.compiled.ir().bodies().filter(|b| Modules::module(&self.compiled, b.id()).is_some()).map(|b| b.name().to_string()).collect()
    }

    fn body(&self, name: &str) -> piperine_ir::BodyId {
        self.compiled.ir().bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body `{name}`")).id()
    }

    pub fn compiled_module(&self, name: &str) -> &'static RawDeviceType {
        Modules::module(&self.compiled, self.body(name)).unwrap_or_else(|| panic!("`{name}` has no compiled module"))
    }

    /// An instance of the compiled module of `name`, at the defaults.
    pub fn instance(&self, name: &str) -> DeviceHandle {
        DeviceHandle::create(self.compiled_module(name), &[]).unwrap_or_else(|e| panic!("create `{name}`: {e}"))
    }
}

impl Written {
    /// Runs function `k` of `h` on `input`, its reads but the pin of the prepared values (`PreparedReads`); every partial is seeded
    /// unless `seed` says otherwise.
    pub fn eval(h: &DeviceHandle, k: u32, input: &[Vec<u8>], seed: Option<&[u8]>) -> Result<Written, CallError> {
        let input = PreparedReads::complete(h, k, input)?;
        let shape = h.shape();
        let f = shape.functions.get(k as usize).unwrap_or_else(|| panic!("no function {k}"));
        let view = piperine_abi::shape::view::ShapeView::of(shape).unwrap_or_else(|refused| panic!("{refused}"));
        let frames = piperine_abi::shape::frame_lengths::FrameLengths::of(&view);
        let lens = frames.write_lengths_of(piperine_abi::shape::index::FunctionIndex::at(k)).expect("write lens").to_vec();
        let n = f.partials.len();
        let reads: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
        let mut cells: Vec<Vec<u8>> = lens.iter().map(|len| vec![0u8; *len]).collect();
        let mut writes: Vec<&mut [u8]> = cells.iter_mut().map(Vec::as_mut_slice).collect();
        let all = vec![1u8; n];
        let mut jac = vec![0.0; n];
        h.evaluate(k, &reads, &mut writes, seed.unwrap_or(&all), &mut jac)?;
        Ok(Written { cells, jacobian: jac })
    }
}

/// A fixed-seed generator (xorshift64*), so a sweep is the same on every run.
pub struct RandomNumberGenerator(pub u64);

impl RandomNumberGenerator {
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (bits >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `[lo, hi)`.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}
