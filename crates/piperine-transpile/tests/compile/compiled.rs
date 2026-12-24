//! The compiled design as modules and a circuit (checks C26, C27, C28, C29, C105): each running body is bound to the module the library gives
//! under its name, as the plan says which bodies run; every loaded default shape equals the plan's
//! shape entry by entry; a library whose shape differs from its plan is refused naming the entry;
//! the shape of every golden body and of the digital bodies of two bench cases, their discrete pins read from the
//! table file, equals its plan's table by table;
//! a panic in compiled code comes back as a fault with its message and the instance answers the
//! next call; the compiled divider solves to the divider ratio; and one compiled design is shared by two threads that each
//! build a circuit of it.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Barrier, Mutex};

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{List, RawDeviceType, RawRead, RawShape, RawWrite, status};
use piperine_abi::shape::view::ShapeView;
use piperine_ir::{BodyId, Ir, IrBuilder, NodeRef};
use piperine_plan::{BodyPlan, Modules, PlanNetlist};
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};
use piperine_transpile::{Compiled, TranspileError, Settings, Transpiler};

use piperine_ir_fixtures::devices;
use piperine_ir_fixtures::circuits;

use circuits::HandCircuits;
use devices::Devices;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::digital_cases::BenchCases;

/// Writing an executable and exec'ing it races with another thread's `fork` holding the write
/// descriptor (ETXTBSY); the tests here take turns.
pub(crate) static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A design compiled under fresh settings.
pub(crate) struct CompileTarget;

impl CompileTarget {
    pub(crate) fn compile(ir: &Ir, settings: &Settings) -> Compiled {
        let t = Transpiler::new(Arc::new(ir.clone())).unwrap_or_else(|e| panic!("{e}"));
        t.compile(settings).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The settings of a build into the cache every test shares: none of the tests that ask is about the cache.
    pub(crate) fn shared() -> Settings {
        CompileCache::shared().settings()
    }
}

/// The five M1 bodies in one design.
struct AllFiveDesign;

impl AllFiveDesign {
    /// A design that holds every M1 device body (the top is a resistor alone).
    fn all_five() -> Ir {
        let mut b = IrBuilder::new();
        let r = Devices::resistor(&mut b);
        Devices::capacitor(&mut b);
        Devices::voltage_source(&mut b);
        Devices::current_source(&mut b);
        Devices::diode(&mut b);
        let top = Devices::alone(&mut b, r, "R", 1, vec![1000.0]);
        b.finish(top)
    }
}

/// The elements of an ABI list.
struct LoadedItems;

impl LoadedItems {
    /// A list's elements, read through the safe accessor.
    fn items<T: Copy>(list: &List<'_, T>) -> Vec<T> {
        (0..list.len()).map(|i| *list.get(i).expect("a readable element")).collect()
    }
}

// RS-05 AC 1: a library's modules are read through its symbol and bound by body, as the plan
// says: a body with an `analog` block or a held node has the module of its name, a body with
// nothing to run has none.
#[test]
fn modules_come_through_the_symbol_and_bind_by_body() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileTarget::shared();
    let ir = HandCircuits::divider();
    let compiled = CompileTarget::compile(&ir, &settings);

    let mut running = 0;
    for body in ir.bodies() {
        let ours = Modules::module(&compiled, body.id());
        let runs = body.analog().is_some() || body.nodes().iter().any(|node| node.initial_value.is_some());
        assert_eq!(ours.is_some(), runs, "{}: the library runs the bodies the plan runs", body.name());
        let Some(ours) = ours else { continue };
        running += 1;
        assert_eq!(ours.name().as_str(), body.name());
        assert!(std::ptr::eq(ours, compiled.loaded().module(body.name()).expect("in the library")), "through the symbol");
    }
    assert_eq!(running, 2, "the divider's V source and resistor run; its top has no analog block");
    assert!(Modules::module(&compiled, ir.top().body().id()).is_none(), "the top body has no module");
    assert_eq!(compiled.loaded().names(), vec!["Vsource", "Resistor"]);
}

/// What a test reads of a shape, entry by entry, as plain values.
struct Entries;

