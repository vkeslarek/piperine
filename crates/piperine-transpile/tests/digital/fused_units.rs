//! A fused unit compiled in process (design.md §8.3): its library built by `rustc` with the units of its domains, and
//! its functions called through `caller::DeviceHandle` on cells the test gives. `evaluate` gives each internal net and
//! each output the bytes the members' own functions give on the same bytes; `events` fires `trigger` exactly when one
//! of the members' own event heads fires, a slot changed being one whose bytes moved, and the pin's initial write
//! marking each slot that has an initial value.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use piperine_abi::caller::{CallError, DeviceHandle, RequestedCommit};
use piperine_abi::device::ReactionOutcome;
use piperine_abi::raw::{RawDeviceType, RawRead, aspect, status};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};
use piperine_ir::{InstanceId, Ir, TypeConstant, ValueType};
use piperine_plan::{BoundarySource, FusedDomainPlan, FusedNet, FusedUnitPlan, FusionMode, Modules, PinLayout, PlanMode, PlanSource, SlotWriter};
use piperine_transpile::Compiled;
use piperine_transpile::runtime::tables::{LibraryTables, TableSection};

use crate::fused_source::FusedDesign;
use piperine_parity::compile_cache::CompileCache;

/// A design compiled with its units, kept for the binary: `rustc` is the cost of every test here.
pub struct UnitLibrary {
    /// The design.
    pub design: FusedDesign,
    /// Its library.
    pub compiled: Compiled,
}

impl UnitLibrary {
    /// Runs `run` on the library of the design `name` (made by `make` the first time), one test at a time: a library is
    /// compiled once, and no two `rustc` run at once.
    pub fn with<R>(name: &str, make: impl FnOnce() -> FusedDesign, run: impl FnOnce(&UnitLibrary) -> R) -> R {
        static LIBRARIES: OnceLock<Mutex<BTreeMap<String, UnitLibrary>>> = OnceLock::new();
        let mut libraries = LIBRARIES.get_or_init(|| Mutex::new(BTreeMap::new())).lock().unwrap_or_else(|e| e.into_inner());
        if !libraries.contains_key(name) {
            libraries.insert(name.to_string(), UnitLibrary::compile(make()));
        }
        run(&libraries[name])
    }

    /// The bench case `name`, compiled with its units.
    pub fn bench<R>(name: &str, run: impl FnOnce(&UnitLibrary) -> R) -> R {
        UnitLibrary::with(name, || FusedDesign::bench(name), run)
    }

    /// `design` compiled with its units.
    fn compile(design: FusedDesign) -> UnitLibrary {
        let settings = CompileCache::shared().settings();
        let compiled = design.transpiler.compile(&settings).unwrap_or_else(|e| panic!("{}: {e}", design.name));
        assert_eq!(compiled.report().warnings, "", "{}: the generated source compiles with no warning", design.name);
        UnitLibrary { design, compiled }
    }

    /// The design.
    pub fn ir(&self) -> &Ir {
        self.design.ir()
    }

    /// Domain `k` of the plan.
    pub fn domain(&self, k: usize) -> &FusedDomainPlan {
        &self.design.fusion.domains[k]
    }

    /// The shape plan of unit `k`.
    pub fn unit_plan(&self, k: usize) -> FusedUnitPlan {
        self.design.fusion.unit(self.ir(), self.design.plans(), k).unwrap_or_else(|e| panic!("{}: {e}", self.design.name))
    }

    /// An instance of unit `k`, its `pass_limit` 64.
    pub fn unit(&self, k: usize) -> DeviceHandle {
        self.unit_in(k, FusionMode::Full)
    }

    /// An instance of unit `k` in mode `mode`, its `pass_limit` 64.
    pub fn unit_in(&self, k: usize, mode: FusionMode) -> DeviceHandle {
        let module: &'static RawDeviceType = self.compiled.fused(k, mode).unwrap_or_else(|| panic!("{}: no unit {k} in mode {}", self.design.name, mode.text()));
        let limit = 64u32.to_le_bytes();
        let values: Vec<(u32, &[u8])> = self.unit_plan(k).pins.pass_limit.map(|pin| (pin.position(), &limit[..])).into_iter().collect();
        DeviceHandle::create(module, &values).unwrap_or_else(|e| panic!("{}: create unit {k}: {e}", self.design.name))
    }

    /// An instance of the body of `member`, at its defaults.
    pub fn member(&self, member: InstanceId) -> DeviceHandle {
        let body = self.ir().instance(member).body().id();
        let module = Modules::module(&self.compiled, body).unwrap_or_else(|| panic!("{}: no module for {}", self.design.name, self.ir().instance(member).path()));
        DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create {}: {e}", self.ir().instance(member).path()))
    }
}

