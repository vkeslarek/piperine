//! The Newton-Raphson engine: the `NonLinearSystem` contract, the
//! strategy-driven damped iteration loop with predictor seed, and the
//! solution-history buffer it owns.
use crate::device::LimitState;
use crate::error::{AnalogError, RunCode, SolverDomain};
use crate::math::singular::SingularityReport;
use crate::math::circular_array::CircularArrayBuffer2;
use crate::math::initial_value::InitialValue;
use crate::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};
use crate::math::linear::{AsIndex, Stamp};
use crate::math::number::NumberScalar;
use crate::convergence::{DampContext, NewtonStrategy};
use crate::tolerances::{Policy, Tolerances};
use ndarray::{Array1, ArrayView1};
use tracing::debug;

/// Supplies stamps, convergence checks and iteration hooks to the Newton solver.
pub trait NonLinearSystem<A: AsIndex, E: NumberScalar> {
    /// Returns linearized stamps for the given solution history.
    fn assemble(
        &mut self,
        state: &CircularArrayBuffer2<E>,
    ) -> crate::error::Result<Vec<Stamp<A, E>>>;

    /// [`assemble`](Self::assemble) into `out`, which the Newton solver keeps between iterations.
    /// A system that can fill a buffer without allocating overrides this; the default takes the
    /// stamps `assemble` returns.
    fn assemble_into(
        &mut self,
        state: &CircularArrayBuffer2<E>,
        out: &mut Vec<Stamp<A, E>>,
    ) -> crate::error::Result<()> {
        *out = self.assemble(state)?;
        Ok(())
    }

    /// The matrix positions every assembly of the system stamps, a zero at one included; a position may be listed twice. The
    /// solver analyses the pattern once, before its first solve. A system whose devices may not be called yet, because what
    /// they read is not there before the analysis starts, overrides this with the positions its devices declare (ABI Annex D,
    /// "Create and bind"); the default takes those of one assembly.
    fn positions(&mut self, state: &CircularArrayBuffer2<E>) -> crate::error::Result<Vec<(A, A)>> {
        let stamped = self.assemble(state)?.into_iter().filter_map(|stamp| match stamp {
            Stamp::Matrix(row, column, _) => Some((row, column)),
            Stamp::RightHandSide(..) => None,
        });
        Ok(stamped.collect())
    }

    /// The netlist naming this system's unknowns. The strategy solve path
    /// reads it for the per-row convergence tests; routing it through the
    /// system (instead of a separate parameter) lets the solver reborrow it
    /// each iteration without aliasing the `&mut system` borrow.
    fn netlist(&self) -> &crate::netlist::AnalogNetlist;

    /// Returns whether the proposed iterate satisfies the system's convergence test.
    fn converged(&self, _state: &CircularArrayBuffer2<E>, _delta: &ArrayView1<E>) -> bool {
        true
    }

    /// Current/branch-residual convergence test (ngspice `NIconvTest`), ANDed
    /// with [`converged`](Self::converged). `residual[i]` is the row-`i`
    /// imbalance `(A·v − b)[i]` of the just-assembled system at the current
    /// point (for a node row: the KCL current mismatch; for a branch row: the
    /// branch-equation residual). `scale[i]` is the sum of the absolute
    /// contributions into that row (the local current/voltage magnitude). A
    /// system applies its own per-row tolerances. Default: no residual gate.
    ///
    /// This is why stiff exponential devices need it: the damped Newton
    /// *step* can go small while this residual is still large (a big residual
    /// divided by a large device conductance is a tiny `Δv`), so the step
    /// test alone accepts non-solutions.
    fn residual_converged(&self, _residual: &[E], _scale: &[f64]) -> bool {
        true
    }

    /// Updates sources and solution history before Newton iterations begin.
    fn update_sources(&mut self, _state: &mut CircularArrayBuffer2<E>) {}
    /// Notifies the system before an iteration is assembled.
    fn before_iter_callback(&mut self, _state: &CircularArrayBuffer2<E>, _iteration_number: usize) {
    }

    /// Notifies the system when iteration fails or produces a non-finite guess.
    fn convergence_failed_callback(
        &mut self,
        _state: &CircularArrayBuffer2<E>,
        _iteration_number: usize,
        _current_guess: &ArrayView1<E>,
    ) {
    }

    /// Notifies the system after a converged guess is committed.
    fn convergence_success_callback(
        &mut self,
        _state: &CircularArrayBuffer2<E>,
        _converged_guess: &ArrayView1<E>,
    ) {
    }

    /// Whether any device in this system reports active limiting.
    /// The Newton strategy calls this each iteration as part of convergence:
    /// a device whose `LIMIT` input is limiting vetoes convergence until the
    /// limited value settles.
    fn any_limiting_report(&self) -> bool {
        !self.limiting_report().is_empty()
    }

