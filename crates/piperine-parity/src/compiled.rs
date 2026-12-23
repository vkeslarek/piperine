//! One body of a hand-built design compiled with `rustc` and called through the device ABI
//! (the evaluation harness of the printer tests of `piperine-transpile`'s `analog` and `digital` targets).

use std::sync::Arc;

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::{RawRead, aspect};
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::view::ShapeView;
use piperine_ir::{BodyId, Ir};
use piperine_plan::Modules;
use piperine_transpile::Transpiler;

use crate::compile_cache::CompileCache;

/// One body of a design compiled into the cache the tests share and instantiated at its defaults.
pub struct CompiledDevice {
    handle: DeviceHandle,
}

impl CompiledDevice {
    /// The body `name` of `ir`, compiled.
    pub fn of_body(ir: Ir, name: &str) -> CompiledDevice {
        let settings = CompileCache::shared().settings();
        let ir = Arc::new(ir);
        let body: BodyId = ir.bodies().find(|b| b.name() == name).unwrap_or_else(|| panic!("no body {name}")).id();
        let compiled = Transpiler::new(ir).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
        let module = Modules::module(&compiled, body).unwrap_or_else(|| panic!("{name} has a module"));
        let handle = DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create: {e}"));
        CompiledDevice { handle }
    }

    /// Runs function `name` on `reads`, one byte string per read but the pin of the prepared values (`PreparedReads`), and returns each write as
    /// an `f64` (its first eight bytes).
    pub fn run(&self, name: &str, reads: &[&[u8]]) -> Result<Vec<f64>, CallError> {
        let (cells, _) = self.run_cells(name, reads)?;
        Ok(cells.iter().map(|c| f64::from_le_bytes(c[..8].try_into().expect("an f64 cell"))).collect())
    }

    /// `run`, and the partials the function declares, in the shape's order.
    pub fn run_with_partials(&self, name: &str, reads: &[&[u8]]) -> Result<(Vec<f64>, Vec<f64>), CallError> {
        let (cells, jac) = self.run_cells(name, reads)?;
        Ok((cells.iter().map(|c| f64::from_le_bytes(c[..8].try_into().expect("an f64 cell"))).collect(), jac))
    }

    /// `run`, with each write as its bytes (one buffer per write, in the shape's order), and the partials the
    /// function declares.
    pub fn run_cells(&self, name: &str, reads: &[&[u8]]) -> Result<(Vec<Vec<u8>>, Vec<f64>), CallError> {
        let shape = self.handle.shape();
        let k = shape.functions.iter().position(|f| f.name.as_str() == name).unwrap_or_else(|| panic!("no function `{name}`"));
        let f = shape.functions.get(k).expect("the function");
        let view = ShapeView::of(shape).expect("a readable shape");
        let lens = FrameLengths::of(&view).write_lengths_of(FunctionIndex::at(k as u32)).expect("write lens").to_vec();
        let mut cells: Vec<Vec<u8>> = lens.iter().map(|len| vec![0u8; *len]).collect();
        let mut writes: Vec<&mut [u8]> = cells.iter_mut().map(Vec::as_mut_slice).collect();
        let seed = vec![1u8; f.partials.len()];
        let mut jac = vec![0.0; f.partials.len()];
        let input = PreparedReads::complete(&self.handle, k as u32, &reads.iter().map(|read| read.to_vec()).collect::<Vec<_>>())?;
        self.handle.evaluate(k as u32, &input.iter().map(Vec::as_slice).collect::<Vec<_>>(), &mut writes, &seed, &mut jac)?;
        Ok((cells, jac))
    }
}

/// The reads of one function with the pin `prepared:values`, which holds what the params alone give: a caller of one function
/// gives the others, and the pin is what the function that writes it computes from them, as a run does before.
pub struct PreparedReads;

impl PreparedReads {
    /// The name of the pin and of the function that writes it.
    const NAME: &'static str = "prepared:values";

    /// The position of the pin among the reads of function `k` of `handle`, if the function reads it.
    pub fn position(handle: &DeviceHandle, k: u32) -> Option<usize> {
        let shape = handle.shape();
        let is_pin = |read: &RawRead| read.aspect == aspect::DISCRETE_PIN_VALUE && shape.discrete_pins.get(read.index as usize).is_some_and(|pin| pin.name.as_str() == Self::NAME);
        shape.functions.get(k as usize).and_then(|f| f.reads.iter().position(is_pin))
    }

    /// `given`, one buffer per read of function `k` of `handle` but the pin, with the bytes of the pin where the function reads it.
    pub fn complete(handle: &DeviceHandle, k: u32, given: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, CallError> {
        let mut input = given.to_vec();
        let Some(at) = Self::position(handle, k) else { return Ok(input) };
        let shape = handle.shape();
        input.insert(at, Vec::new());
        let reads: Vec<(u32, u32)> = shape.functions.get(k as usize).expect("the function").reads.iter().map(|read| (read.aspect, read.index)).collect();
        let writer = shape.functions.iter().position(|f| f.name.as_str() == Self::NAME).expect("the function that writes the pin");
        let own: Vec<Vec<u8>> = shape.functions.get(writer).expect("the function").reads.iter().map(|read| reads.iter().position(|(kind, index)| (*kind, *index) == (read.aspect, read.index)).map_or_else(|| Self::initial(handle, read.index), |same| input[same].clone())).collect();
        let size = shape.discrete_pins.iter().find(|pin| pin.name.as_str() == Self::NAME).expect("the pin").layout.size as usize;
        let mut values = vec![0u8; size];
        handle.evaluate(writer as u32, &own.iter().map(Vec::as_slice).collect::<Vec<_>>(), &mut [&mut values[..]], &[], &mut [])?;
        input[at] = values;
        Ok(input)
    }

    /// The bytes discrete pin `index` starts at: its initial value, or zeros.
    fn initial(handle: &DeviceHandle, index: u32) -> Vec<u8> {
        let pin = handle.shape().discrete_pins.get(index as usize).expect("the pin a function reads");
        if pin.initial_value.is_empty() { vec![0u8; pin.layout.size as usize] } else { pin.initial_value.as_slice().to_vec() }
    }
}

/// FedBytes of the cells the tests feed.
pub struct FedBytes;

impl FedBytes {
    /// A known `f64` held by a continuous pin or an `F64` layout.
    pub fn real(v: f64) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }
}
