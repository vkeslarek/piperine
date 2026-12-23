//! The host entry point into the analyses layer: `Solver` owns the circuit and
//! the run configuration (`Context`/`Policy`/transient options) and hands out
//! the analyses, initializing the process globals once on `build` (MD-06).

use crate::analyses::AnalysisContext;
use crate::analyses::adapters::HostHooks;
use piperine_analog_solver::tolerances::Policy;
use crate::analyses::{ac, dc, noise, pss, pz, sp, tf, transient};
use crate::analyses::finite_difference_sensitivity::{SensitivityAnalysisOptions, SensitivitySolver};

// ── host entry ───────────────────────────────────────────────────────────

/// The host entry point: owns the circuit + run configuration, initializes
/// the process globals once (MD-06), and hands out the analyses, each observed by the host's sink.
pub struct Solver<'s> {
    circuit: crate::circuit::instance::CircuitInstance,
    context: AnalysisContext,
    policy: Policy,
    tran_opts: transient::TransientAnalysisOptions,
    /// The host's waiters and step observer; its sink is `sink`.
    host: crate::analyses::adapters::HostHooks<'static>,
    /// The host's sink, which may borrow from the host: each analysis borrows it in turn.
    sink: Option<std::cell::RefCell<Box<dyn crate::protocol::Sink + 's>>>,
}

impl<'s> Solver<'s> {
    /// Owns a circuit with default analysis context, policy, and transient options.
    pub fn new(circuit: crate::circuit::instance::CircuitInstance) -> Self {
        Self {
            circuit,
            context: AnalysisContext::default(),
            policy: Policy::default(),
            tran_opts: transient::TransientAnalysisOptions::new(1e-3, 1e-6),
            host: Default::default(),
            sink: None,
        }
    }

    /// Replaces the context shared by the analyses.
    pub fn with_context(mut self, ctx: AnalysisContext) -> Self {
        self.context = ctx;
        self
    }

    /// Kept for a host that fixes the policy of a solver (`tests/checkpoint_restore.rs`).
    pub fn with_policy(mut self, policy: Policy) -> Self {
        self.policy = policy;
        self
    }

    /// Replaces the options used to construct transient analyses.
    pub fn with_tran_opts(mut self, opts: transient::TransientAnalysisOptions) -> Self {
        self.tran_opts = opts;
        self
    }

    /// Sends every observation of the analyses of a circuit of devices to
    /// `sink` (ABI §4.2, §6.6): changes, commits, fired crossings, records and
    /// traces, in instant order, each with its path, analysis kind and time.
    pub fn with_sink(mut self, sink: Box<dyn crate::protocol::Sink + 's>) -> Self {
        self.sink = Some(std::cell::RefCell::new(sink));
        self
    }

    /// Hands every accepted step of a transient of devices to `observer`, by reference, once the
    /// sink has every observation up to its time; the start is observed too. A run that keeps
    /// nothing per step (`Keep::Last`) is read through it.
    pub fn with_step_observer(mut self, observer: Box<dyn crate::protocol::StepObserver>) -> Self {
        self.host.observer = Some(std::rc::Rc::new(std::cell::RefCell::new(observer)));
        self
    }

    /// Calls `waiter` once each time the event net `net` fires at an accepted
    /// instant of an analysis of a circuit of devices (ABI Annex D): the
    /// owner lands there, and what the waiter writes is due at the next
    /// microstep.
    pub fn on_event(&mut self, net: &str, waiter: crate::protocol::Waiter) -> &mut Self {
        self.host.waiters.push((net.to_string(), std::rc::Rc::new(std::cell::RefCell::new(waiter))));
        self
    }

    /// Initializes process globals (tracing, faer) via `AnalysisContext::initialize_global`
    /// — guarded by `Once`, so repeated builds are free. Returns self (moves on).
    pub fn build(self) -> Self {
        AnalysisContext::initialize_global();
        self
    }

