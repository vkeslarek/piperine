//! A parent reads a child's `analog` `let` at the host's path, `inst.analog.name` (§8.2.8, §21 rule 5): the value is the child's
//! at the iterate of the solve, with its derivatives, so a current drawn through it converges and linearizes as if the child had
//! drawn it. A value the child alone has, its branch flows and its sources among them, comes from a potential it gives. `Load`
//! computes `twice` from `v(a)` through a `let` assigned under an `if`; every number here has a closed form. A write of a child's
//! param the read took at elaboration is refused, and a run param reaches the read.


use piperine_api::{At, Failure, HostValue, Project, RequestOverrides, RunSpec, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;
use piperine_plan::{FusionChoice, FusionExclusion};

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

    /// The bench with `declaration` as a param of `Top`.
    fn with_param(mut self, declaration: &str) -> Bench {
        self.text = self.text.replace("module Top() {\n", &format!("module Top() {{\n    {declaration}\n"));
        self
    }

    /// `Load` on `s`, `block` as `Top`'s `analog` block.
    fn loaded(block: &str) -> Bench {
        Bench::new(LOAD, "    let load = Load(s);\n", block)
    }

    /// A session of the bench under `overrides`, its spec changed by `options`.
    fn open_with(&self, overrides: RequestOverrides, options: impl FnOnce(&mut RunSpec)) -> Result<Session, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, &self.text).expect("write");
        let project = Project::file(&file)?;
        let mut spec = project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides })?;
        options(&mut spec);
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// A session of the bench under `overrides`.
    fn open(&self, overrides: RequestOverrides) -> Result<Session, Failure> {
        self.open_with(overrides, |_| {})
    }

    /// The table of a run of `overrides`, its spec changed by `options`.
    fn run(&self, overrides: RequestOverrides, options: impl FnOnce(&mut RunSpec)) -> Result<Table, Failure> {
        let mut session = self.open_with(overrides, options)?;
        session.run(&mut Ignore)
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
            Err(failure) => Bench::message(&failure),
        }
    }

    /// What `failure` says: each diagnostic with its code, else its own words.
    fn message(failure: &Failure) -> String {
        match failure {
            Failure::Diagnostics { found, .. } => found.iter().map(|found| format!("{}: {}", found.diagnostic.code, found.diagnostic.message)).collect::<Vec<_>>().join("\n"),
            other => other.to_string(),
        }
    }

    /// `v(s)` of the operating point after the write of `value` to `path`, or why the write is refused.
    fn after_a_write(&self, path: &str, value: f64) -> Result<f64, String> {
        let mut session = self.open(RequestOverrides { analysis: Some("op".into()), print: vec!["s".into()], ..RequestOverrides::default() }).map_err(|f| Bench::message(&f))?;
        session.set(path, HostValue::Real(value), At::Start).map_err(|f| Bench::message(&f))?;
        let table = session.run(&mut Ignore).map_err(|f| Bench::message(&f))?;
        Ok(Bench::real(&table.rows[0][1]))
    }

    /// `v(s)` of the operating point with the run param `path` at `value`, or why the run param is refused.
    fn with_a_run_param(&self, path: &str, value: f64) -> Result<f64, String> {
        let overrides = RequestOverrides { analysis: Some("op".into()), print: vec!["s".into()], params: vec![(path.to_string(), HostValue::Real(value))], ..RequestOverrides::default() };
        let table = self.run(overrides, |_| {}).map_err(|f| Bench::message(&f))?;
        Ok(Bench::real(&table.rows[0][1]))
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
    let items = "pub module Store(a: Electrical) { signal held: Charge; }\nanalog for Store {\n    let q = 1.0e-6 * v(a);\n    charge(held) +> q;\n    let d = ddt(held);\n}\n\
        pub module Ramp(p: Electrical, n: Electrical) {}\nanalog for Ramp { v(p, n) +> 1.0e3 * now(); }\n";
    let body = "    signal u: Electrical;\n    signal held: Electrical;\n    signal charged: Electrical;\n    signal plain: Electrical;\n    signal reached: Charge;\n    signal own: Charge;\n\
        \x20   let ramp = Ramp(u, gnd);\n    let ra = R(u, held);\n    let rb = R(u, charged);\n    let rc = R(u, plain);\n\
        \x20   let one = Store(held);\n    let two = Store(charged);\n";
    let block = "    i(held, gnd) +> one.analog.d;\n    charge(reached) +> two.analog.q;\n    i(charged, gnd) +> ddt(reached);\n    charge(own) +> 1.0e-6 * v(plain);\n    i(plain, gnd) +> ddt(own);\n";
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
    let values = Bench::new(&items(false), body, "").operating_point(&["s"]);
    Bench::assert_close("arm not taken", 10.0, values[0]);
    // under an `analog` `if` of the same `const`, only the arm taken is elaborated (§14 rule 9, P3.7): the read in the other
    // does not exist, and nothing loads `s`
    let values = Bench::new(&items(false), body, guarded).operating_point(&["s"]);
    Bench::assert_close("read in the pruned arm", 10.0, values[0]);
    // read where the placement does not exist: the error of a missing item
    let refusal = Bench::new(&items(false), body, "    i(s, gnd) +> load.analog.twice;\n").refusal();
    assert!(refusal.contains("E0342") && refusal.contains("`load` is declared in an arm"), "{refusal}");
}