    /// Whether this is an operating-point system (ngspice `MODEDCOP`/`MODETRANOP`), the only kind
    /// a node-damping strategy acts on. Default: no.
    fn static_solve(&self) -> bool {
        false
    }

    /// The limits that veto convergence of the iteration just assembled, for
    /// the error of a Newton exhaustion to name. Default: none.
    fn limiting_report(&self) -> Vec<LimitState> {
        Vec::new()
    }
}

/// The part of an iteration a [`SolveTimer`] reading adds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimedPart {
    /// Assembling and stamping the system.
    Assembly,
    /// The sparse linear solve.
    Solve,
}

/// Cumulative wall-clock time of the two parts of a Newton iteration. It reads the clock only
/// when timing was asked for (`TraceFlags::timing`); otherwise both totals stay 0 and no clock
/// is read (a reading costs about 1.5 µs on a machine whose clock source is the HPET).
#[derive(Debug, Clone, Copy, Default)]
struct SolveTimer {
    enabled: bool,
    assembly_nanoseconds: u64,
    solve_nanoseconds: u64,
}

impl SolveTimer {
    /// A timer that reads the clock only when `enabled`.
    fn new(enabled: bool) -> Self {
        Self { enabled, ..Self::default() }
    }

    /// Turn the readings on or off for the solves that follow; the totals are kept.
    fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// The instant a part starts, or `None` when timing is off.
    fn start(&self) -> Option<std::time::Instant> {
        self.enabled.then(std::time::Instant::now)
    }

    /// Add the time since `started` to `part`; nothing when timing is off.
    fn add(&mut self, started: Option<std::time::Instant>, part: TimedPart) {
        let Some(started) = started else { return };
        let elapsed = started.elapsed().as_nanos() as u64;
        match part {
            TimedPart::Assembly => self.assembly_nanoseconds += elapsed,
            TimedPart::Solve => self.solve_nanoseconds += elapsed,
        }
    }

    /// Zero both totals, keeping the on/off setting.
    fn reset(&mut self) {
        self.assembly_nanoseconds = 0;
        self.solve_nanoseconds = 0;
    }
}

/// Newton iteration state, sparse linear system and solution history.
pub struct NewtonRaphsonSolver<A, E>
where
    A: AsIndex,
    E: NumberScalar,
{
    linear_system: FaerSparseLinearSystem<E>,
    symbolic: FaerSymbolicMatrix,
    state: CircularArrayBuffer2<E>,
    /// Per-row nonlinear residual `(A·v − b)`, rebuilt each iteration in
    /// place. Hoisted so the Newton inner loop allocates nothing.
    residual: Vec<E>,
    /// Per row, what the additions of `residual` rounded away so far; added to it once the row is whole.
    rounded_away: Vec<E>,
    /// Per-row absolute-contribution sum for the relative tolerance term.
    scale: Vec<f64>,
    /// The stamps of the iteration, refilled by `assemble_into` and kept between iterations.
    stamps: Vec<Stamp<A, E>>,
    /// The unknowns that are nodes (the ones a damping strategy acts on), listed once.
    nodes: Vec<usize>,
    last_iterations: usize,
    total_iterations: usize,
    /// Cumulative wall-clock time of assembly + stamping and of the sparse LU solve.
    timer: SolveTimer,
    /// One-shot predictor ratio for the next `solve_with_strategy` call: seed `x̂ = x₀ + (x₀ − x₁)·r` from the two newest history
    /// rows instead of plain `x₀`. Consumed (taken) by the solve; `None`
    /// seeds from the latest point as before.
    predictor_ratio: Option<f64>,
    /// Whether the armed predictor moves only the unknowns that the line of the solve before predicted.
    follows_last_line: bool,
    /// The seed of the last solve, when it was a line.
    last_line: Option<Array1<f64>>,
    _marker: std::marker::PhantomData<A>,
}

