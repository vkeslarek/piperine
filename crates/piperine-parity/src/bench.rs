//! A twin loaded through the whole chain: `.msl` source, type check, elaboration to an `Ir`, the
//! compiled design and the solver circuit. A failing stage panics with its name and every diagnostic.

use std::path::PathBuf;
use std::sync::Arc;

use piperine_abi::raw::leaf;
use piperine_api::{Record, Streams};
use piperine_ir::{BranchKind, InstanceHandle, Ir, NodeRef, Terminal, ValueType};
use piperine_language::elaboration::{Elaborator, StructuralOverrides};
use piperine_language::types::Types;
use piperine_language::pom::{Design, DesignDiagnostic, Reflect};
use piperine_plan::CompositeLayout;
use piperine_solver::prelude::{AnalysisContext, BranchIdentifier, CircuitInstance, NodeIdentifier, ParamValue, Solver, TransferInput};
use piperine_transpile::{Compiled, Settings, Transpiler};

use crate::compile_cache::CompileCache;
use crate::corpus::Corpus;
use crate::mixed_design::Seen;
use crate::observed_variable::ObservedVariable;

/// A twin as a bound circuit that answers to the `.cir` names.
///
/// The fields drop in order: the circuit, which holds the loaded library's modules, goes before
/// the library.
pub struct Bench {
    circuit: CircuitInstance,
    compiled: Compiled,
    fixture: String,
    top: String,
    ir: Ir,
}

impl Bench {
    /// The twin of `tests/e2e/<scenario>/<fixture>.msl`.
    pub fn twin_path(fixture: &str) -> PathBuf {
        Corpus::of_repository().twin(fixture).model()
    }

    /// Loads `tests/e2e/twins/<fixture>.msl` as the compiled design.
    pub fn load(fixture: &str) -> Bench {
        Self::load_file(fixture, Self::twin_path(fixture))
    }

    /// Loads `tests/e2e/twins/<fixture>.msl` as the compiled design, built with `settings` (a test that must see
    /// the build hands the settings of a cache that holds no design).
    pub fn load_into(fixture: &str, settings: &Settings) -> Bench {
        Self::built(fixture, Self::twin_path(fixture), &StructuralOverrides::none(), settings)
    }

    /// Loads the twin text at `path` as the compiled design, reported under the name `fixture`.
    /// The design is transpiled and built with `rustc` into the cache the tests share, unless
    /// `PIPERINE_CACHE_DIR` names one; a failure names its stage.
    pub fn load_file(fixture: &str, path: impl Into<PathBuf>) -> Bench {
        Self::load_file_with(fixture, path, &StructuralOverrides::none())
    }

    /// [`load_file`](Self::load_file) with the before-run bindings `overrides` (`<instance>.<param>`)
    /// handed to the elaborator, so a binding of a structural param selects its body variant.
    pub fn load_file_with(fixture: &str, path: impl Into<PathBuf>, overrides: &StructuralOverrides) -> Bench {
        Self::built(fixture, path, overrides, &Self::settings(fixture))
    }

    /// The design of the virtual files `sources` (each a name and its text, the first the root) as the compiled design,
    /// reported under the name `fixture` and built into the cache [`load_file`](Self::load_file) builds into. The device
    /// library writes the operating-point variables `observed` names below the top (`m1.gm`), and no other.
    pub fn load_sources(fixture: &str, sources: Vec<(String, String)>, observed: &[String]) -> Bench {
        let design = sources.into_iter().fold(Design::builder(), |builder, (name, text)| builder.source(name, text)).build();
        Self::bound(fixture, &design, &StructuralOverrides::none(), &Self::settings(fixture), observed)
    }

    /// The twin text at `path` elaborated under `overrides`, compiled with `settings` and bound.
    fn built(fixture: &str, path: impl Into<PathBuf>, overrides: &StructuralOverrides, settings: &Settings) -> Bench {
        Self::bound(fixture, &Design::builder().root_file(path).build(), overrides, settings, &[])
    }

