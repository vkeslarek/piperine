//! `CompiledDesign`: a design elaborated, compiled and loaded once, which opens as many sessions as a host asks, on any thread.
//! What a request fixes at the build is its `DesignStructure`: the bench, the top, the printed signals, the params it
//! differentiates by and the structural params. Everything else of a request (the analysis, the options, the other params) is a
//! session's own.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use piperine_ir::{ExternalAbi, Ir};
use piperine_plan::GradientReads;
use piperine_language::pom::Design;
use piperine_transpile::{BuildStep, Compiled, OwnLinkerReason, Settings, Transpiler};

use crate::batch::declared_checks::DeclaredChecks;
use crate::compile_timing::CompileTiming;
use crate::failure::{Failure, SourceTexts};
use crate::gradients::DesignCasts;
use crate::host_value::HostValue;
use crate::metadata::DeclaredItems;
use crate::project::Project;
use crate::request::{RequestAnalysis, RunSpec};
use crate::session::observables::ObservablePath;
use crate::session::{FrontEnd, LinkFailure, ParamTarget, ResolvedRequest, Session, SessionBuilt};

/// A design elaborated, compiled and loaded once. `Send + Sync`; a clone is another handle on the same design.
#[derive(Clone)]
pub struct CompiledDesign {
    parts: Arc<DesignParts>,
}

/// What a compiled design holds: never written after the build.
struct DesignParts {
    /// The elaborated design, the `let`s the request prints marked observed.
    ir: Arc<Ir>,
    /// The library, its modules and its plans.
    compiled: Compiled,
    /// The top module's name.
    top: String,
    /// What the source of the design declares: its aliases and its `pub` items.
    declared: DeclaredItems,
    /// The warnings of the check, each rendered against its file.
    warnings: Vec<String>,
    /// How long each stage of the build took.
    timing: CompileTiming,
    /// What the request fixed at the build.
    structure: DesignStructure,
    /// The reads the build differentiated against: none for a request with no gradient.
    gradient_reads: GradientReads,
    /// Where the code of the design takes a derivative by a cast: none for a request with no gradient.
    casts: DesignCasts,
    /// What another build of the project starts from.
    origin: Arc<DesignOrigin>,
    /// What each file of the design read as at this build.
    sources: SourceTexts,
}

/// The project and the settings a design was built from: what `CompiledDesign::variant` builds the next one from.
struct DesignOrigin {
    /// The project the request belongs to.
    project: Project,
    /// Where `rustc` and the cache are.
    settings: Settings,
}

/// What a request fixes at the build: a difference in any of them is another design.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DesignStructure {
    /// The bench the crate graph is rooted at.
    bench: Option<PathBuf>,
    /// The top the request names.
    top: Option<String>,
    /// The printed signals, which the build marks observed.
    print: Vec<String>,
    /// The params the request differentiates by, in order: another set is another build.
    gradients: Vec<String>,
    /// Each structural param the request binds, by full path, with its value as text; sorted by path.
    structural: Vec<(String, String)>,
}

impl std::fmt::Debug for CompiledDesign {
    /// The top and how it was built: the design itself is too large to print.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompiledDesign").field("top", &self.parts.top).field("built", &self.built()).field("structure", &self.parts.structure).finish_non_exhaustive()
    }
}

impl CompiledDesign {
    /// `spec` of `project` elaborated, compiled (or found in the cache) and loaded; `settings` locate `rustc` and the cache.
    pub fn build(project: &Project, spec: &RunSpec, settings: &Settings) -> Result<CompiledDesign, Failure> {
        CompiledDesign::build_announced(project, spec, settings, &mut |_, _| {})
    }