impl<A, E> NewtonRaphsonSolver<A, E>
where
    A: AsIndex,
    E: NumberScalar,
{
    /// Builds a solver over the matrix pattern of `system` ([`NonLinearSystem::positions`]).
    pub fn new(
        system: &mut dyn NonLinearSystem<A, E>,
        size: usize,
        history_depth: usize,
    ) -> crate::error::Result<Self> {
        let state = CircularArrayBuffer2::new(history_depth, size);
        let pattern: Vec<Stamp<A, E>> = system.positions(&state)?.into_iter().map(|(row, column)| Stamp::Matrix(row, column, E::zero())).collect();
        let symbolic = match FaerSymbolicMatrix::new(size, pattern) {
            Ok(symbolic) => symbolic,
            Err(cause) => return Err(Self::singular_pattern(system, size, &state, &cause)),
        };
        let linear_system = FaerSparseLinearSystem::new(size);
        let nodes = system
            .netlist()
            .all_references()
            .iter()
            .filter(|reference| reference.is_node())
            .filter_map(|reference| reference.index())
            .collect();

        Ok(Self {
            linear_system,
            symbolic,
            state,
            residual: vec![E::zero(); size],
            rounded_away: vec![E::zero(); size],
            scale: vec![0.0; size],
            stamps: Vec::new(),
            nodes,
            last_iterations: 0,
            total_iterations: 0,
            timer: SolveTimer::new(false),
            predictor_ratio: None,
            follows_last_line: false,
            last_line: None,
            _marker: std::marker::PhantomData,
        })
    }

    /// The error of a pattern that is singular whatever its values are: `E0503`, naming the unknowns the values of one assembly
    /// leave undetermined, or none when the devices give no values before the analysis starts.
    fn singular_pattern(system: &mut dyn NonLinearSystem<A, E>, size: usize, state: &CircularArrayBuffer2<E>, cause: &AnalogError) -> AnalogError {
        let what = format!("the Jacobian is singular ({})", Self::cause_text(cause));
        match system.assemble(state) {
            Ok(stamps) => SingularityReport::error(SolverDomain::Newton, size, &stamps, &what),
            Err(_) => AnalogError::run(RunCode::E0503, SolverDomain::Newton, what),
        }
    }

    /// The library's own text of a failed factorization (the `Caused by` of
    /// the error, or the error itself).
    fn cause_text(error: &AnalogError) -> String {
        match error {
            AnalogError::WithCause { cause, .. } => cause.to_string(),
            other => other.to_string(),
        }
    }

    /// Stores `guess` as the latest row of the iterate buffer; a buffer with no row is the
    /// solver's error, not a panic.
    fn commit(&mut self, guess: &ArrayView1<E>) -> Result<(), AnalogError> {
        match self.state.latest_mut() {
            Some(mut latest) => {
                latest.assign(guess);
                Ok(())
            }
            None => Err(self.singular("the iterate buffer holds no row to commit to")),
        }
    }

    /// The `E0503`/`E0507` of the system just stamped, which `what` failed to
    /// solve: reads the entries still held by the linear system.
    fn singular(&self, what: &str) -> AnalogError {
        let entries: Vec<Stamp<usize, E>> = self
            .linear_system
            .matrix_entries()
            .into_iter()
            .map(|(r, c, v)| Stamp::Matrix(r, c, v))
            .collect();
        SingularityReport::error(SolverDomain::Newton, self.state.size(), &entries, what)
    }

    /// The exhaustion of `max_iter` iterations: names the unknowns of the last
    /// iteration that failed the update or residual test and the limits still
    /// vetoing. The caller's driver re-codes it (`E0505`, `E0508`, `E0504`).
    fn exhausted(max_iter: usize, failing: Vec<usize>, limits: &[LimitState]) -> AnalogError {
        let mut detail = format!("Newton failed to converge after {max_iter} iterations");
        if !limits.is_empty() {
            let named: Vec<String> =
                limits.iter().map(|l| format!("{} (limit {})", l.instance, l.input)).collect();
            detail.push_str(&format!(", limiting: {}", named.join(", ")));
        }
        AnalogError::run(RunCode::E0505, SolverDomain::Newton, detail).with_unknowns(failing)
    }

    /// Rebuild the nonlinear residual + scale vectors in place from the
    /// just-assembled stamps, evaluated at the current point. For a companion
    /// (Norton) stamp set, `(A·v_old − b)[r]` equals the node's current
    /// imbalance `I_r(v_old)` (or a branch row's equation residual);
    /// `scale[r]` accumulates the absolute contributions for the relative
    /// tolerance. Must run before the stamps are consumed by the linear system.
    ///
    /// Each row is a compensated sum (D. E. Knuth, "The Art of Computer Programming", vol. 2, §4.2.2): over a step `h` the row of
    /// a charge adds terms of `q / h` that cancel, and a plain sum would leave their rounding, which can pass the current itself.
    fn compute_residual(&mut self, stamps: &[Stamp<A, E>]) {
        self.residual.fill(E::zero());
        self.rounded_away.fill(E::zero());
        self.scale.fill(0.0);
        let Some(latest) = self.state.latest() else { return };
        Self::for_each_term(stamps, latest, |row, term| {
            Self::add_exactly(&mut self.residual[row], &mut self.rounded_away[row], term);
            self.scale[row] += term.abs();
        });
        for (left, rounded_away) in self.residual.iter_mut().zip(&self.rounded_away) {
            *left += *rounded_away;
        }
    }

    /// Gives `add` the row and the value of each term of `A·x − b` at `point`, in the order of `stamps`.
    fn for_each_term(stamps: &[Stamp<A, E>], point: ArrayView1<'_, E>, mut add: impl FnMut(usize, E)) {
        for stamp in stamps {
            match stamp {
                Stamp::Matrix(row, column, value) => {
                    if let (Some(row), Some(column)) = (row.as_index(), column.as_index()) {
                        add(row, *value * point[column]);
                    }
                }
                Stamp::RightHandSide(row, value) => {
                    if let Some(row) = row.as_index() {
                        add(row, -*value);
                    }
                }
            }
        }
    }

    /// Adds `term` to `sum`, and to `rounded_away` what that addition rounds off.
    fn add_exactly(sum: &mut E, rounded_away: &mut E, term: E) {
        let before = *sum;
        let after = before + term;
        let added = after - before;
        *rounded_away += (before - (after - added)) + (term - added);
        *sum = after;
    }

    /// Pushes a history row with the supplied initial values overlaid.
    pub fn push_initial_conditions(&mut self, ivs: Vec<InitialValue<A, E>>) {
        self.state.apply_current_voltage(ivs);
    }

    /// Iterates the system until convergence and returns the solution, or a solver error.
    pub fn solve(
        &mut self,
        system: &mut dyn NonLinearSystem<A, E>,
        max_iter: usize,
    ) -> crate::error::Result<Array1<E>> {
        let guess = if let Some(prev) = self.state.latest() {
            prev.to_owned()
        } else {
            Array1::zeros(self.state.size())
        };
        self.state.push(&guess.view());

        system.update_sources(&mut self.state);

        for iter in 0..max_iter {
            system.before_iter_callback(&self.state, iter);
            debug!("Newton Iteration {}", iter + 1);

            let current_guess = self.iterate(system, iter)?;

            debug!("New guess: {:?}", current_guess);

            if system.converged(&self.state, &current_guess.view())
                && system.residual_converged(&self.residual, &self.scale)
            {
                // Commit the converged solution — the buffer's latest row is
                // what snapshots read and what the next timestep's companion
                // models treat as the accepted point.
                self.commit(&current_guess.view())?;
                system.convergence_success_callback(&self.state, &current_guess.view());
                debug!("Converged in {} iterations", iter + 1);
                self.last_iterations = iter + 1;
                self.total_iterations += iter + 1;
                return Ok(current_guess);
            }

            self.commit(&current_guess.view())?;
        }

        Err(self.exhausted_after(system, max_iter, Vec::new()))
    }

    /// One iteration's assembly and linear solve: stamps the system at the latest row, folds the residual and returns the
    /// new guess; a singular Jacobian or a non-finite solution is the solver's error.
    fn iterate(
        &mut self,
        system: &mut dyn NonLinearSystem<A, E>,
        iter: usize,
    ) -> crate::error::Result<Array1<E>> {
        let stamps = system.assemble(&self.state)?;
        self.compute_residual(&stamps);

        self.linear_system.reset();
        self.linear_system.apply_stamps(stamps);
        let current_guess = self
            .linear_system
            .solve_with_backend(&self.symbolic)
            .map_err(|cause| {
                self.singular(&format!("the Jacobian is singular ({})", Self::cause_text(&cause)))
            })?;

        if current_guess.iter().any(|x| !x.is_finite()) {
            system.convergence_failed_callback(&self.state, iter, &current_guess.view());

            return Err(self.singular("the linear solve returned a non-finite value"));
        }
        Ok(current_guess)
    }

    /// The solver's error after `max_iter` iterations that did not converge: counts them, tells the system and names
    /// the unknowns `failing` and the devices still limiting.
    fn exhausted_after(
        &mut self,
        system: &mut dyn NonLinearSystem<A, E>,
        max_iter: usize,
        failing: Vec<usize>,
    ) -> AnalogError {
        self.last_iterations = max_iter;
        self.total_iterations += max_iter;
        if let Some(latest) = self.state.latest() {
            system.convergence_failed_callback(&self.state, max_iter, &latest);
        }
        Self::exhausted(max_iter, failing, &system.limiting_report())
    }

    /// Returns the latest iterate, if the history contains one.
    pub fn current_guess(&self) -> Option<ArrayView1<'_, E>> {
        self.state.latest()
    }

    /// Returns the solver's solution history.
    pub fn state(&self) -> &CircularArrayBuffer2<E> {
        &self.state
    }
}