/// Calls of a device's functions on cells the test gives.
pub struct FrameCall;

impl FrameCall {
    /// The items of a raw list.
    pub fn items<T: Copy>(list: &piperine_abi::raw::List<'_, T>) -> Vec<T> {
        list.iter().copied().collect()
    }

    /// The index of `handle`'s function `name`.
    pub fn function(handle: &DeviceHandle, name: &str) -> u32 {
        FrameCall::items(&handle.shape().functions).iter().position(|f| f.name.as_str() == name).unwrap_or_else(|| panic!("no function `{name}`")) as u32
    }

    /// The reads of function `k` of `handle`.
    pub fn reads(handle: &DeviceHandle, k: u32) -> Vec<RawRead> {
        FrameCall::items(&FrameCall::items(&handle.shape().functions)[k as usize].reads)
    }

    /// The name of the discrete pin a read names; empty for an ambient read.
    pub fn pin_name(handle: &DeviceHandle, read: &RawRead) -> String {
        match read.aspect {
            aspect::DISCRETE_PIN_VALUE | aspect::DISCRETE_PIN_PREVIOUS | aspect::DISCRETE_PIN_CHANGED => {
                FrameCall::items(&handle.shape().discrete_pins)[read.index as usize].name.as_str().to_string()
            }
            _ => String::new(),
        }
    }

    /// Runs function `k` of `handle`, read `i` given by `cell(i, read)` (zeros when `None`, at the read's length);
    /// returns its writes.
    pub fn call(handle: &DeviceHandle, k: u32, cell: &mut dyn FnMut(usize, &RawRead) -> Option<Vec<u8>>) -> Vec<Vec<u8>> {
        let lengths = handle.frame_lengths().expect("the frame lengths of a valid shape");
        let read_lengths = lengths.read_lengths_of(FunctionIndex::at(k)).expect("read lengths").to_vec();
        let mut writes: Vec<Vec<u8>> = lengths.write_lengths_of(FunctionIndex::at(k)).expect("write lengths").iter().map(|n| vec![0u8; *n]).collect();
        let input: Vec<Vec<u8>> = FrameCall::reads(handle, k)
            .iter()
            .enumerate()
            .map(|(i, read)| {
                let mut bytes = cell(i, read).unwrap_or_default();
                bytes.resize(read_lengths[i], 0);
                bytes
            })
            .collect();
        let reads: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
        let mut cells: Vec<&mut [u8]> = writes.iter_mut().map(Vec::as_mut_slice).collect();
        handle.evaluate(k, &reads, &mut cells, &[], &mut []).unwrap_or_else(|e| panic!("function {k}: {e}"));
        writes
    }
}

/// Valid bytes for a value type, varied by a seed.
pub struct SampleBytes;

impl SampleBytes {
    /// A value of `ty` picked by `seed`, as pin bytes; `None` for a type with no sample (an enum, a composite).
    pub fn of(ir: &Ir, ty: &ValueType, seed: u64) -> Option<Vec<u8>> {
        let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17) ^ seed;
        let constant = match ty {
            ValueType::Bool => TypeConstant::Bool(seed % 2 == 1),
            ValueType::UnsignedInteger(width) => TypeConstant::Integer(i128::from(mixed & ((1u64 << (*width).min(63)) - 1))),
            ValueType::Integer(width) => TypeConstant::Integer(i128::from(mixed & ((1u64 << (*width).saturating_sub(1).min(62)) - 1))),
            _ => return None,
        };
        PinLayout::bytes_in(ir, ty, constant)
    }

    /// The value type of `net`.
    pub fn type_of(ir: &Ir, net: &FusedNet) -> ValueType {
        match net {
            FusedNet::Design(id) => ir.net(*id).value_type().clone(),
            FusedNet::Private { instance, carrier } => ir.instance(*instance).body().carriers()[*carrier as usize].value_type.clone(),
        }
    }
}

/// The aspects of every net the members of a domain read, as the engine would hold them: the oracle.
#[derive(Clone, Debug, Default)]
pub struct NetSnapshot {
    /// Each net's value.
    pub value: BTreeMap<FusedNet, Vec<u8>>,
    /// Each net's `PREVIOUS`.
    pub previous: BTreeMap<FusedNet, Vec<u8>>,
    /// Each net's `CHANGED`.
    pub changed: BTreeMap<FusedNet, bool>,
}

