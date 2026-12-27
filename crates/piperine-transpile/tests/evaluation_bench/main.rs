//! The time of one evaluation of a generated device, frame traffic included: the `terms` function and each `limit`
//! function of the `Mos2` of the inverter twin, of the `Hisim2` of a transient twin and of the `Vbic` of the differential pair twin, bound through
//! `DeviceHandle` and run on reads recorded from those transients (`*.records`, one line a call, `position:bytes` for each cell read; a cell not read is 0). The records are those of the reads
//! of the functions as printed today: when a device's reads change, they are recorded again from a transient of the twin.
//! It prints `GATE` lines and judges nothing but that the records fit the functions; it is run by hand, alone on the
//! machine (`cargo test -p piperine-transpile --test evaluation_bench -- --nocapture`).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::view::ShapeView;
use piperine_parity::project::ParityProject;
use piperine_plan::Modules;
use piperine_transpile::Transpiler;

/// The cells one recorded call read, by their positions among the reads of the function.
struct Record(BTreeMap<usize, Vec<u8>>);

impl Record {
    /// The records of `text`.
    fn all(text: &str) -> Vec<Record> {
        let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex");
        let read = |field: &str| {
            let (position, bytes) = field.split_once(':').expect("position:bytes");
            (position.parse().expect("a position"), bytes.as_bytes().chunks(2).map(byte).collect())
        };
        text.lines().map(|line| Record(line.split_whitespace().map(read).collect())).collect()
    }

    /// Whether every cell recorded has the length `lengths` gives its position.
    fn fits(&self, lengths: &[usize]) -> bool {
        self.0.iter().all(|(at, bytes)| lengths.get(*at) == Some(&bytes.len()))
    }

    /// The cell at `position`, `length` bytes long: what was recorded there, or zeros for a cell the function did not read.
    fn cell(&self, position: Option<usize>, length: usize) -> Vec<u8> {
        position.and_then(|at| self.0.get(&at)).filter(|bytes| bytes.len() == length).cloned().unwrap_or_else(|| vec![0; length])
    }
}

/// One function of a device with the reads it is timed on and the cells it writes.
struct Timed {
    function: u32,
    name: String,
    calls: Vec<Vec<Vec<u8>>>,
    writes: Vec<usize>,
    partials: usize,
}

impl Timed {
    /// The batches timed; the least is reported.
    const ROUNDS: usize = 9;
    /// The most calls of one batch.
    const CALLS: usize = 4_000;
    /// The time a batch of a slow function is cut to, in seconds.
    const BATCH_SECONDS: f64 = 0.1;

    /// The nanoseconds of one call, the least of the batches, asking every partial or none.
    fn nanoseconds(&self, handle: &DeviceHandle, asked: bool) -> f64 {
        let mut cells: Vec<Vec<u8>> = self.writes.iter().map(|len| vec![0u8; *len]).collect();
        let wanted = vec![u8::from(asked); self.partials];
        let mut partials = vec![0.0; self.partials];
        let calls: Vec<Vec<&[u8]>> = self.calls.iter().map(|call| call.iter().map(Vec::as_slice).collect()).collect();
        let mut least = f64::INFINITY;
        let count = {
            let mut writes: Vec<&mut [u8]> = cells.iter_mut().map(Vec::as_mut_slice).collect();
            let started = Instant::now();
            handle.evaluate(self.function, &calls[0], &mut writes, &wanted, &mut partials).unwrap_or_else(|error| panic!("{}: {error}", self.name));
            ((Self::BATCH_SECONDS / started.elapsed().as_secs_f64()) as usize).clamp(20, Self::CALLS)
        };
        for _ in 0..Self::ROUNDS {
            let mut writes: Vec<&mut [u8]> = cells.iter_mut().map(Vec::as_mut_slice).collect();
            let started = Instant::now();
            for at in 0..count {
                handle.evaluate(self.function, &calls[at % calls.len()], &mut writes, &wanted, &mut partials).unwrap_or_else(|error| panic!("{}: {error}", self.name));
            }
            least = least.min(started.elapsed().as_secs_f64() * 1e9 / count as f64);
        }
        least
    }
}