impl Entries {
    fn of(shape: &RawShape<'_>) -> Vec<String> {
        let mut out = Vec::new();
        for p in LoadedItems::items(&shape.continuous_pins) {
            out.push(format!(
                "continuous pin {} {} unit {} linkage {:?} present {} hold {:?} tolerances {:?}",
                p.name.as_str(), p.origin.as_str(), p.unit.as_str(), (p.linkage.linkage_kind, p.linkage.port_position, p.linkage.flags), p.present,
                p.hold_potential, (p.potential_tolerance, p.flow_tolerance)
            ));
        }
        for p in LoadedItems::items(&shape.discrete_pins) {
            out.push(format!(
                "discrete pin {} {} unit {} linkage {:?} present {} flags {} size {} init {:?} elements {}",
                p.name.as_str(), p.origin.as_str(), p.unit.as_str(), (p.linkage.linkage_kind, p.linkage.port_position, p.linkage.flags), p.present,
                p.flags, p.layout.size, p.initial_value.as_slice(), p.element_count
            ));
        }
        for p in LoadedItems::items(&shape.event_pins) {
            out.push(format!("event pin {} {} linkage {:?}", p.name.as_str(), p.origin.as_str(), (p.linkage.linkage_kind, p.linkage.port_position, p.linkage.flags)));
        }
        for t in LoadedItems::items(&shape.terms) {
            out.push(format!(
                "term {} {} operator {} {} {} tolerance {} delay {}",
                t.name.as_str(), t.origin.as_str(), t.operator, t.positive, t.negative, t.state_tolerance, t.maximum_delay
            ));
        }
        for limit in LoadedItems::items(&shape.limits) {
            out.push(format!("limit {} {}", limit.name.as_str(), limit.origin.as_str()));
        }
        for source in LoadedItems::items(&shape.small_signal_sources) {
            out.push(format!("small-signal source {} {} kind {}", source.name.as_str(), source.origin.as_str(), source.small_signal_source_kind));
        }
        for f in LoadedItems::items(&shape.functions) {
            let reads = |l: &List<'_, RawRead>| LoadedItems::items(l).iter().map(|c| (c.aspect, c.index, c.element)).collect::<Vec<_>>();
            let writes = |l: &List<'_, RawWrite>| LoadedItems::items(l).iter().map(|c| (c.aspect, c.index)).collect::<Vec<_>>();
            let partials: Vec<_> = LoadedItems::items(&f.partials).iter().map(|p| (p.write, p.write_offset, p.read, p.read_offset)).collect();
            out.push(format!(
                "function {} {} flags {} reads {:?} writes {:?} partials {:?}",
                f.name.as_str(), f.origin.as_str(), f.flags, reads(&f.reads), writes(&f.writes), partials
            ));
        }
        let watches = shape.crossings.len() + shape.operating_point_variables.len() + shape.traces.len();
        out.push(format!("watches {} reactions {}", watches, shape.reactions.len()));
        out
    }
}

// RS-05 AC 2: every loaded module has a shape equal, entry by entry, to the shape
// `piperine-plan` gives for the same body.
#[test]
fn loaded_shapes_equal_the_plans_entry_by_entry() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileTarget::shared();
    let ir = AllFiveDesign::all_five();
    let compiled = CompileTarget::compile(&ir, &settings);
    let mut checked = 0;
    for body in ir.bodies() {
        let module = Modules::module(&compiled, body.id()).unwrap_or_else(|| panic!("{} has a module", body.name()));
        let plan = BodyPlan::build(body).expect("the body plans");
        let (want, got) = (Entries::of(plan.shape()), Entries::of(module.default_shape()));
        assert!(want.len() > 3, "{}: a shape with entries", body.name());
        assert_eq!(got, want, "{}", body.name());
        checked += 1;
    }
    assert_eq!(checked, 5, "Resistor, Capacitor, Vsource, Isource, Diode");
}