impl NetSnapshot {
    /// The cell of `source`, a read of `member`; ambient reads are zeros.
    pub fn cell(&self, ir: &Ir, member: InstanceId, source: PlanSource) -> Option<Vec<u8>> {
        let net = |c: u32| FusedNet::of(ir.instance(member), c);
        let missing = |c: u32, what: &str| -> ! { panic!("{}: the {what} of {} is not in the snapshot", ir.instance(member).path(), net(c).path(ir)) };
        match source {
            PlanSource::Carrier(c) => Some(self.value.get(&net(c)).cloned().unwrap_or_else(|| missing(c, "value"))),
            PlanSource::CarrierPrevious(c) => Some(self.previous.get(&net(c)).cloned().unwrap_or_else(|| missing(c, "previous"))),
            PlanSource::CarrierChanged(c) => Some(vec![u8::from(self.changed.get(&net(c)).copied().unwrap_or_else(|| missing(c, "change")))]),
            PlanSource::Param(_) | PlanSource::ParamPrevious(_) | PlanSource::ParamChanged(_) => panic!("{}: a param read is not sampled", ir.instance(member).path()),
            _ => None,
        }
    }

    /// Runs function `k` of `member` (its own module) on this snapshot; returns its writes.
    pub fn run(&self, library: &UnitLibrary, member: InstanceId, k: u32) -> Vec<Vec<u8>> {
        let ir = library.ir();
        let plan = library.design.plans()[ir.instance(member).body().id().index()].as_ref().expect("a member's plan");
        let handle = library.member(member);
        let reads = plan.functions()[k as usize].reads.clone();
        FrameCall::call(&handle, k, &mut |i, _| self.cell(ir, member, reads[i]))
    }

    /// Gives each definition of `domain`, in its static order, the value its member's own function computes here.
    pub fn define(&mut self, library: &UnitLibrary, domain: &FusedDomainPlan) {
        let ir = library.ir();
        for (member, k) in &domain.order.definitions {
            let plan = library.design.plans()[ir.instance(*member).body().id().index()].as_ref().expect("a member's plan");
            let Some(piperine_plan::PlanTarget::Carrier(c)) = plan.functions()[*k as usize].writes.first().copied() else { panic!("a definition writes a carrier") };
            let written = self.run(library, *member, *k);
            self.value.insert(FusedNet::of(ir.instance(*member), c), written[0].clone());
        }
    }

    /// Whether one of the event heads of `domain`'s members fires here.
    pub fn fires(&self, library: &UnitLibrary, domain: &FusedDomainPlan) -> bool {
        let ir = library.ir();
        let mut fired = false;
        for member in &domain.domain.members {
            let plan = library.design.plans()[ir.instance(*member).body().id().index()].as_ref().expect("a member's plan");
            for (k, function) in plan.functions().iter().enumerate() {
                if matches!(function.mode, PlanMode::Event(_)) {
                    fired |= self.run(library, *member, k as u32)[0][0] != 0;
                }
            }
        }
        fired
    }
}

/// The cells of a unit's frame, by pin: the state pins and the boundary values a scenario gives.
#[derive(Clone, Debug, Default)]
pub struct UnitCells {
    /// By pin name and aspect.
    pub cells: BTreeMap<(String, u32), Vec<u8>>,
}

impl UnitCells {
    /// Gives `aspect` of pin `name`.
    pub fn give(&mut self, name: &str, at: u32, bytes: Vec<u8>) {
        self.cells.insert((name.to_string(), at), bytes);
    }

    /// Runs the unit's function `name` on these cells; returns its writes.
    pub fn call(&self, handle: &DeviceHandle, name: &str) -> Vec<Vec<u8>> {
        let k = FrameCall::function(handle, name);
        FrameCall::call(handle, k, &mut |_, read| self.cells.get(&(FrameCall::pin_name(handle, read), read.aspect)).cloned())
    }

    /// Runs the unit's reaction on these cells, `pass_limit` 64; returns what it returned and each commit as
    /// `(statement, bytes)`, in the order made.
    pub fn react(&self, handle: &mut DeviceHandle) -> (Result<ReactionOutcome, CallError>, Vec<(u32, Vec<u8>)>) {
        self.react_bounded(handle, 64)
    }

