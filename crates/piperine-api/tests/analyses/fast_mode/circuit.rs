//! The circuits, and one transient of one of them as its host reads it.

use piperine_api::{At, Failure, HostValue, Project, Record, RequestOverrides, RunSink, RunSpec, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_solver::prelude::FastCounts;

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

/// The tank with a watch on the node, a record at every rising zero of its voltage, and a step bound of 1 ns.
const WATCHED_TANK: &str = r#"
use std::spice::passive::{Capacitor, Inductor, Resistor};

module Tank() {
    signal a: Electrical = 1.0;
    signal b: Electrical;
    signal over: Tracked;
    let rises = above(over);
    let l1 = Inductor(b, gnd) { l: 15.9155u };
    let r1 = Resistor(a, b) { r: 1.0 };
    let c1 = Capacitor(a, gnd) { c: 1.59155n };
}
analog for Tank {
    potential(over) +> v(a);
    bound_step(1n);
}
digital for Tank {
    on rises { emit("zero", v: v(a)); }
}
"#;

/// An exponential of 25 mV with no limiting behind 1 ohm, on a sine of 2 V: Newton does not reach it from far away.
const STEEP: &str = r#"
use std::spice::passive::{Capacitor, Resistor};
use std::spice::source::{VoltageSource, sine};

module Exponential(p: Electrical, n: Electrical) {}
analog for Exponential {
    i(p, n) +> 1e-14 * ((v(p, n) / 5m).exp() - 1.0);
}

module Steep() {
    signal input: Electrical;
    signal a: Electrical;
    let v1 = VoltageSource(input, gnd) { waveform: sine { vo: 0.0, va: 100.0, freq: 1k } };
    let r1 = Resistor(input, a) { r: 1.0 };
    let d1 = Exponential(a, gnd);
    let c1 = Capacitor(a, gnd) { c: 1u };
}
"#;

/// A sine of 430 kHz that begins at 2 s into 1 kohm and 100 pF, with a comparator whose level it never reaches: from 2 s
/// neighbouring times are 0.44 fs apart, so a step asked at the floor comes out more than a tick longer than it.
const LATE_SINE: &str = r#"
use std::convert::A2D;
use std::spice::passive::{Capacitor, Resistor};
use std::spice::source::{VoltageSource, sine};

module Late() {
    signal input: Electrical;
    signal a: Electrical;
    signal over: Bit;
    let v1 = VoltageSource(input, gnd) { waveform: sine { vo: 0.0, va: 5.0, freq: 430k, td: 2.0 } };
    let r1 = Resistor(input, a) { r: 1k };
    let c1 = Capacitor(a, gnd) { c: 100p };
    let watch = A2D(a, over) { vth: 100.0 };
}
"#;

/// One of the circuits with the span of its run.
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
    /// What a run that gives no fast step makes, as the commit before the fast transient made it; `None` where no test holds it.
    pin: Option<Pin>,
}

/// The accepted steps, the attempts the truncation test rejected, those Newton did, and the [`Ran::fingerprint`] of a run.
type Pin = ((usize, usize, usize), u64);

impl Circuit {
    /// Ten periods of the buck stage.
    pub const BUCK: Circuit = Circuit { source: BUCK, top: "Buck", node: "load", stop: 500e-6, max_step: None, pin: Some(((10715, 14, 0), 12268012480816243314)) };
    /// Six periods of the ring.
    pub const RING: Circuit = Circuit { source: RING, top: "Ring", node: "n0", stop: 5e-9, max_step: None, pin: Some(((1792, 0, 0), 11208374355168240982)) };
    /// Twenty periods of the tank.
    pub const TANK: Circuit = Circuit { source: TANK, top: "Tank", node: "a", stop: 20e-6, max_step: Some(250e-9), pin: Some(((1796, 1, 0), 13735190129253139515)) };

    /// The tank with its watch and its bound.
    pub const WATCHED_TANK: Circuit = Circuit { source: WATCHED_TANK, pin: None, ..Circuit::TANK };

