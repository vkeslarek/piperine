//! `Project`: the package a command works on, its runs, and the crate graph of one run. A run with a bench roots its graph at the bench file, a crate named
//! `bench` that depends on the package under the package's name and on each of the package's
//! direct dependencies under their names (Cargo's rule for an integration test); a run without
//! one roots at the package's crate. A lone file is a bench of the package found upward from it,
//! or a crate alone when there is none.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piperine_language::msl::{Diagnostic, Span};
use piperine_language::pom::{CrateGraph, CrateId, Design, DesignDiagnostic};
use piperine_project::{ResolverOptions, PackageError, PackageGraph, ProjectRoot, Resolver};

use crate::failure::Failure;
use crate::project_check::ProjectCheck;
use crate::request::{RequestOverrides, RunSpec};

/// The name the root crate of a run with a bench takes.
const BENCH: &str = "bench";
const MANIFEST: &str = "Piperine.toml";

/// What `Project::check` found when every stage passed: the package and how much it covered.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The package's name; a lone file's stem.
    pub package: String,
    /// The crates of the package graph, the root package's own among them, and the embedded
    /// `std` (a lone file with no package: the file and `std`). A bench is not counted.
    pub crates: usize,
    /// The runs of the manifest whose top was type-checked and elaborated.
    pub runs: usize,
    /// Whether the package was type-checked: every item of every crate for a package with no run (S3), the top of each run otherwise.
    pub typed: bool,
    /// Every warning of the check, each rendered against its file once.
    pub warnings: Vec<String>,
    /// The circuit faults the warnings tell, by instances and nodes: each island with no path to `gnd`, which a host may
    /// still cure by holding a node.
    pub faults: Vec<piperine_plan::CircuitFault>,
    /// The project of the check, holding the designs it read.
    project: Project,
}

impl Checked {
    /// What a check that passed found, with the project that holds the designs it read.
    pub(crate) fn new(package: String, crates: usize, runs: usize, warnings: Vec<String>, faults: Vec<piperine_plan::CircuitFault>, project: Project) -> Checked {
        Checked { package, crates, runs, typed: true, warnings, faults, project }
    }

    /// The project that was checked, holding every design the check read: a run of it takes that design, loaded and typed,
    /// and reads no file of it again. A file edited since is read by the project the check was made of, not by this one.
    pub fn project(&self) -> &Project {
        &self.project
    }
}

/// A design as a check read it: loaded, every item of it typed.
#[derive(Debug, Clone)]
pub(crate) struct Reading {
    /// The bench whose crate the design roots at; `None` for the package's own.
    pub(crate) bench: Option<PathBuf>,
    /// The design, with no diagnostic of its load.
    pub(crate) design: Arc<Design>,
    /// What typing every item of it warned about.
    pub(crate) typing_warnings: Vec<DesignDiagnostic>,
}

/// How far a command may go to resolve the package's dependencies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resolution {
    /// `--locked`: the lockfile is not written.
    pub locked: bool,
    /// `--offline`: no repository is fetched.
    pub offline: bool,
}

/// A package, or a lone file, ready to run.
#[derive(Debug, Clone)]
pub struct Project {
    name: String,
    /// The package directory; a lone file's own directory when it has no package.
    directory: PathBuf,
    /// The resolved packages; `None` for a lone file with no manifest upward.
    packages: Option<PackageGraph>,
    /// The manifest text of the package, read once.
    manifest: Option<String>,
    /// The runs of the package's own manifest (a dependency's are never read).
    runs: Vec<RunSpec>,
    /// The file `Project::file` was given: the bench of every request.
    lone: Option<PathBuf>,
    /// Whether every warning is an error (`--deny-warnings`, §0.2).
    deny_warnings: bool,
    /// The designs a check read, which this project runs; none for a project no check gave.
    readings: Vec<Reading>,
}

impl Project {
    /// The package of the nearest `Piperine.toml` upward from `start` (`E0170` when none).
    pub fn discover(start: &Path) -> Result<Project, Failure> {
        Project::discover_with(start, Resolution::default())
    }