    /// Prepares a DC analysis with this solver's policy and host hooks.
    pub fn dc(&mut self) -> crate::circuit::result::Result<dc::DcSolver<'_>> {
        let mut solver = self.circuit.dc(self.context.clone())?;
        solver.policy = self.policy.clone();
        solver.host = HostHooks::lend(&self.host, &self.sink);
        Ok(solver)
    }

    /// Prepares a transient analysis with the configured options and host hooks.
    pub fn tran(&mut self) -> crate::circuit::result::Result<transient::TransientSolver<'_>> {
        let mut solver = self.circuit.transient(self.tran_opts.clone(), self.context.clone())?;
        solver.policy = self.policy.clone();
        solver.host = HostHooks::lend(&self.host, &self.sink);
        Ok(solver)
    }

    /// Prepares an AC analysis with this solver's policy and host hooks.
    pub fn ac(&mut self) -> crate::circuit::result::Result<ac::AcSolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        let mut solver = ac::AcSolver::observed_by(&mut self.circuit, self.context.clone(), host)?;
        solver.policy = self.policy.clone();
        Ok(solver)
    }

    /// Prepares a noise analysis with the requested options and host hooks.
    pub fn noise(&mut self, opts: noise::NoiseAnalysisOptions) -> crate::circuit::result::Result<noise::NoiseSolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        noise::NoiseSolver::observed_by(&mut self.circuit, opts, self.context.clone(), host)
    }

    /// Prepares a transfer function analysis with the requested options.
    pub fn tf(&mut self, opts: tf::TransferFunctionAnalysisOptions) -> crate::circuit::result::Result<tf::TransferFunctionSolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        tf::TransferFunctionSolver::observed_by(&mut self.circuit, opts, self.context.clone(), host)
    }

    /// Prepares a pole-zero analysis with the requested input and output, its operating point observed.
    pub fn pz(&mut self, opts: pz::PoleZeroOptions) -> crate::circuit::result::Result<pz::PoleZeroSolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        pz::PoleZeroSolver::observed_by(&mut self.circuit, opts, self.context.clone(), host)
    }

    /// Prepares an S-parameter analysis between the requested ports, its operating point observed.
    pub fn sp(&mut self, opts: sp::SpOptions) -> crate::circuit::result::Result<sp::SpSolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        let mut solver = sp::SpSolver::observed_by(&mut self.circuit, opts, self.context.clone(), host)?;
        solver.policy = self.policy.clone();
        Ok(solver)
    }

    /// Prepares a DC sensitivity analysis with this solver's policy, its operating point observed.
    pub fn sensitivity(&mut self, opts: SensitivityAnalysisOptions) -> crate::circuit::result::Result<SensitivitySolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        let mut solver = SensitivitySolver::new(&mut self.circuit, opts, self.context.clone())?.observed_by(host);
        solver.policy = self.policy.clone();
        Ok(solver)
    }

    /// Prepares a periodic steady state with this solver's policy, its operating point and its period observed.
    pub fn pss(&mut self, opts: pss::PssAnalysisOptions) -> crate::circuit::result::Result<pss::PssSolver<'_>> {
        let host = HostHooks::lend(&self.host, &self.sink);
        let mut solver = pss::PssSolver::new(&mut self.circuit, opts, self.context.clone())?.observed_by(host);
        solver.policy = self.policy.clone();
        Ok(solver)
    }

    /// The circuit owned by this solver.
    pub fn circuit(&self) -> &crate::circuit::instance::CircuitInstance {
        &self.circuit
    }

    /// The owned circuit, to set a param of it between two analyses.
    pub fn circuit_mut(&mut self) -> &mut crate::circuit::instance::CircuitInstance {
        &mut self.circuit
    }

    /// The context shared by analyses prepared by this solver.
    pub fn context(&self) -> &AnalysisContext {
        &self.context
    }
}