    /// [`CompiledDesign::build`], calling `compiling` with the top's name and each [`BuildStep`] when the cache does not hold
    /// the design; `BuildStep::Started` comes once, before `rustc` runs.
    pub fn build_announced(project: &Project, spec: &RunSpec, settings: &Settings, compiling: &mut dyn FnMut(&str, BuildStep)) -> Result<CompiledDesign, Failure> {
        let origin = Arc::new(DesignOrigin { project: project.clone(), settings: settings.clone() });
        CompiledDesign::build_resolved(origin, spec, compiling).map(|(design, _)| design)
    }

    /// A session of `spec` bound to its own circuit: no elaboration, no print, no `rustc`. `P0010` naming the key when `spec`
    /// has another structure than this design (`bench`, `top`, `print`, `gradients` or a structural param of `params`) or names, as its `output`, one of
    /// its `ports` or a node of its `nodeset`, a signal the request of this design did not name and the solver holds no unknown for:
    /// [`CompiledDesign::variant`] gives the design of such a request.
    pub fn session(&self, spec: &RunSpec) -> Result<Session, Failure> {
        self.session_at(spec, &[])
    }

    /// [`CompiledDesign::session`] at a point of a batch: `values` are given after the request's own params and written together
    /// with them.
    pub(crate) fn session_at(&self, spec: &RunSpec, values: &[(String, HostValue)]) -> Result<Session, Failure> {
        let binding = Instant::now();
        let request = self.resolved(spec)?;
        Session::bound(self, spec, request, values, binding)
    }