    /// `design` elaborated under `overrides` for a host that reads its variables `observed` (paths below the top), those
    /// marked, compiled with `settings` and bound.
    fn bound(fixture: &str, design: &Design, overrides: &StructuralOverrides, settings: &Settings, observed: &[String]) -> Bench {
        if !design.diagnostics().is_empty() {
            Self::fail(fixture, "parse", design.diagnostics());
        }
        let tops: Vec<String> = design.modules().into_iter().filter(|m| m.stands_alone()).filter_map(|m| m.name().map(str::to_string)).collect();
        let [top] = tops.as_slice() else {
            panic!("{fixture}: stage `parse`: expected one module without a port, found {tops:?}");
        };
        if let Err(found) = Types::check(design, top) {
            Self::fail(fixture, "typeck", &found);
        }
        let ir = Elaborator::new(design).run_with(top, &overrides.clone().with_observed(observed)).unwrap_or_else(|found| Self::fail(fixture, "elaborate", &found));
        let observed: Result<Vec<ObservedVariable>, String> = observed.iter().map(|path| ObservedVariable::find(&ir, &format!("{top}.{path}"))).collect();
        let ir = ObservedVariable::mark(ir, &observed.unwrap_or_else(|refusal| panic!("{fixture}: stage `observe`: {refusal}")));
        let transpiler = Transpiler::new(Arc::new(ir.clone())).unwrap_or_else(|error| panic!("{fixture}: stage `transpile`: {error}"));
        let compiled = transpiler.compile(settings).unwrap_or_else(|error| panic!("{fixture}: stage `compile`: {error}"));
        let circuit = compiled.circuit().unwrap_or_else(|error| panic!("{fixture}: stage `bind`: {error}"));
        Bench { circuit, compiled, fixture: fixture.to_string(), top: top.clone(), ir }
    }

    /// The compiler settings of a bench: those of the environment when it names a cache directory, else the
    /// environment's compiler building into the cache the tests share, so a test run never writes the user's own
    /// cache and a twin is compiled once.
    fn settings(fixture: &str) -> Settings {
        let named = std::env::var("PIPERINE_CACHE_DIR").ok().filter(|dir| !dir.is_empty());
        let cache = named.unwrap_or_else(|| CompileCache::shared().path().to_string_lossy().into_owned());
        Settings::resolve(&|name| match name {
            "PIPERINE_CACHE_DIR" => Some(cache.clone()),
            _ => std::env::var(name).ok(),
        })
        .unwrap_or_else(|error| panic!("{fixture}: stage `settings`: {error}"))
    }

    /// The elaborated design the bench runs.
    pub fn ir(&self) -> &Ir {
        &self.ir
    }

    /// The compiled design the bench runs.
    pub fn compiled(&self) -> &Compiled {
        &self.compiled
    }

    /// Panics with the fixture, failed stage and rendered design diagnostics.
    fn fail(fixture: &str, stage: &str, found: &[DesignDiagnostic]) -> ! {
        let rendered: Vec<String> = found.iter().map(|d| format!("{} (file {:?}): {} at {:?}", d.diagnostic.code, d.file, d.diagnostic.message, d.diagnostic.primary.0)).collect();
        panic!("{fixture}: stage `{stage}` failed with {} diagnostic(s):\n{}", found.len(), rendered.join("\n"))
    }

    /// The fixture name used to identify this bench in failures.
    pub fn fixture(&self) -> &str {
        &self.fixture
    }

    /// The bound circuit, available for solver analyses and parameter changes.
    pub fn circuit(&mut self) -> &mut CircuitInstance {
        &mut self.circuit
    }

    /// The path of an instance or node of the top module: `Top.<name>`.
    pub fn path(&self, name: &str) -> String {
        format!("{}.{name}", self.top)
    }

    /// The operating-point variable `path` names below the top: `m1.gm`; a refusal names the path.
    pub fn variable(&self, path: &str) -> Result<ObservedVariable, String> {
        ObservedVariable::find(&self.ir, &self.path(path))
    }

    /// The solver node of the top module's signal `name`.
    pub fn node(&self, name: &str) -> NodeIdentifier {
        let path = self.path(name);
        let node = self.ir.node_at(&path).unwrap_or_else(|| panic!("{}: no node `{path}`", self.fixture));
        NodeIdentifier::Anonymous(node.id().index())
    }

    /// The branch whose flow is the current of the source instance `name`: the private flow pin
    /// of the first potential branch among those `Body::source_branches` gives, else of its first switch branch, whose potential contributions are under conditions (the
    /// rule of the host's `i(source)`, Part III 8.3).
    pub fn source(&self, name: &str) -> BranchIdentifier {
        let path = self.path(name);
        let instance = self.ir.instance_at(&path).unwrap_or_else(|| panic!("{}: no instance `{path}`", self.fixture));
        let branches = instance.body().source_branches();
        let of_kind = |kind: BranchKind| branches.iter().find(|(_, branch)| branch.kind == kind).map(|(index, _)| *index);
        let branch = of_kind(BranchKind::Potential)
            .or_else(|| of_kind(BranchKind::Switch))
            .unwrap_or_else(|| panic!("{}: `{path}` has no potential branch", self.fixture));
        BranchIdentifier::new(path, format!("b{branch}.flow"))
    }

