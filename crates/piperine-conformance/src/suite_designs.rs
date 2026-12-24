//! The designs the suite compiles, counted where they are compiled: `SuiteDesigns` is the one way a run case, a gallery walkthrough, a twin or a program of
//! a test reaches the compiler, so nothing is compiled that is not counted. A design is its generated source: two runs of one program are one design,
//! however many tests make them. The count is that of the running test binary, and the compile that passes the bound fails its test with the count.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use piperine_api::{Failure, Project, RunSpec, Session, SessionBuilt};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::project::ParityProject;

use crate::expressions::ExpressionSet;

/// The designs compiled by the running test binary.
#[derive(Debug, Default)]
pub struct SuiteDesigns {
    /// The generated source of each design but those of the drawn expressions.
    sources: Mutex<BTreeSet<PathBuf>>,
}

impl SuiteDesigns {
    /// The most designs the suite may compile, those of the drawn expressions included.
    pub const MOST: usize = 200;

    /// The file of this module, the only one of the crate that may write one of [`SuiteDesigns::COMPILING_CALLS`].
    pub const FILE: &'static str = "suite_designs.rs";

    /// The calls that compile a design.
    pub const COMPILING_CALLS: [&'static str; 5] = ["Session::open(", "Session::open_announced(", "CompiledDesign::build", "BuiltDesign::of(", "BuiltDesign::new("];

    /// The designs of this process.
    pub fn shared() -> &'static SuiteDesigns {
        static SHARED: OnceLock<SuiteDesigns> = OnceLock::new();
        SHARED.get_or_init(SuiteDesigns::default)
    }

    /// The session of `spec` over `project`, its design counted.
    pub fn session(&self, project: &Project, spec: &RunSpec, cache: &CompileCache) -> Result<Session, Failure> {
        let session = Session::open(project, spec, &cache.settings())?;
        let (SessionBuilt::Compiled { source } | SessionBuilt::Cached { source }) = session.built();
        self.count(&source);
        Ok(session)
    }

    /// The design of `top` in `project`, counted.
    pub fn built(&self, project: &ParityProject, top: &str) -> BuiltDesign {
        let design = BuiltDesign::of(project, top);
        self.count(&design.compiled.source_path());
        design
    }

    /// The design of `top` in `project`, a set of drawn expressions. It is not counted here: every count holds the [`ExpressionSet::DESIGNS`] of the gate
    /// already, and the designs beyond them are asked for by name or reduce a difference that was found.
    pub fn drawn(project: &ParityProject, top: &str) -> BuiltDesign {
        BuiltDesign::of(project, top)
    }

    /// Counts the design whose generated source is `source`; fails when it is one more than the suite may compile.
    fn count(&self, source: &Path) {
        let designs = {
            let mut sources = self.sources.lock().unwrap_or_else(PoisonError::into_inner);
            sources.insert(source.to_path_buf());
            sources.len() + ExpressionSet::DESIGNS
        };
        if let Some(fault) = SuiteDesigns::too_many(designs) {
            panic!("{fault}");
        }
    }

    /// The fault of a suite that compiles `designs` designs, `None` within the bound.
    pub fn too_many(designs: usize) -> Option<String> {
        (designs > SuiteDesigns::MOST).then(|| format!("the suite compiles {designs} designs ({} of them of expressions); at most {} are allowed: join the run cases of one section in one design", ExpressionSet::DESIGNS, SuiteDesigns::MOST))
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    #[test]
    fn the_design_after_the_last_allowed_is_refused_with_the_count() {
        let designs = SuiteDesigns::default();
        for number in 0..SuiteDesigns::MOST - ExpressionSet::DESIGNS {
            designs.count(Path::new(&format!("{number}/design.rs")));
        }
        // a design compiled before is no design more
        designs.count(Path::new("0/design.rs"));
        let refused = catch_unwind(AssertUnwindSafe(|| designs.count(Path::new("one/more.rs")))).expect_err("one design too many");
        let expected = "the suite compiles 201 designs (8 of them of expressions); at most 200 are allowed: join the run cases of one section in one design";
        assert_eq!(refused.downcast_ref::<String>().map(String::as_str), Some(expected));
    }
}
