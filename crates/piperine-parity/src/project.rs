//! `ParityProject`: a crate graph read from disk (a root crate and the dependency crates it names),
//! taken through type check and elaboration to an `Ir`, and through the transpiler to a circuit
//! on the solver. It is how the tests of `msl-digital` run MSL that places items of another
//! package (the buck) without a host API. A stage that refuses the design is returned with its
//! name, never a panic.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piperine_ir::Ir;
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{CrateGraph, Design, DesignDiagnostic};
use piperine_language::types::Types;
use piperine_solver::prelude::{AnalysisContext, CircuitInstance};
use piperine_transpile::print::BlockChunks;
use piperine_transpile::{Compiled, Settings, Transpiler};

use crate::compile_cache::CompileCache;

/// The name the root crate of a project takes in its graph.
const ROOT: &str = "bench";

/// A root crate and its named dependency crates, each by the path of its root file.
#[derive(Debug, Clone)]
pub struct ParityProject {
    root: PathBuf,
    dependencies: Vec<(String, PathBuf)>,
}

/// A design a stage refused: the stage (`graph`, `parse`, `typeck`, `elaborate`, `transpile`,
/// `compile`, `bind`) and what it said.
#[derive(Debug, Clone)]
pub struct ProjectRejection {
    /// The stage that refused the project.
    pub stage: &'static str,
    /// Design diagnostics produced by the stage, if any.
    pub diagnostics: Vec<DesignDiagnostic>,
    /// A summary of the rejection.
    pub message: String,
}

impl std::fmt::Display for ProjectRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "stage `{}`: {}", self.stage, self.message)?;
        for d in &self.diagnostics {
            write!(f, "\n  {} (file {:?}): {}", d.diagnostic.code, d.file, d.diagnostic.message)?;
        }
        Ok(())
    }
}

/// A compiled design bound to the solver. The fields drop in order: the circuit, which holds the
/// loaded library's modules, before the library.
pub struct Running {
    /// The compiled design bound as a solver circuit.
    pub circuit: CircuitInstance,
    /// The elaborated design used to compile the circuit.
    pub ir: Arc<Ir>,
    compiled: Compiled,
}

impl Running {
    /// The compiled library the circuit runs.
    pub fn compiled(&self) -> &Compiled {
        &self.compiled
    }
}

impl ParityProject {
    /// A project whose root crate is the file `root`.
    pub fn new(root: &Path) -> ParityProject {
        ParityProject { root: root.to_path_buf(), dependencies: Vec::new() }
    }

    /// This project with a dependency crate called `name`, rooted at the file `lib`.
    pub fn dependency(mut self, name: &str, lib: &Path) -> ParityProject {
        self.dependencies.push((name.to_string(), lib.to_path_buf()));
        self
    }

    /// The design of the crate graph, or the stage that refused it.
    pub fn design(&self) -> Result<Design, ProjectRejection> {
        let mut graph = CrateGraph::new();
        let refused = |message: String| ProjectRejection { stage: "graph", diagnostics: Vec::new(), message };
        let root = graph.add_crate(ROOT, &self.root).map_err(|e| refused(format!("{e:?}")))?;
        for (name, lib) in &self.dependencies {
            let id = graph.add_crate(name, lib).map_err(|e| refused(format!("{e:?}")))?;
            graph.add_dependency(root, name, id).map_err(|e| refused(format!("{e:?}")))?;
        }
        let design = Design::load_crates(graph);
        if !design.diagnostics().is_empty() {
            return Err(Self::diagnosed("parse", design.diagnostics().to_vec()));
        }
        Ok(design)
    }

    /// `top`, a module of the root crate, type-checked and elaborated.
    pub fn elaborate(&self, top: &str) -> Result<Ir, ProjectRejection> {
        Self::elaborate_in(&self.checked_model()?, top)
    }

    /// Each of `tops` as `elaborate` gives it, over one load of the design and one check of its items, which are the same
    /// for every top: what a test refuses or elaborates several benches of one source by.
    pub fn elaborations(&self, tops: &[&str]) -> Vec<Result<Ir, ProjectRejection>> {
        match self.checked_model() {
            Ok(design) => tops.iter().map(|top| Self::elaborate_in(&design, top)).collect(),
            Err(refused) => tops.iter().map(|_| Err(refused.clone())).collect(),
        }
    }

    /// The design with every item typed, reached from a top or not, as `Session::elaborate` does (S3, GN-09).
    fn checked_model(&self) -> Result<Design, ProjectRejection> {
        let design = self.design()?;
        Types::check_model(&design).map_err(|found| Self::diagnosed("typeck", found))?;
        Ok(design)
    }

    /// `top` of a checked design, type-checked from it and elaborated.
    fn elaborate_in(design: &Design, top: &str) -> Result<Ir, ProjectRejection> {
        Types::check(design, top).map_err(|found| Self::diagnosed("typeck", found))?;
        Elaborator::new(design).run(top).map_err(|found| Self::diagnosed("elaborate", found))
    }

    /// `top` elaborated, transpiled, compiled and bound to the solver.
    pub fn compile(&self, top: &str) -> Result<Running, ProjectRejection> {
        self.compile_with_block_bound(top, BlockChunks::BOUND)
    }

    /// `top` compiled as `compile` does, with a `terms` block over `bound` statements printed in runs of `bound`: what
    /// a test runs a body split and unsplit by.
    pub fn compile_with_block_bound(&self, top: &str, bound: usize) -> Result<Running, ProjectRejection> {
        let ir = Arc::new(self.elaborate(top)?);
        let refused = |stage: &'static str, message: String| ProjectRejection { stage, diagnostics: Vec::new(), message };
        let settings = self.settings().map_err(|e| refused("settings", e))?;
        let transpiler = Transpiler::new(ir.clone()).map_err(|e| refused("transpile", e.to_string()))?.with_block_bound(bound);
        let compiled = transpiler.compile(&settings).map_err(|e| refused("compile", e.to_string()))?;
        let circuit = compiled.circuit().map_err(|e| refused("bind", e.to_string()))?;
        Ok(Running { circuit, ir, compiled })
    }

    /// Solves the operating point of `top`: nothing, or what the first stage that refuses it says.
    pub fn operating_point(&self, top: &str) -> Result<(), String> {
        let mut running = self.compile(top).map_err(|refusal| refusal.to_string())?;
        running.circuit.dc(AnalysisContext::default()).and_then(|mut point| point.solve()).map(|_| ()).map_err(|error| error.to_string())
    }

    /// The compiler of the environment, building into the cache the tests share: a test never writes the user's
    /// own cache.
    fn settings(&self) -> Result<Settings, String> {
        let cache = CompileCache::shared().path().to_string_lossy().into_owned();
        Settings::resolve(&|name| match name {
            "PIPERINE_CACHE_DIR" => Some(cache.clone()),
            _ => std::env::var(name).ok(),
        })
        .map_err(|e| e.to_string())
    }

    /// Packages a stage's design diagnostics as a project rejection.
    fn diagnosed(stage: &'static str, diagnostics: Vec<DesignDiagnostic>) -> ProjectRejection {
        let message = format!("{} diagnostic(s)", diagnostics.len());
        ProjectRejection { stage, diagnostics, message }
    }
}