// FS-P4 AC 2 (check C25 of front-end-scaling): the shape a loaded library returns for a body equals its plan's, table
// by table, its discrete pins declared from the table file: the five golden bodies, and the digital bodies of the
// bench cases `counter64` and `dpwm`, whose pins are rows of the table (one of them a custom layout with an initial value).
#[test]
fn the_loaded_shape_of_every_golden_body_equals_its_plan() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileTarget::shared();
    let mut designs = vec![("the five golden bodies".to_string(), AllFiveDesign::all_five())];
    for case in ["counter64", "dpwm"] {
        let bench = BenchCases::named(case).unwrap_or_else(|| panic!("no bench case {case}"));
        designs.push((case.to_string(), SourceElaboration::ir(&bench.source, bench.top)));
    }
    let (mut bodies, mut discrete) = (0, 0);
    for (name, ir) in designs {
        let compiled = CompileTarget::compile(&ir, &settings);
        for body in ir.bodies() {
            let Some(module) = Modules::module(&compiled, body.id()) else { continue };
            let plan = BodyPlan::build(body).unwrap_or_else(|e| panic!("{name}: {} plans: {e:?}", body.name()));
            let expected = ShapeView::of(plan.shape()).expect("the plan's shape reads");
            let loaded = ShapeView::of(module.default_shape()).unwrap_or_else(|e| panic!("{name}: {}: {e:?}", body.name()));
            assert_eq!(loaded.tables(), expected.tables(), "{name}: {}: the loaded shape is the plan's, table by table", body.name());
            bodies += 1;
            discrete += expected.discrete_pins().count();
        }
    }
    assert!(bodies >= 7, "the five golden bodies and the digital ones: {bodies}");
    assert!(discrete > 0, "a body with discrete pins, read from the table");
}

// RS-05 AC 2: a library whose shape differs from the plan's is refused with the body and the
// entry named. The compiler here is a wrapper that renames the pin `p` in the generated source
// before building it, a printing defect the check exists to catch.
#[test]
fn a_shape_that_differs_from_its_plan_is_refused() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let work = tempfile::tempdir().unwrap();
    let wrapper = work.path().join("rustc");
    let script = "#!/bin/sh\nREAL=$(command -v rustc)\n\
        if [ \"$1\" = \"-vV\" ]; then exec \"$REAL\" -vV; fi\n\
        for a in \"$@\"; do shift; case \"$a\" in\n\
          *design.rs) sed 's/ContinuousPinSpecification::new(\"p\", /ContinuousPinSpecification::new(\"pp\", /' \"$a\" > \"$(dirname \"$a\")/mutated.rs\"\n\
                      set -- \"$@\" \"$(dirname \"$a\")/mutated.rs\";;\n\
          *) set -- \"$@\" \"$a\";; esac; done\nexec \"$REAL\" \"$@\"\n";
    std::fs::write(&wrapper, script).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let settings = Settings::new(Some(wrapper), work.path().join("cache"));

    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let t = Transpiler::new(Arc::new(b.finish(top))).unwrap();
    let err = t.compile(&settings).expect_err("the library's shape differs from the plan's");
    let TranspileError::ShapeMismatch { body, entry } = &err else { panic!("{err:?}") };
    assert_eq!(body, "Resistor");
    assert!(entry.starts_with("continuous_pins 0:"), "the entry is named: {entry}");
    assert!(entry.contains("\"p\"") && entry.contains("\"pp\""), "both sides are shown: {entry}");
    assert!(err.to_string().contains("transpiler defect"), "{err}");
}

