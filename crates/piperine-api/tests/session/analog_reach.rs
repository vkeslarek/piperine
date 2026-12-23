//! A parent reads a child's `analog` `let` at the host's path, `inst.analog.name` (§8.2.8, §21 rule 5): the value is the child's
//! at the iterate of the solve, with its derivatives, so a current drawn through it converges and linearizes as if the child had
//! drawn it. `Load` computes `twice` from `v(a)` through a `let` assigned under an `if`; every number here has a closed form.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, RunSpec, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;
use piperine_plan::FusionChoice;

/// The source `Vsource`, with its AC stimulus, and `R`, a 1 kOhm resistor.
const PARTS: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Vsource { v(p, n) +> dc + ac_stim(1.0); }\n\
pub module R(p: Electrical, n: Electrical) { r: f64 = 1k; }\n\
analog for R { i(p, n) +> v(p, n) / r; }\n";

/// `Load`: `q` is `1m·v` up to 1 V and `1m·v²` above it, `twice` is `2q`. It draws no current of its own.
const LOAD: &str = "pub module Load(a: Electrical) {}\n\
analog for Load {\n    let x = v(a);\n    let q = 1.0e-3 * x;\n    if x > 1.0 { q = 1.0e-3 * x * x; }\n    let twice = 2.0 * q;\n}\n";

/// `Top` holds `n` at `dc` volts and feeds the node `s` through 1 kOhm; `s` is loaded by what `body` places and `block` draws.
struct Bench {
    text: String,
}

impl Bench {
    /// The bench over the items `items` with `body` added to `Top` and `block` as its `analog` block.
    fn new(items: &str, body: &str, block: &str) -> Bench {
        let text = format!(
            "{PARTS}{items}module Top() {{\n    signal n: Electrical;\n    signal s: Electrical;\n    let v1 = Vsource(n, gnd) {{ dc: 10.0 }};\n    let r1 = R(n, s);\n{body}}}\nanalog for Top {{\n{block}}}\n"
        );
        Bench { text }
    }

    /// `Load` on `s`, `block` as `Top`'s `analog` block.
    fn loaded(block: &str) -> Bench {
        Bench::new(LOAD, "    let load = Load(s);\n", block)
    }

    /// The table of a run of `overrides`, its spec changed by `options`.
    fn run(&self, overrides: RequestOverrides, options: impl FnOnce(&mut RunSpec)) -> Result<Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, &self.text).expect("write");
        let project = ApiProject::file(&file)?;
        let mut spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides })?;
        options(&mut spec);
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(Rc::new(RefCell::new(Ignore)))
    }

    /// The table of `analysis` printing `print`.
    fn table(&self, overrides: RequestOverrides, print: &[&str]) -> Table {
        let overrides = RequestOverrides { print: print.iter().map(|name| (*name).to_string()).collect(), ..overrides };
        self.run(overrides, |_| {}).unwrap_or_else(|f| panic!("{f}\n{}", self.text))
    }

    /// The operating point of the signals `print`, each the value of its row.
    fn operating_point(&self, print: &[&str]) -> Vec<f64> {
        let table = self.table(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }, print);
        table.rows.iter().map(|row| Bench::real(&row[1])).collect()
    }

    /// Why the design is refused.
    fn refusal(&self) -> String {
        match self.run(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }, |_| {}) {
            Ok(table) => panic!("accepted: {table:?}\n{}", self.text),
            Err(failure) => failure.to_string(),
        }
    }

    /// The real of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("not a real: {other:?}"),
        }
    }

    /// The column `name` of `table`.
    fn column(table: &Table, name: &str) -> Vec<f64> {
        let at = table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", table.columns));
        table.rows.iter().map(|row| Bench::real(&row[at])).collect()
    }

    /// `actual` is `expected` within the bound of an operating-point voltage.
    fn assert_close(case: &str, expected: f64, actual: f64) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(case, "value", Coordinate::OperatingPoint), expected, actual);
    }
}

