//! What the environment selects of the compile bench.

use piperine_api::CompileStage;
use piperine_parity::digital_cases::CompileCaseId;

/// `COMPILE_BENCH`, `COMPILE_BENCH_HEAVY`, `COMPILE_BENCH_MILLION`, `COMPILE_BENCH_UNTIL` and `COMPILE_BENCH_BUDGET_S`.
#[derive(Clone, Debug)]
pub struct CompileSelection {
    /// Case names, or series names; empty selects every case.
    pub names: Vec<String>,
    /// Whether the 100 000 cases are admitted.
    pub heavy: bool,
    /// Whether the 1 000 000 cases are admitted.
    pub million: bool,
    /// The stage each open stops after, when asked.
    pub until: Option<CompileStage>,
    /// The wall a case may take, in seconds.
    pub budget_seconds: f64,
}

impl CompileSelection {
    /// The seconds a case may take when `COMPILE_BENCH_BUDGET_S` is not set.
    const DEFAULT_BUDGET_SECONDS: f64 = 600.0;

    /// The selection of this process's environment.
    pub fn from_environment() -> CompileSelection {
        let flag = |name: &str| std::env::var(name).is_ok_and(|text| text == "1");
        CompileSelection::from_text(
            std::env::var("COMPILE_BENCH").ok().as_deref(),
            (flag("COMPILE_BENCH_HEAVY"), flag("COMPILE_BENCH_MILLION")),
            std::env::var("COMPILE_BENCH_UNTIL").ok().as_deref(),
            std::env::var("COMPILE_BENCH_BUDGET_S").ok().as_deref(),
        )
    }

    /// The selection the texts of the variables give; a stage or a budget that is not understood is a panic naming it.
    pub fn from_text(names: Option<&str>, (heavy, million): (bool, bool), until: Option<&str>, budget: Option<&str>) -> CompileSelection {
        let names = names.map(|text| text.split(',').filter(|part| !part.is_empty()).map(String::from).collect()).unwrap_or_default();
        let until = until.map(|text| CompileStage::ALL.into_iter().find(|stage| stage.name() == text).unwrap_or_else(|| panic!("COMPILE_BENCH_UNTIL names no stage: `{text}`")));
        let budget_seconds = budget.map(|text| text.parse::<f64>().unwrap_or_else(|_| panic!("COMPILE_BENCH_BUDGET_S is a number of seconds: `{text}`"))).unwrap_or(CompileSelection::DEFAULT_BUDGET_SECONDS);
        CompileSelection { names, heavy, million, until, budget_seconds }
    }

    /// Whether the selection admits a case: named by itself or by its series (an empty selection names every case but
    /// the measured-only ones), and not heavy or a million unless asked.
    pub fn admits(&self, id: &CompileCaseId) -> bool {
        let named_explicitly = self.names.iter().any(|name| name == &id.name() || name == id.series.name());
        let named = named_explicitly || (self.names.is_empty() && !id.measured_only());
        named && (self.heavy || !id.heavy()) && (self.million || !id.million())
    }
}