    /// Runs the unit's reaction on these cells with `pass_limit` `limit`.
    pub fn react_bounded(&self, handle: &mut DeviceHandle, limit: u32) -> (Result<ReactionOutcome, CallError>, Vec<(u32, Vec<u8>)>) {
        let mut cells = self.clone();
        cells.give(FusedUnitPlan::PASS_LIMIT, aspect::DISCRETE_PIN_VALUE, limit.to_le_bytes().to_vec());
        let reads = FrameCall::items(&FrameCall::items(&handle.shape().reactions)[0].reads);
        let lengths = handle.frame_lengths().and_then(|l| l.reaction_read_lengths_of(ReactionIndex::at(0))).expect("the read lengths of `react`").to_vec();
        let input: Vec<Vec<u8>> = reads
            .iter()
            .zip(&lengths)
            .map(|(read, length)| {
                let mut bytes = cells.cells.get(&(FrameCall::pin_name(handle, read), read.aspect)).cloned().unwrap_or_default();
                bytes.resize(*length, 0);
                bytes
            })
            .collect();
        let reads: Vec<&[u8]> = input.iter().map(Vec::as_slice).collect();
        let mut made = Vec::new();
        let returned = handle.react(0, &reads, &mut |commit: RequestedCommit<'_>| {
            assert_eq!((commit.offset, commit.after), (0, 0.0), "a unit commits whole, undelayed");
            made.push((commit.commit_site, commit.bytes.to_vec()));
            status::OK
        });
        (returned, made)
    }
}

/// One scenario of a domain: `registers` before and after a microstep, whether the pin changed, and each boundary
/// input's three aspects.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// `registers` before.
    pub before: Vec<u8>,
    /// `registers` after: its `VALUE`.
    pub after: Vec<u8>,
    /// The `CHANGED` of `registers`.
    pub changed: bool,
    /// Each boundary input's value, previous and change, in input order.
    pub inputs: Vec<(Vec<u8>, Vec<u8>, bool)>,
}

impl Scenario {
    /// The registers of `domain` with each slot (and its previous slot) a sample picked by `seed`.
    pub fn registers(ir: &Ir, domain: &FusedDomainPlan, seed: u64) -> Vec<u8> {
        let state = &domain.state;
        let mut bytes = state.initial_registers();
        for (k, slot) in state.registers.iter().chain(&state.register_previous).enumerate() {
            if let Some(sample) = SampleBytes::of(ir, &SampleBytes::type_of(ir, &slot.net), seed.wrapping_mul(1000) + k as u64) {
                bytes[slot.offset as usize..(slot.offset + slot.length) as usize].copy_from_slice(&sample);
            }
        }
        bytes
    }

    /// `registers` with slot `k` moved to a new sample, the old bytes kept in its previous slot as a commit keeps them.
    pub fn moved(ir: &Ir, domain: &FusedDomainPlan, registers: &[u8], k: usize, seed: u64) -> Vec<u8> {
        let state = &domain.state;
        let slot = &state.registers[k];
        let mut bytes = registers.to_vec();
        let range = slot.offset as usize..(slot.offset + slot.length) as usize;
        let old = bytes[range.clone()].to_vec();
        let mut sample = SampleBytes::of(ir, &SampleBytes::type_of(ir, &slot.net), seed).unwrap_or_else(|| old.clone());
        if sample == old {
            sample = SampleBytes::of(ir, &SampleBytes::type_of(ir, &slot.net), seed + 1).unwrap_or(sample);
        }
        if let Some(previous) = state.register_previous.iter().find(|p| p.net == slot.net) {
            bytes[previous.offset as usize..(previous.offset + previous.length) as usize].copy_from_slice(&old);
        }
        bytes[range].copy_from_slice(&sample);
        bytes
    }

    /// Each boundary input of `domain` at a sample picked by `seed`, unchanged.
    pub fn quiet_inputs(library: &UnitLibrary, domain: &FusedDomainPlan, seed: u64) -> Vec<(Vec<u8>, Vec<u8>, bool)> {
        let ir = library.ir();
        domain
            .boundary
            .inputs
            .iter()
            .enumerate()
            .map(|(i, input)| {
                let ty = match input.source {
                    BoundarySource::Net(net) => SampleBytes::type_of(ir, &net),
                    BoundarySource::Param { instance, param } => ir.instance(instance).body().params()[param as usize].value_type.clone(),
                };
                let value = SampleBytes::of(ir, &ty, seed + i as u64).unwrap_or_else(|| panic!("{}: no sample of {ty:?}", input.name));
                (value.clone(), value, false)
            })
            .collect()
    }