// RS-06 AC 6: value-level code that panics fails the call with a fault that carries the panic
// message, and the process and the instance stay usable. The compiler here is a wrapper that
// adds `if p > 100.0 { panic!(..) }` to the resistor's generated `terms` before building it: a
// panic in compiled code the transpiler itself never writes.
#[test]
fn a_panic_in_compiled_code_is_a_fault_and_the_instance_survives() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let work = tempfile::tempdir().unwrap();
    let inject = work.path().join("inject.sed");
    std::fs::write(&inject, "s/let p = cx_.read::<f64>(ReadPosition::at(0))?;/let p = cx_.read::<f64>(ReadPosition::at(0))?; if p > 100.0 { panic!(\"boom at {p}\"); }/\n").unwrap();
    let wrapper = work.path().join("rustc");
    let script = format!(
        "#!/bin/sh\nREAL=$(command -v rustc)\n\
        if [ \"$1\" = \"-vV\" ]; then exec \"$REAL\" -vV; fi\n\
        for a in \"$@\"; do shift; case \"$a\" in\n\
          *design.rs) sed -f '{}' \"$a\" > \"$(dirname \"$a\")/mutated.rs\"\n\
                      set -- \"$@\" \"$(dirname \"$a\")/mutated.rs\";;\n\
          *) set -- \"$@\" \"$a\";; esac; done\nexec \"$REAL\" \"$@\"\n",
        inject.display()
    );
    std::fs::write(&wrapper, script).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let settings = Settings::new(Some(wrapper), work.path().join("cache"));

    let mut b = IrBuilder::new();
    let body = Devices::resistor(&mut b);
    let top = Devices::alone(&mut b, body, "R", 1, vec![1000.0]);
    let ir = b.finish(top);
    let compiled = CompileTarget::compile(&ir, &settings);
    let module = Modules::module(&compiled, body).expect("the resistor's module");
    let handle = DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create: {e}"));
    let k = handle.shape().functions.iter().position(|f| f.name.as_str() == "terms").expect("terms") as u32;
    // terms reads [p, n, r] and writes b0.flow, with two partials
    let run = |p: f64| {
        let input: Vec<[u8; 8]> = [p, 0.0, 1000.0].iter().map(|v| v.to_le_bytes()).collect();
        let reads: Vec<&[u8]> = input.iter().map(|b| b.as_slice()).collect();
        let mut out = [0u8; 8];
        let mut jac = [0.0; 2];
        handle.evaluate(k, &reads, &mut [&mut out[..]], &[1, 1], &mut jac).map(|()| f64::from_le_bytes(out))
    };

    let fault = run(200.0).expect_err("the injected panic fires above 100 V");
    assert_eq!(fault.status, status::FAULT, "{fault}");
    assert!(fault.message.contains("boom at 200"), "the panic's message is carried: {fault}");
    // the same instance answers the next call, with the resistor's value
    assert_eq!(run(0.5).unwrap_or_else(|e| panic!("the call after the fault: {e}")), 0.5 / 1000.0);
    // and faults again where the code panics, the process still alive
    assert!(run(300.0).is_err_and(|e| e.status == status::FAULT && e.message.contains("boom at 300")));
}

// RS-05 independent test: the compiled resistor divider runs a `Dc` and `mid` reads the divider
// ratio (10 V across 1 k and 3 k: 7.5 V) to 1e-12 relative.
#[test]
fn the_compiled_divider_solves() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileTarget::shared();
    let ir = HandCircuits::divider();
    let compiled = CompileTarget::compile(&ir, &settings);
    let mid = NodeIdentifier::Anonymous(ir.node_at("Divider.mid").expect("node mid").id().index());
    let vin = ir.node_at("Divider.vin").expect("node vin");
    assert_eq!(ir.instance_at("Divider.v1").expect("v1").binding(0), Some(NodeRef::Node(vin.id())));

    let mut circuit = compiled.circuit().unwrap_or_else(|e| panic!("circuit: {e}"));
    let v = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("solve").get_node(&mid).expect("v(mid)");
    let expected = 10.0 * 3000.0 / (1000.0 + 3000.0);
    assert!((v - expected).abs() <= 1e-12 * expected, "v(mid) = {v}, divider ratio {expected}");
}

/// A supplier of modules other than `Compiled` itself: the modules of a compiled design, withholding the bodies named
/// in `withheld`.
struct Supplier {
    from: Compiled,
    withheld: &'static [&'static str],
}

impl Modules for Supplier {
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType> {
        let name = self.from.ir().body(body).name();
        if self.withheld.contains(&name) { None } else { Modules::module(&self.from, body) }
    }
}

/// The instance paths of a circuit the netlist built from a supplier.
struct CircuitInstances;

impl CircuitInstances {
    /// The sorted instance paths bound by `PlanNetlist::circuit` over `supplier`, and the circuit.
    fn bound(ir: &Ir, supplier: &Supplier) -> (Vec<String>, piperine_solver::prelude::CircuitInstance) {
        let circuit = PlanNetlist::new(ir).circuit(supplier).unwrap_or_else(|e| panic!("circuit: {e}"));
        let mut paths = circuit.bound().names.instances.clone();
        paths.sort();
        (paths, circuit)
    }
}

