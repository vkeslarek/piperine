//! The pins of `std::mcu` through `Session`: levels, pulls, thresholds and currents.

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A design of pad cells and the circuit around them, written to a directory of its own.
struct PinBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl PinBench {
    /// The parts every bench may use: a resistor, a capacitor and a DC source to ground.
    const PARTS: &'static str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
";

    /// The bench whose items, `Top` and its behaviors among them, are `items`, over the names `uses` of `std::mcu`.
    fn of(uses: &str, items: &str) -> PinBench {
        let source = format!("use std::mcu::{{{uses}}};\n{parts}{items}", parts = PinBench::PARTS);
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        PinBench { directory }
    }

    /// A transient to `stop` printing `print`, run to its table.
    fn run(&self, stop: f64, print: &[&str]) -> PinTable {
        let mut session = self.open(stop, print);
        PinTable(session.run(&mut Ignore).unwrap_or_else(|f| panic!("the transient runs: {}", f.report())))
    }

    /// The session of a transient to `stop` printing `print`.
    fn open(&self, stop: f64, print: &[&str]) -> Session {
        let file = self.directory.path().join("top.msl");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            print: print.iter().map(|probe| probe.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }
}

/// The table of a bench's run, read by column name.
struct PinTable(Table);

impl PinTable {
    /// The value of the column `name` in the last row at or before `time` seconds.
    fn at(&self, name: &str, time: f64) -> f64 {
        let column = self.column(name);
        let row = self.0.rows.iter().take_while(|row| PinTable::real(&row[0]) <= time + 1e-15).last().expect("a row at or before the time");
        PinTable::real(&row[column])
    }

    /// The index of the column `name`.
    fn column(&self, name: &str) -> usize {
        self.0.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", self.0.columns))
    }

    /// The number in `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            TableCell::Integer(value) => *value as f64,
            other => panic!("a number, not {other:?}"),
        }
    }
}

/// The formulas of a pad (§22.15) at the cell's default params.
struct PadFormula;

impl PadFormula {
    /// The pad's resistance driving high or low (`ron`).
    const RON: f64 = 25.0;
    /// The pull's resistance (`rpull`).
    const RPULL: f64 = 45e3;
    /// A pad's and a pin's leakage to `vss` (`rleak`).
    const RLEAK: f64 = 1e12;

    /// The node voltage of conductances to fixed voltages: `(Σ v/r) / (Σ 1/r)` over `(volts, ohms)`.
    fn node(branches: &[(f64, f64)]) -> f64 {
        branches.iter().map(|(volts, ohms)| volts / ohms).sum::<f64>() / branches.iter().map(|(_, ohms)| 1.0 / ohms).sum::<f64>()
    }

    /// Whether `seen` is `wanted` to a part in 10^9.
    fn close(seen: f64, wanted: f64) -> bool {
        (seen - wanted).abs() <= 1e-9 * wanted.abs().max(1e-3)
    }
}

#[test]
fn a_push_pull_pad_is_a_supply_behind_ron_over_its_own_vss() {
    // `vss` at 1 V and `vdd` at 4.3 V: the supply of the pad is 3.3 V. The load is 1 kΩ to 2.65 V, half way between.
    // Driven low the pad is (1/25 + 2.65/1000) / (1/25 + 1/1000) = 1.040244 V; driven high (4.3/25 + 2.65/1000) / 0.041
    // = 4.259756 V; the leakage to `vss` is in the formula. The drive turns high at 1 µs and low at 2 µs, and moves in
    // `tr` = 10 ns: half way through, the driver's target is 1 + 3.3/2 = 2.65 V, the load's voltage, so the pad crosses
    // 2.65 V at 1.005 µs and at 2.005 µs
    let items = "\
module Top() {
    signal pad: Electrical; signal vdd: Electrical; signal vss: Electrical; signal mid: Electrical;
    signal drive: Bit<u8> = 0; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal level: Bit<u8>; signal edge: Bit<u32>;
    let rail = Supply(vdd) { volts: 4.3 };
    let ground = Supply(vss) { volts: 1.0 };
    let half = Supply(mid) { volts: 2.65 };
    let cell = McuPadCell(drive, pull, sense, watch, level, edge, pad, vdd, vss);
    let load = Resistor(pad, mid) { r: 1k };
    signal up: Tracked; signal down: Tracked;
    signal rose: Bit<f64> = 0.0; signal fell: Bit<f64> = 0.0;
}
analog for Top { potential(up) +> v(pad) - 2.65; potential(down) +> 2.65 - v(pad); }
digital for Top {
    on at(1u) { drive <- 1; }
    on at(2u) { drive <- 0; }
    on above(up) { rose <- now(); }
    on above(down) { fell <- now(); }
}
";
    let table = PinBench::of("McuPadCell", items).run(3e-6, &["Top.pad", "Top.rose", "Top.fell"]);
    let low = PadFormula::node(&[(1.0, PadFormula::RON), (2.65, 1e3), (1.0, PadFormula::RLEAK)]);
    let high = PadFormula::node(&[(4.3, PadFormula::RON), (2.65, 1e3), (1.0, PadFormula::RLEAK)]);
    for (time, wanted) in [(0.5e-6, low), (1.5e-6, high), (2.5e-6, low)] {
        let seen = table.at("Top.pad", time);
        assert!(PadFormula::close(seen, wanted), "at {time} s: {seen} V, the formula {wanted} V");
    }
    let (rose, fell) = (table.at("Top.rose", 3e-6), table.at("Top.fell", 3e-6));
    assert!((rose - 1.005e-6).abs() < 1e-9, "the rise through half at {rose} s");
    assert!((fell - 2.005e-6).abs() < 1e-9, "the fall through half at {fell} s");
}