    /// The unit's cells for this scenario: `registers` and each input; `derived` before and after when given.
    pub fn cells(&self, domain: &FusedDomainPlan, derived: Option<(&[u8], &[u8])>) -> UnitCells {
        let mut cells = UnitCells::default();
        cells.give("registers", aspect::DISCRETE_PIN_VALUE, self.after.clone());
        cells.give("registers", aspect::DISCRETE_PIN_PREVIOUS, self.before.clone());
        cells.give("registers", aspect::DISCRETE_PIN_CHANGED, vec![u8::from(self.changed)]);
        if let Some((before, after)) = derived {
            cells.give("derived", aspect::DISCRETE_PIN_VALUE, after.to_vec());
            cells.give("derived", aspect::DISCRETE_PIN_PREVIOUS, before.to_vec());
            cells.give("derived", aspect::DISCRETE_PIN_CHANGED, vec![u8::from(self.changed_derived(before, after))]);
        }
        for (input, (value, previous, changed)) in domain.boundary.inputs.iter().zip(&self.inputs) {
            cells.give(&input.name, aspect::DISCRETE_PIN_VALUE, value.clone());
            cells.give(&input.name, aspect::DISCRETE_PIN_PREVIOUS, previous.clone());
            cells.give(&input.name, aspect::DISCRETE_PIN_CHANGED, vec![u8::from(*changed)]);
        }
        cells
    }

    /// Whether `derived` changed: its bytes moved, or this is the initial write of `registers` (all pins start
    /// together).
    fn changed_derived(&self, before: &[u8], after: &[u8]) -> bool {
        before != after || self.initial()
    }

    /// Whether this is the initial write of `registers`: changed, with its `PREVIOUS` its `VALUE`.
    pub fn initial(&self) -> bool {
        self.changed && self.before == self.after
    }

    /// The snapshot the members read before the definitions: the registers' slots and the inputs.
    pub fn snapshot(&self, ir: &Ir, domain: &FusedDomainPlan) -> NetSnapshot {
        let state = &domain.state;
        let mut snapshot = NetSnapshot::default();
        for slot in &state.registers {
            let range = slot.offset as usize..(slot.offset + slot.length) as usize;
            let moved = self.after[range.clone()] != self.before[range.clone()];
            snapshot.value.insert(slot.net, self.after[range.clone()].to_vec());
            let previous = state.register_previous.iter().find(|p| p.net == slot.net).map_or_else(|| self.before[range.clone()].to_vec(), |p| self.after[p.offset as usize..(p.offset + p.length) as usize].to_vec());
            snapshot.previous.insert(slot.net, previous);
            snapshot.changed.insert(slot.net, if self.initial() { slot.initial.is_some() } else { self.changed && moved });
        }
        for (input, (value, previous, changed)) in domain.boundary.inputs.iter().zip(&self.inputs) {
            if let BoundarySource::Net(net) = input.source {
                snapshot.value.insert(net, value.clone());
                snapshot.previous.insert(net, previous.clone());
                snapshot.changed.insert(net, *changed);
            }
        }
        let _ = ir;
        snapshot
    }

    /// The snapshot after the definitions ran on `before` and on `after`: each derived net's change is whether its bytes
    /// moved (every one at the initial write).
    pub fn defined_snapshot(&self, library: &UnitLibrary, domain: &FusedDomainPlan) -> NetSnapshot {
        let ir = library.ir();
        let mut after = self.snapshot(ir, domain);
        after.define(library, domain);
        let earlier = Scenario { after: self.before.clone(), ..self.clone() };
        let mut before = earlier.snapshot(ir, domain);
        before.define(library, domain);
        for slot in &domain.state.derived {
            let moved = after.value.get(&slot.net) != before.value.get(&slot.net);
            after.changed.insert(slot.net, self.initial() || moved);
        }
        after
    }
}

/// The unit's own view of a scenario.
pub struct UnitRun;

impl UnitRun {
    /// `derived` as `evaluate` writes it over `registers`, or empty when the unit has none.
    pub fn derived(handle: &DeviceHandle, domain: &FusedDomainPlan, scenario: &Scenario, registers: &[u8]) -> Vec<u8> {
        if domain.state.derived_pin_size == 0 {
            return Vec::new();
        }
        let run = Scenario { after: registers.to_vec(), ..scenario.clone() };
        run.cells(domain, None).call(handle, FusedUnitPlan::EVALUATE)[0].clone()
    }

    /// The cells `events` and `react` read in `scenario`: `derived` as `evaluate` wrote it before and after.
    pub fn cells(handle: &DeviceHandle, domain: &FusedDomainPlan, scenario: &Scenario) -> UnitCells {
        let before = UnitRun::derived(handle, domain, scenario, &scenario.before);
        let after = UnitRun::derived(handle, domain, scenario, &scenario.after);
        let derived = (domain.state.derived_pin_size > 0).then_some((before.as_slice(), after.as_slice()));
        let derived = if scenario.initial() { derived.map(|(_, after)| (after, after)) } else { derived };
        scenario.cells(domain, derived)
    }