#[test]
fn sm29_ac3_a_hoisted_or_fused_child_reads_the_same() {
    // a child with a value input (and so a result), hoisted: `g = 100u·k·v(a)` with `k = v(n) = 10` is `1m·s`, so `s = 5`; and `ds/dn` is
    // `(1m - 500u) / (1m + 1m) = 1/4`, the partial through the value input included
    let items = "pub module Scaled(a: Electrical, k: f64) -> f64 { 0.0 }\nanalog for Scaled { let g = 1.0e-4 * k * v(a); }\n";
    let bench = Bench::new(items, "    let load = Scaled(s, v(n));\n", "    i(s, gnd) +> load.analog.g;\n");
    let values = bench.operating_point(&["s"]);
    Bench::assert_close("value input", 5.0, values[0]);
    let ac = RequestOverrides { analysis: Some("ac".into()), from: Some(1.0), to: Some(10.0), points: Some(2), ..RequestOverrides::default() };
    for magnitude in Bench::column(&bench.table(ac, &["s"]), "mag(Top.s)") {
        Bench::assert_close("value input ac", 0.25, magnitude);
    }

    // a child with a digital block beside a counter and its step, which fuse: run fused (the default) and as separate units
    let items = "module Osc(out clk: Bit = false) { f: f64 = 100M where f > 0.0; }\ndigital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
        module Count(in clk: Bit, out q: Bit<u32> = 0) {}\ndigital for Count { on clk.rise() { q <- q + 1; } }\n\
        module Src(in clk: Bit, out q: Bit<u32> = 0, a: Electrical) {}\ndigital for Src { on clk.rise() { q <- q + 1; } }\nanalog for Src { let g = 1.0e-3 * v(a); }\n\
        module Mix(in a: Bit<u32>, out y: Bit<u32>) { y = (a ^ (a >> 3)) + 7; }\n";
    let body = "    signal clk: Bit;\n    signal count: Bit<u32>;\n    signal tally: Bit<u32>;\n    signal mixed: Bit<u32>;\n    let osc = Osc(clk);\n    let src = Src(clk, count, s);\n    let counter = Count(clk, tally);\n    let mix = Mix(tally, mixed);\n";
    let bench = Bench::new(items, body, "    i(s, gnd) +> src.analog.g;\n");
    let transient = || RequestOverrides { analysis: Some("transient".into()), stop: Some(1.0e-7), max_step: Some(1.0e-8), print: vec!["s".into()], ..RequestOverrides::default() };
    let mut fused = bench.open(transient()).unwrap_or_else(|f| panic!("{f}"));
    let mut members = bench.open_with(transient(), |spec| spec.options.fusion = Some(FusionChoice::Members)).unwrap_or_else(|f| panic!("{f}"));
    // the two runs differ in fusion: one holds a domain of the counter and its step, the child read staying out of it
    let report = &fused.outcome().fusion;
    assert!(report.decision.is_fused(), "{}", report.text());
    assert!(report.plan.domains.iter().any(|domain| domain.members == ["Top.counter", "Top.mix"]), "{}", report.text());
    assert!(report.plan.left.contains(&("Top.src".to_string(), FusionExclusion::AnalogPart)), "{}", report.text());
    assert!(!members.outcome().fusion.decision.is_fused(), "{}", members.outcome().fusion.text());
    let found = Bench::column(&fused.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")), "Top.s");
    assert_eq!(found, Bench::column(&members.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")), "Top.s"));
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

    // a value the child alone computes comes through potentials, and one that is no `f64` has none
    let refusal = Resistive::bench("i(a, gnd) > 1.0e-3", "    i(s, gnd) +> if load.analog.g { 1.0e-3 } else { 0.0 };\n").refusal();
    assert!(refusal.contains("E0460") && refusal.contains("`g`"), "{refusal}");
}

/// `Resistive` draws `1m·v(a)`; its `let` `g` reads what the module alone has.
struct Resistive;

impl Resistive {
    /// The bench of the module with `value` as `g` and `block` as the `analog` block of its reader.
    fn bench(value: &str, block: &str) -> Bench {
        let items = format!("module Half(x: f64) -> f64 {{ 0.5 * x }}\npub module Resistive(a: Electrical) {{}}\nanalog for Resistive {{\n    i(a, gnd) +> 1.0e-3 * v(a);\n    let g = {value};\n}}\n");
        Bench::new(&items, "    let load = Resistive(s);\n", block)
    }

    /// The magnitude of `v(s)` over an `ac` run of `bench`, one for each frequency.
    fn magnitudes(bench: &Bench) -> Vec<f64> {
        let ac = RequestOverrides { analysis: Some("ac".into()), from: Some(1.0), to: Some(10.0), points: Some(2), ..RequestOverrides::default() };
        Bench::column(&bench.table(ac, &["s"]), "mag(Top.s)")
    }
}

#[test]
fn sm29_ac9_a_read_of_a_branch_flow_gives_the_child_flow() {
    // the reader draws twice the child's current beside it: `(10 - s)/1k = 1m·s + 2m·s`, so `s = 2.5`, and `v(n)` reaches it by 1/4
    for value in ["2.0 * i(a, gnd)", "2.0 * a.inflow()"] {
        let bench = Resistive::bench(value, "    i(s, gnd) +> load.analog.g;\n");
        let read = bench.operating_point(&["s", "Top.load.analog.g"]);
        Bench::assert_close(value, 2.5, read[0]);
        Bench::assert_close(value, 5.0e-3, read[1]);
        for magnitude in Resistive::magnitudes(&bench) {
            Bench::assert_close(value, 0.25, magnitude);
        }
    }
    // each `f64` of a value with several
    let bench = Resistive::bench("(i(a, gnd), [v(a), 2.0 * i(a, gnd)])", "    let (one, both) = load.analog.g;\n    i(s, gnd) +> both[1];\n    let seen = both[0] + 1.0e3 * one;\n");
    let read = bench.operating_point(&["s", "Top.seen"]);
    Bench::assert_close("parts", 2.5, read[0]);
    Bench::assert_close("parts", 5.0, read[1]);
    // what no one but the child computes has no derivative in the reader
    let refusal = Resistive::bench("i(a, gnd)", "    let slope = ddx(load.analog.g, v(s));\n    i(s, gnd) +> 0.0 * slope;\n").refusal();
    assert!(refusal.contains("E0459") && refusal.contains("a value of an instance"), "{refusal}");
}

#[test]
fn sm29_ac10_a_value_that_places_a_module_or_a_source_is_read() {
    // the module gives `0.5·s`: `(10 - s)/1k = 1m·s + 0.5m·s`, so `s = 4`
    let placed = Resistive::bench("1.0e-3 * Half(v(a))", "    i(s, gnd) +> load.analog.g;\n");
    Bench::assert_close("a module", 4.0, placed.operating_point(&["s"])[0]);
    // the source is 0 in the operating point: `s = 5`; in `ac` the reader draws 0.5 mA: `1 - s = s + 0.5`
    let driven = Resistive::bench("0.5e-3 * ac_stim(1.0)", "    i(s, gnd) +> load.analog.g;\n");
    Bench::assert_close("a stimulus", 5.0, driven.operating_point(&["s"])[0]);
    for magnitude in Resistive::magnitudes(&driven) {
        Bench::assert_close("a stimulus", 0.25, magnitude);
    }
    // the reader differentiates the value itself, the source 0 in it: `d(s² + ac_stim)/ds = 2s`
    let slope = Resistive::bench("v(a) * v(a) + ac_stim(1.0)", "    let slope = ddx(load.analog.g, v(s));\n    i(s, gnd) +> 0.0 * slope;\n");
    Bench::assert_close("a derivative", 10.0, slope.operating_point(&["Top.slope"])[0]);
}

#[test]
fn sm29_ac11_a_read_where_the_reader_stands_alone_binds_what_it_needs() {
    // `twice` is computed through a `let` an `if` assigns; `s = 2` as ever, so it is 8 mA and its derivative `4m·s`. Read by a body
    // `let`, by a derivative there and by the input of a placement
    let items = format!("{LOAD}module Hold(x: f64) -> f64 {{ 0.0 }}\nanalog for Hold {{ let seen = 2.0 * x; }}\n");
    let body = "    let load = Load(s);\n    let drawn = 1.0e3 * load.analog.twice;\n    let slope = ddx(load.analog.twice, v(s));\n    let hold = Hold(1.0e3 * load.analog.twice);\n";
    let bench = Bench::new(&items, body, "    i(s, gnd) +> load.analog.twice;\n");
    let read = bench.operating_point(&["s", "Top.drawn", "Top.slope", "Top.hold.analog.seen"]);
    for (value, expected) in read.iter().zip([2.0, 8.0, 8.0e-3, 16.0]) {
        Bench::assert_close("alone", expected, *value);
    }
}

#[test]
fn sm29_ac12_a_child_placed_through_a_callable_param_is_read() {
    // the module that places it and the one above read `g = 4m·s`: `s = 2`
    let bank = |block: &str| format!("{GAIN}module Bank<C: Fn(Electrical)>(a: Electrical) {{ cell: C; pub let load = cell(a); }}\nanalog<C> for Bank<C> {{ {block} }}\n");
    let body = "    let bank = Bank::<_>(s) { cell: Gain { k: 4.0e-3 } };\n";
    let bench = Bench::new(&bank("i(a, gnd) +> load.analog.g;"), body, "");
    Bench::assert_close("its placer", 2.0, bench.operating_point(&["s"])[0]);
    let bench = Bench::new(&bank(""), body, "    i(s, gnd) +> bank.load.analog.g;\n");
    Bench::assert_close("the one above", 2.0, bench.operating_point(&["s"])[0]);
    let refusal = Bench::new(&bank(""), body, "    i(s, gnd) +> bank.load.analog.nothing;\n").refusal();
    assert!(refusal.contains("E0161") && refusal.contains("no `analog` `let` `nothing` in module `Gain`"), "{refusal}");
}

#[test]
fn sm29_ac13_a_run_param_reaches_a_read_below_the_top() {
    // `mid` reads `g` of its own child: 5 V as written, 2 V under the run param
    let nested = Bench::new(&format!("{GAIN}{MID}"), "    let mid = Mid(s);\n", "");
    Bench::assert_close("as written", 5.0, nested.operating_point(&["s"])[0]);
    Bench::assert_close("run param", 2.0, nested.with_a_run_param("mid.load.k", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
    // one of two instances of the reader: the other keeps what is written, `(10 - s)/1k = 1m·s + 4m·s`
    let pair = Bench::new(&format!("{GAIN}{MID}"), "    let mid = Mid(s);\n    let other = Mid(s);\n", "");
    Bench::assert_close("one of two", 10.0 / 6.0, pair.with_a_run_param("mid.load.k", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
    // one leaf of a composite param of a child of the top
    let items = "struct Law { k: f64, scale: f64 }\nmodule Pair(a: Electrical) { law: Law = Law { k: 1.0e-3, scale: 1.0 }; }\nanalog for Pair { let g = law.k * law.scale * v(a); }\n";
    let leaf = Bench::new(items, "    let load = Pair(s);\n", "    i(s, gnd) +> load.analog.g;\n");
    Bench::assert_close("a leaf", 2.0, leaf.with_a_run_param("load.law.k", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
}

/// `Mid` draws `drawn` of its child `load`, a `Cell` whose param `k` is 1 mS (or `scale`, where it is passed on) and whose `twice` is `2k`.
struct Nested;

impl Nested {
    /// The bench with the instances `body` of `Mid` on `s`.
    fn bench(drawn: &str, body: &str) -> Bench {
        let items = format!(
            "pub struct Law {{ k: f64, parts: [f64; 2] }}\npub module Cell(a: Electrical) {{ pub k: f64 = 1.0e-3; pub law: Law = Law {{ k: 1.0e-3, parts: [0.0, 1.0e-3] }}; pub let twice = 2.0 * k; }}\n\
             pub module Mid(a: Electrical) {{ scale: f64 = 1.0e-3; pub let load = Cell(a); pub let passed = Cell(a) {{ k: scale }}; }}\n\
             analog for Mid {{ i(a, gnd) +> {drawn}; }}\n"
        );
        Bench::new(&items, body, "")
    }
}

#[test]
fn sm29_ac13_a_run_param_reaches_a_public_param_read_below_the_top() {
    // `s = 10 / (1 + 1000·g)` with `g` what `Mid` reads: a param, a named expression made from it, a field and an element of a
    // composite one, and one its own placement passes on
    for (drawn, path) in [
        ("load.k * v(a)", "mid.load.k"),
        ("0.5 * load.twice * v(a)", "mid.load.k"),
        ("load.law.k * v(a)", "mid.load.law.k"),
        ("load.law.parts[1] * v(a)", "mid.load.law.parts[1]"),
        ("passed.k * v(a)", "mid.scale"),
    ] {
        let bench = Nested::bench(drawn, "    let mid = Mid(s);\n");
        Bench::assert_close(drawn, 5.0, bench.operating_point(&["s"])[0]);
        Bench::assert_close(path, 2.0, bench.with_a_run_param(path, 4.0e-3).unwrap_or_else(|f| panic!("{path}: {f}")));
    }
    // the other instance of the reader keeps what is written: `(10 - s)/1k = 1m·s + 4m·s`
    let pair = Nested::bench("load.k * v(a)", "    let mid = Mid(s);\n    let other = Mid(s);\n");
    Bench::assert_close("one of two", 10.0 / 6.0, pair.with_a_run_param("mid.load.k", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
}

#[test]
fn sm29_ac7_a_write_of_a_param_passed_on_to_the_child_read_is_refused() {
    // `Top` reads `mid.passed.k`, which `Mid` gives as `scale`: a write of `mid.scale` after the session opened would reach the child alone
    let top = |block: &str| Bench { text: Nested::bench("0.0", "    let mid = Mid(s);\n").text.replace("analog for Top {\n", &format!("analog for Top {{\n    {block}\n")) };
    let bench = top("i(s, gnd) +> mid.passed.k * v(s);");
    Bench::assert_close("as written", 5.0, bench.operating_point(&["s"])[0]);
    let refusal = bench.after_a_write("mid.scale", 4.0e-3).expect_err("refused");
    assert!(refusal.contains("`Top.mid.scale` is read by `Top`"), "{refusal}");
    Bench::assert_close("run param", 2.0, bench.with_a_run_param("mid.scale", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
    // `Mid` reads the same param over its own `scale`, which no position needing a constant reads (§8.1.2): a write reaches it
    let own = Nested::bench("passed.k * v(a)", "    let mid = Mid(s);\n");
    Bench::assert_close("its placer", 2.0, own.after_a_write("mid.scale", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
}

#[test]
fn sm29_ac5_the_analog_block_that_places_reads_a_child_analog_let() {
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

/// `Gain` draws nothing: `g = k·v(a)`, so a parent that draws it from `s` gives `s = 10 / (1 + 1000·k)`: 5 V at `k = 1m`,
/// 2 V at `k = 4m`.
const GAIN: &str = "pub module Gain(a: Electrical) { k: f64 = 1.0e-3; }\nanalog for Gain { let g = k * v(a); }\n";

#[test]
fn sm29_ac7_a_write_the_read_would_not_see_is_refused() {
    // a literal param and a default one: the read took `k` at elaboration, so the write names the reader
    for body in ["    let load = Gain(s) { k: 1.0e-3 };\n", "    let load = Gain(s);\n"] {
        let bench = Bench::new(GAIN, body, "    i(s, gnd) +> load.analog.g;\n");
        Bench::assert_close("unwritten", 5.0, bench.operating_point(&["s"])[0]);
        let refusal = bench.after_a_write("load.k", 4.0e-3).expect_err("refused");
        assert!(refusal.contains("`Top.load.k` is read by `Top`") && refusal.contains("run param"), "{refusal}");
        let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("load.k".into()), from: Some(1.0e-3), to: Some(4.0e-3), step: Some(1.0e-3), print: vec!["s".into()], ..RequestOverrides::default() };
        let refusal = bench.run(sweep, |_| {}).expect_err("refused");
        let refusal = Bench::message(&refusal);
        assert!(refusal.contains("is read by `Top`"), "{refusal}");
    }

    // a param the parent passes on: the read follows the parent's param; the child's is derived from it
    let passed = Bench::new(GAIN, "    let load = Gain(s) { k: scale };\n", "    i(s, gnd) +> load.analog.g;\n").with_param("scale: f64 = 1.0e-3;");
    Bench::assert_close("passed on", 2.0, passed.after_a_write("Top.scale", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
    let refusal = passed.after_a_write("load.k", 4.0e-3).expect_err("refused");
    assert!(refusal.contains("set that param instead"), "{refusal}");

    // read below the top: the same refusal names that reader
    let nested = Bench::new(&format!("{GAIN}{MID}"), "    let mid = Mid(s);\n", "");
    let refusal = nested.after_a_write("mid.load.k", 4.0e-3).expect_err("refused");
    assert!(refusal.contains("`Top.mid.load.k` is read by `Top.mid`"), "{refusal}");
}

/// `Mid` places `Gain` and draws what it computes.
const MID: &str = "pub module Mid(a: Electrical) { let load = Gain(a); }\nanalog for Mid { i(a, gnd) +> load.analog.g; }\n";

#[test]
fn sm29_ac8_a_run_param_reaches_the_read() {
    for body in ["    let load = Gain(s) { k: 1.0e-3 };\n", "    let load = Gain(s);\n"] {
        let bench = Bench::new(GAIN, body, "    i(s, gnd) +> load.analog.g;\n");
        Bench::assert_close("run param", 2.0, bench.with_a_run_param("load.k", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
    }
    let passed = Bench::new(GAIN, "    let load = Gain(s) { k: scale };\n", "    i(s, gnd) +> load.analog.g;\n").with_param("scale: f64 = 1.0e-3;");
    Bench::assert_close("passed on", 2.0, passed.with_a_run_param("Top.scale", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
}

/// `Load` draws nothing; its `let` is `value`, after the functions `functions`.
struct Called;

impl Called {
    /// The bench drawing `load.analog.g` from `s`.
    fn bench(functions: &str, value: &str) -> Bench {
        let items = format!("{functions}pub module Load(a: Electrical) {{}}\nanalog for Load {{ let g = {value}; }}\n");
        Bench::new(&items, "    let load = Load(s);\n", "    i(s, gnd) +> load.analog.g;\n")
    }
}

#[test]
fn sm29_a_child_let_that_calls_a_function_with_ddx_is_read() {
    // `slope` is `2v`, so `g = 1m·v²`: `(10 - s)/1k = 1m·s²`, so `s = (√41 - 1)/2`
    let bench = Called::bench("fn slope(a: Electrical) -> f64 { ddx(v(a) * v(a), v(a)) }\n", "0.5e-3 * slope(a) * v(a)");
    let s = (41.0_f64.sqrt() - 1.0) / 2.0;
    let read = bench.operating_point(&["s", "load.analog.g"]);
    Bench::assert_close("ddx in a function", s, read[0]);
    Bench::assert_close("ddx in a function, the current", 1.0e-3 * s * s, read[1]);
}

#[test]
fn sm29_a_child_let_that_reads_is_operating_point_is_read() {
    // 1 kOhm at the operating point, 500 Ohm after it: `s = 5`, then `10/3`
    let bench = Called::bench("", "if is_operating_point() { 1.0e-3 * v(a) } else { 2.0e-3 * v(a) }");
    Bench::assert_close("operating point", 5.0, bench.operating_point(&["s"])[0]);
    let found = bench.table(RequestOverrides { analysis: Some("transient".into()), stop: Some(1.0e-6), max_step: Some(1.0e-7), ..RequestOverrides::default() }, &["s"]);
    let last = *Bench::column(&found, "Top.s").last().expect("a row");
    Bench::assert_close("transient", 10.0 / 3.0, last);
}

#[test]
fn sm29_a_read_stands_in_the_arguments_of_the_reader_s_function_call() {
    // both are `2q`, the second through a function expanded for its `ddx`: `s = 2`, as `twice`
    let functions = "fn doubled(x: f64) -> f64 { 2.0 * x }\nfn scaled(x: f64, a: Electrical) -> f64 { x * ddx(2.0 * v(a), v(a)) }\n";
    for drawn in ["doubled(load.analog.q)", "scaled(load.analog.q, s)"] {
        let bench = Bench::new(&format!("{functions}{LOAD}"), "    let load = Load(s);\n", &format!("    i(s, gnd) +> {drawn};\n"));
        let read = bench.operating_point(&["s", "load.analog.q"]);
        Bench::assert_close(drawn, 2.0, read[0]);
        Bench::assert_close(drawn, 4.0e-3, read[1]);
    }
}

#[test]
fn sm29_a_function_the_read_let_calls_is_walked_for_a_source() {
    // the child computes it: 5 V at the operating point, and `1 - s = s + 0.5` in `ac`
    let bench = Called::bench("fn excited(x: f64) -> f64 { x + ac_stim(0.5e-3) }\n", "excited(1.0e-3 * v(a))");
    Bench::assert_close("operating point", 5.0, bench.operating_point(&["s"])[0]);
    for magnitude in Resistive::magnitudes(&bench) {
        Bench::assert_close("ac", 0.25, magnitude);
    }
}

/// `Cell` is 1 kOhm and two signals: `v(w) = 1m·v(x)` over `v(x) = v(a)²`, so `gm = 2m·v(a)` and `second = 2m`.
struct Cell;

impl Cell {
    /// The module, its reads of the signals before or after their contributions.
    fn source(reads_first: bool) -> String {
        let reads = "    let seen = v(w);\n    let gm = ddx(v(w), v(a));\n    let second = ddx(ddx(v(w), v(a)), v(a));\n";
        let signals = "    v(w) +> 1.0e-3 * v(x);\n    v(x) +> v(a) * v(a);\n";
        let (first, last) = if reads_first { (reads, signals) } else { (signals, reads) };
        format!("pub module Cell(a: Electrical) {{\n    pub signal x: VSignal;\n    pub signal w: VSignal;\n}}\nanalog for Cell {{\n{first}{last}    i(a, gnd) +> 1.0e-3 * v(a);\n}}\n")
    }

    /// The bench of the module with `block` as the `analog` block of its parent.
    fn bench(reads_first: bool, block: &str) -> Bench {
        Bench::new(&Self::source(reads_first), "    let load = Cell(s);\n", block)
    }
}

#[test]
fn a_parent_that_reads_a_derivative_through_signals_changes_nothing() {
    for reads_first in [false, true] {
        let names = ["s", "Top.load.analog.gm", "Top.load.analog.second"];
        let alone = Cell::bench(reads_first, "").operating_point(&names);
        for (expected, value) in [5.0, 1.0e-2, 2.0e-3].into_iter().zip(&alone) {
            Bench::assert_close("no reader", expected, *value);
        }
        // the reader keeps an unknown of each signal: the child's values stay, and the reader's are the same
        let read = Cell::bench(reads_first, "    let seen = load.analog.gm;\n    let twice = load.analog.second;\n    i(s, gnd) +> 0.0 * v(load.x);\n");
        let values = read.operating_point(&[&names[..], &["Top.seen", "Top.twice"]].concat());
        for (expected, value) in [5.0, 1.0e-2, 2.0e-3, 1.0e-2, 2.0e-3].into_iter().zip(&values) {
            Bench::assert_close("a reader", expected, *value);
        }
        // drawn, the derivative loads `s`: `(10 - s)/1k = 1m·s + 2m·s`, so `s = 2.5`
        let drawn = Cell::bench(reads_first, "    i(s, gnd) +> load.analog.gm;\n").operating_point(&["s", "Top.load.analog.gm"]);
        Bench::assert_close("drawn", 2.5, drawn[0]);
        Bench::assert_close("drawn gm", 5.0e-3, drawn[1]);
    }
}

#[test]
fn a_derivative_of_a_read_follows_the_signals_of_the_child() {
    // the reader differentiates `seen`, the value of `w`, itself: `2m·s` at `s = 5`
    let bench = Cell::bench(false, "    let slope = ddx(load.analog.seen, v(s));\n    i(s, gnd) +> 0.0 * slope;\n");
    let values = bench.operating_point(&["s", "Top.slope"]);
    Bench::assert_close("s", 5.0, values[0]);
    Bench::assert_close("slope", 1.0e-2, values[1]);
    // `v(load.w)`, which the reader probes itself, is a result: constant against `v(s)`, the variable against itself. `1e3·2m·s·1m·s²` is
    // 0.25 and `d(w·w)/dw = 2w` is 0.05
    for (value, expected) in [("ddx(1.0e3 * load.analog.seen * v(load.w), v(s))", 0.25), ("ddx(load.analog.seen * v(load.w), v(load.w))", 0.05)] {
        let bench = Cell::bench(false, &format!("    let slope = {value};\n    i(s, gnd) +> 0.0 * slope;\n"));
        Bench::assert_close(value, expected, bench.operating_point(&["Top.slope"])[0]);
    }
    // a stimulus in the value contributed is 0 in the solve and in its derivative: `2s`
    let slope = Shared::bench("v(a) * v(a) + ac_stim(1.0)").operating_point(&["Top.slope"])[0];
    Bench::assert_close("a stimulus", 10.0, slope);
    // a flow of the child is the child's: no value of it in the reader
    let refusal = Shared::bench("1.0e3 * i(a, gnd)").refusal();
    assert!(refusal.contains("E0459") && refusal.contains("a value of an instance"), "{refusal}");
}

/// `Shared` is 1 kOhm and a signal `w` whose value its `let` `seen` reads.
struct Shared;

impl Shared {
    /// The bench of the module, `value` contributed to `w`, whose reader differentiates `seen` against `v(s)`.
    fn bench(value: &str) -> Bench {
        let items = format!("pub module Shared(a: Electrical) {{ pub signal w: VSignal; }}\nanalog for Shared {{\n    v(w) +> {value};\n    i(a, gnd) +> 1.0e-3 * v(a);\n    let seen = v(w);\n}}\n");
        Bench::new(&items, "    let load = Shared(s);\n", "    let slope = ddx(load.analog.seen, v(s));\n    i(s, gnd) +> 0.0 * slope;\n")
    }
}

/// `Top` with a signal it contributes under a run condition, which no expression of the block stands for.
struct Conditional;

impl Conditional {
    /// The operating-point value of `name` over the signals `signals`, `block` run where `k > 0.5`, the rest of the body `body`; `s` is loaded
    /// by 1 kOhm, so it is 5 where `block` draws nothing.
    fn value(signals: &str, body: &str, block: &str, name: &str) -> f64 {
        let block = format!("    if k > 0.5 {{ {block} }}\n    i(s, gnd) +> 1.0e-3 * v(s);\n");
        Bench::new("", &format!("    {signals}\n{body}"), &block).with_param("k: f64 = 1.0;").operating_point(&[name])[0]
    }
}

#[test]
fn a_derivative_follows_a_signal_whose_value_has_no_name_where_it_stands() {
    let one = "signal x: VSignal;";
    // in a body `let`, outside the block: `d(s⁴)/ds = 4s³`
    let outside = Conditional::value(one, "    let slope = ddx(v(x) * v(x), v(s));\n", "v(x) +> v(s) * v(s);", "Top.slope");
    Bench::assert_close("outside the block", 500.0, outside);
    // through an element whose value reads another: `d(2s²)/ds = 4s`
    let element = Conditional::value("signal x: [VSignal; 2];", "    let slope = ddx(v(x[1]), v(s));\n", "v(x[0]) +> v(s) * v(s); v(x[1]) +> 2.0 * v(x[0]);", "Top.slope");
    Bench::assert_close("an element", 20.0, element);
    // in the `if` that holds the contribution, ahead of it: `(10 - s)/1k = 1m·s + 0.1m·2s`, so `s = 10/2.2`
    let beside = Conditional::value(one, "", "i(s, gnd) +> 1.0e-4 * ddx(v(x), v(s)); v(x) +> v(s) * v(s);", "s");
    Bench::assert_close("beside the contribution", 10.0 / 2.2, beside);
}

/// `Held` gives `2 v(p)` through the conservative signal `w` and `5 v(p)` through the signal-flow one `z`; `Top` gives `7 v(s)` through the
/// conservative `x`. Of a derivative against `v(s)` each is constant: a node the solve gives, or the result of an instance.
struct Leaves;

impl Leaves {
    /// The child.
    const HELD: &str = "module Held(p: Electrical) { pub signal w: Electrical; pub signal z: VSignal; }\n\
analog for Held { v(w) +> 2.0 * v(p); v(z) +> 5.0 * v(p); let seen = v(w) + v(p); }\n";
    /// The statements that differentiate a leaf beside `v(s)`, each with the signal it gives: 1 every one.
    const SLOPES: [(&str, &str); 5] = [
        ("instance", "v(instance) +> ddx(v(held.w) + v(s), v(s));"),
        ("own", "v(own) +> ddx(v(x) + v(s), v(s));"),
        ("result", "v(result) +> ddx(v(held.z) + v(s), v(s));"),
        ("read", "v(read) +> ddx(held.analog.seen, v(s));"),
        ("rate", "v(rate) +> ddx(ddt(held.w) + v(s), v(s));"),
    ];
    /// The statements of a signal-flow node and of a derivative through it, which is 11.
    const NEIGHBOUR: &str = "v(e) +> 11.0 * v(s); v(f) +> ddx(v(e), v(s));";

    /// The bench of the first `count` slopes and `beside`, one before the other as `after` says, with `body` added to `Top`.
    fn bench(body: &str, count: usize, beside: &str, after: bool) -> Bench {
        let slopes = &Leaves::SLOPES[..count];
        let signals: String = slopes.iter().map(|(name, _)| format!("    signal {name}: Electrical;\n")).collect();
        let statements: String = slopes.iter().map(|(_, slope)| format!("    {slope}\n")).collect();
        let statements = if after { format!("{statements}    {beside}\n") } else { format!("    {beside}\n{statements}") };
        let body = format!("{signals}    signal x: Electrical;\n    signal e: VSignal;\n    signal f: Electrical;\n    let held = Held(s);\n{body}");
        Bench::new(Leaves::HELD, &body, &format!("    v(x) +> 7.0 * v(s);\n{statements}"))
    }

    /// The values of `names` in the operating point of `bench` that prints `print`, everything when it is empty.
    fn printed(bench: &Bench, print: &[&str], names: &[&str]) -> Vec<f64> {
        let table = bench.table(RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }, print);
        let row = |name: &&str| table.rows.iter().find(|row| matches!(&row[0], TableCell::Text(text) if text == name || text.strip_prefix("Top.") == Some(name)));
        names.iter().map(|name| Bench::real(&row(name).unwrap_or_else(|| panic!("no row {name} in {table:?}"))[1])).collect()
    }
}

#[test]
fn a_derivative_reads_the_same_leaves_whatever_stands_beside_it() {
    // §14.2.3, §6 rule 19: only a signal-flow node moves as the value contributed to it. Alone, and with a derivative that follows such a
    // node before them or after them, every slope is `d(leaf + s)/ds` = 1; `f` is the neighbour's slope, 11, or 1 where nothing is differentiated
    let names = [Leaves::SLOPES.map(|(name, _)| name).as_slice(), &["f"]].concat();
    for (beside, after, slope) in [("v(e) +> 1.0; v(f) +> 1.0;", true, 1.0), (Leaves::NEIGHBOUR, true, 11.0), (Leaves::NEIGHBOUR, false, 11.0)] {
        let values = Leaves::printed(&Leaves::bench("", Leaves::SLOPES.len(), beside, after), &[], &names);
        for (name, value) in names.iter().zip(values) {
            Bench::assert_close(&format!("{name} beside {beside}"), if *name == "f" { slope } else { 1.0 }, value);
        }
    }
    // in a body `let`, which holds none of the contributions: `1 + 11`, in both orders; `e` is printed, so it keeps its unknown
    for value in ["ddx(v(x) + v(s), v(s)) + ddx(v(e), v(s))", "ddx(v(e), v(s)) + ddx(v(x) + v(s), v(s))", "ddx(v(e), v(s)) + ddx(v(held.w) + v(s), v(s))"] {
        let bench = Leaves::bench(&format!("    let slope = {value};\n"), 0, "v(e) +> 11.0 * v(s); v(f) +> 1.0;", true);
        Bench::assert_close(value, 12.0, bench.operating_point(&["Top.slope", "e"])[0]);
    }
}

#[test]
fn a_derivative_is_the_same_whatever_the_host_prints() {
    // a signal the host prints keeps its unknown (Appendix C.1.2, note 7), which changes no meaning: 1 and 11 under every print
    let bench = Leaves::bench("", 1, Leaves::NEIGHBOUR, true);
    for print in [&[][..], &["instance", "f"], &["instance", "f", "e"], &["instance", "f", "held.w"], &["instance", "f", "s"], &["e", "f", "instance", "held.w", "held.z", "x"]] {
        let values = Leaves::printed(&bench, print, &["instance", "f"]);
        Bench::assert_close(&format!("printing {print:?}"), 1.0, values[0]);
        Bench::assert_close(&format!("printing {print:?}"), 11.0, values[1]);
    }
    for (name, expected) in [("instance", 1.0), ("f", 11.0)] {
        Bench::assert_close(&format!("printing {name} alone"), expected, Leaves::printed(&bench, &[name], &[name])[0]);
    }
}

/// A bench whose child nodes are read by more than one name: `m` holds 3 V and `v(s)`, `s` is 5 V.
struct ReadTwice;

impl ReadTwice {
    /// `Cell` gives `v(a)²` through the signal `x` and at once, `Pair` and `Duo` the product of their two nodes, `Outer` and `Rows` place
    /// them a level down.
    const ITEMS: &str = "const PICK: f64 = 1.0;\nstruct Two { p: Electrical, n: Electrical }\n\
module Cell(a: Electrical) { pub signal x: VSignal; }\nanalog for Cell { v(x) +> v(a) * v(a); let seen = v(x); let plain = v(a) * v(a); }\n\
module Pair(a: [Electrical; 2]) { }\nanalog for Pair { let plain = v(a[0]) * v(a[1]); }\n\
module Duo(d: Two) { }\nanalog for Duo { let plain = v(d.p) * v(d.n); }\n\
module Outer(p: Electrical) { pub let c0 = Cell(p); }\n\
module Rows(p: [Electrical; 2]) { for j in 0..2 { pub let cells = Cell(p[j]); } pub let both = Pair(p); }\n";
    /// The array of nodes `m` and what holds it.
    const ARRAY: (&str, &str) = ("    signal m: [Electrical; 2];\n", "    i(m[0], gnd) +> 1.0e-3 * (v(m[0]) - 3.0);\n    i(m[1], gnd) +> 1.0e-3 * (v(m[1]) - v(s));\n");

    /// `ddx(value, against)` where `Top` places `body`; `over_the_array` for one connected to `m`.
    fn slope(body: &str, over_the_array: bool, (value, against): (&str, &str)) -> f64 {
        let (signals, held) = if over_the_array { ReadTwice::ARRAY } else { ("", "") };
        let block = format!("    i(s, gnd) +> 1.0e-3 * v(s);\n{held}    let slope = ddx({value}, {against});\n    i(s, gnd) +> 0.0 * slope;\n");
        Bench::new(ReadTwice::ITEMS, &format!("{signals}    {body}\n"), &block).operating_point(&["Top.slope"])[0]
    }
}

#[test]
fn sm29_a_port_of_a_child_is_the_node_its_placement_connects_for_a_derivative() {
    // §8.2.8, §14.2.3: `s` and `c.a` are one net, so a derivative against either follows a read through the other: `d(s²)/ds = 2s = 10`,
    // and `d(m0·m1)/dm1 = m0 = 3` (every value by hand)
    for (body, over_the_array, read, expected) in [
        ("let c = Cell(s);", false, ("c.analog.plain", "v(s)"), 10.0),
        ("let c = Cell(s);", false, ("c.analog.plain", "v(c.a)"), 10.0),
        ("let c = Cell(s);", false, ("c.analog.seen", "v(s)"), 10.0),
        ("let c = Cell(s);", false, ("v(c.a) * v(c.a)", "v(s)"), 10.0),
        // a node chosen at elaboration
        ("let c = Cell(if PICK > 0.5 { s } else { n });", false, ("c.analog.plain", "v(s)"), 10.0),
        ("let c = Cell(if PICK > 0.5 { s } else { n });", false, ("c.analog.plain", "v(n)"), 0.0),
        // a node out of an array, an array port and one written in place: `d(s·n)/ds = n = 10`
        ("let c = Cell(m[1]);", true, ("c.analog.plain", "v(m[1])"), 10.0),
        ("let c = Pair(m);", true, ("c.analog.plain", "v(m[1])"), 3.0),
        ("let c = Pair(m);", true, ("v(c.a[1]) * v(m[1])", "v(m[1])"), 10.0),
        ("let c = Pair([s, n]);", false, ("c.analog.plain", "v(s)"), 10.0),
        // a field of a bundle written in place
        ("let c = Duo(Two { p: s, n: n });", false, ("c.analog.plain", "v(s)"), 10.0),
        // two levels of children, by name and in generation
        ("let o = Outer(s);", false, ("o.c0.analog.plain", "v(s)"), 10.0),
        ("let o = Outer(s);", false, ("o.c0.analog.seen", "v(o.p)"), 10.0),
        ("let o = Outer(s);", false, ("v(o.c0.a) * v(o.p)", "v(s)"), 10.0),
        ("let r = Rows(m);", true, ("r.cells[1].analog.plain", "v(m[1])"), 10.0),
        ("let r = Rows(m);", true, ("r.cells[1].analog.plain", "v(m[0])"), 0.0),
        ("let r = Rows(m);", true, ("r.both.analog.plain", "v(m[1])"), 3.0),
    ] {
        Bench::assert_close(&format!("{body} {read:?}"), expected, ReadTwice::slope(body, over_the_array, read));
    }
}

#[test]
fn sm29_a_contribution_through_a_let_of_a_node_is_the_nodes_for_a_derivative() {
    // §1.4.7, §14.2.3: a `let` bound to a node names it, so `v(n) +> v(a)²` gives `x` its value: `2s = 10` read in the module, by its
    // parent and two levels up. A signal of two contributions is an unknown of its own, constant: 0 (every value by hand)
    for (signals, block, expected) in [
        ("pub signal x: VSignal;", "let n = x; v(n) +> v(a) * v(a); let seen = v(x);", 10.0),
        ("pub signal x: VSignal;", "let n = x; let m = n; v(m, gnd) +> v(a) * v(a); let seen = v(n);", 10.0),
        ("pub signal x: VSignal;", "let g = gnd; v(x, g) +> v(a) * v(a); let seen = v(x);", 10.0),
        ("pub signal x: VSignal;", "v(x) +> v(a) * v(a); let n = x; v(n) +> 3.0 * v(a); let seen = v(x);", 0.0),
        // a node chosen at elaboration, where it is contributed and by a `let`
        ("pub signal x: VSignal; pub signal y: VSignal;", "v(if k > 1.0 { x } else { y }) +> v(a) * v(a); v(if k > 1.0 { y } else { x }) +> 1.0; let seen = v(x);", 10.0),
        ("pub signal x: VSignal; pub signal y: VSignal;", "let n = if k > 1.0 { x } else { y }; v(n) +> v(a) * v(a); v(if k > 1.0 { y } else { x }) +> 1.0; let seen = v(x);", 10.0),
        // a node out of an array
        ("pub signal z: [VSignal; 2];", "let n = z[1]; v(n) +> v(a) * v(a); v(z[0]) +> 1.0; let seen = v(z[1]);", 10.0),
    ] {
        let items = format!("module Named(a: Electrical) {{ k: f64 = 2.0; {signals} }}\nanalog for Named {{ {block} let own = ddx(seen, v(a)); }}\nmodule Outer(p: Electrical) {{ pub let c0 = Named(p); }}\n");
        let read = "    i(s, gnd) +> 1.0e-3 * v(s);\n    let one = ddx(c.analog.seen, v(s));\n    let two = ddx(o.c0.analog.seen, v(s));\n    i(s, gnd) +> 0.0 * (one + two);\n";
        let values = Bench::new(&items, "    let c = Named(s);\n    let o = Outer(s);\n", read).operating_point(&["Top.c.analog.own", "Top.one", "Top.two"]);
        for (reader, value) in ["the module", "the parent", "two levels up"].into_iter().zip(values) {
            Bench::assert_close(&format!("{block} read by {reader}"), expected, value);
        }
    }
}

#[test]
fn a_write_of_a_param_a_template_read_took_is_refused() {
    // §8.4.8, §8.1.24, §23.1 rule 7: `load.k`, read through the template `cell` for the param of `twin`, was folded at elaboration, so a
    // write of it is refused as one read through a named module is, and never accepted without effect; a run param reaches the read
    let items = format!(
        "{}pub module Mid<C: Fn(Electrical)>(a: Electrical) {{ cell: C; let load = cell(a); let twin = Gain(a) {{ k: load.k }}; }}\n\
         analog<C> for Mid<C> {{ i(a, gnd) +> twin.analog.g; }}\n",
        GAIN.replace("{ k:", "{ pub k:")
    );
    let bench = Bench::new(&items, "    let mid = Mid(s) { cell: Gain { k: 1.0e-3 } };\n", "");
    Bench::assert_close("unwritten", 5.0, bench.operating_point(&["s"])[0]);
    let refusal = bench.after_a_write("mid.load.k", 4.0e-3).expect_err("refused");
    assert!(refusal.contains("Top.mid.load.k"), "{refusal}");
    Bench::assert_close("run param", 2.0, bench.with_a_run_param("mid.load.k", 4.0e-3).unwrap_or_else(|f| panic!("{f}")));
}
