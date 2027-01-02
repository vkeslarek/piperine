//! Scope: the values of an `analog` body that read params alone (`.specs/features/spec-closure/params-once.md`), run from
//! source: each change of what they read (a param, a point of a sweep, the temperature, the kind of the analysis) computes them
//! again and nothing else does, a fault they hold is raised where they are read, a derivative by a param goes through them, and each instance and each thread has its own.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, status};
use piperine_abi::shape::builder::SharedShape;
use piperine_abi::shape::index::{DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_ir::BodyId;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::host::HostRun;
use piperine_parity::project::{ParityProject, Running};
use piperine_plan::{BodyPlan, Modules, PlanNetlist};
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, AnalogVariable, AnalysisContext, CircuitInstance, NodeIdentifier, NoiseAnalysisOptions, ParamValue, PoleZeroOptions, SpOptions,
    SpPort, TransferFunctionAnalysisOptions, TransferInput, TransientAnalysisOptions,
};

/// A bench of one device `d` from `o` to ground, fed by 1 V through 1 kOhm.
struct DeviceBench {
    /// The directory that holds the source.
    directory: tempfile::TempDir,
}

impl DeviceBench {
    /// The bench whose device is the module `Device(a: Electrical)` of `device`.
    fn new(device: &str) -> DeviceBench {
        Self::placing(device, "signal o: Electrical; let series = Series(s, o); let d = Device(o);")
    }

    /// The bench of the modules `devices` whose top places the feed at `s`, then `placed`.
    fn placing(devices: &str, placed: &str) -> DeviceBench {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let text = format!(
            "module Feed(s: Electrical) {{ volts: f64 = 1.0; }}
            analog for Feed {{ v(s, gnd) +> volts + ac_stim(1.0); }}
            module Series(p: Electrical, n: Electrical) {{ r: f64 = 1000.0; }}
            analog for Series {{ i(p, n) +> v(p, n) / r; }}
            {devices}
            module Bench() {{
                signal s: Electrical;
                let feed = Feed(s);
                {placed}
            }}"
        );
        std::fs::write(directory.path().join("bench.msl"), text).expect("the design is written");
        DeviceBench { directory }
    }

    /// The bench, compiled and bound.
    fn running(&self) -> Running {
        let path: PathBuf = self.directory.path().join("bench.msl");
        ParityProject::new(&path).compile("Bench").unwrap_or_else(|rejection| panic!("{rejection}"))
    }

    /// The node `o` of `running`.
    fn output(running: &Running) -> NodeIdentifier {
        NodeIdentifier::Anonymous(running.ir.node_at("Bench.o").expect("the node o").id().index())
    }

    /// `v(o)` at the operating point of `running`, or the text of the fault.
    fn operating_point(running: &mut Running) -> Result<f64, String> {
        let node = Self::output(running);
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().map_err(|error| error.to_string())?;
        Ok(solved.get_node(&node).expect("v(o)"))
    }

    /// Sets the param `param` of the instance `path` of `running` to `value`.
    fn set(running: &mut Running, path: &str, param: &str, value: f64) {
        running.circuit.set(path, param, ParamValue::Real(value)).unwrap_or_else(|error| panic!("set {path}.{param}: {error}"));
    }

    /// Asserts that `v(o)` is the divider of a device of conductance `g` below 1 kOhm: `1 / (1 + 1000 g)`.
    fn assert_divider(quantity: &str, g: f64, actual: f64) {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("a device of a prepared conductance", quantity, Coordinate::OperatingPoint), 1.0 / (1.0 + 1000.0 * g), actual);
    }

    /// Whether the body `Device` of `running` prepares a value.
    fn prepares(running: &Running) -> bool {
        Self::prepares_in(running, "Device")
    }

    /// Whether the body `name` of `running` prepares a value.
    fn prepares_in(running: &Running, name: &str) -> bool {
        let body = running.ir.bodies().find(|body| body.name() == name).unwrap_or_else(|| panic!("no body {name}"));
        !BodyPlan::build(body).unwrap_or_else(|error| panic!("{name}: {error:?}")).prepared().is_empty()
    }

    /// The derivative of `v(o)` by the param `param` of the device: as `sens` gives it.
    fn derivative(&self, param: &str) -> f64 {
        let run = HostRun::of(&self.directory.path().join("bench.msl"), "params once", "sens").keys(|keys| {
            keys.top = Some("Bench".into());
            keys.with_respect_to = vec![format!("d.{param}")];
            keys.print = vec!["o".into()];
        });
        HostRun::real(&HostRun::row(&run.table(), &format!("Bench.d.{param}"))[1])
    }
}

/// Devices compiled as one design, device `k` at the node `o<k>` below 1 kOhm from 1 V: each is a block and the conductance it
/// has by hand, in mS.
struct DeviceRow<'c> {
    /// The items and the params every device has.
    items: &'c str,
    /// The params of every device.
    params: &'c str,
    /// The block and the conductance of each.
    devices: &'c [(&'c str, f64)],
}

impl DeviceRow<'_> {
    /// The row, compiled and bound; each device prepares a value.
    fn running(&self) -> Running {
        let modules: Vec<String> = (0..).zip(self.devices).map(|(k, (block, _))| format!("module Device{k}(a: Electrical) {{ {} }}\nanalog for Device{k} {{ {block} }}", self.params)).collect();
        let placed: Vec<String> = (0..self.devices.len()).map(|k| format!("signal o{k}: Electrical; let series{k} = Series(s, o{k}); let d{k} = Device{k}(o{k});")).collect();
        let running = DeviceBench::placing(&format!("{}\n{}", self.items, modules.join("\n")), &placed.join("\n")).running();
        for (k, (block, _)) in self.devices.iter().enumerate() {
            assert!(DeviceBench::prepares_in(&running, &format!("Device{k}")), "a value is prepared: {block}");
        }
        running
    }

    /// Asserts that the operating point of `running` is the one of the conductances.
    fn assert(&self, running: &mut Running) {
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().unwrap_or_else(|error| panic!("the operating point solves: {error}"));
        for (k, (block, millisiemens)) in self.devices.iter().enumerate() {
            let node = NodeIdentifier::Anonymous(running.ir.node_at(&format!("Bench.o{k}")).expect("the node of the device").id().index());
            DeviceBench::assert_divider(block, millisiemens * 1e-3, solved.get_node(&node).expect("the potential of the device"));
        }
    }
}