    /// Whether `events` fires `trigger` in `scenario`.
    pub fn fires(handle: &DeviceHandle, domain: &FusedDomainPlan, scenario: &Scenario) -> bool {
        UnitRun::cells(handle, domain, scenario).call(handle, FusedUnitPlan::EVENTS)[0][0] != 0
    }

    /// The scenarios of a domain: the inputs quiet with `registers` unchanged, then each input rising and falling, then
    /// each of the first register slots moved alone, then the initial write.
    pub fn scenarios(library: &UnitLibrary, domain: &FusedDomainPlan) -> Vec<Scenario> {
        let ir = library.ir();
        let before = Scenario::registers(ir, domain, 1);
        let quiet = Scenario { before: before.clone(), after: before.clone(), changed: false, inputs: Scenario::quiet_inputs(library, domain, 7) };
        let mut scenarios = vec![quiet.clone()];
        for (i, input) in domain.boundary.inputs.iter().enumerate() {
            if let BoundarySource::Net(net) = input.source
                && SampleBytes::type_of(ir, &net) == ValueType::Bool
            {
                for (from, to) in [(0u8, 1u8), (1, 0)] {
                    let mut inputs = quiet.inputs.clone();
                    inputs[i] = (vec![to], vec![from], true);
                    scenarios.push(Scenario { inputs, ..quiet.clone() });
                }
            }
        }
        let slots = domain.state.registers.len();
        for k in (0..slots).filter(|k| *k < 6 || *k + 2 > slots) {
            let after = Scenario::moved(ir, domain, &before, k, 99 + k as u64);
            scenarios.push(Scenario { after, changed: true, ..quiet.clone() });
        }
        let initial = domain.state.initial_registers();
        scenarios.push(Scenario { before: initial.clone(), after: initial, changed: true, ..quiet });
        scenarios
    }
}

/// The source of the designs only these tests run.
pub struct UnitSources;

impl UnitSources {
    /// The free-running clock, its delay an expression of its param: never fused.
    const CLOCK: &'static str = "module Osc(out clk: Bit = false) {\n    f: f64 = 100M where f > 0.0;\n}\n\
digital for Osc {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\n\n";

    /// A chain of three definitions after a counter, the last one read by an instance left out (a delayed commit), so
    /// its net is a boundary output a definition drives.
    pub fn chain() -> FusedDesign {
        let source = format!(
            "{}module Src(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for Src {{\n    on clk.rise() {{\n        q <- q + 1;\n    }}\n}}\n\n\
             module Mix(in a: Bit<u32>, out y: Bit<u32>) {{\n    y = (a ^ (a >> 3)) + 7;\n}}\n\n\
             module Late(in a: Bit<u32>, out y: Bit<u32> = 0) {{}}\ndigital for Late {{\n    on a.changed() {{\n        y <- a after 1n;\n    }}\n}}\n\n\
             module Top() {{\n    signal clk: Bit;\n    signal c0: Bit<u32>;\n    signal c1: Bit<u32>;\n    signal c2: Bit<u32>;\n    signal c3: Bit<u32>;\n    signal y: Bit<u32>;\n\
             \x20   let osc = Osc(clk);\n    let src = Src(clk, c0);\n    let m1 = Mix(c0, c1);\n    let m2 = Mix(c1, c2);\n    let m3 = Mix(c2, c3);\n    let late = Late(c3, y);\n}}\n",
            UnitSources::CLOCK
        );
        FusedDesign::of("chain", &source, "Top")
    }

    /// Two domains on two clocks, each a counter whose count another counter watches: the first count has an initial
    /// value, the second none (an integer starts at its default, with no write at the start).
    pub fn watched() -> FusedDesign {
        let source = format!(
            "{}module T(in clk: Bit, out q: Bit<u32> = 0) {{}}\ndigital for T {{\n    on clk.rise() {{\n        q <- q + 1;\n    }}\n}}\n\n\
             module U(in clk: Bit, out q: Bit<Option<u32>>) {{}}\ndigital for U {{\n    on clk.rise() {{\n        q <- Some(7);\n    }}\n}}\n\n\
             module V(in d: Bit<Option<u32>>, out n: Bit<u32> = 0) {{}}\ndigital for V {{\n    on d.changed() {{\n        n <- n + 1;\n    }}\n}}\n\n\
             module W(in d: Bit<u32>, out n: Bit<u32> = 0) {{}}\ndigital for W {{\n    on d.changed() {{\n        n <- n + 1;\n    }}\n}}\n\n\
             module Top() {{\n    signal k1: Bit;\n    signal k2: Bit;\n    signal a: Bit<u32>;\n    signal b: Bit<Option<u32>>;\n    signal na: Bit<u32>;\n    signal nb: Bit<u32>;\n\
             \x20   let o1 = Osc(k1);\n    let o2 = Osc(k2) {{ f: 10M }};\n    let ta = T(k1, a);\n    let wa = W(a, na);\n    let ub = U(k2, b);\n    let wb = V(b, nb);\n}}\n",
            UnitSources::CLOCK
        );
        FusedDesign::of("watched", &source, "Top")
    }
}

