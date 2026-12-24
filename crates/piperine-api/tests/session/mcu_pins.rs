//! The pins of `std::mcu` through `Session`: levels, pulls, thresholds and currents.

use piperine_api::{Project, Record, RecordField, RequestOverrides, RunSink, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The records of a run, kept in the order the solver delivers them.
#[derive(Default)]
struct PinRecords(Vec<Record>);

impl RunSink for PinRecords {
    fn record(&mut self, record: &Record) {
        self.0.push(record.clone());
    }
}

impl PinRecords {
    /// The instance and time of each record of `stream`, sorted by instance.
    fn of(&self, stream: &str) -> Vec<(String, f64)> {
        let mut found: Vec<(String, f64)> = self
            .0
            .iter()
            .filter(|record| record.stream == stream)
            .map(|record| (record.instance.clone(), record.time.expect("a record of a transient has a time")))
            .collect();
        found.sort_by(|left, right| left.0.cmp(&right.0));
        found
    }

    /// The name and verdict of each `require` record.
    fn requires(&self) -> Vec<(String, bool)> {
        self.0
            .iter()
            .filter(|record| record.stream == "checks")
            .map(|record| {
                let field = |name: &str| record.fields.iter().find(|(found, _)| found == name).map(|(_, value)| value.clone());
                match (field("name"), field("pass")) {
                    (Some(RecordField::Text(name)), Some(RecordField::Bool(pass))) => (name, pass),
                    other => panic!("a check has a name and a pass: {other:?}"),
                }
            })
            .collect()
    }
}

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

    /// A transient to `stop` printing `print`, run to its table and its records.
    fn run_records(&self, stop: f64, print: &[&str]) -> (PinTable, PinRecords) {
        let mut session = self.open(stop, print);
        let mut records = PinRecords::default();
        let table = PinTable(session.run(&mut records).unwrap_or_else(|f| panic!("the transient runs: {}", f.report())));
        (table, records)
    }

    /// The report of the failure a transient to `stop` ends with; a run that succeeds panics.
    fn run_failure(&self, stop: f64) -> String {
        self.open(stop, &[]).run(&mut Ignore).err().expect("the run fails").report()
    }

    /// The declaration of the module `Firmware` over the fixture library `library`.
    fn firmware(library: &str) -> String {
        format!("#[link(\"{}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{}}\n", McuFixtureLibrary::path(library).display())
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

    /// The value of a discrete column `name` from its first row and at each change, with the time of the change.
    fn changes(&self, name: &str) -> Vec<(f64, i128)> {
        let column = self.column(name);
        let mut found: Vec<(f64, i128)> = Vec::new();
        for row in &self.0.rows {
            let TableCell::Integer(value) = row[column] else { panic!("{name} is a discrete integer column: {:?}", row[column]) };
            if found.last().is_none_or(|(_, last)| *last != value) {
                found.push((PinTable::real(&row[0]), value));
            }
        }
        found
    }

    /// The time of the first row after `time` seconds.
    fn first_after(&self, time: f64) -> f64 {
        self.0.rows.iter().map(|row| PinTable::real(&row[0])).find(|at| *at > time + 1e-15).expect("a row after the time")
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

/// The instants of the changes of a level, each within a nanosecond of the one wanted, and the levels.
struct LevelChanges;

impl LevelChanges {
    /// Asserts that `seen` are the levels of `wanted`, each at its instant.
    fn assert(what: &str, seen: &[(f64, i128)], wanted: &[(f64, i128)]) {
        assert_eq!(seen.iter().map(|(_, level)| *level).collect::<Vec<_>>(), wanted.iter().map(|(_, level)| *level).collect::<Vec<_>>(), "{what}: {seen:?}");
        for ((seen_at, _), (wanted_at, _)) in seen.iter().zip(wanted) {
            assert!((seen_at - wanted_at).abs() < 1e-9, "{what}: a change at {seen_at} s, wanted at {wanted_at} s");
        }
    }
}

#[test]
fn the_thresholds_follow_the_supply() {
    // one triangle from 0 to 5 V at 2 µs and back at 4 µs on two pads, of supplies 3.3 V and 5 V. The pad of 3.3 V
    // turns 1 at 0.7·3.3 = 2.31 V, at 2.31/5·2 µs = 0.924 µs, and 0 at 0.3·3.3 = 0.99 V falling, at
    // 2 µs + (5 − 0.99)/5·2 µs = 3.604 µs; the pad of 5 V at 3.5 V (1.4 µs) and at 1.5 V falling (3.4 µs). The count is
    // turned on at 0.1 µs, after the settling at 0, so each pad counts two edges.
    // The third pad, of 3.3 V, steps to 3 V, to 2 V (under `vih`, over `vil`) and to 3 V again: one rise, counted once
    let items = "\
module Triangle(p: Electrical) { peak: f64; half: f64; }
analog for Triangle { v(p) +> peak * (1.0 - (now() / half - 1.0).abs()); }
module Follower(p: Electrical, in volts: Bit<f64>) {}
analog for Follower { v(p) +> volts; }
module Top() {
    signal ramp: Electrical; signal noisy: Electrical; signal low: Electrical; signal high: Electrical;
    signal drive: Bit<u8> = 2; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal la: Bit<u8>; signal ea: Bit<u32>; signal lb: Bit<u8>; signal eb: Bit<u32>; signal lc: Bit<u8>; signal ec: Bit<u32>;
    signal stepped: Bit<f64> = 0.0;
    let small = Supply(low) { volts: 3.3 };
    let large = Supply(high) { volts: 5.0 };
    let wave = Triangle(ramp) { peak: 5.0, half: 2u };
    let steps = Follower(noisy, stepped);
    let first = McuPadCell(drive, pull, sense, watch, la, ea, ramp, low, gnd);
    let second = McuPadCell(drive, pull, sense, watch, lb, eb, ramp, high, gnd);
    let third = McuPadCell(drive, pull, sense, watch, lc, ec, noisy, low, gnd);
}
digital for Top {
    on at(0.1u) { watch <- 1; }
    on at(1u) { stepped <- 3.0; }
    on at(2u) { stepped <- 2.0; }
    on at(3u) { stepped <- 3.0; }
}
";
    let table = PinBench::of("McuPadCell", items).run(3.9e-6, &["Top.la", "Top.lb", "Top.lc", "Top.ea", "Top.eb", "Top.ec"]);
    LevelChanges::assert("3.3 V", &table.changes("Top.la"), &[(0.0, 0), (0.924e-6, 1), (3.604e-6, 0)]);
    LevelChanges::assert("5 V", &table.changes("Top.lb"), &[(0.0, 0), (1.4e-6, 1), (3.4e-6, 0)]);
    // A crossing made by a jump is not located (§14): it is at the end of the step that reads the jump, the first after 1 µs.
    LevelChanges::assert("stepped", &table.changes("Top.lc"), &[(0.0, 0), (table.first_after(1e-6), 1)]);
    for (name, edges) in [("Top.ea", 2.0), ("Top.eb", 2.0), ("Top.ec", 1.0)] {
        assert_eq!(table.at(name, 3.9e-6), edges, "{name}");
    }
}

#[test]
fn a_pad_taken_over_at_its_own_level_does_not_move() {
    // One pad is held at 3.3 V by its pull-up and one at 0 V by its pull-down, both released. At 1 µs each is driven at the
    // level it has: the driver starts from the pad's level and not from 0 V, so neither moves. A line that idles high, the
    // TXD of a CAN controller, would else show a start of frame. The leak of 1e12 Ω takes 0.15 µV off the pull-up of 45 kΩ.
    let items = "\
module Top() {
    signal high: Electrical; signal low: Electrical; signal vdd: Electrical;
    signal up: Bit<u8> = 1; signal down: Bit<u8> = 2; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 1;
    signal first: Bit<u8> = 2; signal second: Bit<u8> = 2;
    signal la: Bit<u8>; signal ea: Bit<u32>; signal lb: Bit<u8>; signal eb: Bit<u32>;
    let rail = Supply(vdd) { volts: 3.3 };
    let upper = McuPadCell(first, up, sense, watch, la, ea, high, vdd, gnd);
    let lower = McuPadCell(second, down, sense, watch, lb, eb, low, vdd, gnd);
}
digital for Top { on at(1u) { first <- 1; second <- 0; } }
";
    let table = PinBench::of("McuPadCell", items).run(2e-6, &["Top.high", "Top.low", "Top.ea", "Top.eb"]);
    for (name, volts) in [("Top.high", 3.3), ("Top.low", 0.0)] {
        let column = table.column(name);
        let seen: Vec<f64> = table.0.rows.iter().map(|row| PinTable::real(&row[column])).collect();
        assert!(seen.iter().all(|seen| (seen - volts).abs() < 1e-6), "{name} stays at {volts} V: {seen:?}");
    }
    assert_eq!([table.at("Top.ea", 2e-6), table.at("Top.eb", 2e-6)], [table.at("Top.ea", 0.5e-6), table.at("Top.eb", 0.5e-6)], "no edge is counted");
}

#[test]
fn an_analog_pad_has_no_digital_input() {
    // the pad is held at 3 V, read 1. At 1 µs the digital input is turned off: unknown (2). At 2 µs the source falls to
    // 0 V, a crossing that counts nothing and leaves the level 2. At 3 µs the input is turned on again: the pad's own
    // level, 0, with no edge counted
    let items = "\
module Follower(p: Electrical, in volts: Bit<f64>) {}
analog for Follower { v(p) +> volts; }
module Top() {
    signal pad: Electrical; signal vdd: Electrical;
    signal drive: Bit<u8> = 2; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal level: Bit<u8>; signal edge: Bit<u32>;
    signal held: Bit<f64> = 3.0;
    let rail = Supply(vdd) { volts: 3.3 };
    let source = Follower(pad, held);
    let cell = McuPadCell(drive, pull, sense, watch, level, edge, pad, vdd, gnd);
}
digital for Top {
    on at(0.1u) { watch <- 1; }
    on at(1u) { sense <- 0; }
    on at(2u) { held <- 0.0; }
    on at(3u) { sense <- 1; }
}
";
    let table = PinBench::of("McuPadCell", items).run(4e-6, &["Top.level", "Top.edge"]);
    LevelChanges::assert("the level", &table.changes("Top.level"), &[(0.0, 1), (1e-6, 2), (3e-6, 0)]);
    assert_eq!(table.at("Top.edge", 4e-6), 0.0, "no edge counted");
}

#[test]
fn two_pads_that_fight_are_a_divider_and_a_record_each() {
    // two pads on one net, supply 3.3 V, one high and one low from 1 µs to 3 µs: the net sits at the divider of their
    // `ron`, 1.65 V, and each carries 1.65/25 = 66 mA, over `imax` = 20 mA from ramp·66 mA > 20 mA, that is from 3.03 ns
    // into the 10 ns ramp of the high pad. After `timax` = 1 µs, at 2.00303 µs, each writes one failed `require` and one
    // `overcurrent`
    let items = "\
module Top() {
    signal net: Electrical; signal vdd: Electrical;
    signal up: Bit<u8> = 2; signal down: Bit<u8> = 2; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal la: Bit<u8>; signal ea: Bit<u32>; signal lb: Bit<u8>; signal eb: Bit<u32>;
    let rail = Supply(vdd) { volts: 3.3 };
    let high = McuPadCell(up, pull, sense, watch, la, ea, net, vdd, gnd);
    let low = McuPadCell(down, pull, sense, watch, lb, eb, net, vdd, gnd);
}
digital for Top {
    on at(1u) { up <- 1; down <- 0; }
    on at(3u) { up <- 2; down <- 2; }
}
";
    let (table, records) = PinBench::of("McuPadCell", items).run_records(4e-6, &["Top.net"]);
    let seen = table.at("Top.net", 2.5e-6);
    assert!(PadFormula::close(seen, 1.65), "the divider: {seen} V");
    let amperes = records.of("overcurrent");
    assert_eq!(amperes.iter().map(|(instance, _)| instance.as_str()).collect::<Vec<_>>(), ["Top.high", "Top.low"], "one record a pad: {amperes:?}");
    let wanted = 1e-6 + 10e-9 * 20.0 / 66.0 + 1e-6;
    for (instance, time) in &amperes {
        assert!((time - wanted).abs() < 1e-9, "{instance} reports at {time} s, wanted at {wanted} s");
    }
    assert_eq!(records.requires(), vec![("overcurrent".to_string(), false); 2]);

    // the falling edge of an open-drain pad with 4.7 kΩ and 100 pF peaks at 3.3/25 = 132 mA and is under 20 mA after
    // 25 Ω·100 pF·ln 6.6 = 4.7 ns: no record. A released pad on a 3.3 V source reports nothing either
    let quiet = "\
module Top() {
    signal bus: Electrical; signal held: Electrical; signal vdd: Electrical;
    signal drive: Bit<u8> = 2; signal free: Bit<u8> = 2; signal pull: Bit<u8> = 0; signal sense: Bit<u8> = 1; signal watch: Bit<u8> = 0;
    signal la: Bit<u8>; signal ea: Bit<u32>; signal lb: Bit<u8>; signal eb: Bit<u32>;
    let rail = Supply(vdd) { volts: 3.3 };
    let source = Supply(held) { volts: 3.3 };
    let edge = McuPadCell(drive, pull, sense, watch, la, ea, bus, vdd, gnd);
    let released = McuPadCell(free, pull, sense, watch, lb, eb, held, vdd, gnd);
    let up = Resistor(vdd, bus) { r: 4.7k };
    let trace = Capacitor(bus, gnd) { c: 100p };
}
digital for Top { on at(1u) { drive <- 0; } }
";
    let (_, records) = PinBench::of("McuPadCell", quiet).run_records(4e-6, &["Top.bus"]);
    assert_eq!((records.of("overcurrent"), records.requires()), (Vec::new(), Vec::new()));
}

