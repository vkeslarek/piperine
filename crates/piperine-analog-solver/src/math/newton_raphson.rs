//! The Newton-Raphson engine: the `NonLinearSystem` contract, the
//! iteration loop with predictor seed, and the solution-history buffer it owns.
use crate::device::LimitState;
use crate::error::{AnalogError, RunCode, SolverDomain};
use crate::math::singular::SingularityReport;
use crate::math::circular_array::CircularArrayBuffer2;
use crate::math::defined::DefinedUnknowns;
use crate::math::initial_value::InitialValue;
use crate::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};
use crate::math::linear::{AsIndex, Stamp, StampList, Term};
use crate::math::number::NumberScalar;
use crate::tolerances::{Policy, RowScale, UnknownTolerances};
use ndarray::{Array1, ArrayView1, Zip};
use std::collections::BTreeSet;
use std::sync::Arc;
use tracing::debug;

/// What a solve with defined unknowns taken out works in.
#[derive(Debug)]
struct Reduced<E> {
    /// The solution of the system factored.
    solution: Vec<E>,
    /// A right side by row of the full system.
    right: Vec<E>,
    /// A solution of the full system.
    full: Vec<E>,
    /// What the second solve adds to the solution of the system factored.
    correction: Vec<E>,
}

/// Supplies stamps, convergence checks and iteration hooks to the Newton solver.
pub trait NonLinearSystem<A: AsIndex + Clone, E: NumberScalar> {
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
        out: &mut StampList<A, E>,
    ) -> crate::error::Result<()> {
        out.replace(self.assemble(state)?);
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

    /// The unknowns whose rows give them from others (ABI §6.1.3): the solver takes them out of the matrix it factors and
    /// recovers each from its row. None by default: a small-signal analysis keeps them.
    fn defined_unknowns(&self) -> Arc<BTreeSet<usize>> {
        Arc::default()
    }

    /// The netlist naming this system's unknowns. The strategy solve path
    /// reads it for the per-row convergence tests; routing it through the
    /// system (instead of a separate parameter) lets the solver reborrow it
    /// each iteration without aliasing the `&mut system` borrow.
    fn netlist(&self) -> &crate::netlist::AnalogNetlist;

    /// Writes to `guess`, the iterate a solve starts from, the unknowns whose value the system knows before it solves: those
    /// a history gives (`last_accepted`, §14.15.6), which the line of a predictor or the latest accepted point would give
    /// the value of another point. No system but that of a transient stage has any.
    fn seed_known(&self, _guess: &mut Array1<E>) {}

    /// Notifies the system before an iteration is assembled.
    fn before_iter_callback(&mut self, _state: &CircularArrayBuffer2<E>, _iteration_number: usize) {
    }

    /// Notifies the system after a converged guess is committed.
    fn convergence_success_callback(
        &mut self,
        _state: &CircularArrayBuffer2<E>,
        _converged_guess: &ArrayView1<E>,
    ) {
    }

    /// Whether any device in this system reports active limiting.
    /// The loop calls this each iteration as part of convergence:
    /// a device whose `LIMIT` input is limiting vetoes convergence until the
    /// limited value settles.
    fn any_limiting_report(&self) -> bool {
        !self.limiting_report().is_empty()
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

/// The two iterates a solve to tolerances works on, kept from one solve to the next.
#[derive(Default)]
struct WorkingIterates<E> {
    /// The iterate being made.
    next: Array1<E>,
    /// The one before the latest, once there is one.
    before: Array1<E>,
    /// How far the rounding of the rows can move each unknown, worked out only when the update test fails.
    rounding: Array1<E>,
}

impl<E: NumberScalar> WorkingIterates<E> {
    /// The iterates of a system of order `size`.
    fn new(size: usize) -> Self {
        Self { next: Array1::zeros(size), before: Array1::zeros(size), rounding: Array1::zeros(size) }
    }
}

/// What a solve is seeded from, as [`NewtonRaphsonSolver::seed_snapshot`] takes it.
pub struct SeedSnapshot {
    /// The predictor the driver armed.
    predictor_ratio: Option<f64>,
    /// Whether that predictor moves only what the line before predicted.
    follows_last_line: bool,
    /// The seed of the last solve that was a line.
    last_line: Array1<f64>,
    /// Whether the last solve started from a line.
    has_last_line: bool,
}

/// Newton iteration state, sparse linear system and solution history.
pub struct NewtonRaphsonSolver<A, E>
where
    A: AsIndex + Clone,
    E: NumberScalar,
{
    /// The system that is factored: that of the unknowns solved.
    linear_system: FaerSparseLinearSystem<E>,
    symbolic: FaerSymbolicMatrix,
    /// The unknowns taken out of it; `None` when the system defines none.
    defined: Option<DefinedUnknowns<E>>,
    /// What a solve with unknowns taken out works in.
    reduced: Reduced<E>,
    state: CircularArrayBuffer2<E>,
    /// Per-row nonlinear residual `(A·v − b)`, rebuilt each iteration in
    /// place. Hoisted so the Newton inner loop allocates nothing.
    residual: Vec<E>,
    /// Per row, what the additions of `residual` rounded away so far; added to it once the row is whole.
    rounded_away: Vec<E>,
    /// Per row, what the relative tolerance term is held beside, read as `row_scale` says.
    scale: Vec<f64>,
    /// Per row, the sum of the magnitudes of its linearized stamps: what the arithmetic of the row is held beside.
    magnitude: Vec<f64>,
    /// Per row, what the contribution being summed has added to it.
    contributed: Vec<E>,
    /// The rows that contribution has added to.
    contributed_rows: Vec<usize>,
    /// What the solve under way reads the scale of a row from.
    row_scale: RowScale,
    /// The stamps of the iteration, refilled by `assemble_into` and kept between iterations.
    stamps: StampList<A, E>,
    /// The stamps of the iteration that are not 0, by index, as the linear system took them.
    terms: Vec<Term<E>>,
    iterates: WorkingIterates<E>,
    last_iterations: usize,
    total_iterations: usize,
    /// Cumulative wall-clock time of assembly + stamping and of the sparse LU solve.
    timer: SolveTimer,
    /// One-shot predictor ratio for the next `solve_to_tolerances` call: seed `x̂ = x₀ + (x₀ − x₁)·r` from the two newest history
    /// rows instead of plain `x₀`. Consumed (taken) by the solve; `None`
    /// seeds from the latest point as before.
    predictor_ratio: Option<f64>,
    /// Whether the armed predictor moves only the unknowns that the line of the solve before predicted.
    follows_last_line: bool,
    /// The seed of the last solve that was a line, kept in place between solves.
    last_line: Array1<f64>,
    /// Whether the last solve started from a line, which `last_line` then holds.
    has_last_line: bool,
    _marker: std::marker::PhantomData<A>,
}

impl<A, E> NewtonRaphsonSolver<A, E>
where
    A: AsIndex + Clone,
    E: NumberScalar,
{
    /// Builds a solver over the matrix pattern of `system` ([`NonLinearSystem::positions`]).
    pub fn new(
        system: &mut dyn NonLinearSystem<A, E>,
        size: usize,
        history_depth: usize,
    ) -> crate::error::Result<Self> {
        let state = CircularArrayBuffer2::new(history_depth, size);
        let positions = system.positions(&state)?;
        let defined = system.defined_unknowns();
        let defined = (!defined.is_empty()).then(|| {
            let indices = positions.iter().filter_map(|(row, column)| Some((row.as_index()?, column.as_index()?)));
            DefinedUnknowns::new(size, indices, (*defined).clone())
        });
        let solved = defined.as_ref().map_or(size, DefinedUnknowns::solved);
        let analysed = match &defined {
            Some(defined) => FaerSymbolicMatrix::new(solved, defined.pattern()),
            None => FaerSymbolicMatrix::new(size, positions.into_iter().map(|(row, column)| Stamp::Matrix(row, column, E::zero())).collect::<Vec<_>>()),
        };
        let symbolic = match analysed {
            Ok(symbolic) => symbolic,
            Err(_) => return Err(Self::singular_pattern(system, size, &state)),
        };
        let linear_system = FaerSparseLinearSystem::new(solved);
        Ok(Self {
            linear_system,
            defined,
            reduced: Reduced { solution: Vec::new(), right: Vec::new(), full: Vec::new(), correction: Vec::new() },
            symbolic,
            state,
            residual: vec![E::zero(); size],
            rounded_away: vec![E::zero(); size],
            scale: vec![0.0; size],
            magnitude: vec![0.0; size],
            contributed: vec![E::zero(); size],
            contributed_rows: Vec::new(),
            row_scale: RowScale::Flows,
            stamps: StampList::default(),
            terms: Vec::new(),
            iterates: WorkingIterates::new(size),
            last_iterations: 0,
            total_iterations: 0,
            timer: SolveTimer::new(false),
            predictor_ratio: None,
            follows_last_line: false,
            last_line: Array1::zeros(size),
            has_last_line: false,
            _marker: std::marker::PhantomData,
        })
    }

    /// The error of a pattern that is singular whatever its values are: `E0503`, naming the unknowns the values of one assembly
    /// leave undetermined, or none when the devices give no values before the analysis starts.
    fn singular_pattern(system: &mut dyn NonLinearSystem<A, E>, size: usize, state: &CircularArrayBuffer2<E>) -> AnalogError {
        match system.assemble(state) {
            Ok(stamps) => SingularityReport::error(SolverDomain::Newton, size, &stamps, Self::SINGULAR),
            Err(_) => AnalogError::run(RunCode::E0503, SolverDomain::Newton, Self::SINGULAR),
        }
    }

    /// What a solve of a singular system says, before the names of its unknowns.
    const SINGULAR: &'static str = "the Jacobian is singular, so the circuit has no single solution";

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
        let entries: Vec<Stamp<usize, E>> = match &self.defined {
            // a value that is not finite is told of where it was stamped, before it was carried elsewhere
            Some(_) if self.terms.iter().any(|term| !term.value.is_finite()) => {
                self.terms.iter().map(|term| term.column.map_or(Stamp::RightHandSide(term.row, term.value), |column| Stamp::Matrix(term.row, column, term.value))).collect()
            }
            Some(defined) => defined.diagnosis(),
            None => self.linear_system.matrix_entries().into_iter().map(|(r, c, v)| Stamp::Matrix(r, c, v)).collect(),
        };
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

    /// Rebuild the nonlinear residual, scale and magnitude vectors in place from the
    /// just-assembled stamps, evaluated at the current point. For a companion
    /// (Norton) stamp set, `(A·v_old − b)[r]` equals the node's current
    /// imbalance `I_r(v_old)` (or a branch row's equation residual);
    /// Under [`RowScale::Flows`], `scale[r]` is the largest magnitude among what
    /// each contribution adds to the row, the flow itself: its stamps `G·v` and
    /// `G·v − I` can be far above it where its slope is steep, and they cancel.
    /// `magnitude[r]` sums theirs, which says how much the arithmetic of the row
    /// can hold, and is the scale under [`RowScale::Stamps`]. Must run before
    /// the stamps are consumed by the linear system.
    ///
    /// Each row is a compensated sum (D. E. Knuth, "The Art of Computer Programming", vol. 2, §4.2.2): over a step `h` the row of
    /// a charge adds terms of `q / h` that cancel, and a plain sum would leave their rounding, which can pass the current itself.
    fn compute_residual(&mut self) {
        self.residual.fill(E::zero());
        self.rounded_away.fill(E::zero());
        self.scale.fill(0.0);
        self.magnitude.fill(0.0);
        let Some(latest) = self.state.latest() else { return };
        let mut summing = Term::<E>::ALONE;
        for term in &self.terms {
            let value = match term.column {
                Some(column) => term.value * latest[column],
                None => -term.value,
            };
            Self::add_exactly(&mut self.residual[term.row], &mut self.rounded_away[term.row], value);
            self.magnitude[term.row] += value.abs();
            if self.row_scale == RowScale::Stamps {
                continue;
            }
            if term.contribution != summing {
                Self::close_contribution(&mut self.contributed_rows, &mut self.contributed, &mut self.scale);
                summing = term.contribution;
            }
            if summing == Term::<E>::ALONE {
                self.scale[term.row] = self.scale[term.row].max(value.abs());
            } else {
                self.contributed_rows.push(term.row);
                self.contributed[term.row] += value;
            }
        }
        Self::close_contribution(&mut self.contributed_rows, &mut self.contributed, &mut self.scale);
        if self.row_scale == RowScale::Stamps {
            self.scale.copy_from_slice(&self.magnitude);
        }
        for (left, rounded_away) in self.residual.iter_mut().zip(&self.rounded_away) {
            *left += *rounded_away;
        }
    }

    /// Takes the magnitude of what a contribution added to each row of `rows` into the `scale` of the row, and leaves
    /// nothing summed for the next one.
    fn close_contribution(rows: &mut Vec<usize>, contributed: &mut [E], scale: &mut [f64]) {
        for row in rows.drain(..) {
            scale[row] = scale[row].max(contributed[row].abs());
            contributed[row] = E::zero();
        }
    }

    /// Gives `add` the row and the value of each term of `A·x − b` at `point`, in the order of `terms`. A stamp of zero is
    /// no term: adding it changes neither a sum nor what the sum rounded away, and most partials of a device model are zero
    /// where it stands.
    fn for_each_term(terms: &[Term<E>], point: ArrayView1<'_, E>, mut add: impl FnMut(usize, E)) {
        for term in terms {
            match term.column {
                Some(column) => add(term.row, term.value * point[column]),
                None => add(term.row, -term.value),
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

    /// The solution of a linear system: one assembly and one solve, with nothing to iterate. A singular matrix or a
    /// non-finite solution is the solver's error.
    pub fn solve_linear(&mut self, system: &mut dyn NonLinearSystem<A, E>) -> crate::error::Result<Array1<E>> {
        let stamps = system.assemble(&self.state)?;
        self.linear_system.reset();
        match &mut self.defined {
            None => self.linear_system.apply_stamps(stamps),
            Some(defined) => {
                self.stamps.replace(stamps);
                self.terms.clear();
                self.stamps.gather(&mut self.terms);
                defined.reduce(&self.terms);
                self.linear_system.apply_stamps_from(defined.stamps());
            }
        }
        let mut solution = self
            .linear_system
            .solve_with_backend(&self.symbolic)
            .map_err(|_| self.singular(Self::SINGULAR))?;
        if let Some(defined) = &self.defined {
            let mut full = vec![E::zero(); self.state.size()];
            defined.recover(&solution.to_vec(), &mut full);
            solution = Array1::from(full);
        }
        if solution.iter().any(|x| !x.is_finite()) {
            return Err(self.singular("the linear solve returned a non-finite value"));
        }
        Ok(solution)
    }

    /// The solver's error after `max_iter` iterations that did not converge: counts them and names
    /// the unknowns `failing` and the devices still limiting.
    fn exhausted_after(
        &mut self,
        system: &mut dyn NonLinearSystem<A, E>,
        max_iter: usize,
        failing: Vec<usize>,
    ) -> AnalogError {
        self.last_iterations = max_iter;
        self.total_iterations += max_iter;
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

// ── f64-only path: the solve of an operating point or of a transient step ──

impl<A> NewtonRaphsonSolver<A, f64>
where
    A: AsIndex + Clone,
{
    /// Iterations taken by the last `solve` / `solve_to_tolerances` call.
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

    /// Arm the first-order predictor for the next `solve_to_tolerances`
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

    /// What the next solve is seeded from, taken before a solve that may be run again: a solve consumes it.
    pub fn seed_snapshot(&self) -> SeedSnapshot {
        SeedSnapshot {
            predictor_ratio: self.predictor_ratio,
            follows_last_line: self.follows_last_line,
            last_line: self.last_line.clone(),
            has_last_line: self.has_last_line,
        }
    }

    /// Seeds the next solve as the one run after `snapshot` was taken: with the history rows restored beside it, it starts
    /// from the same iterate.
    pub fn restore_seed(&mut self, snapshot: &SeedSnapshot) {
        self.predictor_ratio = snapshot.predictor_ratio;
        self.follows_last_line = snapshot.follows_last_line;
        self.last_line.assign(&snapshot.last_line);
        self.has_last_line = snapshot.has_last_line;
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

    /// [`restore_state`](Self::restore_state) of a snapshot that is kept: the history is written over with it.
    pub fn restore_state_from(&mut self, snapshot: &CircularArrayBuffer2<f64>) {
        self.state.clone_from(snapshot);
    }

    /// Newton solve to the update-and-residual test of `tolerances` ([`UnknownTolerances::newton_converged`]). Junction
    /// limiting is per device (`LIMIT` inputs). The DC and transient drivers call this; a linear system
    /// is solved once ([`solve_linear`](Self::solve_linear)).
    pub fn solve_to_tolerances(
        &mut self,
        system: &mut dyn NonLinearSystem<A, f64>,
        tolerances: &UnknownTolerances,
        policy: &Policy,
    ) -> crate::error::Result<Array1<f64>> {
        self.converge(system, tolerances, policy)?;
        Ok(self.current_guess().map(|solution| solution.to_owned()).unwrap_or_default())
    }

    /// [`solve_to_tolerances`](Self::solve_to_tolerances) for a driver that reads the solution where the solver keeps it, as the
    /// [`current_guess`](Self::current_guess).
    pub fn converge(&mut self, system: &mut dyn NonLinearSystem<A, f64>, tolerances: &UnknownTolerances, policy: &Policy) -> crate::error::Result<()> {
        // lent to the iterations, which read the solver beside them
        let mut iterates = std::mem::take(&mut self.iterates);
        let converged = self.iterate_to_tolerances(system, tolerances, policy, &mut iterates);
        self.iterates = iterates;
        converged
    }

    /// The iterations within which a solve that starts beside its solution ends: ngspice's limit of a transient step
    /// (`itl4`). A solve asked to read its stamps reads its flows from this many on.
    const ITERATIONS_BESIDE: usize = 10;

    /// The iterations of a solve, over the kept `iterates`.
    fn iterate_to_tolerances(
        &mut self,
        system: &mut dyn NonLinearSystem<A, f64>,
        tolerances: &UnknownTolerances,
        policy: &Policy,
        iterates: &mut WorkingIterates<f64>,
    ) -> crate::error::Result<()> {
        let WorkingIterates { next: guess, before, rounding } = iterates;
        self.seed(guess);
        system.seed_known(guess);
        self.state.push(&guess.view());
        self.timer.enable(policy.trace.timing);
        self.row_scale = policy.row_scale;

        let max_iter = policy.max_iter;
        let mut failing = Vec::new();

        for iter in 0..max_iter {
            system.before_iter_callback(&self.state, iter);
            debug!("Newton Iteration {}", iter + 1);
            // a solve this long did not start beside its solution: what its stamps excuse is no longer small (§17.1 rule 2)
            if iter == Self::ITERATIONS_BESIDE {
                self.row_scale = RowScale::Flows;
            }

            self.iterate_timed(system, tolerances, guess)?;

            debug!("New guess: {:?}", guess);

            // Device limiting gate: the tolerances check update+residual;
            // limiting_report is a system-level check done per iteration.
            if !system.any_limiting_report() && self.settled(tolerances, guess, rounding) {
                self.commit(&guess.view())?;
                system.convergence_success_callback(&self.state, &guess.view());
                debug!("Converged in {} iterations", iter + 1);
                self.last_iterations = iter + 1;
                self.total_iterations += iter + 1;
                return Ok(());
            }

            if iter + 1 == max_iter {
                failing = self.failing_unknowns(tolerances, guess);
            }

            if let Some(latest) = self.state.latest() {
                if iter > 0 && tolerances.has_converged(before.view(), &guess.view()) {
                    Self::leave_cycle(guess, &latest);
                }
                before.assign(&latest);
            }
            self.commit(&guess.view())?;
        }

        Err(self.exhausted_after(system, max_iter, failing))
    }

    /// Whether the iteration that gave `guess` has converged (§17.1 rules 1 and 2): every row balances, and no unknown moved
    /// by more than its tolerance, a flow also by what the rounding of the defined quantities moves it.
    ///
    /// A rate is a difference of terms far above what it leaves (over a step `h` a charge adds `q / h`), and its last digit is
    /// all the arithmetic holds of it. A flow that sums rates, as that of a source feeding a large capacitance, follows them
    /// by `J⁻¹` and can move by more than its own tolerance for ever. How far is `J⁻¹` of one last digit of the scale of each
    /// defined row: one more solve with the factors of this iteration, made only when the rows balance and the plain test fails.
    fn settled(&mut self, tolerances: &UnknownTolerances, guess: &Array1<f64>, rounding: &mut Array1<f64>) -> bool {
        let Some(latest) = self.state.latest() else { return false };
        if !tolerances.residual_test(&self.residual, &self.scale, &self.magnitude) {
            return false;
        }
        if tolerances.has_converged(latest, &guess.view()) {
            return true;
        }
        let Some(rounding) = rounding.as_slice_mut() else { return false };
        if !tolerances.defined_rounding(&self.magnitude, rounding) {
            return false;
        }
        match &self.defined {
            None => self.linear_system.solve_kept(&self.symbolic, rounding),
            Some(defined) => {
                let Reduced { solution, full, .. } = &mut self.reduced;
                solution.resize(defined.solved(), 0.0);
                full.resize(rounding.len(), 0.0);
                defined.reduce_right(rounding, solution);
                self.linear_system.solve_kept(&self.symbolic, solution);
                defined.recover_of(solution, rounding, full);
                rounding.copy_from_slice(full);
            }
        }
        rounding.iter().all(|value| value.is_finite()) && tolerances.has_converged_beyond(latest, &guess.view(), rounding)
    }

    /// Moves `guess`, which has not converged and is back at the iterate before the `latest` one, halfway to it from the latest.
    /// Each iterate is a function of the last one alone, so an iteration that comes back goes round for ever, over a solution
    /// that lies between its two sides. The convergence test always reads the whole step, so a halved one never passes for a
    /// small one.
    fn leave_cycle(guess: &mut Array1<f64>, latest: &ArrayView1<'_, f64>) {
        guess.zip_mut_with(latest, |guess, latest| *guess = (*guess + latest) * 0.5);
    }

    /// The unknowns of `guess` that fail the tolerances against the latest row, for the report of an exhausted solve.
    fn failing_unknowns(&self, tolerances: &UnknownTolerances, guess: &Array1<f64>) -> Vec<usize> {
        match self.state.latest() {
            Some(previous) => tolerances.failing(previous, &guess.view(), &self.residual, &self.scale, &self.magnitude),
            None => Vec::new(),
        }
    }

    /// Writes the seed of a solve to tolerances to `guess`: first-order extrapolation when the driver armed the predictor and two
    /// history rows exist, over every unknown or over those the line of the solve before predicted
    /// ([`follow_line_that_held`](Self::follow_line_that_held)); else the latest accepted point; else zeros (cold start).
    fn seed(&mut self, guess: &mut Array1<f64>) {
        let judged = std::mem::take(&mut self.has_last_line) && self.follows_last_line;
        let predictor = self.predictor_ratio.take();
        match (predictor, self.state.view(0), self.state.view(1)) {
            (Some(ratio), Some(latest), Some(earlier)) if ratio.is_finite() => {
                Zip::from(&mut *guess).and(latest).and(earlier).and(&self.last_line).for_each(|guess, &latest, &earlier, &predicted| {
                    let moved = latest - earlier;
                    let missed = judged && (latest - predicted).abs() >= Self::LINE_HELD * moved.abs();
                    *guess = latest + if missed { 0.0 } else { moved * ratio };
                });
                self.last_line.assign(guess);
                self.has_last_line = true;
            }
            (_, Some(latest), _) => guess.assign(&latest),
            _ => guess.fill(0.0),
        }
    }

    /// The next iterate: the solution of the stamped system, solved once more with the same factors for what it leaves.
    ///
    /// The factors leave each unknown an error beside the largest entries of the matrix, and the flow of a source next to a
    /// companion row of `1 / h` carries it: it would move by more than the tolerance at each iteration. The second solve
    /// brings the error to the last digits of each unknown's own row. The iterate is a function of the stamps and of the pivot
    /// order in force, not of the iterate before it: while the order stands the same stamps give the same bits, so an
    /// iteration that one node needs does not move another. The order starts empty with the solver, one an analysis.
    fn solve_stamped(&mut self, tolerances: &UnknownTolerances, solution: &mut [f64]) -> crate::error::Result<()> {
        let (terms, rounded_away) = (self.terms.as_slice(), &mut self.rounded_away);
        // what the solution `at` leaves of the right side of the full system, by row
        let mut remainder = |at: &[f64], left: &mut [f64]| {
            left.fill(0.0);
            rounded_away.fill(0.0);
            Self::for_each_term(terms, ArrayView1::from(at), |row, term| Self::add_exactly(&mut left[row], &mut rounded_away[row], -term));
            left.iter_mut().zip(rounded_away.iter()).for_each(|(left, rounded_away)| *left += *rounded_away);
        };
        let Some(defined) = &self.defined else {
            return self.linear_system.solve_corrected(&self.symbolic, solution, |_, _, at, left| {
                remainder(at, left);
                left.iter().all(|value| value.is_finite())
            });
        };
        let Reduced { solution: solved, right, full, correction } = &mut self.reduced;
        solved.resize(defined.solved(), 0.0);
        right.resize(solution.len(), 0.0);
        full.resize(solution.len(), 0.0);
        correction.resize(defined.solved(), 0.0);
        self.linear_system.solve_corrected(&self.symbolic, solved, |_, _, _, _| false)?;
        defined.recover(solved, full);
        remainder(full, right);
        defined.reduce_right(right, correction);
        if correction.iter().any(|left| !left.is_finite()) {
            solution.copy_from_slice(full);
            return Ok(());
        }
        // The move is solved for itself and never taken as the difference of two solutions: beside a potential of volts its
        // own digits would be rounded away, and an unknown recovered from its row would carry that rounding times the row.
        self.linear_system.solve_kept(&self.symbolic, correction);
        defined.recover_of(correction, right, solution);
        solution.iter_mut().zip(full.iter()).for_each(|(correction, full)| *correction += full);
        // An unknown recovered through a chain of rows with large coefficients can be far from its value before the move.
        // The sum then holds the rounding of that term, and where its row does not allow it one more move takes it from
        // what the sum leaves.
        if tolerances.lost_in_rounding(solution, full) {
            full.copy_from_slice(solution);
            remainder(full, right);
            defined.reduce_right(right, correction);
            if correction.iter().all(|left| left.is_finite()) {
                self.linear_system.solve_kept(&self.symbolic, correction);
                defined.recover_of(correction, right, solution);
                solution.iter_mut().zip(full.iter()).for_each(|(correction, full)| *correction += full);
            }
        }
        Ok(())
    }

    /// One iteration from the latest iterate, its assembly and its sparse solve timed apart: writes the next iterate to `guess`.
    fn iterate_timed(
        &mut self,
        system: &mut dyn NonLinearSystem<A, f64>,
        tolerances: &UnknownTolerances,
        guess: &mut Array1<f64>,
    ) -> crate::error::Result<()> {
        let assembly_started = self.timer.start();
        system.assemble_into(&self.state, &mut self.stamps)?;

        self.linear_system.reset();
        self.terms.clear();
        match &mut self.defined {
            None => {
                if let Some((key, table, values)) = self.stamps.recorded_table() {
                    self.linear_system.apply_table(key, table, values, &mut self.terms);
                }
                self.linear_system.apply_stamps_collecting(self.stamps.listed(), &mut self.terms);
            }
            Some(defined) => {
                self.stamps.gather(&mut self.terms);
                defined.reduce(&self.terms);
                self.linear_system.apply_stamps_from(defined.stamps());
            }
        }
        self.compute_residual();
        self.timer.add(assembly_started, TimedPart::Assembly);

        let solve_started = self.timer.start();
        let solved = match guess.as_slice_mut() {
            Some(guess) => self.solve_stamped(tolerances, guess),
            None => return Err(self.singular("the iterate is not one run of values")),
        };
        self.timer.add(solve_started, TimedPart::Solve);
        solved.map_err(|_| self.singular(Self::SINGULAR))?;

        if guess.iter().any(|x| !x.is_finite()) {
            return Err(self.singular("the linear solve returned a non-finite value"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tolerances::Tolerances;
    use crate::netlist::AnalogNetlist;
    use crate::netlist::{AnalogReference, BranchIdentifier, NodeIdentifier};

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

        /// The iterate the next solve of `solver` would start from.
        fn seed(solver: &mut Solver) -> Vec<f64> {
            let mut guess = Array1::zeros(solver.state.size());
            solver.seed(&mut guess);
            guess.to_vec()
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

    /// `x + a1 q1 + a2 q2 + a3 q3 = 1` with the three defined rows `q1 = k (x - 1)`, `q2 = k q1` and
    /// `q3 = k q2 + c`: three derivatives chained over one short step, `k = 1 / h`.
    struct ChainedRates {
        netlist: AnalogNetlist,
        unknowns: Vec<AnalogReference>,
    }

    impl ChainedRates {
        const RATE: f64 = 3.7990735140930806e14;
        const WEIGHTS: [f64; 3] = [2e-5, 1e-9, 1e-24];
        const RIGHT: f64 = 1.000_000_000_018_300_3;
        const OFFSET: f64 = -5.213_914_149_884_92e-2;

        fn new() -> Self {
            let mut netlist = AnalogNetlist::new();
            let unknowns = (0..4).map(|index| netlist.connect_node(NodeIdentifier::Anonymous(index + 1))).collect();
            Self { netlist, unknowns }
        }
    }

    impl NonLinearSystem<AnalogReference, f64> for ChainedRates {
        fn assemble(&mut self, _: &CircularArrayBuffer2<f64>) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            let [first, second, third] = Self::WEIGHTS;
            let k = Self::RATE;
            let entries = [(0, 0, 1.0), (0, 1, first), (0, 2, second), (0, 3, third), (1, 1, 1.0), (1, 0, -k), (2, 2, 1.0), (2, 1, -k), (3, 3, 1.0), (3, 2, -k)];
            let mut stamps: Vec<_> = entries.iter().map(|&(row, column, value)| Stamp::Matrix(self.unknowns[row].clone(), self.unknowns[column].clone(), value)).collect();
            for (row, right) in [(0, Self::RIGHT), (1, -3.799_073_514_093_082e14), (3, Self::OFFSET)] {
                stamps.push(Stamp::RightHandSide(self.unknowns[row].clone(), right));
            }
            Ok(stamps)
        }

        fn defined_unknowns(&self) -> Arc<BTreeSet<usize>> {
            Arc::new([1, 2, 3].into_iter().collect())
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn three_rates_chained_over_a_short_step_converge() {
        // each recovery from `x` multiplies one last digit of it by `1 / h`: the move that cancels the result must not
        // leave the rounding of what it cancelled
        let mut system = ChainedRates::new();
        let tolerances = Tolerances::default().of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 4, 3).expect("a pattern");
        let solution = solver.solve_to_tolerances(&mut system, &tolerances, &Policy::default()).expect("a linear system");
        // the rows of the chain hold what they were given to their own tolerance, far above the unknowns: `x` is what is told apart
        assert!((solution[0] - 1.0).abs() < 1e-6, "{solution:?}");
    }

    #[test]
    fn a_non_finite_solution_of_finite_stamps_is_e0503() {
        // 1e-320 S against a 1e300 A source: every stamp is finite, the
        // solution 1e620 is not.
        let mut system = Diagonal::new(vec![1e-320], |_, _| 1e300);
        let tolerances = Tolerances::default().of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 1, 3).expect("a pattern");
        let err = solver
            .solve_to_tolerances(&mut system, &tolerances, &Policy::default())
            .expect_err("the solution is not finite");
        assert_eq!(err.code(), Some(RunCode::E0503), "{err}");
        assert!(!err.to_string().contains("returned NaN"), "{err}");
    }

    #[test]
    fn exhaustion_names_the_unknowns_that_failed() {
        // Unknown 0 solves x = x + 1 (it never settles); unknown 1 solves x = 0 (settled from the zero seed).
        let mut system = Diagonal::new(vec![1.0, 1.0], |i, previous| if i == 0 { previous + 1.0 } else { 0.0 });
        let tolerances = Tolerances::default().of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 2, 3).expect("a pattern");
        let policy = Policy { max_iter: 6, ..Policy::default() };
        let err = solver
            .solve_to_tolerances(&mut system, &tolerances, &policy)
            .expect_err("unknown 0 never settles");
        let AnalogError::Run(run) = &err else { panic!("a run error, got {err}") };
        assert_eq!(run.code, RunCode::E0505);
        assert_eq!(run.unknowns, vec![0], "only the diverging unknown failed: {err}");
        assert!(run.detail.contains("6 iterations"), "{err}");
    }

    /// A source of `volts` through 1 ohm into a conductance of 1e-12 S: the unknowns are the two voltages and the flow of the source.
    struct LeakBehindOneOhm {
        netlist: AnalogNetlist,
        unknowns: Vec<AnalogReference>,
        volts: f64,
    }

    impl LeakBehindOneOhm {
        const LEAK: f64 = 1e-12;

        /// The flow of the source, by the solver.
        fn flow(volts: f64) -> f64 {
            let mut netlist = AnalogNetlist::new();
            let unknowns = (0..3).map(|index| netlist.connect_node(NodeIdentifier::Anonymous(index + 1))).collect();
            let mut system = Self { netlist, unknowns, volts };
            let mut solver = Solver::new(&mut system, 3, 3).expect("a pattern");
            let tolerances = Tolerances::default().of_unknowns(system.netlist());
            solver.solve_to_tolerances(&mut system, &tolerances, &Policy::default()).expect("a linear circuit")[2]
        }
    }

    impl NonLinearSystem<AnalogReference, f64> for LeakBehindOneOhm {
        fn assemble(&mut self, _: &CircularArrayBuffer2<f64>) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            let entries = [(0, 0, 1.0), (0, 1, -1.0), (1, 0, -1.0), (1, 1, 1.0), (1, 1, Self::LEAK), (0, 2, 1.0), (2, 0, 1.0)];
            let mut stamps: Vec<_> = entries.iter().map(|&(row, column, value)| Stamp::Matrix(self.unknowns[row].clone(), self.unknowns[column].clone(), value)).collect();
            stamps.push(Stamp::RightHandSide(self.unknowns[2].clone(), self.volts));
            Ok(stamps)
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn a_small_flow_does_not_take_the_last_digit_of_a_large_voltage() {
        // -v * 1e-12 / (1 + 1e-12): 2e-11 A at 20 V, whose last digit is 3.6e-15 V
        for volts in 1..=20 {
            let volts = -f64::from(volts);
            let exact = -volts * LeakBehindOneOhm::LEAK / (1.0 + LeakBehindOneOhm::LEAK);
            let flow = LeakBehindOneOhm::flow(volts);
            assert!((flow - exact).abs() < 1e-18, "{volts} V: {flow:e} A for {exact:e} A");
        }
    }

    /// A node of potential `v` behind 1 mS, the flow `i` of a branch at it, and `r = K (v - 5)`, which the system defines and
    /// which is that flow: a companion conductance `K` written as the rate of a term and read by a branch.
    struct CompanionAsDefinedRate {
        netlist: AnalogNetlist,
        unknowns: Vec<AnalogReference>,
    }

    impl CompanionAsDefinedRate {
        const CONDUCTANCE: f64 = 1e-3;
        const COMPANION: f64 = 1.7e6;
        const POTENTIAL: f64 = 5.0;
        const SOURCE: f64 = 1e-9;
    }

    impl NonLinearSystem<AnalogReference, f64> for CompanionAsDefinedRate {
        fn assemble(&mut self, _: &CircularArrayBuffer2<f64>) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            let entries = [(0, 0, Self::CONDUCTANCE), (0, 1, 1.0), (1, 1, 1.0), (1, 2, -1.0), (2, 2, 1.0), (2, 0, -Self::COMPANION)];
            let mut stamps: Vec<_> = entries.iter().map(|&(row, column, value)| Stamp::Matrix(self.unknowns[row].clone(), self.unknowns[column].clone(), value)).collect();
            stamps.push(Stamp::RightHandSide(self.unknowns[0].clone(), Self::CONDUCTANCE * Self::POTENTIAL + Self::SOURCE));
            stamps.push(Stamp::RightHandSide(self.unknowns[2].clone(), -Self::COMPANION * Self::POTENTIAL));
            Ok(stamps)
        }

        fn defined_unknowns(&self) -> Arc<BTreeSet<usize>> {
            Arc::new([2].into_iter().collect())
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn the_move_of_a_defined_unknown_keeps_its_own_digits() {
        // the flow is 1 nA, and K times the last digit of 5 V is 1.5 nA: only the second solve's own move gives the flow
        let mut netlist = AnalogNetlist::new();
        let unknowns = (0..3).map(|index| netlist.connect_node(NodeIdentifier::Anonymous(index + 1))).collect();
        let mut system = CompanionAsDefinedRate { netlist, unknowns };
        let tolerances = Tolerances::default().of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 3, 3).expect("a pattern");
        let solution = solver.solve_to_tolerances(&mut system, &tolerances, &Policy::default()).expect("a linear circuit");
        for of in [1, 2] {
            assert!((solution[of] - CompanionAsDefinedRate::SOURCE).abs() < 1e-14, "flow {:e} A at unknown {of}", solution[of]);
        }
    }

    #[test]
    fn an_iteration_that_comes_back_goes_on_from_half_the_way() {
        // x = -x from 1 goes 1, -1, 1 for ever; the solution, 0, is halfway
        let mut system = Diagonal::new(vec![1.0], |_, previous| -previous);
        let tolerances = Tolerances::default().of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 1, 3).expect("a pattern");
        let start = InitialValue { reference: system.nodes[0].clone(), value: 1.0 };
        solver.push_initial_conditions(vec![start]);
        let solution = solver.solve_to_tolerances(&mut system, &tolerances, &Policy::default()).expect("a solution");
        assert_eq!(solution[0], 0.0);
        assert_eq!(solver.last_iterations(), 3, "there, back, and the solution");
    }

    #[test]
    fn a_step_cut_in_half_is_not_taken_for_a_small_one() {
        // x = 1 or x = 0 by the side of 1/2 the last iterate is on: the two sides exclude each other and nothing solves it
        let mut system = Diagonal::new(vec![1.0], |_, previous| if previous > 0.5 { 0.0 } else { 1.0 });
        let tolerances = Tolerances::default().of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 1, 3).expect("a pattern");
        let error = solver.solve_to_tolerances(&mut system, &tolerances, &Policy::default()).expect_err("no solution");
        assert_eq!(error.code(), Some(RunCode::E0505), "{error}");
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
        fn gate_junction_voltages(drain: f64, gate: f64) -> [f64; 2] {
            [gate, gate - drain]
        }

        /// The iterations of the solve from zero.
        fn iterations(mut self) -> crate::error::Result<usize> {
            let tolerances = Tolerances::default().of_unknowns(self.netlist());
            let mut solver = Solver::new(&mut self, 6, 3)?;
            let policy = Policy { max_iter: 50, ..Policy::default() };
            solver.solve_to_tolerances(&mut self, &tolerances, &policy)?;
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
            let now = Self::gate_junction_voltages(drain, gate);
            let before = Self::gate_junction_voltages(Self::DRAIN, self.gate[0]);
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
    fn large_charges_beside_voltage_sources_settle_at_every_step() {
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
        assert_eq!(Diagonal::seed(&mut solver), [3.0, 1.0], "both unknowns follow their line");
        // the solve finds the first where its line said, and the second jumped from 1 to 5
        solver.state.push(&Array1::from(vec![3.0, 5.0]).view());
        solver.follow_line_that_held(0.5);
        let (rows, armed) = (solver.state_snapshot(), solver.seed_snapshot());
        assert_eq!(Diagonal::seed(&mut solver), [3.5, 5.0], "the second has no line across its jump");
        // a solve run again, its rows and its seed put back, starts from the same iterate
        solver.state.push(&Array1::from(vec![4.0, 6.0]).view());
        solver.restore_state_from(&rows);
        solver.restore_seed(&armed);
        assert_eq!(Diagonal::seed(&mut solver), [3.5, 5.0], "the same seed as the first time");
    }

    /// A charge a source holds: the unknowns are the voltage `v`, the flow of the source and the rate of the charge, its row
    /// `rate - v / h = -v / h` over a step `h`, each side a term far above the rate, their last digits moving from one iteration
    /// to the next.
    struct HeldCharge {
        netlist: AnalogNetlist,
        unknowns: Vec<AnalogReference>,
        assembly_count: u32,
    }

    impl HeldCharge {
        const VOLTS: f64 = 2.5;
        /// `C / h`: 14 mF over 1 ps.
        const CONDUCTANCE: f64 = 1.4e10;
    }

    impl NonLinearSystem<AnalogReference, f64> for HeldCharge {
        fn assemble(&mut self, _: &CircularArrayBuffer2<f64>) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            self.assembly_count += 1;
            // one last digit of the charge's term either way or none, never twice in a row the same
            let digits = f64::from(self.assembly_count % 3) - 1.0;
            let history = -Self::CONDUCTANCE * Self::VOLTS * (1.0 + digits * f64::EPSILON);
            let at = |index: usize| self.unknowns[index].clone();
            Ok(vec![
                Stamp::Matrix(at(0), at(1), 1.0),
                Stamp::Matrix(at(0), at(2), 1.0),
                Stamp::Matrix(at(1), at(0), 1.0),
                Stamp::RightHandSide(at(1), Self::VOLTS),
                Stamp::Matrix(at(2), at(2), 1.0),
                Stamp::Matrix(at(2), at(0), -Self::CONDUCTANCE),
                Stamp::RightHandSide(at(2), history),
            ])
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn a_flow_the_rounding_of_a_charge_moves_settles() {
        let mut netlist = AnalogNetlist::new();
        let node = netlist.connect_node(NodeIdentifier::Anonymous(1));
        let flows = ["source", "rate"].map(|name| netlist.connect_branch(BranchIdentifier::from(name)));
        let unknowns: Vec<_> = std::iter::once(node).chain(flows).collect();
        let mut system = HeldCharge { netlist, unknowns, assembly_count: 0 };
        // the rate is defined by its own row and left out of the update test; the flow, a sum of rates, is not
        let tolerances = Tolerances { defined_unknowns: std::sync::Arc::new([2].into()), ..Tolerances::default() }.of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 3, 3).expect("a pattern");
        let solution = solver.solve_to_tolerances(&mut system, &tolerances, &Policy { max_iter: 20, ..Policy::default() }).expect("the rows balance");
        assert!(solver.last_iterations() <= 2, "{} iterations", solver.last_iterations());
        assert!(solution[1].abs() < 1e-4, "the flow is that of a held charge, 0 within rounding: {:e}", solution[1]);
        // the point accepted balances every row to its tolerance
        let stamps = system.assemble(&solver.state).expect("stamps");
        solver.linear_system.reset();
        solver.stamps.replace(stamps);
        solver.linear_system.apply_stamps_collecting(solver.stamps.listed(), &mut solver.terms);
        solver.compute_residual();
        assert!(tolerances.residual_test(&solver.residual, &solver.scale, &solver.magnitude), "{:?} of {:?}", solver.residual, solver.scale);
    }

    /// Two nodes joined by 1024 S and held to ground by `gmin` alone (2⁻⁴⁰ S), beside a rate: a source of current into the
    /// island that never settles, its voltage moving 8 mV at each iteration, the rows balancing within their tolerance. Every
    /// number is a power of two, so the arithmetic holds the island exactly.
    struct IslandThatNeverSettles {
        netlist: AnalogNetlist,
        unknowns: Vec<AnalogReference>,
        assembly_count: u32,
    }

    impl IslandThatNeverSettles {
        const JOIN: f64 = 1024.0;
        const HELD: f64 = 1.0 / (1u64 << 40) as f64;
        /// The rate: one last digit of its row is 16 mV across `HELD`.
        const RATE: f64 = 32.0;
    }

    impl NonLinearSystem<AnalogReference, f64> for IslandThatNeverSettles {
        fn assemble(&mut self, _: &CircularArrayBuffer2<f64>) -> crate::error::Result<Vec<Stamp<AnalogReference, f64>>> {
            self.assembly_count += 1;
            let volts = 1.0 + f64::from(self.assembly_count % 3) / 128.0;
            let at = |index: usize| self.unknowns[index].clone();
            let mut stamps = Vec::new();
            // the rate flows into the island and the source beside it takes it out again
            for (row, column, value) in [(0, 0, Self::JOIN + Self::HELD), (0, 1, -Self::JOIN), (0, 2, 1.0), (1, 0, -Self::JOIN), (1, 1, Self::JOIN), (2, 2, 1.0)] {
                stamps.push(Stamp::Matrix(at(row), at(column), value));
            }
            stamps.push(Stamp::RightHandSide(at(0), Self::HELD * volts + Self::RATE));
            stamps.push(Stamp::RightHandSide(at(2), Self::RATE));
            Ok(stamps)
        }

        fn netlist(&self) -> &AnalogNetlist {
            &self.netlist
        }
    }

    #[test]
    fn a_nearly_singular_island_that_has_not_settled_is_not_accepted() {
        let mut netlist = AnalogNetlist::new();
        let mut unknowns: Vec<_> = (0..2).map(|index| netlist.connect_node(NodeIdentifier::Anonymous(index + 1))).collect();
        unknowns.push(netlist.connect_branch(BranchIdentifier::from("rate")));
        let mut system = IslandThatNeverSettles { netlist, unknowns, assembly_count: 0 };
        // the third unknown is a rate, so the allowance is worked out; it flows into the island, whose `J⁻¹` is 1e12: the rounding
        // of its row is 16 mV there, more than the island moves, and excuses flows alone
        let tolerances = Tolerances { defined_unknowns: std::sync::Arc::new([2].into()), ..Tolerances::default() }.of_unknowns(system.netlist());
        let mut solver = Solver::new(&mut system, 3, 3).expect("a pattern");
        let error = solver.solve_to_tolerances(&mut system, &tolerances, &Policy { max_iter: 12, ..Policy::default() }).expect_err("the island moves 8 mV at each iteration");
        assert_eq!(error.code(), Some(RunCode::E0505), "{error}");
    }

    /// The solver the timing tests inspect after one solve.
    struct SolverTiming;

    impl SolverTiming {
        /// One converging solve of a unit diagonal system, with timing on or off.
        fn solver_after_one_solve(timing: bool) -> Solver {
            let mut system = Diagonal::new(vec![1.0], |_, _| 1.0);
            let tolerances = Tolerances::default().of_unknowns(system.netlist());
            let mut solver = Solver::new(&mut system, 1, 3).expect("a pattern");
            let policy = Policy {
                trace: crate::configuration::TraceFlags { timing, ..Default::default() },
                ..Policy::default()
            };
            solver
                .solve_to_tolerances(&mut system, &tolerances, &policy)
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