#[test]
fn a_local_written_between_its_reads_gives_each_read_the_value_it_had_there() {
    // `s` is 2 before the write that multiplies it by 3. Each block reads it before the write and after it, with the write in the
    // list of the reads, in an arm (one taken, one not), in a loop (54 after three), in a loop that contributes, in the argument of
    // a call (6 passed, 12 given), in a part of a tuple and in the contribution itself
    let row = DeviceRow {
        items: "fn doubled(x: f64) -> f64 { x + x }",
        params: "r: f64 = 4.0; l: f64 = 3.0;",
        devices: &[
            ("let s = r.sqrt(); i(a, gnd) +> v(a) * 1.0e-3 * s; s = s * l; i(a, gnd) +> v(a) * 1.0e-3 * s;", 2.0 + 6.0),
            ("let s = r.sqrt(); i(a, gnd) +> v(a) * 1.0e-3 * s; if r > 1.0 { s = s * l; } i(a, gnd) +> v(a) * 1.0e-3 * s; if r > 10.0 { s = 0.0; } i(a, gnd) +> v(a) * 1.0e-3 * s;", 2.0 + 6.0 + 6.0),
            ("let s = r.sqrt(); i(a, gnd) +> v(a) * 1.0e-3 * s; for k in 0..3 { s = s * l; } i(a, gnd) +> v(a) * 1.0e-3 * s;", 2.0 + 54.0),
            ("for k in 0..2 { let s = r.sqrt(); i(a, gnd) +> v(a) * 1.0e-3 * s; s = s * l; i(a, gnd) +> v(a) * 1.0e-3 * s; }", 2.0 * (2.0 + 6.0)),
            ("let s = r.sqrt(); i(a, gnd) +> v(a) * 1.0e-3 * s; let t = doubled({ s = s * l; s }); i(a, gnd) +> v(a) * 1.0e-3 * s; i(a, gnd) +> v(a) * 1.0e-3 * t;", 2.0 + 6.0 + 12.0),
            ("let p = (r.sqrt(), l); i(a, gnd) +> v(a) * 1.0e-3 * p.0; p.0 = p.0 * l; i(a, gnd) +> v(a) * 1.0e-3 * p.0;", 2.0 + 6.0),
            ("let s = r.sqrt(); i(a, gnd) +> v(a) * 1.0e-3 * s; i(a, gnd) +> v(a) * 1.0e-3 * doubled({ s = s * l; s }); i(a, gnd) +> v(a) * 1.0e-3 * s;", 2.0 + 12.0 + 6.0),
        ],
    };
    row.assert(&mut row.running());
}

#[test]
fn a_value_a_test_keeps_from_faulting_faults_no_run_that_does_not_reach_it() {
    // each block guards a read that faults without its test: the payload of an absent `Option`, of another variant and of the
    // temperature a run does not set, an element past the end, a quotient by zero, an `unwrap` of nothing. The function takes the
    // other arm, whose conductance is the one by hand; the second row holds the values the tests let through
    let items = "enum Mode { Idle, Fixed(f64), Scaled(f64, f64) }";
    let params = "absent: Option<f64> = None; given: Option<f64> = Some(4.0); l: f64 = 2.0; idle: Mode = Mode::Idle; fixed: Mode = Mode::Fixed(3.0); past: u32 = 5; zero: i32 = 0; three: i32 = 3;";
    let guarded = DeviceRow {
        items,
        params,
        devices: &[
            ("match absent { Some(x) => { i(a, gnd) +> v(a) / (x * l); } None => { i(a, gnd) +> v(a) * 1.0e-3; } }", 1.0),
            ("match idle { Mode::Idle => { i(a, gnd) +> v(a) * 2.0e-3; } Mode::Fixed(g) => { i(a, gnd) +> v(a) * (g * l); } Mode::Scaled(g, k) => { i(a, gnd) +> v(a) * (g * k * l); } }", 2.0),
            ("if let Some(t) = temperature() { i(a, gnd) +> v(a) * (t / 300.0 * 1.0e-3); } else { i(a, gnd) +> v(a) * 3.0e-3; }", 3.0),
            ("let w = [l, l * l]; if past < 2 { i(a, gnd) +> v(a) * (w[past as usize] * l); } else { i(a, gnd) +> v(a) * 4.0e-3; }", 4.0),
            ("if zero != 0 { i(a, gnd) +> v(a) * ((12 / zero) as f64 * l); } else { i(a, gnd) +> v(a) * 5.0e-3; }", 5.0),
            ("if absent.is_some() { i(a, gnd) +> v(a) * (absent.unwrap() * l); } else { i(a, gnd) +> v(a) * 6.0e-3; }", 6.0),
        ],
    };
    guarded.assert(&mut guarded.running());
    let reached = DeviceRow {
        items,
        params,
        devices: &[
            ("match given { Some(x) => { i(a, gnd) +> v(a) / (x * l * 125.0); } None => { i(a, gnd) +> v(a); } }", 1.0),
            ("match fixed { Mode::Idle => { i(a, gnd) +> v(a); } Mode::Fixed(g) => { i(a, gnd) +> v(a) * (g * l * 1.0e-3); } Mode::Scaled(g, k) => { i(a, gnd) +> v(a) * (g * k * l); } }", 6.0),
            ("if let Some(t) = temperature() { i(a, gnd) +> v(a) * (t / 300.0 * 1.0e-3); } else { i(a, gnd) +> v(a); }", 1.5),
            ("if three != 0 { i(a, gnd) +> v(a) * ((12 / three) as f64 * 1.0e-3); } else { i(a, gnd) +> v(a); }", 4.0),
        ],
    };
    let mut running = reached.running();
    running.circuit.set_temperature(450.0);
    reached.assert(&mut running);
}

/// Functions that a run of params past what they are for would never end: `paths(200)` makes about 2^138 calls and
/// `exact(1000000)` 10^12 iterations, each loop under its bound.
const LONG_FUNCTIONS: &str = "fn paths(n: u32) -> f64 { if n < 2 { 1.0 } else { paths(n - 1) + paths(n - 2) } }
    fn exact(n: u32) -> f64 { let sum = 0.0; for j in 0..n { for k in 0..n { sum += 1.0 / ((j + k + 1) as f64); } } sum }";