#[test]
fn evaluate_gives_each_internal_net_the_value_the_members_give() {
    UnitLibrary::with("chain", UnitSources::chain, |library| {
        let domain = library.domain(0);
        assert_eq!(domain.boundary.outputs.iter().map(|o| (o.name.as_str(), o.writer)).collect::<Vec<_>>(), [("Top.c3", SlotWriter::Definition)], "`c3` is read outside: an output a definition drives");
        let unit = library.unit(0);
        for seed in [1, 2, 3] {
            let registers = Scenario::registers(library.ir(), domain, seed);
            let scenario = Scenario { before: registers.clone(), after: registers, changed: false, inputs: Scenario::quiet_inputs(library, domain, seed) };
            let writes = scenario.cells(domain, None).call(&unit, FusedUnitPlan::EVALUATE);
            let snapshot = scenario.defined_snapshot(library, domain);
            for slot in &domain.state.derived {
                let held = &writes[0][slot.offset as usize..(slot.offset + slot.length) as usize];
                assert_eq!(held, snapshot.value[&slot.net].as_slice(), "seed {seed}: `{}` in `derived`", slot.name);
            }
            assert_eq!(writes[1], snapshot.value[&domain.boundary.outputs[0].net], "seed {seed}: the output `Top.c3`");
            let c0 = u32::from_le_bytes(snapshot.value[&domain.state.registers[0].net][..4].try_into().expect("four bytes"));
            let mix = |a: u32| (a ^ (a >> 3)).wrapping_add(7);
            assert_eq!(writes[1][..4], mix(mix(mix(c0))).to_le_bytes(), "seed {seed}: three steps of `Mix` from `c0`");
        }
    });
}

#[test]
fn a_definition_kernel_computes_what_its_function_computes() {
    for name in ["fsm", "dpwm", "pipeline100", "chain100"] {
        UnitLibrary::bench(name, |library| {
            for (k, domain) in library.design.fusion.domains.iter().enumerate() {
                let unit = library.unit(k);
                for scenario in UnitRun::scenarios(library, domain) {
                    let writes = scenario.cells(domain, None).call(&unit, FusedUnitPlan::EVALUATE);
                    let snapshot = scenario.defined_snapshot(library, domain);
                    for slot in &domain.state.derived {
                        let held = &writes[0][slot.offset as usize..(slot.offset + slot.length) as usize];
                        assert_eq!(held, snapshot.value[&slot.net].as_slice(), "{name}: `{}`", slot.name);
                    }
                }
            }
        });
    }
}

#[test]
fn an_event_kernel_fires_when_its_function_fires() {
    // the unit's `trigger` is the or of its members' event heads: each scenario moves one input or one slot, so a head
    // that fires alone is seen
    for name in ["counter64", "fsm", "dpwm", "pipeline100_require", "flops100", "pipeline100", "chain100"] {
        UnitLibrary::bench(name, |library| {
            for (k, domain) in library.design.fusion.domains.iter().enumerate() {
                let unit = library.unit(k);
                let mut seen = (false, false);
                for (i, scenario) in UnitRun::scenarios(library, domain).iter().enumerate() {
                    let members = scenario.defined_snapshot(library, domain).fires(library, domain);
                    assert_eq!(UnitRun::fires(&unit, domain, scenario), members, "{name}: scenario {i}");
                    seen = (seen.0 || members, seen.1 || !members);
                }
                assert_eq!(seen, (true, true), "{name}: the scenarios fire and keep quiet");
            }
        });
    }
}

