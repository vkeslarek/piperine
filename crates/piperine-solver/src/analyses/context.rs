//! The run configuration every analysis driver speaks: `Tolerances` (immutable
//! per-run numerics plus the convergence tests that read only them), `Policy`
//! (the mutable convergence tunables a driver owns, MD-04), and `Context` (the
//! shared immutable bundle handed to every analysis, and the owner of the
//! one-time process init, MD-06).

use piperine_analog_solver::device::HostReads;
use piperine_analog_solver::error::AnalogError;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::netlist::AnalogReference;
use piperine_analog_solver::tolerances::{Policy, Tolerances};
use faer::{Par, set_global_parallelism};
use std::num::NonZeroUsize;
use std::sync::Once;

use crate::protocol::CancelFlags;

static INIT: Once = Once::new();

// ── Context (shared, immutable) ────────────────────────────────────────────

/// Which analysis is currently running, used to gate scoped requires. A `require` inside `@ dc { … }` is evaluated
/// only when the running analysis is `Dc`; an analysis that never runs
/// leaves the scoped require "not exercised" (never a silent vacuous
/// pass). The names match the constraint event-term names (`dc`/`tran`/`ac`)
/// exactly — the `as_str` is the comparison key the device reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextAnalysisKind {
    /// Operating-point analysis.
    Dc,
    /// Transient analysis.
    Tran,
    /// Small-signal frequency analysis.
    Ac,
}

impl ContextAnalysisKind {
    /// The analysis's event-term name — the comparison key the device
    /// matches against a margin's `analyses` set.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dc => "dc",
            Self::Tran => "tran",
            Self::Ac => "ac",
        }
    }
}

/// The shared context every analysis receives: the immutable
/// [`Tolerances`], and the [`Policy`] each solve of the analysis starts from, the operating point inside a small-signal one among
/// them. Simulation time reaches elements through their analysis context or as an
/// explicit argument (MD-04).
///
/// `Debug`/`Default` are hand-written — see the impls below.
#[derive(Clone)]
pub struct AnalysisContext {
    /// Numerical tolerances shared by the analysis.
    pub tolerances: Tolerances,
    /// The convergence tunables of every solve of the analysis.
    pub policy: Policy,
    /// The bound on the rounds of an operating point (`E0506`); 20 unless the host says otherwise.
    pub max_rounds: u32,
    /// Where every operating point the analysis takes starts: node values the circuit is first settled around, which the
    /// host's `nodeset` gives (ngspice `.nodeset`). Empty leaves the solver's own start. The
    /// solution still converges to the circuit's own equation; only the start moves.
    pub nodeset: Vec<InitialValue<AnalogReference, f64>>,
    /// The host's flags that stop the analysis: once one is set, the next Newton attempt of an operating point, the next
    /// frequency of a sweep or the next accepted step of a transient ends it with `AnalogError::Cancelled`. `None`
    /// reads nothing.
    pub cancel: Option<CancelFlags>,
    /// Whether the host reads operating-point variables (§21 rule 5). The analog side of a circuit with no unknown is evaluated for
    /// them, and left alone in a run that reads none.
    pub reads_variables: bool,
    /// What the host prints or records of the analog solve: a `ddt` none of it reads, and no equation reads, is no part of a
    /// chain of derivatives (§17.2 Resolution "a derivative of a derivative").
    pub host_reads: HostReads,
}

impl std::fmt::Debug for AnalysisContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("tolerances", &self.tolerances)
            .field("policy", &self.policy)
            .field("max_rounds", &self.max_rounds)
            .field("nodeset", &self.nodeset.len())
            .field("cancel", &self.cancel)
            .field("reads_variables", &self.reads_variables)
            .field("host_reads", &self.host_reads)
            .finish()
    }
}

impl Default for AnalysisContext {
    fn default() -> Self {
        Self {
            tolerances: Tolerances::default(),
            policy: Policy::default(),
            max_rounds: Self::DEFAULT_MAX_ROUNDS,
            nodeset: Vec::new(),
            cancel: None,
            reads_variables: false,
            host_reads: HostReads::default(),
        }
    }
}

impl AnalysisContext {
    /// The default bound on the rounds of an operating point.
    pub const DEFAULT_MAX_ROUNDS: u32 = 20;

    /// `AnalogError::Cancelled` at `time` when a flag of the host's is set.
    pub(crate) fn refuse_cancelled(&self, time: f64) -> crate::circuit::result::Result<()> {
        match &self.cancel {
            Some(flags) if flags.is_set() => Err(AnalogError::Cancelled { time }),
            _ => Ok(()),
        }
    }

    /// Initializes process-wide tracing and linear algebra parallelism once.
    pub fn initialize_global() {
        INIT.call_once(|| {
            // Keep piperine's own diagnostics at INFO, but silence the Cranelift
            // JIT backend (it logs every compiled function's CL IR at INFO via
            // the `log` crate, which drowns real output). `cranelift*=off` keeps
            // the log-compat shim on for any other crate without the IR spam.
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::new("info,cranelift_jit=off,cranelift_codegen=off"),
                )
                .with_thread_ids(true)
                .with_thread_names(true)
                .init();

            set_global_parallelism(Par::Rayon(NonZeroUsize::new(1).unwrap()));
        });
    }
}