    /// The names of `spec` in this design, which must be the design of `spec` (`P0010`).
    pub(crate) fn resolved<'r>(&self, spec: &'r RunSpec) -> Result<ResolvedRequest<'r>, Failure> {
        if let Some(key) = self.differs_from(spec)? {
            let message = format!("run `{}`: `{key}` is not what the design was built with, and the build fixes it: open the session on the design of this request (`CompiledDesign::variant`)", spec.name);
            return Err(Failure::Host { code: "P0010", message });
        }
        ResolvedRequest::of(self.ir(), spec, Session::probes_of(self.ir(), spec)?)
    }

    /// The design of the same project and settings for `spec`: this one when `spec` has this design's structure, a new build
    /// when it has not.
    pub fn variant(&self, spec: &RunSpec) -> Result<CompiledDesign, Failure> {
        // a param path this design does not have may be one of the other structure: that build says so when it is not
        match self.differs_from(spec) {
            Ok(None) => Ok(self.clone()),
            Ok(Some(_)) | Err(_) => CompiledDesign::build_resolved(self.parts.origin.clone(), spec, &mut |_, _| {}).map(|(design, _)| design),
        }
    }

    /// The top module's name.
    pub fn top(&self) -> &str {
        &self.parts.top
    }

    /// How the design was built: compiled now, or found in the cache.
    pub fn built(&self) -> SessionBuilt {
        let source = self.compiled().source_path();
        if self.compiled().report().cache_hit { SessionBuilt::Cached { source } } else { SessionBuilt::Compiled { source } }
    }

    /// Why the build of this design was linked by the compiler's own linker; `None` when the system's linked it, and
    /// when the cache held the design.
    pub fn own_linker(&self) -> Option<OwnLinkerReason> {
        self.compiled().own_linker()
    }

    /// How long each stage of the build took; its bind stage is the resolution of the request's names alone.
    pub fn compile_timing(&self) -> CompileTiming {
        self.parts.timing
    }

    /// Whether the design places a device whose state every session of the process shares, so that two sessions at once would
    /// run into each other: a firmware (`extern "cosim"`), whose mutable `static`s are one for the process. A batch over such a
    /// design runs on one thread unless the request names a thread count. No other device has such state: a library keeps
    /// none (ABI §12.2).
    pub fn shares_state_between_sessions(&self) -> bool {
        self.ir().instances().any(|instance| instance.body().external().is_some_and(|external| matches!(external.abi, ExternalAbi::Cosim)))
    }

    /// Whether a run of this design can be judged at all: an instance of it writes a `require` or a `target`, calls `fatal`,
    /// or is an extern device, whose records the design does not say.
    pub fn holds_checks(&self) -> bool {
        DeclaredChecks::any(self.ir())
    }

    /// The elaborated design.
    pub(crate) fn ir(&self) -> &Arc<Ir> {
        &self.parts.ir
    }

    /// The loaded library, its modules and its plans.
    pub(crate) fn compiled(&self) -> &Compiled {
        &self.parts.compiled
    }

    /// What the request fixed at the build.
    pub(crate) fn structure(&self) -> &DesignStructure {
        &self.parts.structure
    }

    /// The reads the build differentiated against.
    pub(crate) fn gradient_reads(&self) -> &GradientReads {
        &self.parts.gradient_reads
    }

    /// Where the code of the design takes a derivative by a cast.
    pub(crate) fn casts(&self) -> &DesignCasts {
        &self.parts.casts
    }

    /// What the source of the design declares.
    pub(crate) fn declared(&self) -> &DeclaredItems {
        &self.parts.declared
    }

    /// The warnings of the check of the design, each rendered against its file.
    pub fn warnings(&self) -> &[String] {
        &self.parts.warnings
    }

    /// What each file of the design read as when it was built.
    pub(crate) fn sources(&self) -> &SourceTexts {
        &self.parts.sources
    }

    /// The design of `spec` as its source reads now, for the lines a failure shows; `None` when it no longer loads.
    pub(crate) fn source(&self, spec: &RunSpec) -> Option<Design> {
        self.parts.origin.project.design(spec).ok()
    }

    /// Whether a warning of a run fails it, as one of the check did (`Project::set_deny_warnings`).
    pub(crate) fn denies_warnings(&self) -> bool {
        self.parts.origin.project.denies_warnings()
    }

    /// The session [`Session::open_announced`] gives: the build, then a session on the names the build resolved.
    pub(crate) fn open(project: &Project, spec: &RunSpec, settings: &Settings, compiling: &mut dyn FnMut(&str, BuildStep)) -> Result<Session, Failure> {
        let origin = Arc::new(DesignOrigin { project: project.clone(), settings: settings.clone() });
        let (design, request) = CompiledDesign::build_resolved(origin, spec, compiling)?;
        Session::bound(&design, spec, request, &[], Instant::now())
    }

    /// The design of `spec`, with the names of `spec` as the build resolved them: every one of them is resolved before anything
    /// compiles, so a typo costs no `rustc`.
    fn build_resolved<'r>(origin: Arc<DesignOrigin>, spec: &'r RunSpec, compiling: &mut dyn FnMut(&str, BuildStep)) -> Result<(CompiledDesign, ResolvedRequest<'r>), Failure> {
        let opening = Instant::now();
        let FrontEnd { ir, top, declared, mut warnings, timing: front, sources } = Session::elaborate(&origin.project, spec)?;
        let probes = Session::probes_of(&ir, spec)?;
        warnings.extend(Session::probes_left_out(&ir, spec));
        let ir = Session::with_observed(ir, &probes);
        let request = ResolvedRequest::of(&ir, spec, probes)?;
        let structure = DesignStructure::of(&ir, spec)?;
        let gradient_reads = request.gradients.reads(&ir);
        let (compiled, casts) = CompiledDesign::compile(&ir, &origin, spec, gradient_reads.clone(), &mut |step| compiling(&top, step))?;
        let timing = CompileTiming::of(&front, compiled.report(), opening.elapsed());
        Ok((CompiledDesign { parts: Arc::new(DesignParts { ir, compiled, top, declared, warnings, timing, structure, gradient_reads, casts, origin, sources }) }, request))
    }

    /// `ir`, the design of `spec`, compiled or found in the cache, with the partials of `reads`, and the casts of its code; `compiling` is called once
    /// before `rustc` runs. The compiled design owns what a bind reads: the transpiler's plans are dropped here, so the two never live together with a circuit. A
    /// library of an extern module that cannot be opened or matched is a coded diagnostic at the module.
    fn compile(ir: &Arc<Ir>, origin: &DesignOrigin, spec: &RunSpec, reads: GradientReads, compiling: &mut dyn FnMut(BuildStep)) -> Result<(Compiled, DesignCasts), Failure> {
        let failures = LinkFailure { project: &origin.project, spec };
        let transpiler = Transpiler::differentiated(ir.clone(), reads).map_err(|e| failures.of(e))?;
        let compiled = transpiler.compile_announced(&origin.settings, compiling).map_err(|e| failures.of(e))?;
        Ok((compiled, DesignCasts::of(&transpiler)))
    }

    /// The first key of `spec` that names a signal this design holds no unknown for, since the request it was built for did not name it
    /// (Part II §6 rule 19).
    fn key_of_an_explicit_node(&self, spec: &RunSpec) -> Option<&'static str> {
        let (ir, top) = (self.ir(), self.ir().top().path());
        let names_one = |entry: &str| entry.trim_start_matches("v(").trim_end_matches(')').split(',').any(|path| ObservablePath::names_explicit_node(ir, top, path.trim()));
        spec.named_nodes().find(|(_, entry)| names_one(entry)).map(|(key, _)| key)
    }

    /// The first key of `spec` that asks another design than this one, `None` when this is its design. The params are read
    /// last: their paths mean something only in a design of the same top.
    fn differs_from(&self, spec: &RunSpec) -> Result<Option<&'static str>, Failure> {
        let named = DesignStructure { structural: self.structure().structural.clone(), ..DesignStructure::named(spec) };
        if let Some(key) = self.structure().differs(&named) {
            return Ok(Some(key));
        }
        if let Some(key) = self.structure().differs(&DesignStructure::of(self.ir(), spec)?) {
            return Ok(Some(key));
        }
        Ok(self.key_of_an_explicit_node(spec))
    }
}