#[test]
fn the_initial_write_marks_every_slot_that_has_an_initial_value() {
    // every carrier of a source has a value from (0, 0) (E0187, §3.3.4): an integer's and an `Option`'s alike, so every
    // register slot of a source has one, and the start marks each, as the engine's host write at (0, 0) does
    UnitLibrary::with("watched", UnitSources::watched, |library| {
        let names: Vec<Vec<&str>> = library.design.fusion.domains.iter().map(|d| d.state.registers.iter().map(|s| s.name.as_str()).collect()).collect();
        assert_eq!(names, [vec!["Top.a", "Top.na"], vec!["Top.b", "Top.nb"]]);
        for (k, watched) in ["Top.a", "Top.b"].iter().enumerate() {
            let domain = library.domain(k);
            let unit = library.unit(k);
            assert!(domain.state.registers.iter().all(|slot| slot.initial.is_some()), "`{watched}`: every slot has an initial value");
            let registers = domain.state.initial_registers();
            let quiet = Scenario::quiet_inputs(library, domain, 3);
            let start = Scenario { before: registers.clone(), after: registers.clone(), changed: true, inputs: quiet.clone() };
            assert!(UnitRun::fires(&unit, domain, &start), "the initial write: `{watched}` changed, whatever it holds");
            let still = Scenario { changed: false, ..start.clone() };
            assert!(!UnitRun::fires(&unit, domain, &still), "no write: nothing changed");
            let later = Scenario { before: registers.clone(), after: Scenario::moved(library.ir(), domain, &registers, 1, 5), changed: true, inputs: quiet };
            assert!(!UnitRun::fires(&unit, domain, &later), "a later write that moves only the count: `{watched}` did not change");
        }
        // the `changed` bytes are the rows of the units' `CHANGES` sections in the table file, `initial` their last word
        let printed = library.design.transpiler.printed().unwrap_or_else(|e| panic!("{e}"));
        let file = LibraryTables::open(&printed.tables).unwrap_or_else(|fault| panic!("{}", fault.message));
        let mut changes: Vec<Vec<u32>> = Vec::new();
        for section in file.sections().into_iter().filter(|section| section.owner() >= TableSection::UNIT && section.kind() == TableSection::CHANGES) {
            changes.extend(file.rows(section).unwrap_or_else(|fault| panic!("{}", fault.message)).rows().map(<[u32]>::to_vec));
        }
        assert_eq!(changes.len(), 2, "one `changed` byte per watched count");
        assert!(changes.iter().all(|row| row[5] == 1), "{changes:?}");
    });
}

#[test]
fn a_slot_changed_is_a_slot_whose_bytes_moved_in_this_microstep() {
    UnitLibrary::with("watched", UnitSources::watched, |library| {
        let domain = library.domain(0);
        let unit = library.unit(0);
        let (a, na) = (&domain.state.registers[0], &domain.state.registers[1]);
        let with = |a_value: u32, count: u32| {
            let mut bytes = domain.state.initial_registers();
            bytes[a.offset as usize..a.offset as usize + 4].copy_from_slice(&a_value.to_le_bytes());
            bytes[na.offset as usize..na.offset as usize + 4].copy_from_slice(&count.to_le_bytes());
            bytes
        };
        let inputs = Scenario::quiet_inputs(library, domain, 3);
        let moved = Scenario { before: with(0, 5), after: with(1, 5), changed: true, inputs: inputs.clone() };
        assert!(UnitRun::fires(&unit, domain, &moved), "`a` moved: `wa` fires");
        let other = Scenario { before: with(1, 5), after: with(1, 6), changed: true, inputs: inputs.clone() };
        assert!(!UnitRun::fires(&unit, domain, &other), "the pin changed, `a` did not move: `wa` keeps quiet");
        let unchanged = Scenario { before: with(0, 5), after: with(1, 5), changed: false, inputs };
        assert!(!UnitRun::fires(&unit, domain, &unchanged), "the pin did not change in this microstep: no slot did");
    });
}

#[test]
fn the_tables_of_a_thousand_members_are_one_run() {
    let design = FusedDesign::bench("flops1000");
    let printed = design.transpiler.printed().unwrap_or_else(|e| panic!("{e}"));
    let source = printed.source;
    let at = source.find("pub mod fused0_ {").expect("the unit's module");
    let unit = &source[at..];
    // the event-head runs of unit 0 are the sections of kind `run(EVENTS, k)` it owns, in run order
    let file = LibraryTables::open(&printed.tables).unwrap_or_else(|fault| panic!("{}", fault.message));
    let tables: Vec<usize> = file
        .sections()
        .into_iter()
        .filter(|section| section.owner() == TableSection::unit_owner(0) && section.kind() >> 24 == TableSection::EVENTS)
        .map(|section| file.rows(section).unwrap_or_else(|fault| panic!("{}", fault.message)).count())
        .collect();
    assert_eq!(tables, [1, 1000], "the counter's head, then one table of the thousand flops' heads");
    let kernels = unit.lines().filter(|line| line.trim_start().starts_with("fn ") && line.contains("work_: &mut [u8], row_: &[u32]")).count();
    assert_eq!(kernels, 2, "one kernel per body: the counter's head and the flop's");
}