// `PlanNetlist::circuit` binds each instance to the module of its body as whatever implements `Modules` supplies it,
// and nothing else: here a compiled design that withholds bodies.
#[test]
fn the_netlist_binds_whatever_supplies_the_modules() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileTarget::shared();
    let ir = HandCircuits::divider();
    let supplier = |withheld| Supplier { from: CompileTarget::compile(&ir, &settings), withheld };

    // every module supplied: the three instances are bound and the divider reads 7.5 V
    // (10 V across 1 k and 3 k)
    let (paths, mut circuit) = CircuitInstances::bound(&ir, &supplier(&[]));
    assert_eq!(paths, ["Divider.r1", "Divider.r2", "Divider.v1"]);
    let mid = NodeIdentifier::Anonymous(ir.node_at("Divider.mid").expect("mid").id().index());
    let v = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("solve").get_node(&mid).expect("v(mid)");
    assert!((v - 7.5).abs() < 1e-9, "v(mid) = {v}");

    // a body the supplier does not supply gets no device: only the source is bound
    let (paths, _) = CircuitInstances::bound(&ir, &supplier(&["Resistor"]));
    assert_eq!(paths, ["Divider.v1"]);
}

/// The thread marks of a type, held when the target compiles.
struct ThreadMarks;

impl ThreadMarks {
    /// Compiles only for a type that threads may share and that may move to another thread.
    fn send_and_sync<T: Send + Sync>() {}

    /// Compiles only for a type each thread may take a copy of.
    fn send_sync_and_clone<T: Send + Sync + Clone>() {}
}

// SMO-17: a compiled design crosses threads, and so do the settings it was built under. The marks follow from the fields:
// a field that is not `Send + Sync` stops this target from compiling.
#[test]
fn smo17_a_compiled_design_is_send_and_sync() {
    ThreadMarks::send_and_sync::<Compiled>();
    ThreadMarks::send_sync_and_clone::<Settings>();
}

// SMO-17, ABI §12.2 and §12.6: two threads instantiate one compiled design at the same time, each getting a circuit of
// the three instances `RcLowpass` places.
#[test]
fn smo17_two_threads_instantiate_one_compiled_design() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileTarget::shared();
    let compiled = CompileTarget::compile(&HandCircuits::rc_lowpass(), &settings);
    let together = Barrier::new(2);
    let instantiate = || {
        together.wait();
        compiled.circuit().map(|circuit| {
            let mut paths = circuit.bound().names.instances.clone();
            paths.sort();
            paths
        }).map_err(|error| error.to_string())
    };
    let built = std::thread::scope(|scope| {
        let threads = [scope.spawn(instantiate), scope.spawn(instantiate)];
        threads.map(|thread| thread.join().expect("the thread ends"))
    });
    for paths in built {
        assert_eq!(paths, Ok(["RcLowpass.c1", "RcLowpass.r1", "RcLowpass.v1"].map(String::from).to_vec()));
    }
}

/// A design whose body name and noise group hold braces.
struct BracedNames;

impl BracedNames {
    /// `Mid` takes a struct key param, so its body is `Mid~p={1.0,1}`.
    const SOURCE: &str = "#[derive(Repr)]\n\
struct P { g: f64, n: i8 }\n\
module Res(a: Electrical, b: Electrical) { g: f64 = 1.0; }\n\
analog for Res { i(a, b) +> v(a, b) * g; }\n\
module Mid(a: Electrical, b: Electrical) { p: P = P { g: 1.0, n: 1 }; for k in 0..(p.n as usize) { let r = Res(a, b); } }\n\
analog for Mid { i(a, b) +> v(a, b) * p.g + white_noise(1e-18, \"{n}\"); }\n\
module Top() { signal a: Electrical; let m = Mid(a, gnd); }\n";
}

#[test]
fn a_name_with_braces_is_text_in_the_generated_code() {
    // the name of a body and of a noise group are written into the messages of the faults, never read as a format
    let ir = SourceElaboration::ir(BracedNames::SOURCE, "Top");
    let body = ir.bodies().find(|body| body.name().starts_with("Mid~p={")).expect("the body of `Mid` is named by its key").id();
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let compiled = CompileTarget::compile(&ir, &CompileTarget::shared());
    assert!(Modules::module(&compiled, body).is_some(), "the library gives the module of the body");
}