#[test]
fn two_logic_chips_on_one_net_that_fight_read_unknown() {
    // two digital chips of six pins on one array of nets. Pin 0: both drive high, read 1. Pin 1: high against low, two
    // strong drives, unknown (2). Pin 2: one drives low, the other released, 0. Pin 3: a pull-up against a released pin,
    // 1. Pin 4: a pull-up against a strong low, 0. Pin 5: released on both sides, 2. Both chips read the one net
    let items = "\
module Left(io: McuIo) {
    io.drive[0] = 1; io.drive[1] = 1; io.drive[2] = 0;
    io.pull[3] = 1; io.pull[4] = 1;
}
module Right(io: McuIo) {
    io.drive[0] = 1; io.drive[1] = 0; io.drive[4] = 0;
}
module Top() {
    signal pin: [McuPad; 6];
    let left = McuLogic(pin) { firmware: Left };
    let right = McuLogic(pin) { firmware: Right };
}
";
    let names: Vec<String> = ["left", "right"].iter().flat_map(|chip| (0..6).map(move |pin| format!("Top.{chip}.io.level[{pin}]"))).collect();
    let probes: Vec<&str> = names.iter().map(String::as_str).collect();
    let table = PinBench::of("McuLogic, McuPad, McuIo", items).run(1e-6, &probes);
    for (name, wanted) in names.iter().zip([1.0, 2.0, 0.0, 1.0, 0.0, 2.0].into_iter().cycle()) {
        assert_eq!(table.at(name, 0.5e-6), wanted, "{name}");
    }
}

