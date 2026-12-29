//! The three circuits, and one transient of one of them as its host reads it.

use piperine_api::{Project, Record, RequestOverrides, RunSink, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;

/// A buck stage: 12 V, a switch driven through a 1 ns edge by a 20 kHz pulse of the logic side at a duty of 0.4, a diode
/// of 100 pF, 100 uH, 22 uF and 5 ohm. The driver bounds the step to a two-hundredth of its edge while it moves.
const BUCK: &str = r#"
use std::spice::diode::Diode;
use std::spice::passive::{Capacitor, Inductor, Resistor};
use std::spice::source::VoltageSource;
use std::spice::switch::VoltageControlledSwitch;

module Pulse(out q: Bit = false) {
    period: f64 = 50u;
    high: f64 = 20u;
}
digital for Pulse {
    on q.changed() { q <- !q after if q { high } else { period - high }; }
}

module Drive(in d: Bit, y: Electrical) {
    let ramp = transition(if d { 5.0 } else { 0.0 }, 0.0, 1n, 1n);
}
analog for Drive {
    i(y) +> (v(y) - ramp) / 50.0;
    if ramp != (if d { 5.0 } else { 0.0 }) { bound_step(5p); }
}

module Buck() {
    signal vin: Electrical;
    signal sw: Electrical;
    signal load: Electrical;
    signal gate: Electrical;
    signal q: Bit;
    let supply = VoltageSource(vin, gnd) { dc: 12.0 };
    let pulse = Pulse(q);
    let drive = Drive(q, gate);
    let s1 = VoltageControlledSwitch(vin, sw, gate, gnd) { vt: 2.5, ron: 50m, roff: 1M };
    let d1 = Diode(gnd, sw) { is: 1u, rs: 0.05, n: 1.05, cjo: 100p, bv: 40.0 };
    let l1 = Inductor(sw, load) { l: 100u };
    let c1 = Capacitor(load, gnd) { c: 22u };
    let r1 = Resistor(load, gnd) { r: 5.0 };
}
digital for Buck {
    on q.changed() { emit("level", value: q); }
}
"#;

/// A ring of five MOS1 inverters with 20 fF on each node, started away from its balance.
const RING: &str = r#"
use std::spice::mosfet::{Mos1, MosfetPolarity};
use std::spice::passive::Capacitor;
use std::spice::source::VoltageSource;

alias Nch = Mos1 { vto: 0.7, kp: 110u, gamma: 0.4, lambda: 0.04, phi: 0.7, cgso: 0.3n, cgdo: 0.3n, tox: 9n };
alias Pch = Mos1 { polarity: MosfetPolarity::Pmos, vto: -0.7, kp: 50u, gamma: 0.57, lambda: 0.05, phi: 0.8, cgso: 0.3n, cgdo: 0.3n, tox: 9n };

module Ring() {
    signal vdd: Electrical;
    signal n0: Electrical = 0.0;
    signal n1: Electrical = 3.3;
    signal n2: Electrical = 0.0;
    signal n3: Electrical = 3.3;
    signal n4: Electrical = 0.0;
    let supply = VoltageSource(vdd, gnd) { dc: 3.3 };
    let mn0 = Nch(n1, n0, gnd, gnd) { w: 2u, l: 0.5u };
    let mp0 = Pch(n1, n0, vdd, vdd) { w: 4u, l: 0.5u };
    let c0 = Capacitor(n1, gnd) { c: 20f };
    let mn1 = Nch(n2, n1, gnd, gnd) { w: 2u, l: 0.5u };
    let mp1 = Pch(n2, n1, vdd, vdd) { w: 4u, l: 0.5u };
    let c1 = Capacitor(n2, gnd) { c: 20f };
    let mn2 = Nch(n3, n2, gnd, gnd) { w: 2u, l: 0.5u };
    let mp2 = Pch(n3, n2, vdd, vdd) { w: 4u, l: 0.5u };
    let c2 = Capacitor(n3, gnd) { c: 20f };
    let mn3 = Nch(n4, n3, gnd, gnd) { w: 2u, l: 0.5u };
    let mp3 = Pch(n4, n3, vdd, vdd) { w: 4u, l: 0.5u };
    let c3 = Capacitor(n4, gnd) { c: 20f };
    let mn4 = Nch(n0, n4, gnd, gnd) { w: 2u, l: 0.5u };
    let mp4 = Pch(n0, n4, vdd, vdd) { w: 4u, l: 0.5u };
    let c4 = Capacitor(n0, gnd) { c: 20f };
}
"#;

/// An LC tank of 1 MHz and Q 100, struck by its initial voltage.
const TANK: &str = r#"
use std::spice::passive::{Capacitor, Inductor, Resistor};

module Tank() {
    signal a: Electrical = 1.0;
    signal b: Electrical;
    let l1 = Inductor(b, gnd) { l: 15.9155u };
    let r1 = Resistor(a, b) { r: 1.0 };
    let c1 = Capacitor(a, gnd) { c: 1.59155n };
}
"#;

/// One of the three circuits with the span of its run.
#[derive(Clone, Copy)]
pub struct Circuit {
    /// Its source text.
    source: &'static str,
    /// Its top module.
    top: &'static str,
    /// The node the run prints.
    node: &'static str,
    /// The stop time, in seconds.
    pub stop: f64,
    /// The largest step, in seconds, where the default of the stop over 100 does not serve.
    max_step: Option<f64>,
}

impl Circuit {
    /// Ten periods of the buck stage.
    pub const BUCK: Circuit = Circuit { source: BUCK, top: "Buck", node: "load", stop: 500e-6, max_step: None };
    /// Six periods of the ring.
    pub const RING: Circuit = Circuit { source: RING, top: "Ring", node: "n0", stop: 5e-9, max_step: None };
    /// Twenty periods of the tank.
    pub const TANK: Circuit = Circuit { source: TANK, top: "Tank", node: "a", stop: 20e-6, max_step: Some(250e-9) };

    /// The transient of this circuit, run to its stop.
    pub fn run(&self) -> Ran {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("circuit.msl");
        std::fs::write(&file, self.source).expect("the source is written");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some(self.top.into()),
            stop: Some(self.stop),
            max_step: self.max_step,
            print: vec![self.node.into()],
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut records = Records::default();
        let table = session.run(&mut records).unwrap_or_else(|f| panic!("{f}"));
        Ran { table, records: records.kept, session }
    }
}

/// The records a run hands.
#[derive(Default)]
struct Records {
    /// Each record, in order.
    kept: Vec<Record>,
}

impl RunSink for Records {
    fn record(&mut self, record: &Record) {
        self.kept.push(record.clone());
    }
}

/// A finished run: its table, its records and the session that ran it.
pub struct Ran {
    /// The table: the time and the printed node.
    table: Table,
    /// The records, in order.
    pub records: Vec<Record>,
    /// The session, for its outcome.
    pub session: Session,
}

impl Ran {
    /// The accepted steps, the attempts the truncation test rejected and those Newton did.
    pub fn steps(&self) -> (usize, usize, usize) {
        let statistics = self.session.outcome().statistics.as_ref().expect("a transient leaves its statistics");
        let analog = statistics.analog();
        (analog.steps_accepted, analog.rejected_truncation, analog.rejected_newton)
    }

    /// The FNV-1a of the bits of every cell of the table and of the instant of every record.
    pub fn fingerprint(&self) -> u64 {
        let cells = self.table.rows.iter().flat_map(|row| row.iter().map(Ran::real));
        let instants = self.records.iter().map(|record| record.time.expect("a record of a transient has an instant"));
        cells.chain(instants).flat_map(|value| value.to_bits().to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
    }

    /// The number of a cell.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("the table holds numbers, not {other:?}"),
        }
    }
}