#[test]
fn an_open_drain_pad_rises_with_the_rc_of_its_pull_up() {
    // 4.7 kΩ to 3.3 V and 100 pF. Held low the pad is 3.3·25/(4700 + 25) = 17.460 mV. Released at 1 µs the driver is cut
    // and the node charges as 3.3 − (3.3 − 0.017460)·exp(−t/470 ns); it reaches 0.7·3.3 = 2.31 V after
    // 470 ns · ln(3.282540 / 0.99) = 563.37 ns, at 1.563374 µs, and the level turns 1 there
    let items = "\
module Top() {
    signal pad: Electrical; signal vdd: Electrical;
    signal drive: Bit<u8> = 0; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal level: Bit<u8>; signal edge: Bit<u32>;
    let rail = Supply(vdd) { volts: 3.3 };
    let cell = McuPadCell(drive, pull, sense, watch, level, edge, pad, vdd, gnd);
    let up = Resistor(vdd, pad) { r: 4.7k };
    let trace = Capacitor(pad, gnd) { c: 100p };
    signal reached: Tracked;
    signal crossed: Bit<f64> = 0.0;
    signal read: Bit<f64> = 0.0;
}
analog for Top { potential(reached) +> v(pad) - 2.31; }
digital for Top {
    on at(1u) { drive <- 2; }
    on above(reached) { crossed <- now(); }
    on level.changed() && level == 1 { read <- now(); }
}
";
    let table = PinBench::of("McuPadCell", items).run(2.5e-6, &["Top.pad", "Top.crossed", "Top.read"]);
    let held = PadFormula::node(&[(3.3, 4.7e3), (0.0, PadFormula::RON), (0.0, PadFormula::RLEAK)]);
    let seen = table.at("Top.pad", 0.5e-6);
    assert!(PadFormula::close(seen, held), "held low: {seen} V, the formula {held} V");
    let reached = 1e-6 + 470e-9 * ((3.3 - held) / (3.3 - 2.31)).ln();
    let (crossed, read) = (table.at("Top.crossed", 2.5e-6), table.at("Top.read", 2.5e-6));
    assert!((crossed - reached).abs() < 1e-9, "70 % at {crossed} s, the formula {reached} s");
    assert!((read - reached).abs() < 1e-9, "the level turns 1 at {read} s, the formula {reached} s");
}

#[test]
fn a_pull_is_rpull_to_its_rail() {
    // `vss` at 1 V, `vdd` at 4.3 V, both pads released. The first pulls up, loaded by 100 kΩ to `vss`:
    // (4.3·100 + 1·45)/145 = 3.275862 V; from 1 µs on it has no pull and settles at `vss`. The second pulls down, loaded
    // by 100 kΩ to `vdd`: (4.3·45 + 1·100)/145 = 2.024138 V. The leakage to `vss` is in the formulas
    let items = "\
module Top() {
    signal high: Electrical; signal low: Electrical; signal vdd: Electrical; signal vss: Electrical;
    signal drive: Bit<u8> = 2; signal up: Bit<u8> = 1; signal down: Bit<u8> = 2;
    signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal la: Bit<u8>; signal ea: Bit<u32>; signal lb: Bit<u8>; signal eb: Bit<u32>;
    let rail = Supply(vdd) { volts: 4.3 };
    let ground = Supply(vss) { volts: 1.0 };
    let first = McuPadCell(drive, up, sense, watch, la, ea, high, vdd, vss);
    let second = McuPadCell(drive, down, sense, watch, lb, eb, low, vdd, vss);
    let sink = Resistor(high, vss) { r: 100k };
    let feed = Resistor(vdd, low) { r: 100k };
}
digital for Top { on at(1u) { up <- 0; } }
";
    let table = PinBench::of("McuPadCell", items).run(2e-6, &["Top.high", "Top.low"]);
    let pulled_up = PadFormula::node(&[(4.3, PadFormula::RPULL), (1.0, 100e3), (1.0, PadFormula::RLEAK)]);
    let pulled_down = PadFormula::node(&[(1.0, PadFormula::RPULL), (4.3, 100e3), (1.0, PadFormula::RLEAK)]);
    for (name, time, wanted) in [("Top.high", 0.5e-6, pulled_up), ("Top.low", 0.5e-6, pulled_down), ("Top.high", 1.5e-6, 1.0)] {
        let seen = table.at(name, time);
        assert!(PadFormula::close(seen, wanted), "{name} at {time} s: {seen} V, the formula {wanted} V");
    }
}

#[test]
fn an_unconnected_pin_is_no_floating_node() {
    // a released pad with nothing on its net, and a package pin with no pad: each has its leakage to `vss` alone, so the
    // run starts and both sit at `vss`, here 1 V
    let items = "\
module Top() {
    signal pad: Electrical; signal pin: Electrical; signal vdd: Electrical; signal vss: Electrical;
    signal drive: Bit<u8> = 2; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal level: Bit<u8>; signal edge: Bit<u32>;
    let rail = Supply(vdd) { volts: 4.3 };
    let ground = Supply(vss) { volts: 1.0 };
    let cell = McuPadCell(drive, pull, sense, watch, level, edge, pad, vdd, vss);
    let strap = McuPinLeak(pin, vss);
}
";
    let table = PinBench::of("McuPadCell, McuPinLeak", items).run(1e-6, &["Top.pad", "Top.pin"]);
    for name in ["Top.pad", "Top.pin"] {
        let seen = table.at(name, 0.5e-6);
        assert!(PadFormula::close(seen, 1.0), "{name}: {seen} V");
    }
}
