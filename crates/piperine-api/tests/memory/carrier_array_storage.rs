//! An array of carriers costs what is written (part II §5.1.8): `signal mem: [Bit<u8>; 1 << 32]`
//! with a thousand distinct elements committed holds the same peak live heap as `1 << 16` elements, measured by a counting
//! allocator around `Session::run`, and a positive control shows the meter sees the thousand written elements.
#![cfg(unix)]

use std::path::Path;

use piperine_api::{RequestOverrides, Project, Session, TableCell};
use piperine_transpile::Settings;
use piperine_parity::sinks::Ignore;

use crate::HEAP;

/// One design of an array of `length` carriers that commits `writes` distinct elements, one per rising edge.
struct Store {
    length: u64,
    writes: u32,
}

impl Store {
    /// The MSL source: a 1 GHz oscillator, a counter and the memory written at element `n * 61 % 65536` for `n < writes`.
    fn source(&self) -> String {
        format!(
            "pub module Osc(out clk: Bit = false) {{ f: f64 = 200M where f > 0.0; }}\n\
             digital for Osc {{ on clk.changed() {{ clk <- !clk after 0.5 / f; }} }}\n\
             module Memory(in clk: Bit) {{\n    signal n: Bit<u16> = 0;\n    signal mem: [Bit<u8>; {length}] = [0; {length}];\n}}\n\
             digital for Memory {{ on clk.rise() {{ n <- n + 1; if n < {writes} {{ mem[(n as u32) * 61 % 65536] <- 1; }} }} }}\n\
             module Bench() {{ signal clk: Bit; let osc = Osc(clk) {{ f: 1G }}; let memory = Memory(clk); }}\n",
            length = self.length,
            writes = self.writes
        )
    }

    /// The peak live heap of the transient of this design, 1.1 us long.
    fn peak(&self, directory: &Path, cache: &Path) -> usize {
        let mut session = self.session(directory, cache, Vec::new());
        let base = HEAP.begin();
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        HEAP.peak_since(base)
    }

    /// The peak live heap of reading `memory.mem[61]` before the run and printing it over the transient, with the value read
    /// first and the one of the last row.
    fn element_peak(&self, directory: &Path, cache: &Path) -> (usize, TableCell, TableCell) {
        let element = "Bench.memory.mem[61]";
        let mut session = self.session(directory, cache, vec![element.to_string()]);
        let base = HEAP.begin();
        let before = session.read(element).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        let peak = HEAP.peak_since(base);
        let last = table.rows.last().expect("a row")[1].clone();
        (peak, before, last)
    }

    /// The session of the transient of this design over the probes `print`, opened and not run.
    fn session(&self, directory: &Path, cache: &Path, print: Vec<String>) -> Session {
        let file = directory.join("store.msl");
        std::fs::write(&file, self.source()).expect("write the model");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Bench".into()), stop: Some(1.1e-6), print_step: Some(1e-7), max_step: Some(1e-9), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &Settings::new(None, cache.to_path_buf())).unwrap_or_else(|f| panic!("{f}"))
    }
}

#[test]
fn printing_one_element_reads_that_element_and_not_the_array() {
    let _turn = HEAP.alone();
    // §5.1.8: element 61 is written 1 by the second rising edge. Read at every step, the whole array of `1 << 22` bytes would
    // be built beside the run: 4 MiB over the `1 << 16` one (64 KiB). One element costs the same in both, within 256 KiB
    let (directory, cache) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
    let (long, before, last) = Store { length: 1 << 22, writes: 1000 }.element_peak(directory.path(), cache.path());
    let (short, ..) = Store { length: 1 << 16, writes: 1000 }.element_peak(directory.path(), cache.path());
    assert_eq!((before, last), (TableCell::Integer(0), TableCell::Integer(1)), "the initial value, then what the edge wrote");
    assert!(long.abs_diff(short) <= 256 * 1024, "peaks {long} and {short} differ by {} B", long.abs_diff(short));
}

#[test]
fn peak_heap_does_not_depend_on_the_declared_length() {
    let _turn = HEAP.alone();
    // CV-27 AC 1: the peak of `1 << 32` elements and of `1 << 16`, a thousand distinct elements written in each, differ by
    // at most 256 KiB (a million-fold longer array that allocated per element would differ by gigabytes)
    let (directory, cache) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
    let huge = Store { length: 1 << 32, writes: 1000 }.peak(directory.path(), cache.path());
    let small = Store { length: 1 << 16, writes: 1000 }.peak(directory.path(), cache.path());
    eprintln!("peak live heap: 1<<32 {huge} B, 1<<16 {small} B, difference {} B", huge.abs_diff(small));
    assert!(huge.abs_diff(small) <= 256 * 1024, "peaks {huge} and {small} differ by {} B", huge.abs_diff(small));
    // the positive control: with nothing written the same array holds less, so the meter sees the thousand elements (at least 64 B each)
    let idle = Store { length: 1 << 32, writes: 0 }.peak(directory.path(), cache.path());
    assert!(huge > idle + 64 * 1000, "a thousand written elements raise the peak by at least 64 B each: {huge} B written, {idle} B idle");
}