#[test]
fn long_code_whose_place_is_not_reached_does_not_run() {
    // each device guards a call that would never end by a test of a param or of the potential, 1 V at most, and the run ends at
    // once with the conductance of the other arm; in the last one the test holds and `paths(4)` is 5
    let row = DeviceRow {
        items: LONG_FUNCTIONS,
        params: "n: u32 = 200; many: u32 = 1000000; few: u32 = 4; r: f64 = 4.0;",
        devices: &[
            ("if n <= 20 { i(a, gnd) +> v(a) * paths(n); } else { i(a, gnd) +> v(a) * 1.0e-3; }", 1.0),
            ("if many <= 64 { i(a, gnd) +> v(a) * exact(many); } else { i(a, gnd) +> v(a) * 2.0e-3; }", 2.0),
            ("if v(a) > 10.0 { i(a, gnd) +> v(a) * paths(n); } i(a, gnd) +> v(a) * (1.5e-3 * r.sqrt());", 3.0),
            ("if v(a) > 10.0 { let g = exact(many); i(a, gnd) +> v(a) * g; } i(a, gnd) +> v(a) * (2.0e-3 * r.sqrt());", 4.0),
            ("if few <= 20 { i(a, gnd) +> v(a) * (1.0e-3 * paths(few)); } else { i(a, gnd) +> v(a); }", 5.0),
        ],
    };
    row.assert(&mut row.running());
}

#[test]
fn what_an_ac_stim_is_given_takes_no_part_in_an_operating_point() {
    // a small-signal sweep alone evaluates the arguments of `ac_stim`: under `op` the division by zero of the first is no fault,
    // though `paths(4)`, which is 5, runs after it, and the recursion of the second, which would never end, does not run
    let row = DeviceRow {
        items: LONG_FUNCTIONS,
        params: "k: i32 = 0; n: u32 = 200; few: u32 = 4; r: f64 = 4.0;",
        devices: &[
            ("i(a, gnd) +> ac_stim((12 / k) as f64 * 2.0); i(a, gnd) +> v(a) * (1.0e-3 * paths(few));", 5.0),
            ("i(a, gnd) +> v(a) * (0.5e-3 * r.sqrt()) + ac_stim(paths(n));", 1.0),
        ],
    };
    row.assert(&mut row.running());
}