    /// [`Project::discover`], resolving the dependencies no further than `resolution` allows.
    pub fn discover_with(start: &Path, resolution: Resolution) -> Result<Project, Failure> {
        match ProjectRoot::find_root(start) {
            Some(dir) => Project::at_with(&dir, resolution),
            None => {
                let message = format!("no `{MANIFEST}` found in `{}` or any directory above it", start.display());
                let diagnostic = Diagnostic::new("E0170", message, Span::new(0, 0), "a package holds a `Piperine.toml`");
                Err(Failure::Package(vec![PackageError { file: start.join(MANIFEST), text: String::new(), diagnostic }]))
            }
        }
    }

    /// The package at `dir`; no search upward.
    pub fn at(dir: &Path) -> Result<Project, Failure> {
        Project::at_with(dir, Resolution::default())
    }

    /// [`Project::at`], resolving the dependencies no further than `resolution` allows.
    pub fn at_with(dir: &Path, resolution: Resolution) -> Result<Project, Failure> {
        let options = ResolverOptions { locked: resolution.locked, offline: resolution.offline, ..ResolverOptions::default() };
        let packages = Resolver::resolve(dir, options).map_err(Failure::Package)?;
        let root = &packages.packages[0];
        let file = root.directory.join(MANIFEST);
        let text = std::fs::read_to_string(&file).map_err(|error| Failure::Io { path: file.clone(), error })?;
        let runs = RunSpec::read(&text, &file).unwrap_or_default();
        Ok(Project {
            name: root.manifest.package.name.clone(),
            directory: root.directory.clone(),
            runs,
            manifest: Some(text),
            packages: Some(packages),
            lone: None,
            deny_warnings: false,
            readings: Vec::new(),
        })
    }

    /// A lone file: a bench of the package found upward from its directory, a crate alone when
    /// there is none; a file under that package's `src/` is refused (`P0010`).
    pub fn file(path: &Path) -> Result<Project, Failure> {
        Project::file_with(path, Resolution::default())
    }

    /// [`Project::file`], resolving the dependencies of the package found no further than `resolution` allows.
    pub fn file_with(path: &Path, resolution: Resolution) -> Result<Project, Failure> {
        let file = path.canonicalize().map_err(|error| Failure::Io { path: path.to_path_buf(), error })?;
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(root) = ProjectRoot::find_root(&dir) else {
            return Ok(Project { name: stem, directory: dir, packages: None, manifest: None, runs: Vec::new(), lone: Some(file), deny_warnings: false, readings: Vec::new() });
        };
        let mut project = Project::at_with(&root, resolution)?;
        if file.starts_with(project.directory.join("src")) {
            let message = format!(
                "`{}` is part of the crate of package `{}`, not a bench: run a file outside `src/`, or a run of the package",
                path.display(),
                project.name
            );
            return Err(Failure::Host { code: "P0010", message });
        }
        project.name = stem;
        project.runs = Vec::new();
        project.lone = Some(file);
        Ok(project)
    }

    /// Makes every warning of this project an error (§0.2): a check, an open and a run fail on it.
    pub fn set_deny_warnings(&mut self, deny: bool) {
        self.deny_warnings = deny;
    }

    /// Whether every warning of this project is an error.
    pub(crate) fn denies_warnings(&self) -> bool {
        self.deny_warnings
    }

    /// The package's name; a lone file's stem.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The package directory; a lone file's directory when it has no package.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// The runs of the package's manifest, in source order; none for a lone file, and none when
    /// the run table is malformed (`request` reports why).
    pub fn runs(&self) -> &[RunSpec] {
        &self.runs
    }