// ── f64-only path: NewtonStrategy integration ──────────────────────────────

impl<A> NewtonRaphsonSolver<A, f64>
where
    A: AsIndex,
{
    /// Iterations taken by the last `solve` / `solve_with_strategy` call.
    /// Drivers read this to populate `SolverStats`.
    pub fn last_iterations(&self) -> usize {
        self.last_iterations
    }

    /// Total iterations across all solves since the last reset. Transient
    /// drivers reset before the step loop and read the total after.
    pub fn total_iterations(&self) -> usize {
        self.total_iterations
    }

    /// Reset the cumulative iteration + timing counters (call before a solve
    /// or step loop whose stats will be reported).
    pub fn reset_iteration_counter(&mut self) {
        self.total_iterations = 0;
        self.timer.reset();
    }

    /// Cumulative assembly+stamping wall time (ns) since the last reset.
    pub fn assembly_time_nanoseconds(&self) -> u64 {
        self.timer.assembly_nanoseconds
    }

    /// Cumulative sparse-solve wall time (ns) since the last reset.
    pub fn solve_time_nanoseconds(&self) -> u64 {
        self.timer.solve_nanoseconds
    }

    /// Arm the first-order predictor for the next `solve_with_strategy`
    /// call: the Newton seed becomes `x̂ = x₀ + (x₀ − x₁)·ratio` over the two
    /// newest history rows. One-shot — consumed by the solve. The transient
    /// driver arms it per step with `ratio = γ·dt / ((1−γ)·prev_h)` and skips
    /// arming after breakpoints/rejections (no valid history).
    pub fn set_predictor_ratio(&mut self, ratio: f64) {
        self.predictor_ratio = Some(ratio);
        self.follows_last_line = false;
    }

    /// The part of an unknown's move a line may miss and still have predicted it.
    const LINE_HELD: f64 = 0.5;

    /// As [`set_predictor_ratio`](Self::set_predictor_ratio), for a solve that follows another within one step: the line moves
    /// only the unknowns the line of that solve predicted, those it left nearer to their solution than to where they started
    /// by half. An unknown that jumps where the step starts, as one that holds a sample does, has no line to follow across the
    /// jump, and stays at its latest value.
    pub fn follow_line_that_held(&mut self, ratio: f64) {
        self.predictor_ratio = Some(ratio);
        self.follows_last_line = true;
    }

    /// Snapshot the solution-history buffer before a candidate step. Each
    /// solve pushes a row, so a rejected TR-BDF2 attempt leaves its two
    /// rejected rows where the retry's charge-history views (`x_n`,
    /// `x_{n−γ}`, …) expect accepted points — the companion then integrates
    /// off the rejected trajectory. The transient driver snapshots before
    /// each attempt and [`restore_state`](Self::restore_state)s on rejection.
    pub fn state_snapshot(&self) -> CircularArrayBuffer2<f64> {
        self.state.clone()
    }

    /// Unwind the solution history to a [`state_snapshot`](Self::state_snapshot)
    /// taken before a rejected candidate step.
    pub fn restore_state(&mut self, snapshot: CircularArrayBuffer2<f64>) {
        self.state = snapshot;
    }

    /// Newton solve with damping and convergence delegated to a
    /// [`NewtonStrategy`]. The DC and transient drivers call this; AC/Noise/TF
    /// (Complex) continue to use the generic [`solve`] path.
    pub fn solve_with_strategy(
        &mut self,
        system: &mut dyn NonLinearSystem<A, f64>,
        strategy: &dyn NewtonStrategy,
        tolerances: &Tolerances,
        policy: &Policy,
    ) -> crate::error::Result<Array1<f64>> {
        let guess = self.seed_guess();
        self.state.push(&guess.view());
        self.timer.enable(policy.trace.timing);

        system.update_sources(&mut self.state);

        let max_iter = strategy.max_iter(policy);
        let mut failing = Vec::new();

        for iter in 0..max_iter {
            system.before_iter_callback(&self.state, iter);
            debug!("Newton Iteration {}", iter + 1);

            let mut current_guess = self.iterate_timed(system, iter)?;

            debug!("New guess: {:?}", current_guess);

            self.damp(system, strategy, iter, &mut current_guess);

            // Device limiting gate: the strategy checks update+residual;
            // limiting_report is a system-level check done per iteration.
            if !system.any_limiting_report()
                && strategy.is_converged(
                    &self.state,
                    &current_guess.view(),
                    &self.residual,
                    &self.scale,
                    system.netlist(),
                    tolerances,
                ) {
                self.commit(&current_guess.view())?;
                system.convergence_success_callback(&self.state, &current_guess.view());
                debug!("Converged in {} iterations", iter + 1);
                self.last_iterations = iter + 1;
                self.total_iterations += iter + 1;
                return Ok(current_guess);
            }

            if iter + 1 == max_iter {
                failing = self.failing_unknowns(system, tolerances, &current_guess);
            }

            self.commit(&current_guess.view())?;
        }

        Err(self.exhausted_after(system, max_iter, failing))
    }

    /// Damping through the strategy: moves `guess` from the latest row by what the strategy allows at `iter`.
    fn damp(&self, system: &mut dyn NonLinearSystem<A, f64>, strategy: &dyn NewtonStrategy, iter: usize, guess: &mut Array1<f64>) {
        if let Some(prev) = self.state.latest() {
            let context = DampContext {
                static_solve: system.static_solve(),
                iteration: iter,
                limiting: system.any_limiting_report(),
                nodes: &self.nodes,
            };
            strategy.damp_update(prev, guess.view_mut(), &context);
        }
    }

    /// The unknowns of `guess` that fail the tolerances against the latest row, for the report of an exhausted solve.
    fn failing_unknowns(&self, system: &dyn NonLinearSystem<A, f64>, tolerances: &Tolerances, guess: &Array1<f64>) -> Vec<usize> {
        match self.state.latest() {
            Some(previous) => tolerances.failing(previous, &guess.view(), system.netlist(), &self.residual, &self.scale),
            None => Vec::new(),
        }
    }

    /// The seed of a strategy solve: first-order extrapolation when the driver armed the
    /// predictor and two history rows exist; else the latest
    /// accepted point; else zeros (cold start).
    fn seed_guess(&mut self) -> Array1<f64> {
        let last_line = self.last_line.take().filter(|_| self.follows_last_line);
        let predictor = self.predictor_ratio.take();
        match (predictor, self.state.view(0), self.state.view(1)) {
            (Some(r), Some(x0), Some(x1)) if r.is_finite() => {
                let mut moves = &x0 - &x1;
                if let Some(line) = last_line {
                    for ((moved, solution), predicted) in moves.iter_mut().zip(&x0).zip(&line) {
                        if (solution - predicted).abs() >= Self::LINE_HELD * moved.abs() {
                            *moved = 0.0;
                        }
                    }
                }
                let seed = &x0 + &(moves * r);
                self.last_line = Some(seed.clone());
                seed
            }
            (_, Some(x0), _) => x0.to_owned(),
            _ => Array1::zeros(self.state.size()),
        }
    }

    /// The next iterate: the solution of the stamped system, solved once more with the same factors for what it leaves.
    ///
    /// The factors leave each unknown an error beside the largest entries of the matrix, and the flow of a source next to a
    /// companion row of `1 / h` carries it: it would move by more than the tolerance at each iteration. The second solve
    /// brings the error to the last digits of each unknown's own row. The iterate is a function of the stamps alone and not of
    /// the iterate before it: the same stamps give the same bits, so an iteration that one node needs does not move another.
    fn solve_stamped(&self) -> crate::error::Result<Array1<f64>> {
        self.linear_system.solve_refined(&self.symbolic, |solution| {
            let mut left = vec![0.0; solution.len()];
            let mut rounded_away = vec![0.0; solution.len()];
            Self::for_each_term(&self.stamps, solution.view(), |row, term| Self::add_exactly(&mut left[row], &mut rounded_away[row], -term));
            left.iter_mut().zip(&rounded_away).for_each(|(left, rounded_away)| *left += *rounded_away);
            left.iter().all(|value| value.is_finite()).then_some(left)
        })
    }

    /// [`iterate`](Self::iterate) with the assembly and the sparse solve timed apart (and the stamp buffer reused).
    fn iterate_timed(
        &mut self,
        system: &mut dyn NonLinearSystem<A, f64>,
        iter: usize,
    ) -> crate::error::Result<Array1<f64>> {
        let assembly_started = self.timer.start();
        let mut stamps = std::mem::take(&mut self.stamps);
        system.assemble_into(&self.state, &mut stamps)?;
        self.compute_residual(&stamps);

        self.linear_system.reset();
        self.linear_system.apply_stamps_from(&stamps);
        self.stamps = stamps;
        self.timer.add(assembly_started, TimedPart::Assembly);

        let solve_started = self.timer.start();
        let solved = self.solve_stamped();
        self.timer.add(solve_started, TimedPart::Solve);
        let current_guess = solved.map_err(|cause| {
            self.singular(&format!("the Jacobian is singular ({})", Self::cause_text(&cause)))
        })?;

        if current_guess.iter().any(|x| !x.is_finite()) {
            system.convergence_failed_callback(&self.state, iter, &current_guess.view());
            return Err(self.singular("the linear solve returned a non-finite value"));
        }
        Ok(current_guess)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convergence::NoDamping;
    use crate::netlist::{AnalogReference, AnalogNetlist, NodeIdentifier};

    type Solver = NewtonRaphsonSolver<AnalogReference, f64>;

    /// A diagonal system `g_i · x_i = rhs_i(x)` over anonymous nodes.
    struct Diagonal {
        netlist: AnalogNetlist,
        nodes: Vec<AnalogReference>,
        conductance: Vec<f64>,
        /// Row `i`'s right-hand side as a function of the previous iterate.
        right_hand_side: fn(usize, f64) -> f64,
    }

    impl Diagonal {
        fn new(conductance: Vec<f64>, right_hand_side: fn(usize, f64) -> f64) -> Self {
            let mut netlist = AnalogNetlist::new();
            let nodes = (0..conductance.len())
                .map(|i| netlist.connect_node(NodeIdentifier::Anonymous(i + 1)))
                .collect();
            Self { netlist, nodes, conductance, right_hand_side }
        }
    }

    impl NonLinearSystem<AnalogReference, f64> for Diagonal {
        fn assemble(
            &mut self,
            state: &CircularArrayBuffer2<f64>,
        ) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            let mut stamps = Vec::new();
            for (i, node) in self.nodes.iter().enumerate() {
                let previous = state.latest().map_or(0.0, |row| row[i]);
                stamps.push(Stamp::Matrix(node.clone(), node.clone(), self.conductance[i]));
                stamps.push(Stamp::RightHandSide(node.clone(), (self.right_hand_side)(i, previous)));
            }
            Ok(stamps)
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn a_non_finite_solution_of_finite_stamps_is_e0503() {
        // 1e-320 S against a 1e300 A source: every stamp is finite, the
        // solution 1e620 is not.
        let mut system = Diagonal::new(vec![1e-320], |_, _| 1e300);
        let mut solver = Solver::new(&mut system, 1, 3).expect("a pattern");
        let err = solver
            .solve_with_strategy(&mut system, &NoDamping, &Tolerances::default(), &Policy::default())
            .expect_err("the solution is not finite");
        assert_eq!(err.code(), Some(RunCode::E0503), "{err}");
        assert!(!err.to_string().contains("returned NaN"), "{err}");
    }

    #[test]
    fn exhaustion_names_the_unknowns_that_failed() {
        // Unknown 0 solves x = x + 1 (it never settles); unknown 1 solves x = 0 (settled from the zero seed).
        let mut system = Diagonal::new(vec![1.0, 1.0], |i, previous| if i == 0 { previous + 1.0 } else { 0.0 });
        let mut solver = Solver::new(&mut system, 2, 3).expect("a pattern");
        let policy = Policy { max_iter: 6, ..Policy::default() };
        let err = solver
            .solve_with_strategy(&mut system, &NoDamping, &Tolerances::default(), &policy)
            .expect_err("unknown 0 never settles");
        let AnalogError::Run(run) = &err else { panic!("a run error, got {err}") };
        assert_eq!(run.code, RunCode::E0505);
        assert_eq!(run.unknowns, vec![0], "only the diverging unknown failed: {err}");
        assert!(run.detail.contains("6 iterations"), "{err}");
    }

    /// The charges of a transistor of farads whose drain and gate voltage sources hold, over one step of `1 / inverse_step`:
    /// the unknowns are the voltages of the drain and of the gate, the flows of their sources and the rates of the gate-source
    /// and gate-drain charges.
    struct HeldCharges {
        netlist: AnalogNetlist,
        unknowns: Vec<AnalogReference>,
        /// The gate voltage at the start and at the end of the step.
        gate: [f64; 2],
        inverse_step: f64,
    }

    impl HeldCharges {
        /// The drain voltage.
        const DRAIN: f64 = 1.5;
        /// The zero-bias capacitances of the gate-source and the gate-drain charge, and their potential.
        const CAPACITANCES: [f64; 2] = [15.0, 7.5];
        const POTENTIAL: f64 = 0.6;
        /// The conductance beside each charge.
        const SHUNT: f64 = 3e-12;

        fn new(gate: [f64; 2], inverse_step: f64) -> Self {
            let mut netlist = AnalogNetlist::new();
            let unknowns = (0..6).map(|index| netlist.connect_node(NodeIdentifier::Anonymous(index + 1))).collect();
            Self { netlist, unknowns, gate, inverse_step }
        }

        /// The depletion charge of zero-bias capacitance `capacitance` at `voltage`, and its slope.
        fn charge(capacitance: f64, voltage: f64) -> (f64, f64) {
            let root = (1.0 - voltage / Self::POTENTIAL).sqrt();
            (-2.0 * capacitance * Self::POTENTIAL * root, capacitance / root)
        }

        /// The voltages of the gate-source and the gate-drain charge at the drain and gate voltages.
        fn junctions(drain: f64, gate: f64) -> [f64; 2] {
            [gate, gate - drain]
        }

        /// The iterations of the solve from zero.
        fn iterations(mut self) -> crate::error::Result<usize> {
            let mut solver = Solver::new(&mut self, 6, 3)?;
            let policy = Policy { max_iter: 50, ..Policy::default() };
            solver.solve_with_strategy(&mut self, &NoDamping, &Tolerances::default(), &policy)?;
            Ok(solver.last_iterations())
        }
    }

    impl NonLinearSystem<AnalogReference, f64> for HeldCharges {
        fn assemble(&mut self, state: &CircularArrayBuffer2<f64>) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            let (drain, gate) = state.latest().map_or((0.0, 0.0), |row| (row[0], row[1]));
            let at = |index: usize| self.unknowns[index].clone();
            let mut stamps: Vec<_> = [(0, 2), (2, 0), (1, 3), (3, 1), (1, 4), (1, 5)]
                .into_iter()
                .map(|(row, column)| Stamp::Matrix(at(row), at(column), 1.0))
                .collect();
            stamps.push(Stamp::Matrix(at(0), at(5), -1.0));
            stamps.push(Stamp::RightHandSide(at(2), Self::DRAIN));
            stamps.push(Stamp::RightHandSide(at(3), self.gate[1]));
            stamps.push(Stamp::Matrix(at(1), at(1), Self::SHUNT));
            for (row, column, sign) in [(1, 1, 1.0), (1, 0, -1.0), (0, 1, -1.0), (0, 0, 1.0)] {
                stamps.push(Stamp::Matrix(at(row), at(column), sign * Self::SHUNT));
            }
            let now = Self::junctions(drain, gate);
            let before = Self::junctions(Self::DRAIN, self.gate[0]);
            for (index, capacitance) in Self::CAPACITANCES.into_iter().enumerate() {
                let row = 4 + index;
                let (charge, slope) = Self::charge(capacitance, now[index].min(0.5));
                let conductance = self.inverse_step * slope;
                stamps.push(Stamp::Matrix(at(row), at(row), 1.0));
                stamps.push(Stamp::RightHandSide(at(row), -self.inverse_step * Self::charge(capacitance, before[index]).0));
                stamps.push(Stamp::Matrix(at(row), at(1), -conductance));
                if index == 1 {
                    stamps.push(Stamp::Matrix(at(row), at(0), conductance));
                }
                stamps.push(Stamp::RightHandSide(at(row), self.inverse_step * charge - conductance * now[index]));
            }
            Ok(stamps)
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn charges_of_coulombs_beside_voltage_sources_settle_at_every_step() {
        let mut unsettled = Vec::new();
        for decade in 3..15 {
            for point in 0..30 {
                let start = -3.0 + 0.1 * f64::from(point);
                let inverse_step = 2.0 * 10f64.powi(decade);
                match HeldCharges::new([start, start + 1.17 / inverse_step], inverse_step).iterations() {
                    Ok(_) => {}
                    Err(error) => unsettled.push(format!("gate {start} V, 1 / h = {inverse_step:e}: {error}")),
                }
            }
        }
        assert!(unsettled.is_empty(), "{} of 360 solves do not settle, the first: {}", unsettled.len(), unsettled[0]);
    }

    #[test]
    fn a_second_line_leaves_an_unknown_that_jumped_where_the_first_solve_put_it() {
        let mut system = Diagonal::new(vec![1.0, 1.0], |_, _| 0.0);
        let mut solver = Solver::new(&mut system, 2, 3).expect("a pattern");
        for row in [[1.0, 1.0], [2.0, 1.0]] {
            solver.state.push(&Array1::from(row.to_vec()).view());
        }
        solver.set_predictor_ratio(1.0);
        assert_eq!(solver.seed_guess().to_vec(), [3.0, 1.0], "both unknowns follow their line");
        // the solve finds the first where its line said, and the second jumped from 1 to 5
        solver.state.push(&Array1::from(vec![3.0, 5.0]).view());
        solver.follow_line_that_held(0.5);
        assert_eq!(solver.seed_guess().to_vec(), [3.5, 5.0], "the second has no line across its jump");
    }

    /// The solver the timing tests inspect after one solve.
    struct SolverTiming;

    impl SolverTiming {
        /// One converging solve of a unit diagonal system, with timing on or off.
        fn solver_after_one_solve(timing: bool) -> Solver {
            let mut system = Diagonal::new(vec![1.0], |_, _| 1.0);
            let mut solver = Solver::new(&mut system, 1, 3).expect("a pattern");
            let policy = Policy {
                trace: crate::configuration::TraceFlags { timing, ..Default::default() },
                ..Policy::default()
            };
            solver
                .solve_with_strategy(&mut system, &NoDamping, &Tolerances::default(), &policy)
                .expect("the system converges");
            solver
        }
    }

    #[test]
    fn without_timing_a_solve_reads_no_clock() {
        let solver = SolverTiming::solver_after_one_solve(false);
        assert_eq!(solver.assembly_time_nanoseconds(), 0);
        assert_eq!(solver.solve_time_nanoseconds(), 0);
    }

    #[test]
    fn with_timing_a_solve_reports_both_totals() {
        let solver = SolverTiming::solver_after_one_solve(true);
        assert!(solver.assembly_time_nanoseconds() > 0, "assembly time");
        assert!(solver.solve_time_nanoseconds() > 0, "solve time");
    }
}