#[test]
fn long_code_after_a_fault_or_a_refused_param_does_not_run() {
    // the panic comes before the double sum of 10^12 terms, so its message comes at once; at n = 2 the sum is
    // `1 + 1/2 + 1/2 + 1/3 = 7/3`, in mS
    let bench = DeviceBench::new(&format!(
        "use std::core::panic;
        {LONG_FUNCTIONS}
        module Device(a: Electrical) {{ n: u32 = 1000000; }}
        analog for Device {{ if n > 64 {{ panic(\"n is too large\"); }} let g = exact(n); i(a, gnd) +> v(a) * g * 1.0e-3; }}"
    ));
    let mut running = bench.running();
    let message = DeviceBench::operating_point(&mut running).expect_err("n is too large");
    assert!(message.contains("n is too large"), "{message}");
    running.circuit.set("Bench.d", "n", ParamValue::Integer(2)).expect("n = 2 is taken");
    DeviceBench::assert_divider("v(o) at n = 2", 7.0 / 3.0 * 1e-3, DeviceBench::operating_point(&mut running).expect("the operating point solves"));

    // a `where` refuses 200 before anything runs on it, and the param keeps its 10: `paths(10)` is 89
    let bench = DeviceBench::new(&format!("{LONG_FUNCTIONS}\nmodule Device(a: Electrical) {{ n: u32 = 10 where n <= 20; }} analog for Device {{ i(a, gnd) +> v(a) * (1.0e-5 * paths(n)); }}"));
    let mut running = bench.running();
    assert!(running.circuit.set("Bench.d", "n", ParamValue::Integer(200)).is_err(), "200 fails the `where`");
    DeviceBench::assert_divider("v(o) at n = 10", 89.0e-5, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
}

#[test]
fn a_value_an_analog_and_a_digital_function_read_is_one() {
    // `g = 1 / r` is read by the block, from the pin, and by a drive, which computes it in place: the device conducts `g` twice
    let bench = DeviceBench::new(
        "module Device(a: Electrical) { r: f64 = 1000.0; let g = 1.0 / (r * r).sqrt(); signal level: Bit<f64>; level = g * 1000.0; }
        analog for Device { i(a, gnd) +> v(a) * g + v(a) * level * 1.0e-3; }",
    );
    let mut running = bench.running();
    assert!(DeviceBench::prepares(&running), "g is prepared");
    for r in [1000.0, 250.0, 4000.0] {
        DeviceBench::set(&mut running, "Bench.d", "r", r);
        DeviceBench::assert_divider(&format!("v(o) at r = {r}"), 2.0 / r, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
    }
}

#[test]
fn a_nan_operand_of_min_and_max_gives_the_other_prepared_or_not() {
    // H.2 rule 3: `(l - l) / (l - l)` is NaN. The first two blocks choose among params, in the computation; the others hold
    // `v(a) - v(a)`, zero, in one operand, so the function Newton evaluates chooses, with the NaN on either side
    let row = DeviceRow {
        items: "",
        params: "r: f64 = 2.0; l: f64 = 3.0;",
        devices: &[
            ("i(a, gnd) +> v(a) * (1.0e-3 * r.min((l - l) / (l - l)));", 2.0),
            ("i(a, gnd) +> v(a) * (1.0e-3 * ((l - l) / (l - l)).max(r));", 2.0),
            ("i(a, gnd) +> v(a) * 1.0e-3 * (v(a) - v(a) + r).min((l - l) / (l - l));", 2.0),
            ("i(a, gnd) +> v(a) * 1.0e-3 * (v(a) - v(a) + r).max((l - l) / (l - l));", 2.0),
            ("i(a, gnd) +> v(a) * 1.0e-3 * ((l - l) / (l - l)).min(v(a) - v(a) + l);", 3.0),
            ("i(a, gnd) +> v(a) * 1.0e-3 * ((l - l) / (l - l)).max(v(a) - v(a) + l);", 3.0),
        ],
    };
    row.assert(&mut row.running());
}

#[test]
fn a_sensitivity_sees_what_the_cone_computes_from_the_param() {
    // the device conducts `g = 1 / r`, which a drive computes from the param: `v(o) = r / (r + 1000)`, so by `r` it is
    // `1000 / (r + 1000)^2 = 2.5e-4` at 1000. The block reads `g` alone, so a derivative that moved only the param's own
    // slot of the analog side would be 0
    let bench = DeviceBench::new("module Device(a: Electrical) { r: f64 = 1000.0; signal g: Bit<f64>; g = 1.0 / r; } analog for Device { i(a, gnd) +> v(a) * g; }");
    let at = Point::new("a drive over a param", "d v(o) / d r", Coordinate::OperatingPoint);
    ToleranceContract::SENSITIVITY.assert(&at, 2.5e-4, bench.derivative("r"));
}

#[test]
fn a_derivative_by_a_param_goes_through_a_prepared_value() {
    // `g = 1 / |r|` is prepared, so the block reads `r` nowhere: `v(o) = r / (r + 1000)`, and by `r` it is
    // `1000 / (r + 1000)^2 = 2.5e-4` at 1000. In the second device `r` is read in the block too, through one operation: the
    // conductance is `1 / r + 1 / r` and `v(o) = r / (r + 2000)`, by `r` `2000 / (r + 2000)^2 = 2.2222e-4`
    for (block, derivative) in [("i(a, gnd) +> v(a) * g;", 2.5e-4), ("i(a, gnd) +> v(a) * g + v(a) / r;", 2000.0 / (3000.0 * 3000.0))] {
        let bench = DeviceBench::new(&format!("module Device(a: Electrical) {{ r: f64 = 1000.0; }} analog for Device {{ let g = 1.0 / (r * r).sqrt(); {block} }}"));
        assert!(DeviceBench::prepares(&bench.running()), "g is prepared");
        let at = Point::new("a prepared conductance", block, Coordinate::OperatingPoint);
        ToleranceContract::SENSITIVITY.assert(&at, derivative, bench.derivative("r"));
    }
}

#[test]
fn a_value_of_each_width_is_stored_with_every_bit() {
    // the struct is passed whole, so the pin holds each field at its own type. `h + 1` is a tie of `f16` at 2048, which rounds to
    // 2048; `q + 1` is exact in `f128`, and `(q + 1) - 1e20` is 1 where an `f64` on the way would leave 0; the block reads
    // `2 + 1 + 4 + 11 + 0.5` mS. The loop of the second device reads each element of an array of
    // `f16` and of one of `f128` at its own bytes: `(2 + 0) + (2 + 1) + (1 + 2)` mS
    let row = DeviceRow {
        items: "struct Widths { half: f16, quad: f128, flag: bool, count: u16, single: f32 }
        fn widths(h: f16, q: f128, n: u16, s: f32) -> Widths { Widths { half: h + 1.0, quad: q + 1.0, flag: n > 3, count: n * 2 + 1, single: s * 2.0 } }
        fn drawn(w: Widths, x: f64) -> f64 {
            let sum = (w.half as f64 - 2046.0) + ((w.quad - 1.0e20) as f64) + (w.count as f64) + (w.single as f64);
            x * 1.0e-3 * (if w.flag { sum + 4.0 } else { sum })
        }",
        params: "h: f16 = 2048.0; q: f128 = 1.0e20; n: u16 = 5; s: f32 = 0.25;",
        devices: &[
            ("i(a, gnd) +> drawn(widths(h, q, n, s), v(a));", 18.5),
            ("let halves = [h, h + 1.0, h - 1.0]; let quads = [q, q + 1.0, q + 2.0]; let sum = 0.0; for k in 0..3 { sum += v(a) * 1.0e-3 * ((halves[k] as f64 - 2046.0) + ((quads[k] - 1.0e20) as f64)); } i(a, gnd) +> sum;", 8.0),
        ],
    };
    row.assert(&mut row.running());
}

#[test]
fn each_instance_of_an_array_has_its_own_values() {
    // three devices of one body, of 1, 2 and 3 kOhm; a `set` of the second computes its values and leaves those of the others
    let bench = DeviceBench::placing(
        "module Device(a: Electrical) { r: f64 = 1000.0; } analog for Device { let g = 1.0 / (r * r).sqrt(); i(a, gnd) +> v(a) * g; }",
        "signal o: [Electrical; 3]; for k in 0..3 { let series = Series(s, o[k]); let bank = Device { r: 1000.0 * ((k + 1) as f64) }(o[k]); }",
    );
    let mut running = bench.running();
    assert!(DeviceBench::prepares(&running), "g is prepared");
    for resistances in [[1000.0, 2000.0, 3000.0], [1000.0, 250.0, 3000.0]] {
        DeviceBench::set(&mut running, "Bench.bank[1]", "r", resistances[1]);
        let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        for (k, r) in resistances.into_iter().enumerate() {
            let node = NodeIdentifier::Anonymous(running.ir.node_at(&format!("Bench.o[{k}]")).expect("a node of the array").id().index());
            DeviceBench::assert_divider(&format!("v(o[{k}]) at r = {r}"), 1.0 / r, solved.get_node(&node).expect("the potential of the device"));
        }
    }
}

#[test]
fn runs_on_several_threads_keep_their_own_values_and_faults() {
    // four threads run the design at once, each with a circuit of its own, eight values of `r` each. On two of them `r` is
    // negative, so the pin holds the fault of the `let` under `v(a) > 2`, which 1 V does not reach and 50 V does
    let bench = DeviceBench::new(
        "use std::core::panic;
        module Device(a: Electrical) { r: f64 = 1000.0; }
        analog for Device {
            if v(a) > 2.0 { let extra = if r < 0.0 { panic(\"r is negative\") } else { r.sqrt() * 1.0e-6 }; i(a, gnd) +> v(a) * extra; }
            i(a, gnd) +> v(a) / (r * r).sqrt();
        }",
    );
    assert!(DeviceBench::prepares(&bench.running()), "the conductance is prepared");
    std::thread::scope(|scope| {
        for thread in 0..4 {
            let bench = &bench;
            scope.spawn(move || {
                let sign = if thread % 2 == 0 { 1.0 } else { -1.0 };
                let mut running = bench.running();
                for step in 1..=8 {
                    let r = f64::from(100 * step + 1000 * thread);
                    DeviceBench::set(&mut running, "Bench.d", "r", sign * r);
                    DeviceBench::assert_divider(&format!("v(o) of thread {thread} at |r| = {r}"), 1.0 / r, DeviceBench::operating_point(&mut running).expect("the fault is not reached"));
                }
                DeviceBench::set(&mut running, "Bench.feed", "volts", 50.0);
                let reached = DeviceBench::operating_point(&mut running);
                assert_eq!(reached.is_err(), sign < 0.0, "thread {thread} at 50 V: {reached:?}");
            });
        }
    });
}

#[test]
fn a_param_set_between_analyses_and_at_a_sweep_point_computes_the_values_again() {
    // the block conducts `g = 1 / r`, a value of the param alone; each `set` and each point of a sweep gives the divider of its `r`
    let bench = DeviceBench::new("module Device(a: Electrical) { r: f64 = 1000.0; } analog for Device { let g = 1.0 / (r * r).sqrt(); i(a, gnd) +> v(a) * g; }");
    let mut running = bench.running();
    assert!(DeviceBench::prepares(&running), "g is prepared");
    for r in [1000.0, 250.0, 4000.0] {
        DeviceBench::set(&mut running, "Bench.d", "r", r);
        DeviceBench::assert_divider(&format!("v(o) at r = {r} set"), 1.0 / r, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
    }
    let node = DeviceBench::output(&running);
    let points = [250.0, 500.0, 1000.0, 2000.0];
    for (k, r) in points.into_iter().enumerate() {
        DeviceBench::set(&mut running, "Bench.d", "r", r);
        let mut point = running.circuit.dc(AnalysisContext::default()).expect("dc").as_a_sweep_point().followed_by_another_point(k + 1 < points.len()).after_another_point(k > 0);
        let solved = point.solve().unwrap_or_else(|error| panic!("the point r = {r}: {error}"));
        DeviceBench::assert_divider(&format!("v(o) at the sweep point r = {r}"), 1.0 / r, solved.get_node(&node).expect("v(o)"));
    }
}

#[test]
fn the_temperature_computes_the_values_again() {
    // `g = (T / 300)^2 / r` reads the temperature the run sets
    let bench = DeviceBench::new(
        "module Device(a: Electrical) { r: f64 = 1000.0; } analog for Device { let t = temperature().unwrap_or(300.0) / 300.0; let g = t * t / r; i(a, gnd) +> v(a) * g; }",
    );
    let mut running = bench.running();
    assert!(DeviceBench::prepares(&running), "g is prepared");
    for kelvin in [300.0, 450.0, 150.0] {
        running.circuit.set_temperature(kelvin);
        let ratio: f64 = kelvin / 300.0;
        DeviceBench::assert_divider(&format!("v(o) at {kelvin} K"), ratio * ratio / 1000.0, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
    }
}

/// A device whose conductance depends on the kind of the analysis: `r / 250` in an `ac` analysis and `r / 1000` in any other.
struct KindOfAnalysis;

impl KindOfAnalysis {
    /// The bench whose device has the block `conductance`, a capacitor and a noise source.
    fn bench(conductance: &str) -> DeviceBench {
        DeviceBench::new(&format!(
            "module Device(a: Electrical) {{ r: f64 = 1.0; signal q: Charge; }}
            analog for Device {{ {conductance} charge(q) +> v(a) * 1.0e-12; i(a, gnd) +> ddt(q); i(a, gnd) +> white_noise(1.0e-18, \"device\"); }}"
        ))
    }

    /// One number of each analysis that solves `circuit`, by name; `o` is the node the device is at.
    fn quantities(circuit: &mut CircuitInstance, o: &NodeIdentifier) -> Vec<(&'static str, f64)> {
        let context = AnalysisContext::default;
        let sweep = || AcSweepAnalysisOptions { start_frequency: 1e3, stop_frequency: 1e4, steps: 2, logarithmic: true };
        let input = || TransferInput::Current { plus: NodeIdentifier::Gnd, minus: o.clone() };
        let output = || AnalogVariable::Node(o.clone());
        let mut found = Vec::new();
        let solved = circuit.dc(context()).expect("dc").solve().expect("the operating point solves");
        found.push(("op v(o)", solved.get_node(o).expect("v(o)")));
        let solved = circuit.ac(context()).expect("ac").solve_sweep(sweep()).expect("the ac solves");
        found.push(("ac |v(o)|", solved.iter().next().and_then(|point| point.get_node(o)).expect("v(o)").norm()));
        let options = NoiseAnalysisOptions { sweep_options: sweep(), output_node: o.clone(), reference_node: NodeIdentifier::Gnd, input_source_name: None, output_flow: None };
        found.push(("noise at o", circuit.noise(options, context()).expect("noise").solve().expect("the noise solves").out_noise_squared[0]));
        let solved = circuit.transient(TransientAnalysisOptions::new(1e-9, 1e-10), context()).expect("tran").solve().expect("the transient solves");
        found.push(("tran v(o)", solved.iter().last().and_then(|step| step.get_node(o)).expect("v(o)")));
        let solved = circuit.dc(context()).expect("dc").as_a_sweep_point().solve().expect("the sweep point solves");
        found.push(("dc sweep v(o)", solved.get_node(o).expect("v(o)")));
        let options = TransferFunctionAnalysisOptions { output: output(), output_ref: None, input: input() };
        found.push(("tf gain", circuit.transfer_function(options, context()).expect("tf").solve().expect("the transfer solves").gain));
        let options = PoleZeroOptions { input: input(), output: output(), output_ref: None };
        let poles = circuit.pz(options, context()).expect("pz").poles().expect("the poles are found");
        found.push(("pz pole", poles.first().expect("the pole of the capacitor").re));
        let options = SpOptions { ports: vec![SpPort { number: 1, node: o.clone(), reference_impedance: 50.0 }], sweep: sweep() };
        found.push(("sp S11", circuit.sp(options, context()).expect("sp").solve_sweep().expect("the scattering solves").scattering[0][[0, 0]].re));
        // the operating point again: no analysis leaves its kind behind
        let solved = circuit.dc(context()).expect("dc").solve().expect("the operating point solves again");
        found.push(("op v(o) again", solved.get_node(o).expect("v(o)")));
        found
    }
}

#[test]
fn a_prepared_value_sees_the_kind_of_analysis_the_function_sees_in_every_solve() {
    // the first device prepares the conductance, the second reads the kind in the function Newton evaluates; whichever kind an
    // analysis shows a model (`sp`, `tf` and `pz` are the solver's to say, `Dc` or `Ac`), both devices see the same one
    let mut prepared = KindOfAnalysis::bench("let g = if analysis(Analysis::Ac) { r / 250.0 } else { r / 1000.0 }; i(a, gnd) +> v(a) * g;").running();
    let mut direct = KindOfAnalysis::bench("if analysis(Analysis::Ac) { i(a, gnd) +> v(a) * (r / 250.0); } else { i(a, gnd) +> v(a) * (r / 1000.0); }").running();
    assert!(DeviceBench::prepares(&prepared) && !DeviceBench::prepares(&direct), "one device prepares the conductance and the other does not");
    let (o, twin) = (DeviceBench::output(&prepared), DeviceBench::output(&direct));
    let found = KindOfAnalysis::quantities(&mut prepared.circuit, &o);
    let wanted = KindOfAnalysis::quantities(&mut direct.circuit, &twin);
    for ((name, value), (_, twin)) in found.iter().zip(&wanted) {
        assert_eq!(value.to_bits(), twin.to_bits(), "{name}: {value} with the conductance prepared, {twin} without");
    }
    // `r / 1000` gives half the volt, and `r / 250` a fifth
    DeviceBench::assert_divider("op v(o)", 1e-3, found[0].1);
    ToleranceContract::AC_MAGNITUDE.assert(&Point::new("a device that reads the kind", "|v(o)|", Coordinate::Frequency(1e3)), 0.2, found[1].1);
}

#[test]
fn a_structural_param_gives_each_design_its_own_values() {
    // `n` is the length of an array, so each value of it is a body of its own with its own pin: `g = n / r`, and a later `set` of
    // `r` computes the `n` values again
    for (n, conductance) in [(1, 1e-3), (3, 3e-3)] {
        let bench = DeviceBench::new(&format!(
            "module Device(a: Electrical) {{ r: f64 = 1000.0; n: usize = {n}; }}
            analog for Device {{ let w: [f64; n] = [1.0 / (r * r).sqrt(); n]; let g = 0.0; for k in 0..n {{ g += w[k]; }} i(a, gnd) +> v(a) * g; }}"
        ));
        let mut running = bench.running();
        assert!(DeviceBench::prepares_in(&running, &format!("Device~n={n}")), "g is prepared");
        DeviceBench::assert_divider(&format!("v(o) of {n}"), conductance, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
        DeviceBench::set(&mut running, "Bench.d", "r", 500.0);
        DeviceBench::assert_divider(&format!("v(o) of {n} at r = 500"), 2.0 * conductance, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
    }
}

#[test]
fn a_fault_of_the_params_is_raised_where_the_value_is_read_and_nowhere_else() {
    // the panic of `g` stands under `v(a) > 2`: with `r` negative and 1 V the run solves, and with 50 V it fails as the device whose
    // condition also reads the time, which no function prepares, at the same line and column
    let outcomes = |condition: &str| {
        let bench = DeviceBench::new(&format!(
            "use std::core::panic;
            module Device(a: Electrical) {{ r: f64 = 1000.0; }}
            analog for Device {{
                if v(a) > 2.0 {{
                    let g = if {condition} {{
                        panic(\"r is negative\")
                    }} else {{ 1.0 / (r * r).sqrt() }};
                    i(a, gnd) +> v(a) * g;
                }}
                i(a, gnd) +> v(a) * 1.0e-3;
            }}"
        ));
        let mut running = bench.running();
        DeviceBench::set(&mut running, "Bench.d", "r", -1.0);
        let unreached = DeviceBench::operating_point(&mut running);
        DeviceBench::set(&mut running, "Bench.feed", "volts", 50.0);
        (unreached, DeviceBench::operating_point(&mut running))
    };
    let (unreached, reached) = outcomes("r < 0.0");
    DeviceBench::assert_divider("v(o) with the fault not reached", 1e-3, unreached.expect("the fault is not reached"));
    let message = reached.expect_err("the fault is reached");
    assert!(message.contains("r is negative"), "{message}");
    assert_eq!(message, outcomes("r + 0.0 * now() < 0.0").1.expect_err("the twin faults"), "the message and the place of the function that prepares nothing");
}

#[test]
fn a_loop_counts_by_a_value_of_the_params_from_the_first_evaluation() {
    // `g` is the root of 4, so the loop makes the 4 turns that take `n * g` to 8 and `s` is 0.4 v + 4; at `g` = 0 it never ends (`E0105`).
    // The flows at `o`: (1 - v) / 1000 = v - s, so v = 4.001 / 0.601. With `k` = 7 `g` is 3 and there are 3 turns: v = 3.001 / 0.701
    let bench = DeviceBench::new(
        "module Device(a: Electrical) { k: f64 = 2.0; }
        analog for Device { let g = (k + 2.0).sqrt(); let n = 0.0; let s = 0.0; while n * g < 7.0 { n += 1.0; s += 0.1 * v(a) + 1.0; } i(a, gnd) +> v(a) - s; }",
    );
    let mut running = bench.running();
    let place = Point::new("a loop over a prepared value", "v(o)", Coordinate::OperatingPoint);
    ToleranceContract::DC_VOLTAGE.assert(&place, 4.001 / 0.601, DeviceBench::operating_point(&mut running).expect("four turns"));
    DeviceBench::set(&mut running, "Bench.d", "k", 7.0);
    ToleranceContract::DC_VOLTAGE.assert(&place, 3.001 / 0.701, DeviceBench::operating_point(&mut running).expect("three turns"));
}

#[test]
fn a_setup_of_a_loop_read_in_a_filter_is_its_value() {
    // the setup of a coupled line: `line = setup(4)` finds the root 2 in a loop and the block reads `line.gain = 1 / 2` in a loop of
    // four filters of the time constant `line.time`. At rest a filter gives its input, so 1 A meets `4 v / 2 + v`: v = 1 / 3
    let bench = DeviceBench::new(
        "struct Line { pub time: f64, pub gain: f64 }
        fn setup(r: f64) -> Line {
            let x = r;
            for k in 0..50 { x = 0.5 * (x + r / x); }
            Line { time: x, gain: 1.0 / x }
        }
        module Device(a: Electrical) { r: f64 = 4.0; let line = setup(r); }
        analog for Device {
            let drawn = 0.0;
            for k in 0..4 { drawn += line.gain * laplace_nd::<1, 2>(v(a)) { num: [1.0], den: [1.0, line.time] }; }
            i(a, gnd) +> drawn + v(a);
            i(a, gnd) +> -1.0;
        }",
    );
    let mut running = bench.running();
    assert!(DeviceBench::prepares(&running), "the setup is prepared");
    // the series resistor adds 1 mA from 1 V: `(v - 1) / 1000 + 3 v = 1`
    let actual = DeviceBench::operating_point(&mut running).expect("the operating point solves");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("a setup read in a filter", "v(o)", Coordinate::OperatingPoint), 1.001 / 3.001, actual);
}

#[test]
fn a_device_of_more_reads_than_a_group_has_the_value_and_the_partials_of_each() {
    // 40 states are more reads than one evaluation of the block differentiates by, and each filter reads the setup, written once. At
    // rest a filter gives its input: `i = v / 2 + v^2 / 2` against `(1 - v) / 1000 = i`, whose Newton needs every partial
    let bench = DeviceBench::new(
        "fn root(r: f64) -> f64 { let x = r; for k in 0..50 { x = 0.5 * (x + r / x); } x }
        module Device(a: Electrical) { r: f64 = 4.0; let time = root(r); }
        analog for Device {
            let drawn = 0.0;
            for k in 0..40 { drawn += laplace_nd::<1, 2>(v(a)) { num: [1.0], den: [1.0, time] } / 40.0; }
            i(a, gnd) +> drawn / time + v(a) * v(a) / time;
        }",
    );
    let mut running = bench.running();
    let actual = DeviceBench::operating_point(&mut running).expect("the operating point solves");
    // `500 v^2 + 501 v - 1 = 0`
    let expected = ((501.0_f64 * 501.0 + 2000.0).sqrt() - 501.0) / 1000.0;
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("a device of 40 filters", "v(o)", Coordinate::OperatingPoint), expected, actual);
}

/// A compiled device type whose calls are counted, by function: every call goes on to the compiled one.
struct CountedDevice {
    /// The compiled device type.
    compiled: &'static RawDeviceType,
    /// Its shape.
    shape: SharedShape,
    /// The calls of each function.
    calls: Arc<[AtomicUsize]>,
}

/// An instance of a [`CountedDevice`].
struct CountedInstance {
    /// The compiled instance.
    handle: DeviceHandle,
    /// The calls of each function of the device type.
    calls: Arc<[AtomicUsize]>,
}

impl CountedInstance {
    /// The fault of the compiled device as the fault of this one.
    fn fault(error: piperine_abi::caller::CallError) -> Fault {
        Fault::new(error.code, error.message)
    }
}

impl DeviceFactory for CountedDevice {
    type Instance = CountedInstance;

    fn default_shape(&self) -> &SharedShape {
        &self.shape
    }

    fn create(&self, values: &ParameterValues<'_>) -> Result<(CountedInstance, SharedShape), Fault> {
        let pins = 0..self.shape.raw().discrete_pins.len() as u32;
        let given: Vec<(u32, &[u8])> = pins.filter_map(|pin| values.get(DiscretePinIndex::at(pin)).map(|bytes| (pin, bytes))).collect();
        let handle = DeviceHandle::create(self.compiled, &given).map_err(CountedInstance::fault)?;
        Ok((CountedInstance { handle, calls: self.calls.clone() }, self.shape.clone()))
    }

    fn evaluate(instance: &CountedInstance, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let position = function.position();
        instance.calls[position as usize].fetch_add(1, Ordering::Relaxed);
        let entry = instance.handle.shape().functions.get(position as usize).ok_or_else(|| Fault::unknown_function(function))?;
        let reads = (0..entry.reads.len() as u32).map(|k| frame.with_bytes(ReadPosition::at(k), <[u8]>::to_vec)).collect::<Result<Vec<_>, _>>()?;
        let mut writes = (0..entry.writes.len() as u32).map(|k| frame.with_write_bytes(WritePosition::at(k), |bytes| vec![0u8; bytes.len()])).collect::<Result<Vec<_>, _>>()?;
        let wanted: Vec<u8> = (0..entry.partials.len()).map(|k| u8::from(frame.wanted(k))).collect();
        let mut partials = vec![0.0; wanted.len()];
        let lent: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        instance.handle.evaluate(position, &lent, &mut writes.iter_mut().map(Vec::as_mut_slice).collect::<Vec<_>>(), &wanted, &mut partials).map_err(CountedInstance::fault)?;
        for (k, written) in (0u32..).zip(&writes) {
            frame.with_write_bytes(WritePosition::at(k), |bytes| bytes.copy_from_slice(written))?;
        }
        for (k, value) in partials.into_iter().enumerate().filter(|(k, _)| wanted[*k] != 0) {
            frame.partial(k, value)?;
        }
        Ok(())
    }

    fn react(_instance: &CountedInstance, reaction: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Err(Fault::new(status::FAULT, format!("the device has no reaction at position {}", reaction.position())))
    }
}

/// The modules of a compiled design, the one of the body `Device` counted.
struct CountedModules<'r> {
    /// The compiled design.
    running: &'r Running,
    /// The body that is counted.
    body: BodyId,
    /// Its counted device type.
    counted: &'static RawDeviceType,
}

impl Modules for CountedModules<'_> {
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType> {
        if body == self.body { Some(self.counted) } else { Modules::module(self.running.compiled(), body) }
    }
}

/// How often a run calls the functions of the device `Device`.
struct CountedRun {
    /// The calls of `prepared:values`.
    prepared: usize,
    /// The calls of `terms`.
    terms: usize,
}

impl CountedRun {
    /// The calls of a transient of `steps` steps of 0.1 ns of `running`'s design, in a circuit of its own.
    fn transient(running: &Running, steps: usize) -> CountedRun {
        let body = running.ir.bodies().find(|body| body.name() == "Device").expect("the body Device");
        let plan = BodyPlan::build(body).expect("Device plans");
        let names: Vec<&str> = plan.shape().functions.iter().map(|function| function.name.as_str()).collect();
        let calls: Arc<[AtomicUsize]> = names.iter().map(|_| AtomicUsize::new(0)).collect();
        let compiled = Modules::module(running.compiled(), body.id()).expect("the module of Device");
        // a device type lives as long as the process (ABI §2.1), and so does what makes its instances
        let factory: &'static CountedDevice = Box::leak(Box::new(CountedDevice { compiled, shape: plan.shared_shape().clone(), calls: calls.clone() }));
        let counted: &'static RawDeviceType = Box::leak(Box::new(RawDeviceType::made_by("Device", factory)));
        let mut circuit = PlanNetlist::new(&running.ir).circuit(&CountedModules { running, body: body.id(), counted }).unwrap_or_else(|error| panic!("the counted circuit binds: {error}"));
        let mut options = TransientAnalysisOptions::new(steps as f64 * 1e-10, 1e-10);
        options.max_time_step = 1e-10;
        circuit.transient(options, AnalysisContext::default()).expect("tran").solve().unwrap_or_else(|error| panic!("the transient solves: {error}"));
        let of = |name: &str| calls[names.iter().position(|found| *found == name).unwrap_or_else(|| panic!("no function {name}"))].load(Ordering::Relaxed);
        CountedRun { prepared: of("prepared:values"), terms: of("terms") }
    }
}

#[test]
fn neither_an_iteration_nor_a_step_computes_the_values() {
    // a diode-like current with a capacitor: a transient of 200 steps evaluates `terms` at least 180 times more than one of 20, and
    // `prepared:values`, which the start of a run alone calls, as often in both. The current grows with the time: a function whose
    // reads a step leaves as they were is not called
    let bench = DeviceBench::new(
        "module Device(a: Electrical) { n: f64 = 1.5; signal q: Charge; }
        analog for Device { let nvt = n * 6.7e-4_f64.sqrt(); i(a, gnd) +> 1.0e-9 * ((v(a) / nvt).exp() - 1.0) + 1.0e3 * now(); charge(q) +> v(a) * 1.0e-12; i(a, gnd) +> ddt(q); }",
    );
    let running = bench.running();
    let (short, long) = (CountedRun::transient(&running, 20), CountedRun::transient(&running, 200));
    assert!(short.prepared > 0, "the start computes the values");
    assert_eq!(short.prepared, long.prepared, "no step computes them");
    assert!(long.terms >= short.terms + 180, "each step evaluates the terms: {} calls, then {}", short.terms, long.terms);
    assert!(short.terms > short.prepared, "nor does an iteration: {} calls of the terms, {} of the values", short.terms, short.prepared);
}

#[test]
fn a_fault_of_the_params_is_said_alike_for_params_given_at_open_and_set_by_the_host() {
    // the function that faults reads its params from the instance's param net, each at its place: the one the prepared
    // value is made of, `r`, lies after another of another width
    let device = "use std::core::panic;
        module Device(a: Electrical) { armed: bool = true; r: f64 = 1000.0; }
        analog for Device {
            let g = if armed && r < 0.0 { panic(\"r is negative\") } else { 1.0 / r };
            i(a, gnd) +> v(a) * g;
        }";
    let mut given = DeviceBench::placing(device, "signal o: Electrical; let series = Series(s, o); let d = Device(o) { r: -1.0 };").running();
    let opened = DeviceBench::operating_point(&mut given).expect_err("the param given at open faults");
    let mut running = DeviceBench::new(device).running();
    DeviceBench::assert_divider("v(o) at the default", 1e-3, DeviceBench::operating_point(&mut running).expect("the default solves"));
    DeviceBench::set(&mut running, "Bench.d", "r", -1.0);
    assert!(DeviceBench::prepares(&running), "the body prepares a value");
    assert!(opened.contains("r is negative"), "{opened}");
    assert_eq!(opened, DeviceBench::operating_point(&mut running).expect_err("the param the host set faults"));
}

#[test]
fn a_held_fault_is_said_from_the_reads_of_each_form_as_the_function_that_reads_them_at_once_says_it() {
    // the test of the panic reads a `bool`, an integer, a real and the temperature, which the function that reads `g` binds for
    // nothing else: they are decoded only when the message is asked. The twin reads the time as well, which no function prepares
    let outcome = |also: &str| {
        let bench = DeviceBench::new(&format!(
            "use std::core::panic;
            module Device(a: Electrical) {{ r: f64 = 1000.0; n: u8 = 3; armed: bool = false; }}
            analog for Device {{
                if v(a) > 2.0 {{
                    let g = if armed && (n as f64) > 2.0 && r < temperature().unwrap_or(300.0){also} {{
                        panic(\"r is below the temperature\")
                    }} else {{ 1.0 / r }};
                    i(a, gnd) +> v(a) * g;
                }}
                i(a, gnd) +> v(a) * 1.0e-3;
            }}"
        ));
        let mut running = bench.running();
        running.circuit.set("Bench.d", "armed", ParamValue::Bool(true)).expect("set armed");
        DeviceBench::set(&mut running, "Bench.d", "r", 100.0);
        DeviceBench::set(&mut running, "Bench.feed", "volts", 50.0);
        DeviceBench::operating_point(&mut running).expect_err("the fault is reached")
    };
    let message = outcome("");
    assert!(message.contains("r is below the temperature"), "{message}");
    assert_eq!(message, outcome(" && now() >= 0.0"), "the message and the place of the function that prepares nothing");
}

#[test]
fn a_long_let_left_to_the_functions_and_captured_by_a_closure_is_computed_where_it_stands() {
    // the recursion may run long and stands under `v(a)`, so the functions run its `let`: the closure that captures it, a `let`
    // of constants alone until then, reads no constant either. `c` is 2^3 = 8, so the device conducts 1 + 8 mS
    let bench = DeviceBench::new(
        "fn power(x: f64, n: u32) -> f64 { if n == 0 { 1.0 } else { x * power(x, n - 1) } }
        module Device(a: Electrical) { r: f64 = 2.0; }
        analog for Device {
            i(a, gnd) +> v(a) * 1.0e-3;
            let q = if v(a) > 0.05 { let c = power(r, 3); let f = |x: f64| x * c * 1.0e-3; f(v(a)) } else { 0.0 };
            i(a, gnd) +> q;
        }",
    );
    let mut running = bench.running();
    DeviceBench::assert_divider("v(o) through the closure", 9.0e-3, DeviceBench::operating_point(&mut running).expect("the operating point solves"));
}

#[test]
fn equal_instances_hold_their_params_in_one_copy_until_a_set_tells_them_apart() {
    // a hundred devices of the same params: one copy; a `set` on one makes a second, the same `set` on fifty leaves two
    let bench = DeviceBench::placing(
        "module Device(a: Electrical) { r: f64 = 1000.0; w: f64 = 2.0; l: f64 = 3.0; } analog for Device { i(a, gnd) +> v(a) * (w + l - 5.0 + 1.0 / r); }",
        "signal o: [Electrical; 100]; for k in 0..100 { let series = Series(s, o[k]); let bank = Device(o[k]); }",
    );
    let mut running = bench.running();
    let copies = |running: &Running| (running.circuit.param_block_copies().digital, running.circuit.param_block_copies().analog);
    let solve = |running: &mut Running| running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    solve(&mut running);
    // the feed and the series resistors have their params in nets of their own shape
    let shared = copies(&running);
    DeviceBench::set(&mut running, "Bench.bank[0]", "r", 250.0);
    solve(&mut running);
    let after_one = copies(&running);
    for k in 1..50 {
        DeviceBench::set(&mut running, &format!("Bench.bank[{k}]"), "r", 250.0);
    }
    let solved = solve(&mut running);
    assert!(shared.0 <= 3 && shared.1 <= 3, "a hundred equal instances share their bytes: {shared:?}");
    assert_eq!(after_one, (shared.0 + 1, shared.1 + 1));
    assert_eq!(copies(&running), after_one);
    for (k, r) in [(0, 250.0), (49, 250.0), (50, 1000.0), (99, 1000.0)] {
        let node = NodeIdentifier::Anonymous(running.ir.node_at(&format!("Bench.o[{k}]")).expect("a node of the array").id().index());
        DeviceBench::assert_divider(&format!("v(o[{k}])"), 1.0 / r, solved.get_node(&node).expect("the potential of the device"));
    }
}
