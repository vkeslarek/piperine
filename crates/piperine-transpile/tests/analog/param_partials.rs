//! The partials a differentiated build declares against params, real carriers and the time, each against the difference of the values of the compiled function.

use std::path::PathBuf;
use std::sync::Arc;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{RawPartial, RawRead, RawShape, aspect};
use piperine_abi::shape::frame_lengths::FrameLengths;
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::view::ShapeView;
use piperine_abi::verify::VerifyVerdict;
use piperine_ir::{BodyId, InstanceId, Ir, IrBuilder};
use piperine_ir_fixtures::devices::Devices;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::compiled::PreparedReads;
use piperine_plan::{BodyPlan, GradientReads, Modules, PlanMode};
use piperine_transpile::Transpiler;
use piperine_transpile::print::AnalogPrinter;

use crate::compiled_bodies::Written;

/// The bytes of a function's reads, by the name of the read.
type Point<'p> = &'p [(&'p str, Vec<u8>)];

/// What a request asks of a design.
struct Request;

impl Request {
    /// The params at `paths` of `ir`.
    fn params(ir: &Ir, paths: &[&str]) -> Vec<(InstanceId, u32)> {
        let param = |path: &&str| {
            let (instance, name) = path.rsplit_once('.').expect("a path of an instance and a param");
            let instance = ir.instance_at(instance).unwrap_or_else(|| panic!("no instance {instance}"));
            let index = instance.body().params().iter().position(|param| param.name == name).unwrap_or_else(|| panic!("no param {path}"));
            (instance.id(), index as u32)
        };
        paths.iter().map(param).collect()
    }

    /// The transpiler of the top `Top` of `source`, differentiated against the params at `paths`.
    fn transpiler(source: &str, paths: &[&str]) -> Transpiler {
        let ir = SourceElaboration::ir(source, "Top");
        let reads = GradientReads::of(&ir, &Self::params(&ir, paths));
        Transpiler::differentiated(Arc::new(ir), reads).unwrap_or_else(|e| panic!("{e}"))
    }
}

/// The body `M` of a design built with gradients, compiled, at its defaults.
struct DifferentiatedDevice {
    /// The instance.
    handle: DeviceHandle,
}

impl DifferentiatedDevice {
    /// The body `M` of the top `Top` of `source`, differentiated against the params at `paths`.
    fn of(source: &str, paths: &[&str]) -> DifferentiatedDevice {
        Self::compiled(Request::transpiler(source, paths))
    }

    /// The body `M` of the design of `transpiler`.
    fn compiled(transpiler: Transpiler) -> DifferentiatedDevice {
        let compiled = transpiler.compile(&CompileCache::shared().settings()).unwrap_or_else(|e| panic!("{e}"));
        let body = compiled.ir().bodies().find(|body| body.name() == "M").expect("the body M").id();
        let module = Modules::module(&compiled, body).expect("M has a module");
        DifferentiatedDevice { handle: DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create: {e}")) }
    }

    /// The index of the function whose name starts with `prefix`.
    fn function(&self, prefix: &str) -> u32 {
        self.handle.shape().functions.iter().position(|function| function.name.as_str().starts_with(prefix)).unwrap_or_else(|| panic!("no function {prefix}")) as u32
    }

    /// The name of `read`: that of its pin, or of the ambient it reads.
    fn read_name(shape: &RawShape<'_>, read: &RawRead) -> String {
        match read.aspect {
            aspect::CONTINUOUS_PIN_VALUE => shape.continuous_pins.get(read.index as usize).expect("a pin").name.as_str().to_string(),
            aspect::DISCRETE_PIN_VALUE => shape.discrete_pins.get(read.index as usize).expect("a pin").name.as_str().to_string(),
            aspect::TERM_OUTPUT => shape.terms.get(read.index as usize).expect("a term").name.as_str().to_string(),
            aspect::TIME => "time".to_string(),
            aspect::LIMIT_VALUE => "limited".to_string(),
            aspect::LIMIT_PREVIOUS => "last".to_string(),
            aspect::LIMIT_AGE => "age".to_string(),
            aspect::EQUILIBRIUM => "static".to_string(),
            other => panic!("a read of aspect {other}"),
        }
    }

    /// The bytes of the reads of function `k` at `point`, the pin of the prepared values as the run computes it.
    fn input(&self, k: u32, point: Point<'_>) -> Vec<Vec<u8>> {
        let shape = self.handle.shape();
        let prepared = PreparedReads::position(&self.handle, k);
        let function = shape.functions.get(k as usize).expect("the function");
        let view = ShapeView::of(shape).unwrap_or_else(|refused| panic!("{refused}"));
        let lengths = FrameLengths::of(&view).read_lengths_of(FunctionIndex::at(k)).expect("the read lengths").to_vec();
        let bytes = |(read, length): (&RawRead, &usize)| {
            let name = Self::read_name(shape, read);
            let (_, bytes) = point.iter().find(|(given, _)| *given == name).unwrap_or_else(|| panic!("the point gives no `{name}`"));
            assert_eq!(bytes.len(), *length, "the bytes of `{name}`");
            bytes.clone()
        };
        let given: Vec<Vec<u8>> = function.reads.iter().zip(&lengths).enumerate().filter(|(i, _)| Some(*i) != prepared).map(|(_, read)| bytes(read)).collect();
        PreparedReads::complete(&self.handle, k, &given).unwrap_or_else(|e| panic!("the prepared values: {e}"))
    }

    /// The partials of function `k` at `point`, those `wanted` picks computed, each with what it declares.
    fn partials(&self, k: u32, point: Point<'_>, wanted: impl Fn(&RawPartial) -> bool) -> Vec<(RawPartial, f64)> {
        let given = self.input(k, point);
        let prepared = PreparedReads::position(&self.handle, k);
        let given: Vec<Vec<u8>> = given.into_iter().enumerate().filter(|(i, _)| Some(*i) != prepared).map(|(_, bytes)| bytes).collect();
        let function = self.handle.shape().functions.get(k as usize).expect("the function");
        let seed: Vec<u8> = function.partials.iter().map(|partial| u8::from(wanted(partial))).collect();
        let written = Written::eval(&self.handle, k, &given, Some(&seed)).unwrap_or_else(|e| panic!("{e}"));
        function.partials.iter().copied().zip(written.jacobian).collect()
    }

    /// The partials of function `k` at `point` against the read `name`, each with the byte of the read it is against.
    fn against(&self, k: u32, point: Point<'_>, name: &str) -> Vec<(u32, f64)> {
        let shape = self.handle.shape();
        let function = shape.functions.get(k as usize).expect("the function");
        let read = function.reads.iter().position(|read| Self::read_name(shape, read) == name).unwrap_or_else(|| panic!("no read `{name}`")) as u32;
        self.partials(k, point, |partial| partial.read == read).into_iter().filter(|(partial, _)| partial.read == read).map(|(partial, value)| (partial.read_offset, value)).collect()
    }

    /// Holds every declared partial of function `k` at `point` to its central difference (ABI §7.4).
    fn verify(&self, k: u32, point: Point<'_>) {
        match VerifyVerdict::of_partials(&self.handle, k, &self.input(k, point), 1e-6) {
            Ok(VerifyVerdict::Exact) => {}
            other => panic!("function {k} at {point:?}: {other:?}"),
        }
    }
}

/// The bytes of a value in a point.
struct Bytes;

impl Bytes {
    /// A real.
    fn real(value: f64) -> Vec<u8> {
        value.to_le_bytes().to_vec()
    }

    /// Reals one after another.
    fn reals(values: &[f64]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }
}

/// How near a computed value is to its closed form.
struct ClosedForm;

impl ClosedForm {
    /// `value` is `closed` within the rounding of a few tens of operations: the closed form does them in another order.
    fn holds(value: f64, closed: f64, what: &str) {
        assert!((value - closed).abs() <= 64.0 * f64::EPSILON * closed.abs(), "{what}: {value}, not {closed}");
    }
}

/// A diode whose junction is limited, on a node.
const DIODE: &str = "
pub module M(p: Electrical) { saturation: f64 = 1e-14; emission: f64 = 1.5; thermal: f64 = 0.025; }
analog for M {
    let junction = limit(p, |new, old| if new > old + 1.0 { old + 1.0 } else { new });
    i(p) +> saturation * ((junction / (emission * thermal)).exp() - 1.0);
}
module Top() { signal a: Electrical; let m = M(a); }
";

#[test]
fn a_diode_has_the_derivatives_of_its_exponential() {
    let device = DifferentiatedDevice::of(DIODE, &["Top.m.saturation", "Top.m.emission"]);
    let (saturation, emission, thermal) = (1e-14, 1.5, 0.025);
    let terms = device.function("terms");
    for junction in [-0.3, 0.2, 0.6] {
        let point = [("p", Bytes::real(junction)), ("limited", Bytes::real(junction)), ("saturation", Bytes::real(saturation)), ("emission", Bytes::real(emission)), ("thermal", Bytes::real(thermal))];
        // i = I (e^u - 1) with u = v / (n Vt): di/dI = e^u - 1 and di/dn = -I e^u u / n
        let exponent: f64 = junction / (emission * thermal);
        let [(0, against_saturation)] = device.against(terms, &point, "saturation")[..] else { panic!("one partial against the saturation current") };
        ClosedForm::holds(against_saturation, exponent.exp() - 1.0, "di/dI");
        let [(0, against_emission)] = device.against(terms, &point, "emission")[..] else { panic!("one partial against the emission coefficient") };
        ClosedForm::holds(against_emission, -saturation * exponent.exp() * exponent / emission, "di/dn");
    }
}

/// A level 1 MOS transistor without its body effect.
const TRANSISTOR: &str = "
pub module M(d: Electrical, g: Electrical, s: Electrical) { transconductance: f64 = 0.2; threshold: f64 = 0.7; modulation: f64 = 0.05; }
analog for M {
    let drive = v(g, s) - threshold;
    let across = v(d, s);
    let gain = transconductance * (1.0 + modulation * across);
    if drive > 0.0 {
        if across < drive {
            i(d, s) +> gain * across * (drive - across / 2.0);
        } else {
            i(d, s) +> gain / 2.0 * drive * drive;
        }
    }
}
module Top() { signal a: Electrical; signal b: Electrical; let m = M(a, b, gnd); }
";

#[test]
fn a_transistor_has_the_derivatives_of_each_of_its_regions() {
    let device = DifferentiatedDevice::of(TRANSISTOR, &["Top.m.transconductance", "Top.m.threshold", "Top.m.modulation"]);
    let (transconductance, threshold, modulation) = (0.2, 0.7, 0.05);
    let terms = device.function("terms");
    // cut off, triode, saturation
    for (gate, drain) in [(0.3, 1.0), (2.0, 0.4), (1.2, 1.5)] {
        let point = [
            ("d", Bytes::real(drain)),
            ("g", Bytes::real(gate)),
            ("s", Bytes::real(0.0)),
            ("transconductance", Bytes::real(transconductance)),
            ("threshold", Bytes::real(threshold)),
            ("modulation", Bytes::real(modulation)),
        ];
        device.verify(terms, &point);
        // i = K (1 + λ vds) h, h = vds (vov - vds / 2) or vov² / 2: di/dK = i / K and di/dVt = -K (1 + λ vds) dh/dvov
        let overdrive: f64 = gate - threshold;
        let (shape, slope) = if overdrive <= 0.0 {
            (0.0, 0.0)
        } else if drain < overdrive {
            (drain * (overdrive - drain / 2.0), drain)
        } else {
            (overdrive * overdrive / 2.0, overdrive)
        };
        let [(0, against_gain)] = device.against(terms, &point, "transconductance")[..] else { panic!("one partial against the transconductance") };
        ClosedForm::holds(against_gain, (1.0 + modulation * drain) * shape, "di/dK");
        let [(0, against_threshold)] = device.against(terms, &point, "threshold")[..] else { panic!("one partial against the threshold") };
        ClosedForm::holds(against_threshold, -transconductance * (1.0 + modulation * drain) * slope, "di/dVt");
    }
}

#[test]
fn the_input_of_a_limit_has_its_own_partials() {
    let source = "
pub module M(p: Electrical) { scale: f64 = 2.0; offset: f64 = 0.1; signal inner: Tracked; }
analog for M {
    potential(inner) +> v(p) * scale - offset;
    let held = limit(inner, |new, old| if new > old + 1.0 { old + 1.0 } else { new });
    i(p) +> 0.5 * held * scale;
}
module Top() { signal a: Electrical; let m = M(a); }
";
    let device = DifferentiatedDevice::of(source, &["Top.m.scale", "Top.m.offset"]);
    let input: f64 = 0.75 * 2.0 - 0.125;
    let point = [
        ("p", Bytes::real(0.75)),
        ("scale", Bytes::real(2.0)),
        ("offset", Bytes::real(0.125)),
        ("limited", Bytes::real(input)),
        ("last", Bytes::real(input)),
        ("age", vec![2]),
        ("static", vec![0]),
    ];
    let limit = device.function("limit");
    // x = v(p) k - o: dx/dk = v(p) and dx/do = -1, both exact in binary
    assert_eq!(device.against(limit, &point, "scale"), [(0, 0.75)]);
    assert_eq!(device.against(limit, &point, "offset"), [(0, -1.0)]);
    // i = y k / 2 with the held value y still: di/dk = y / 2; the offset moves the current through y alone
    let terms = device.function("terms");
    assert_eq!(device.against(terms, &point, "scale"), [(0, 0.5 * input)]);
}

#[test]
fn a_switch_branch_has_the_partials_of_the_arm_it_takes() {
    let source = "
pub module M(p: Electrical, in shut: Bit) { closed: f64 = 0.5; open: f64 = 8.0; }
analog for M { if shut { v(p) +> closed * closed; } else { i(p) +> v(p) / open; } }
module Top() { signal a: Electrical; signal shut: Bit = false; let m = M(a, shut); }
";
    let device = DifferentiatedDevice::of(source, &["Top.m.closed", "Top.m.open"]);
    let terms = device.function("terms");
    let shape = device.handle.shape();
    for shut in [0u8, 1] {
        // the flow pin of the branch is named by the compiler: every node but `p` is it
        let flow = shape.continuous_pins.iter().map(|pin| pin.name.as_str()).find(|name| *name != "p").expect("the flow pin of a switch branch");
        let point = [("p", Bytes::real(0.25)), (flow, Bytes::real(0.125)), ("shut", vec![shut]), ("closed", Bytes::real(0.5)), ("open", Bytes::real(8.0))];
        device.verify(terms, &point);
        let sizes = |name: &str| device.against(terms, &point, name).iter().map(|(_, value)| value.abs()).fold(0.0, f64::max);
        // shut, the potential is r²: 2 r = 1; open, the current is v / R: v / R² = 0.25 / 64
        assert_eq!((sizes("closed"), sizes("open")), if shut == 1 { (1.0, 0.0) } else { (0.0, 0.00390625) });
    }
}

#[test]
fn a_block_printed_in_runs_has_the_partials_of_the_whole_one() {
    let links: Vec<String> = (1..12).map(|link| format!("let x{link} = x{} * gain + v(p) * 0.125;", link - 1)).collect();
    let source = format!(
        "pub module M(p: Electrical) {{ gain: f64 = 0.5; }}\nanalog for M {{ let x0 = v(p); {} i(p) +> x11 * gain; }}\nmodule Top() {{ signal a: Electrical; let m = M(a); }}",
        links.join(" ")
    );
    let split = Request::transpiler(&source, &["Top.m.gain"]).with_block_bound(3);
    assert!(split.source().expect("the source").contains("fn terms_block_0"), "the block is printed in runs");
    let (split, whole) = (DifferentiatedDevice::compiled(split), DifferentiatedDevice::of(&source, &["Top.m.gain"]));
    let terms = split.function("terms");
    let point = [("p", Bytes::real(0.75)), ("gain", Bytes::real(0.5))];
    split.verify(terms, &point);
    assert_eq!(split.against(terms, &point, "gain"), whole.against(terms, &point, "gain"));
}

#[test]
fn a_composite_param_has_one_partial_for_each_of_its_reals() {
    let source = "
#[derive(Repr)]
pub struct Pair { slope: f64, bias: f64 }
#[derive(Repr)]
pub enum Law { Flat { level: f64 }, Line { pair: Pair, parts: [f64; 2] } }
pub module M(p: Electrical) { law: Law = Law::Flat { level: 1.0 }; }
analog for M {
    i(p) +> match law { Law::Flat { level } => level, Law::Line { pair, parts } => pair.slope * v(p) + pair.bias * parts[1] + parts[0] };
}
module Top() { x: f64 = 2.0; signal a: Electrical; let m = M(a) { law: Law::Line { pair: Pair { slope: x, bias: 3.0 * x }, parts: [x * x, 2.0 + x] } }; }
";
    let device = DifferentiatedDevice::of(source, &["Top.x"]);
    let terms = device.function("terms");
    // a one-byte tag, then the reals of the variant, unpadded (ABI §4.2)
    let law = |tag: u8, reals: [f64; 4]| [vec![tag], Bytes::reals(&reals)].concat();
    // i = s v + b q + a, with (s, b, a, q) at bytes 1, 9, 17 and 25: v, q, 1 and b
    let line = [("p", Bytes::real(0.75)), ("law", law(1, [2.0, 6.0, 4.0, 5.0]))];
    assert_eq!(device.against(terms, &line, "law"), [(1, 0.75), (9, 5.0), (17, 1.0), (25, 6.0)]);
    // the level of the other variant shares byte 1, and nothing of it is at the others
    let flat = [("p", Bytes::real(0.75)), ("law", law(0, [2.0, 0.0, 0.0, 0.0]))];
    assert_eq!(device.against(terms, &flat, "law"), [(1, 1.0), (9, 0.0), (17, 0.0), (25, 0.0)]);
}

/// A source no param of the request reaches: its level is a carrier and its shape is in time.
const FOLLOWER: &str = "
pub module M(p: Electrical, in level: Bit<f64>) { }
analog for M { i(p) +> level * level * (10.0 * now()).sin(); }
module Top() { x: f64 = 1.0; signal a: Electrical; signal level: Bit<f64> = 0.5; let m = M(a, level); }
";

#[test]
fn a_real_carrier_and_the_time_have_partials_where_no_param_reaches() {
    let device = DifferentiatedDevice::of(FOLLOWER, &["Top.x"]);
    let terms = device.function("terms");
    let point = [("p", Bytes::real(0.0)), ("level", Bytes::real(0.5)), ("time", Bytes::real(0.03125))];
    device.verify(terms, &point);
    // i = c² sin(10 t): 2 c sin(10 t) and 10 c² cos(10 t)
    let angle: f64 = 0.3125;
    let [(0, against_level)] = device.against(terms, &point, "level")[..] else { panic!("one partial against the carrier") };
    ClosedForm::holds(against_level, angle.sin(), "di/dc");
    let [(0, against_time)] = device.against(terms, &point, "time")[..] else { panic!("one partial against the time") };
    ClosedForm::holds(against_time, 2.5 * angle.cos(), "di/dt");
}

#[test]
fn a_partial_no_one_wants_is_not_computed() {
    let device = DifferentiatedDevice::of(TRANSISTOR, &["Top.m.threshold"]);
    let point = [
        ("d", Bytes::real(0.4)),
        ("g", Bytes::real(2.0)),
        ("s", Bytes::real(0.0)),
        ("transconductance", Bytes::real(0.2)),
        ("threshold", Bytes::real(0.7)),
        ("modulation", Bytes::real(0.05)),
    ];
    let partials = device.partials(device.function("terms"), &point, |_| false);
    assert!(partials.iter().all(|(_, value)| *value == 0.0), "{partials:?}");
}

#[test]
fn a_crossing_has_the_partials_of_its_threshold_and_of_the_time() {
    let source = "
pub module M(p: Electrical, out over: Bit = false) { threshold: f64 = 0.5; rate: f64 = 128.0; signal past: Tracked; }
analog for M { potential(past) +> v(p) - threshold - rate * now(); }
digital for M { on cross(past) { over <- true; } }
module Top() { signal a: Electrical; signal over: Bit; let m = M(a, over); }
";
    let device = DifferentiatedDevice::of(source, &["Top.m.threshold", "Top.m.rate"]);
    let cross = device.function("cross:");
    let point = [("p", Bytes::real(0.75)), ("threshold", Bytes::real(0.5)), ("rate", Bytes::real(128.0)), ("time", Bytes::real(0.0009765625))];
    // e = v(p) - th - k t: -1 for th, -t for k and -k for t, each exact in binary
    assert_eq!(device.against(cross, &point, "threshold"), [(0, -1.0)]);
    assert_eq!(device.against(cross, &point, "rate"), [(0, -0.0009765625)]);
    assert_eq!(device.against(cross, &point, "time"), [(0, -128.0)]);
}

/// The hand-built resistor and diode, whose printed sources are pinned files.
struct PinnedBodies;

impl PinnedBodies {
    /// The design of the body `build` makes, alone, as the golden files have it.
    fn alone(build: fn(&mut IrBuilder) -> BodyId, name: &str, params: Vec<f64>) -> Ir {
        let mut b = IrBuilder::new();
        let body = build(&mut b);
        let top = Devices::alone(&mut b, body, name, 1, params);
        b.finish(top)
    }

    /// The `terms` function of the body `name` of `ir`, printed for a build with `reads`.
    fn terms(ir: &Ir, name: &str, reads: &GradientReads) -> String {
        let body = ir.bodies().find(|body| body.name() == name).expect("the body");
        let plan = BodyPlan::differentiated(body, &reads.body(body.id())).unwrap_or_else(|e| panic!("{e}"));
        let k = plan.functions().iter().position(|function| function.mode == PlanMode::Terms).expect("a terms function");
        AnalogPrinter::new(body, &plan).terms(k).unwrap_or_else(|e| panic!("{e}"))
    }

    /// `text` without its tangents: each from its comment to the brace that closes it.
    fn without_tangents(text: &str) -> String {
        let mut kept = Vec::new();
        let mut inside = false;
        for line in text.lines() {
            inside |= line.starts_with("    // the tangent of ");
            if !inside {
                kept.push(line);
            }
            inside &= line != "    }";
        }
        kept.join("\n")
    }
}

#[test]
fn no_request_generates_the_source_of_today() {
    for (file, build, name, params) in [("resistor", Devices::resistor as fn(&mut IrBuilder) -> BodyId, "R", vec![1000.0]), ("diode", Devices::diode, "D", vec![1e-14, 1.0, 0.0])] {
        let ir = PinnedBodies::alone(build, name, params);
        let reads = GradientReads::of(&ir, &[]);
        let source = Transpiler::differentiated(Arc::new(ir), reads).unwrap_or_else(|e| panic!("{e}")).source().unwrap_or_else(|e| panic!("{e}"));
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{file}.rs"));
        let pinned = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(source, pinned, "{file}");
    }
}

#[test]
fn a_request_adds_the_tangents_and_leaves_the_values_as_they_are() {
    let ir = PinnedBodies::alone(Devices::resistor, "R", vec![1000.0]);
    let resistor = ir.instances().find(|instance| instance.body().name() == "Resistor").expect("the resistor").id();
    let today = PinnedBodies::terms(&ir, "Resistor", &GradientReads::default());
    let asked = PinnedBodies::terms(&ir, "Resistor", &GradientReads::of(&ir, &[(resistor, 0)]));
    let tangent = "    // the tangent of r
    if cx_.wanted(2) {
        let tangent_ = Self::terms_block::<RealDual<1>>(RealDual::<1>::constant(p), RealDual::<1>::constant(n), RealDual::<1>::seeded(r, 0));
        // partial 2: d b0.flow / d r
        if cx_.wanted(2) {
            cx_.partial(2, tangent_[0].derivatives[0])?;
        }
    }
";
    assert!(asked.contains(tangent), "{asked}");
    assert_eq!(PinnedBodies::without_tangents(&asked), today);
}

/// The borrow check of `rustc` costs the square of the branches of one body: a `terms` of many reads, a loop over groups of
/// them, keeps the partials of each group in a body of its own.
#[test]
fn a_grouped_terms_function_checks_the_partials_of_each_group_apart() {
    let ports = ["a", "b", "c", "d", "e", "f", "g", "h", "j"];
    let declared: Vec<String> = ports.iter().map(|port| format!("{port}: Electrical")).collect();
    let contributions: Vec<String> = ports.windows(2).map(|pair| format!("i({}) +> v({}) * v({}) * gain;", pair[0], pair[0], pair[1])).collect();
    let signals: String = ports.iter().map(|port| format!("signal n{port}: Electrical; ")).collect();
    let bound: Vec<String> = ports.iter().map(|port| format!("n{port}")).collect();
    let source = format!(
        "pub module M({}) {{ gain: f64 = 0.5; }}\nanalog for M {{ {} }}\nmodule Top() {{ {signals}let m = M({}); }}",
        declared.join(", "),
        contributions.join(" "),
        bound.join(", ")
    );
    // the groups are of the dual numbers, which a block too large for scalar tangents keeps
    let transpiler = Request::transpiler(&source, &["Top.m.gain"]).with_dual_partials();
    let generated = transpiler.source().expect("the source");
    let lines: Vec<&str> = generated.lines().map(str::trim).collect();
    // the first `group_ == 0` holds the values, every other one the partials of its group
    let partials: Vec<usize> = (0..lines.len() - 1).filter(|at| lines[*at].starts_with("if group_ == ") && !lines[at + 1].starts_with("cx_.write(") && !lines[at + 1].starts_with("// term")).collect();
    assert!(partials.len() > 1, "the reads are grouped:\n{generated}");
    for at in partials {
        assert_eq!(lines[at + 1], "(|| -> Result<(), Fault> {", "the partials of `{}` stand in the body of `terms`", lines[at]);
    }
}

/// A body of `ports` terminals: between each two neighbours an affine contribution and one that is not, so that its terms
/// take both evaluations, and a delay when `delayed`, whose time `terms` judges between two of its writes.
struct Chain;

impl Chain {
    /// The source of the chain.
    fn source(ports: usize, delayed: bool) -> String {
        let names: Vec<String> = (0..ports).map(|port| format!("p{port}")).collect();
        let declared: Vec<String> = names.iter().map(|port| format!("{port}: Electrical")).collect();
        let contributions: Vec<String> = names
            .windows(2)
            .map(|pair| format!("i({a}) +> v({a}, {b}) * gain; i({b}) +> v({a}) * v({b}) * gain;", a = pair[0], b = pair[1]))
            .collect();
        let delay = if delayed { "i(p0) +> delay(p1, 1e-9);" } else { "" };
        let signals: String = names.iter().map(|port| format!("signal n{port}: Electrical; ")).collect();
        let bound: Vec<String> = names.iter().map(|port| format!("n{port}")).collect();
        format!(
            "pub module M({}) {{ gain: f64 = 0.375; }}\nanalog for M {{ {} {delay} }}\nmodule Top() {{ {signals}let m = M({}); }}",
            declared.join(", "),
            contributions.join(" "),
            bound.join(", ")
        )
    }

    /// Every declared partial, the written terms and the partials' values of the `terms` function of the chain printed at
    /// `bound`, at one point, and its source.
    fn run(ports: usize, delayed: bool, bound: usize, dual: bool) -> (Vec<(u32, u32, u32, u32)>, Vec<u64>, String) {
        let transpiler = Request::transpiler(&Self::source(ports, delayed), &["Top.m.gain"]).with_block_bound(bound);
        let transpiler = if dual { transpiler.with_dual_partials() } else { transpiler };
        let source = transpiler.source().expect("the source").to_string();
        let device = DifferentiatedDevice::compiled(transpiler);
        let terms = device.function("terms");
        let shape = device.handle.shape();
        let function = shape.functions.get(terms as usize).expect("the function");
        let declared = function.partials.iter().map(|partial| (partial.write, partial.write_offset, partial.read, partial.read_offset)).collect();
        let reads: Vec<Vec<u8>> = function
            .reads
            .iter()
            .enumerate()
            .map(|(i, read)| match DifferentiatedDevice::read_name(shape, read).as_str() {
                "time" => Bytes::real(0.0),
                "static" => vec![1],
                _ => Bytes::real(0.125 + 0.25 * i as f64),
            })
            .collect();
        let prepared = PreparedReads::position(&device.handle, terms);
        let given: Vec<Vec<u8>> = reads.into_iter().enumerate().filter(|(i, _)| Some(*i) != prepared).map(|(_, bytes)| bytes).collect();
        let written = Written::eval(&device.handle, terms, &given, Some(&vec![1; function.partials.len()])).unwrap_or_else(|e| panic!("{e}"));
        let bits = written.reals().iter().chain(&written.jacobian).map(|value| value.to_bits()).collect();
        (declared, bits, source)
    }
}

/// A list over the bound is a table and a loop (`RowTable`): the shape declares the same partials in the same order and
/// `terms` writes the same bits, for a body whose block is evaluated once and for one evaluated by groups.
#[test]
fn lists_printed_as_tables_give_the_bits_of_their_statements() {
    for (ports, delayed) in [(3, false), (9, false), (9, true)] {
        for dual in [false, true] {
            let (tabled, statements) = (Chain::run(ports, delayed, 1, dual), Chain::run(ports, delayed, usize::MAX, dual));
            assert!(tabled.2.contains("static ROWS") && !statements.2.contains("static ROWS"), "{ports} ports: one is tabled");
            // the first terminal has an affine term alone, whose partials are of the evaluation at 0
            assert!(!dual || tabled.2.contains("at_zero_[w_ as usize]"), "{ports} ports: a table of the evaluation at 0");
            assert_eq!(tabled.0, statements.0, "{ports} ports: the declared partials");
            assert_eq!(tabled.1, statements.1, "{ports} ports: the bits");
            assert!(tabled.1.iter().any(|bits| *bits != 0), "{ports} ports: something is written");
        }
        let (written, dual) = (Chain::run(ports, delayed, usize::MAX, false), Chain::run(ports, delayed, usize::MAX, true));
        assert_eq!((written.0, written.1), (dual.0, dual.1), "{ports} ports: the written partials and the dual numbers");
    }
}