/// A device of a twin and the records of its `terms` function.
struct Device {
    name: &'static str,
    twin: &'static str,
    top: &'static str,
    records: &'static str,
}

impl Device {
    /// Compiles the twin, takes the first body whose `terms` reads what was recorded, and prints the time of its functions.
    fn measure(&self) {
        // the written partials, then the dual numbers beside them
        for dual in [false, true] {
            self.measure_path(dual);
        }
    }

    /// [`Self::measure`] for one of the two printings.
    fn measure_path(&self, dual: bool) {
        let path_name = if dual { "dual" } else { "written" };
        let records = Record::all(self.records);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-parity/tests/spice").join(self.twin);
        let ir = Arc::new(ParityProject::new(&path).elaborate(self.top).unwrap_or_else(|rejection| panic!("{rejection}")));
        let transpiler = Transpiler::new(ir.clone()).expect("transpiles");
        let transpiler = if dual { transpiler.with_dual_partials() } else { transpiler };
        let compiled = transpiler.compile(&piperine_parity::compile_cache::CompileCache::shared().settings()).unwrap_or_else(|error| panic!("{error}"));
        let handle = ir
            .bodies()
            .filter_map(|body| Modules::module(&compiled, body.id()))
            .filter_map(|module| DeviceHandle::create(module, &[]).ok())
            .find(|handle| Self::reads_of(handle, "terms").is_some_and(|reads| records.iter().all(|record| record.fits(&reads))))
            .unwrap_or_else(|| panic!("{}: no body whose `terms` reads cells of the recorded lengths: record them again", self.name));
        let shape = handle.shape();
        let view = ShapeView::of(shape).expect("a readable shape");
        let frames = FrameLengths::of(&view);
        let terms = shape.functions.iter().position(|f| f.name.as_str() == "terms").expect("a terms function");
        for (k, function) in (0..shape.functions.len()).filter_map(|k| Some((k, shape.functions.get(k)?))) {
            let name = function.name.as_str().to_string();
            if name != "terms" && !name.starts_with("limit") {
                continue;
            }
            let read_lengths = frames.read_lengths_of(FunctionIndex::at(k as u32)).expect("read lengths");
            // a read `terms` also makes takes what was recorded for it; any other is 0
            let terms_reads = &shape.functions.get(terms).expect("terms").reads;
            let from: Vec<Option<usize>> = function.reads.iter().map(|read| terms_reads.iter().position(|of| of.aspect == read.aspect && of.index == read.index)).collect();
            let calls = records.iter().map(|record| from.iter().zip(read_lengths).map(|(at, length)| record.cell(*at, *length)).collect()).collect();
            let timed = Timed { function: k as u32, name, calls, writes: frames.write_lengths_of(FunctionIndex::at(k as u32)).expect("write lengths").to_vec(), partials: function.partials.len() };
            println!("GATE {} {path_name} {} {:.0} ns, {:.0} ns values alone, {} reads, {} writes, {} partials", self.name, timed.name, timed.nanoseconds(&handle, true), timed.nanoseconds(&handle, false), read_lengths.len(), timed.writes.len(), timed.partials);
        }
    }

    /// The byte length of each read of function `name` of `handle`.
    fn reads_of(handle: &DeviceHandle, name: &str) -> Option<Vec<usize>> {
        let shape = handle.shape();
        let k = shape.functions.iter().position(|f| f.name.as_str() == name)?;
        let view = ShapeView::of(shape).ok()?;
        FrameLengths::of(&view).read_lengths_of(FunctionIndex::at(k as u32)).map(<[usize]>::to_vec)
    }
}

#[test]
fn the_time_of_one_evaluation() {
    Device { name: "mos2", twin: "mosfet/mos2/inverter.msl", top: "Inverter", records: include_str!("mos2.records") }.measure();
    Device { name: "hisim2", twin: "hisim/hisim2/nmos_transient_quasi_static.msl", top: "NmosTransientQuasiStatic", records: include_str!("hisim2.records") }.measure();
    Device { name: "vbic", twin: "bipolar/vbic/deck_diffamp_tran.msl", top: "DeckDiffampTran", records: include_str!("vbic.records") }.measure();
}