#[test]
fn one_blink_on_two_chips_has_the_levels_and_edges_of_each() {
    // `Blink` drives GPIO 0 low when it takes it (tick 0) and high after that call and a pass of the loop, at 2 µs. One
    // chip is of 3.3 V with `ron` 25 Ω and `tr` 10 ns, the other of 5 V with 50 Ω and 100 ns, each loaded by 1 kΩ. High
    // levels: 3.3·1000/1025 = 3.219512 V and 5·1000/1050 = 4.761905 V. The pad follows the driver's linear ramp through
    // a resistive load, so it passes half of its level at half of `tr`: at 2.005 µs and at 2.050 µs
    let items = format!(
        "{firmware}\
module Top() {{
    signal first: [Electrical; 18]; signal second: [Electrical; 18];
    signal small: Electrical; signal large: Electrical;
    let low = Supply(small) {{ volts: 3.3 }};
    let high = Supply(large) {{ volts: 5.0 }};
    let one = Mcu(first, [first[8], first[9], first[10], first[11]], [first[16], first[17]], small, small, gnd) {{ firmware: Firmware }};
    let two = Mcu(second, [second[8], second[9], second[10], second[11]], [second[16], second[17]], large, large, gnd) {{ firmware: Firmware, ron: 50.0, tr: 100n }};
    let load = Resistor(first[0], gnd) {{ r: 1k }};
    let other = Resistor(second[0], gnd) {{ r: 1k }};
    signal half: Tracked; signal across: Tracked;
    signal rose: Bit<f64> = 0.0; signal climbed: Bit<f64> = 0.0;
}}
analog for Top {{
    potential(half) +> v(first[0]) - 1.6097560975609757;
    potential(across) +> v(second[0]) - 2.380952380952381;
}}
digital for Top {{
    on above(half) && rose == 0.0 {{ rose <- now(); }}
    on above(across) && climbed == 0.0 {{ climbed <- now(); }}
}}
",
        firmware = PinBench::firmware(McuFixtureLibrary::BLINK)
    );
    let table = PinBench::of("Mcu, McuIo", &items).run(10e-6, &["Top.first[0]", "Top.second[0]", "Top.rose", "Top.climbed"]);
    let one = PadFormula::node(&[(3.3, PadFormula::RON), (0.0, 1e3), (0.0, PadFormula::RLEAK)]);
    let two = PadFormula::node(&[(5.0, 50.0), (0.0, 1e3), (0.0, PadFormula::RLEAK)]);
    for (name, wanted) in [("Top.first[0]", one), ("Top.second[0]", two)] {
        let seen = table.at(name, 5e-6);
        assert!(PadFormula::close(seen, wanted), "{name}: {seen} V, the formula {wanted} V");
    }
    let (rose, climbed) = (table.at("Top.rose", 10e-6), table.at("Top.climbed", 10e-6));
    assert!((rose - 2.005e-6).abs() < 1e-9, "the first chip passes half at {rose} s");
    assert!((climbed - 2.05e-6).abs() < 1e-9, "the second chip passes half at {climbed} s");
}

#[test]
fn a_pad_past_the_description_fails_by_name() {
    let items = format!(
        "{firmware}\
module Top() {{
    signal pad: [Electrical; 18];
    signal vdd: Electrical;
    let rail = Supply(vdd) {{ volts: 3.3 }};
    let mcu = Mcu(pad, [pad[8], pad[9], pad[10], pad[11]], [pad[16], pad[17]], vdd, vdd, gnd) {{ firmware: Firmware }};
}}
",
        firmware = PinBench::firmware(McuFixtureLibrary::PINS)
    );
    let report = PinBench::of("Mcu, McuIo", &items).run_failure(1e-6);
    assert!(report.contains("the chip has no pin 18"), "{report}");
}