#[test]
fn sm29_ac1_parent_reads_a_child_analog_let_at_the_iterate() {
    // `Top` draws `twice` from `s`: `(10 - s)/1k = 2m·s²`, so `s = 2`, `twice = 8m`; the host reads the same value in the child
    let bench = Bench::loaded("    i(s, gnd) +> load.analog.twice;\n");
    let values = bench.operating_point(&["s", "Top.load.analog.twice"]);
    Bench::assert_close("op s", 2.0, values[0]);
    Bench::assert_close("op twice", 8.0e-3, values[1]);

    // the derivative: `d twice/ds = 4m·s = 8 mS` at `s = 2`, so `s` follows `n` by `1m / (1m + 8m)`; with no partial it follows by 1
    let ac = RequestOverrides { analysis: Some("ac".into()), from: Some(1.0), to: Some(10.0), points: Some(2), ..RequestOverrides::default() };
    let table = bench.table(ac, &["s"]);
    for magnitude in Bench::column(&table, "mag(Top.s)") {
        Bench::assert_close("ac mag", 1.0 / 9.0, magnitude);
    }

    // a sweep crosses the arm of the `if`: below 1 V `twice = 2m·s`, so `s = V/3`; above it the root is `(-1 + sqrt(1 + 8V))/4`
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("v1.dc".into()), from: Some(1.5), to: Some(10.0), step: Some(8.5), ..RequestOverrides::default() };
    let table = bench.table(sweep, &["s"]);
    let found = Bench::column(&table, "Top.s");
    assert_eq!(found.len(), 2, "{table:?}");
    Bench::assert_close("dc low", 0.5, found[0]);
    Bench::assert_close("dc high", 2.0, found[1]);

    // a `let` that holds a `ddt` of the child's state: the parent's current is that of a 1 uF capacitor, read through the local
    // that holds the `let` (`held`) and through a `ddt` of the parent over the charge (`charged`); `plain` is the capacitor
    let items = "pub module Charge(a: Electrical) {}\nanalog for Charge {\n    let q = 1.0e-6 * v(a);\n    let d = ddt(q);\n}\n\
        pub module Ramp(p: Electrical, n: Electrical) {}\nanalog for Ramp { v(p, n) +> 1.0e3 * now(); }\n";
    let body = "    signal u: Electrical;\n    signal held: Electrical;\n    signal charged: Electrical;\n    signal plain: Electrical;\n\
        \x20   let ramp = Ramp(u, gnd);\n    let ra = R(u, held);\n    let rb = R(u, charged);\n    let rc = R(u, plain);\n\
        \x20   let one = Charge(held);\n    let two = Charge(charged);\n";
    let block = "    i(held, gnd) +> one.analog.d;\n    i(charged, gnd) +> ddt(two.analog.q);\n    i(plain, gnd) +> ddt(1.0e-6 * v(plain));\n";
    let transient = RequestOverrides { analysis: Some("transient".into()), stop: Some(1.0e-3), ..RequestOverrides::default() };
    let table = Bench::new(items, body, block).table(transient, &["held", "charged", "plain"]);
    let plain = Bench::column(&table, "Top.plain");
    assert!(plain.last().is_some_and(|last| *last > 0.1), "the capacitor charges: {plain:?}");
    for name in ["Top.held", "Top.charged"] {
        for (found, wanted) in Bench::column(&table, name).iter().zip(&plain) {
            Bench::assert_close(name, *wanted, *found);
        }
    }
}

#[test]
fn sm29_ac2_a_read_under_a_generation_if_follows_its_arm() {
    let body = "    if USE { let load = Load(s); }\n";
    let guarded = "    if USE { i(s, gnd) +> load.analog.twice; }\n";
    let items = |used: bool| format!("const USE: bool = {used};\n{LOAD}");
    // elaborated: the load draws, `s = 2`
    let values = Bench::new(&items(true), body, guarded).operating_point(&["s"]);
    Bench::assert_close("arm taken", 2.0, values[0]);
    // not elaborated, not read: nothing loads `s`
    let values = Bench::new(&items(false), body, guarded).operating_point(&["s"]);
    Bench::assert_close("arm not taken", 10.0, values[0]);
    // read where the placement does not exist: the error of a missing item
    let refusal = Bench::new(&items(false), body, "    i(s, gnd) +> load.analog.twice;\n").refusal();
    assert!(refusal.contains("`load`"), "{refusal}");
}

#[test]
fn sm29_ac3_a_hoisted_or_fused_child_reads_the_same() {
    // a child with a value input, hoisted: `g = 100u·k·v(a)` with `k = v(n) = 10` is `1m·s`, so `s = 5`; and `ds/dn` is
    // `(1m - 500u) / (1m + 1m) = 1/4`, the partial through the value input included
    let items = "pub module Scaled(a: Electrical, k: f64) {}\nanalog for Scaled { let g = 1.0e-4 * k * v(a); }\n";
    let bench = Bench::new(items, "    let load = Scaled(s, v(n));\n", "    i(s, gnd) +> load.analog.g;\n");
    let values = bench.operating_point(&["s"]);
    Bench::assert_close("value input", 5.0, values[0]);
    let ac = RequestOverrides { analysis: Some("ac".into()), from: Some(1.0), to: Some(10.0), points: Some(2), ..RequestOverrides::default() };
    for magnitude in Bench::column(&bench.table(ac, &["s"]), "mag(Top.s)") {
        Bench::assert_close("value input ac", 0.25, magnitude);
    }

    // a child with a digital block, run fused (the default) and as separate units
    let items = "module Osc(out clk: Bit = false) { f: f64 = 100M where f > 0.0; }\ndigital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
        module Src(in clk: Bit, out q: Bit<u32> = 0, a: Electrical) {}\ndigital for Src { on clk.rise() { q <- q + 1; } }\nanalog for Src { let g = 1.0e-3 * v(a); }\n\
        module Mix(in a: Bit<u32>, out y: Bit<u32>) { y = (a ^ (a >> 3)) + 7; }\n";
    let body = "    signal clk: Bit;\n    signal count: Bit<u32>;\n    signal mixed: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, count, s);\n    let mix = Mix(count, mixed);\n";
    let bench = Bench::new(items, body, "    i(s, gnd) +> src.analog.g;\n");
    let transient = || RequestOverrides { analysis: Some("transient".into()), stop: Some(1.0e-7), max_step: Some(1.0e-8), print: vec!["s".into()], ..RequestOverrides::default() };
    let fused = bench.run(transient(), |_| {}).unwrap_or_else(|f| panic!("{f}"));
    let members = bench.run(transient(), |spec| spec.options.fusion = Some(FusionChoice::Members)).unwrap_or_else(|f| panic!("{f}"));
    let found = Bench::column(&fused, "Top.s");
    assert_eq!(found, Bench::column(&members, "Top.s"));
    for value in found {
        Bench::assert_close("mixed child", 5.0, value);
    }
}