    /// The records the reactions of the design write at an operating point solved in the session `context`, on a circuit of its own
    /// with the params as written.
    pub fn operating_point_records(&self, context: AnalysisContext) -> Result<Vec<Record>, String> {
        let circuit = self.compiled.circuit().map_err(|error| format!("{}: the design does not bind: {error}", self.fixture))?;
        let seen = Seen::default();
        let mut solver = Solver::new(circuit).with_context(context).with_sink(seen.sink()).build();
        solver.dc().and_then(|mut dc| dc.solve()).map_err(|error| format!("{}: the operating point does not solve: {error}", self.fixture))?;
        let streams = Streams::of(Arc::new(self.ir.clone()));
        seen.all().iter().flat_map(|observation| streams.records(observation)).collect::<Result<Vec<Record>, _>>().map_err(|failure| format!("{}: {failure}", self.fixture))
    }

    /// The stimulus of the source instance `name` as the input of a transfer analysis: the flow unknown of its potential branch, or
    /// for a current source, which has none, the two nodes of its one flow branch.
    pub fn stimulus(&self, name: &str) -> TransferInput {
        let path = self.path(name);
        let instance = self.ir.instance_at(&path).unwrap_or_else(|| panic!("{}: no instance `{path}`", self.fixture));
        match instance.body().source_branches().as_slice() {
            [(_, only)] if only.kind == BranchKind::Flow => TransferInput::Current { plus: self.terminal_node(&instance, only.plus), minus: self.terminal_node(&instance, only.minus) },
            _ => TransferInput::Voltage(self.source(name)),
        }
    }

    /// The solver node the terminal `terminal` of the body of `instance` is bound to.
    fn terminal_node(&self, instance: &InstanceHandle<'_>, terminal: Terminal) -> NodeIdentifier {
        let node = match terminal {
            Terminal::Ground => Some(NodeRef::Ground),
            Terminal::Node(index) => instance.binding(index as usize),
            Terminal::Own(_) => None,
        };
        match node {
            Some(NodeRef::Node(node)) => NodeIdentifier::Anonymous(node.index()),
            Some(NodeRef::Ground) => NodeIdentifier::Gnd,
            None => panic!("{}: a branch of `{}` ends on no node of the design", self.fixture, instance.path()),
        }
    }

    /// Sets a param of an instance of the top module, as `CircuitInstance::set` does; an `Option<f64>`, as the `dc` of the
    /// library's sources is, takes `Some(value)`.
    pub fn set(&mut self, instance: &str, param: &str, value: f64) {
        let path = self.path(instance);
        let held = self.held(&path, param, value);
        self.circuit.set(&path, param, held).unwrap_or_else(|error| panic!("{}: set {path}.{param}: {error}", self.fixture));
    }

    /// `value` as the param `param` of the instance at `path` holds it: the bytes of `Some(value)` for an `Option<f64>`, else the
    /// number, which the circuit encodes or refuses.
    fn held(&self, path: &str, param: &str, value: f64) -> ParamValue {
        let optional = self.ir.instance_at(path).and_then(|instance| instance.body().params().iter().find(|declared| declared.name == param)).and_then(|declared| self.some(&declared.value_type, value));
        optional.map_or(ParamValue::Real(value), ParamValue::Bytes)
    }

    /// The bytes of `Some(value)` held as `ty` (ABI §4.2: the tag, then the payload); `None` for a type with no such payload.
    fn some(&self, ty: &ValueType, value: f64) -> Option<Vec<u8>> {
        /// The tag of `Some`, the second variant of `Option`.
        const SOME: u8 = 1;
        let layout = CompositeLayout::of(&self.ir, ty)?;
        let offset = |name: &str, scalar: u32| layout.leaves().iter().find(|part| part.name == name && part.leaf == scalar).map(|part| part.offset as usize);
        let (tag, payload) = (offset("tag", leaf::U8)?, offset("Some.0", leaf::F64)?);
        let mut bytes = vec![0; layout.width() as usize];
        *bytes.get_mut(tag)? = SOME;
        bytes.get_mut(payload..payload + size_of::<f64>())?.copy_from_slice(&value.to_le_bytes());
        Some(bytes)
    }
}