    /// A millisecond of the sine that begins at 2 s.
    pub const LATE_SINE: Circuit = Circuit { source: LATE_SINE, top: "Late", node: "a", stop: 2.001, max_step: None, pin: None };

    /// Two periods of the steep element.
    pub const STEEP: Circuit = Circuit { source: STEEP, top: "Steep", node: "a", stop: 2e-3, max_step: None, pin: None };

    /// The fast step of a run that says `fast` and no step (LF-F11).
    pub fn default_fast_step(&self) -> f64 {
        self.stop / 1000.0
    }

    /// The normal transient of this circuit, run to its stop: bit for bit the pinned one (LF-F6), which counts and says
    /// nothing of a fast run.
    pub fn run(&self) -> Ran {
        let ran = Circuit::finish(self.open(None));
        assert_eq!(Some((ran.steps(), ran.fingerprint())), self.pin, "the normal run of `{}`", self.top);
        assert_eq!(ran.fast(), FastCounts::default());
        assert!(ran.session.outcome().fast.is_none() && ran.table_fast_step().is_none());
        ran
    }

    /// The transient of this circuit with the fast step `fast_step`.
    pub fn run_at(&self, fast_step: f64) -> Ran {
        Circuit::finish(self.open(Some(fast_step)))
    }

    /// The transient of this circuit, fast at `fast_step`, in which the host writes `value` to `path` at `time`.
    pub fn run_writing(&self, fast_step: f64, path: &str, value: f64, time: f64) -> Ran {
        let mut session = self.open(Some(fast_step));
        session.set(path, HostValue::Real(value), At::Time(time)).unwrap_or_else(|f| panic!("{f}"));
        Circuit::finish(session)
    }

    /// The session of the transient of this circuit, fast at `fast_step` or normal.
    fn open(&self, fast_step: Option<f64>) -> Session {
        self.open_with(|overrides| overrides.fast_step = fast_step)
    }

    /// The session of the request of this circuit that `change` makes of its transient.
    pub fn open_with(&self, change: impl FnOnce(&mut RequestOverrides)) -> Session {
        let requested = self.request(change);
        let spec = requested.spec.unwrap_or_else(|f| panic!("{f}"));
        Session::open(&requested.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// What the host answers to the request of this circuit that `change` makes of its transient.
    pub fn request(&self, change: impl FnOnce(&mut RequestOverrides)) -> Requested {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("circuit.msl");
        std::fs::write(&file, self.source).expect("the source is written");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let mut overrides = RequestOverrides {
            analysis: Some("transient".into()),
            top: Some(self.top.into()),
            stop: Some(self.stop),
            max_step: self.max_step,
            print: vec![self.node.into()],
            ..RequestOverrides::default()
        };
        change(&mut overrides);
        let spec = project.request(None, &overrides);
        Requested { project, spec, _directory: dir }
    }

    /// Runs `session` to its stop.
    pub fn finish(mut session: Session) -> Ran {
        let mut records = Records::default();
        let table = session.run(&mut records).unwrap_or_else(|f| panic!("{f}"));
        Ran { table, records: records.kept, session }
    }
}

/// A circuit's project and the request made of it, or the refusal.
pub struct Requested {
    /// The project of the circuit's source.
    project: Project,
    /// The request, or why it is refused.
    pub spec: Result<RunSpec, Failure>,
    /// The directory of the source, removed with this.
    _directory: tempfile::TempDir,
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

    /// What the run did not check.
    pub fn fast(&self) -> FastCounts {
        self.session.outcome().statistics.as_ref().expect("a transient leaves its statistics").analog().fast
    }

    /// The `(time, value)` of each row.
    pub fn wave(&self) -> Vec<(f64, f64)> {
        self.table.rows.iter().map(|row| (Ran::real(&row[0]), Ran::real(&row[1]))).collect()
    }

    /// The fast step the run's table says.
    pub fn table_fast_step(&self) -> Option<f64> {
        self.table.fast_step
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