impl DesignStructure {
    /// Of `spec` on `ir`: each param the request binds whose value the elaboration of `ir` took, by full path, with its value as text, sorted
    /// by path. A param bound twice has its last value, as a run writes it.
    pub(crate) fn of(ir: &Ir, spec: &RunSpec) -> Result<DesignStructure, Failure> {
        let top = ir.top().path();
        let mut bound = BTreeMap::new();
        for (entry, value) in &spec.params {
            let target = ParamTarget::resolve(ir, top, entry, Some(value))?;
            if target.param.fixes_design(ir) {
                bound.insert(target.label(), value.shown().trim().to_string());
            }
        }
        // the run starts at the first point of its sweep, whose value an initial value that reads the param holds
        if let RequestAnalysis::Dc { sweep, from, .. } = &spec.analysis {
            let swept = ParamTarget::resolve(ir, top, sweep, Some(&HostValue::Real(*from)))?;
            if swept.param.gives_an_initial_value(ir) {
                bound.insert(swept.label(), HostValue::Real(*from).shown());
            }
        }
        Ok(DesignStructure { structural: bound.into_iter().collect(), ..DesignStructure::named(spec) })
    }

    /// The first key that differs: `bench`, `top`, `print`, `gradients` or `params`.
    pub(crate) fn differs(&self, other: &DesignStructure) -> Option<&'static str> {
        [
            ("bench", self.bench != other.bench),
            ("top", self.top != other.top),
            ("print", self.print != other.print),
            ("gradients", self.gradients != other.gradients),
            ("params", self.structural != other.structural),
        ]
        .into_iter()
        .find_map(|(key, differs)| differs.then_some(key))
    }

    /// The four keys of `spec` that need no design to be read, and no structural param.
    fn named(spec: &RunSpec) -> DesignStructure {
        DesignStructure { bench: spec.bench.clone(), top: spec.top.clone(), print: spec.print.clone(), gradients: spec.differentiated().to_vec(), structural: Vec::new() }
    }
}