#[test]
fn sm29_ac4_host_and_parent_name_one_path() {
    // the parent holds the read in a `let` of its own: the host reads the two names at the same value
    let bench = Bench::loaded("    let drawn = load.analog.twice;\n    i(s, gnd) +> drawn;\n");
    let values = bench.operating_point(&["Top.drawn", "Top.load.analog.twice"]);
    assert_eq!(values[0], values[1]);
    Bench::assert_close("twice", 8.0e-3, values[0]);

    // no other spelling reads it, and only what the `analog` block binds at its top level is there
    let refusal = Bench::loaded("    i(s, gnd) +> load.twice;\n").refusal();
    assert!(refusal.contains("no item `twice` in module `Load`"), "{refusal}");
    let refusal = Bench::loaded("    i(s, gnd) +> load.analog.nothing;\n").refusal();
    assert!(refusal.contains("no `analog` `let` `nothing`"), "{refusal}");

    // what a reader cannot compute is refused by name: the flow of a branch, a source
    let items = "pub module Sense(a: Electrical) {}\nanalog for Sense {\n    let flowing = 2.0 * i(a, gnd);\n    let driven = 1.0e-3 * ac_stim(1.0);\n}\n";
    let body = "    let load = Sense(s);\n";
    let refusal = Bench::new(items, body, "    i(s, gnd) +> load.analog.flowing;\n").refusal();
    assert!(refusal.contains("`flowing`, whose value reads a branch flow"), "{refusal}");
    let refusal = Bench::new(items, body, "    i(s, gnd) +> load.analog.driven;\n").refusal();
    assert!(refusal.contains("`driven`, whose value places a module, a noise source or an `ac_stim`"), "{refusal}");
}

#[test]
fn sm29_ac5_the_placers_analog_block_reads_a_child_analog_let() {
    // two children of one module, each read at its own node, several names of each: `q = twice/2` and `x = v(a)`
    let body = "    signal t: Electrical;\n    let load = Load(s);\n    let r2 = R(n, t);\n    let other = Load(t);\n";
    let block = "    let both = load.analog.twice - load.analog.q;\n    i(s, gnd) +> both + load.analog.q;\n    i(t, gnd) +> other.analog.twice * 0.5 + 0.0 * other.analog.x;\n";
    let bench = Bench::new(LOAD, body, block);
    // `s` as above; `(10 - t)/1k = 1m·t²`, so `t = (-1 + sqrt(41))/2`
    let values = bench.operating_point(&["s", "t", "Top.both"]);
    Bench::assert_close("s", 2.0, values[0]);
    Bench::assert_close("t", (41.0_f64.sqrt() - 1.0) / 2.0, values[1]);
    Bench::assert_close("both", 4.0e-3, values[2]);
}

#[test]
fn sm29_ac6_a_module_places_a_copy_of_itself_under_a_structural_if() {
    // the outer `Twin` draws the current its copy computes, the copy (`copy: false`) places nothing and draws nothing:
    // `(10 - s)/1k = 1m·s`, so `s = 5`
    let items = "pub module Twin(a: Electrical) {\n    copy: bool = true;\n    if copy { let twin = Twin(a) { copy: false }; }\n}\n\
        analog for Twin {\n    let g = 1.0e-3 * v(a);\n    if copy { i(a, gnd) +> twin.analog.g; }\n}\n";
    let bench = Bench::new(items, "    let load = Twin(s);\n", "");
    let values = bench.operating_point(&["s", "Top.load.analog.g", "Top.load.twin.analog.g"]);
    Bench::assert_close("s", 5.0, values[0]);
    Bench::assert_close("outer", 5.0e-3, values[1]);
    Bench::assert_close("copy", 5.0e-3, values[2]);
}