    /// Every fault of the package's run table, each a `P0010` at its span.
    pub fn faults(&self) -> Vec<Failure> {
        match (&self.manifest, &self.lone) {
            (Some(text), None) => RunSpec::read(text, &self.directory.join(MANIFEST)).err().unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Every stage before the design is built, for the whole project: the run table, then for
    /// each run the request, the design, its top, the type check and the elaboration. A package
    /// with no run is parsed, resolved and type-checked whole (every item of every crate); a lone file is checked as a run of its own
    /// (an operating point) so that the top rule of a session applies. No compiler is invoked.
    /// Every failure of every run is collected.
    pub fn check(&self) -> Result<Checked, Vec<Failure>> {
        ProjectCheck::of(self).run()
    }

    /// The run `name` (the only run when `name` is `None`) with `overrides` applied, validated;
    /// a lone file's run is made from `overrides` alone and named by the file's stem.
    pub fn request(&self, name: Option<&str>, overrides: &RequestOverrides) -> Result<RunSpec, Failure> {
        if self.lone.is_some() {
            return RunSpec::from_flags(&self.name, overrides);
        }
        if let Some(first) = self.faults().into_iter().next() {
            return Err(first);
        }
        let names = || self.runs.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        let run = match name {
            Some(name) => self.runs.iter().find(|r| r.name == name),
            None if self.runs.len() == 1 => self.runs.first(),
            None => None,
        };
        let Some(run) = run else { return Err(Failure::NoRun { asked: name.map(str::to_string), runs: names() }) };
        let spec = run.merged(overrides)?;
        if let Some(bench) = &spec.bench {
            if !self.directory.join(bench).is_file() {
                let message = format!("run `{}`: the bench `{}` does not exist", spec.name, bench.display());
                return Err(spec.fault(spec.bench_at(), message, "no such file"));
            }
        }
        Ok(spec)
    }

    /// Whether the project is one file with no package of its own to check.
    pub(crate) fn is_lone(&self) -> bool {
        self.lone.is_some()
    }

    /// The manifest's runs.
    pub(crate) fn declared_runs(&self) -> &[RunSpec] {
        &self.runs
    }

    /// The package graph; none for a lone file with no package.
    pub(crate) fn package_graph(&self) -> Option<&CrateGraph> {
        self.packages.as_ref().map(|packages| &packages.graph)
    }

    /// The file that roots the crate of `spec`'s design beside the package: its bench, or the lone file.
    pub(crate) fn bench_of(&self, spec: &RunSpec) -> Option<PathBuf> {
        spec.bench.as_ref().map(|b| self.directory.join(b)).or_else(|| self.lone.clone())
    }

    /// The design of `spec` a run takes: the one a check read, with what typing it warned about, or the one read now.
    pub(crate) fn read(&self, spec: &RunSpec) -> Result<(Arc<Design>, Option<Vec<DesignDiagnostic>>), Failure> {
        let bench = self.bench_of(spec);
        match self.readings.iter().find(|reading| reading.bench == bench) {
            Some(reading) => Ok((Arc::clone(&reading.design), Some(reading.typing_warnings.clone()))),
            None => Ok((Arc::new(self.design(spec)?), None)),
        }
    }

    /// Holds `reading` for the runs of this project, one for each bench.
    pub(crate) fn keep(&mut self, reading: Reading) {
        if !self.readings.iter().any(|held| held.bench == reading.bench) {
            self.readings.push(reading);
        }
    }

    /// The crate graph of `spec`, read: rooted at its bench (or the lone file) when it has one,
    /// at the package's crate otherwise. A language error is a diagnostic of the design, not a
    /// failure here.
    pub fn design(&self, spec: &RunSpec) -> Result<Design, Failure> {
        let bench = self.bench_of(spec);
        let Some(packages) = &self.packages else {
            // a lone file with no package: the file and `std`
            return Ok(Design::load(bench.unwrap_or_default()));
        };
        let Some(bench) = bench else { return Ok(Design::load_crates(packages.graph.clone())) };
        let graph = Project::bench_graph(&bench, packages).map_err(|message| Failure::Host { code: "P0010", message })?;
        Ok(Design::load_crates(graph))
    }

    /// `bench` as the root crate over the package graph: the package's crates in their order
    /// and with their edges, then `bench` → the package and → each of its direct dependencies.
    fn bench_graph(bench: &Path, packages: &PackageGraph) -> Result<CrateGraph, String> {
        let refused = |e| format!("the crate graph of the bench `{}`: {e:?}", bench.display());
        let given = packages.graph.crates();
        let mut graph = CrateGraph::new();
        let root = graph.add_crate(BENCH, bench).map_err(refused)?;
        let mut ids = Vec::with_capacity(given.len());
        for krate in given {
            ids.push(graph.add_crate(&krate.name, krate.root.clone()).map_err(refused)?);
        }
        let id = |c: CrateId| ids[c.index()];
        for (k, krate) in given.iter().enumerate() {
            for d in &krate.dependencies {
                graph.add_dependency(ids[k], &d.name, id(d.crate_id)).map_err(refused)?;
            }
        }
        let package = &given[0];
        graph.add_dependency(root, &package.name, ids[0]).map_err(refused)?;
        for d in &package.dependencies {
            graph.add_dependency(root, &d.name, id(d.crate_id)).map_err(refused)?;
        }
        Ok(graph)
    }
}
