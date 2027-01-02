//! Periodic steady state (PSS) — options, result types, and the
//! single-shooting driver (MD: user 2026-07-18, "inefficient but
//! sufficient for V1"): Newton on `g(x₀) = x(t₀+T) − x₀` where each
//! evaluation of `g` is an ordinary transient over one period re-entered
//! from `x₀` ([`TransientSolver::with_initial_state`]). Mixed signal runs
//! unchanged inside every shot (scheduler, breakpoints, bridges); Newton
//! sees only the continuous unknowns. The first Jacobian is finite
//! difference (n extra shots), then Broyden rank-1 updates. Digital
//! periodicity is a post-convergence verification — a mismatch fails loud,
//! and when the digital state closes only after `k ≤ 4` periods the error
//! names "circuit period appears to be k·T" (divider case).

use piperine_analog_solver::error::Seconds;
use std::collections::HashMap;
use std::sync::Arc;

use crate::analyses::adapters::{AtStartSink, HostHooks, SinkCell};
use crate::analyses::transient::{ExactStop, Keep, Reentry, TransientAnalysisOptions, TransientSolver};
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::device::PeriodRepeat;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use crate::circuit::result::TransientAnalysisResult;
use crate::circuit::result::{FlowTerm, TransientStep};
use crate::AnalysisContext;
use piperine_analog_solver::netlist::AnalogVariable;
use piperine_digital_solver::queue::Pending;

// ── request/state ────────────────────────────────────────────────────────

/// Single-shooting PSS configuration. The user supplies the drive period
/// `T` (driven circuits only — autonomous period detection is out of
/// scope); `tstab` is an optional pre-roll transient that moves the
/// starting state near the orbit before Newton begins.
#[derive(Debug, Clone)]
pub struct PssAnalysisOptions {
    /// The period `T` the steady state must satisfy (`x(t0+T) = x(t0)`).
    pub period: f64,
    /// Pre-roll length: integrate `[0, tstab]` once and shoot from there.
    pub tstab: f64,
    /// Shooting-Newton iteration cap.
    pub max_shoot_iter: usize,
    /// Convergence bound on `max_i |x_i(T) − x_i(0)|`. Default `1e-6`,
    /// bounded below by the adaptive integrator per-period reproducibility
    /// (~1e-7) — tighter values just spin at the noise floor.
    pub shoot_tolerance: f64,
    /// Initial integrator dt for each shot; `None` → `period / 100`.
    pub time_step: Option<f64>,
    /// The largest step of a shot; `None` leaves the transient's own default.
    pub max_time_step: Option<f64>,
    /// The step budget of every transient of the run (pre-roll and shots); `None` leaves the
    /// transient's own default.
    pub max_steps: Option<usize>,
    /// The default `ttol` of a crossing in every transient of the run; `None` leaves the transient's own default.
    pub ttol: Option<f64>,
    /// The smallest step of every transient of the run; `None` leaves the transient's own default.
    pub min_time_step: Option<f64>,
    /// Whether each kept step of the orbit carries the bytes of every operating-point variable
    /// (`TransientAnalysisOptions::record_operating_point_variables`); off by default.
    pub record_operating_point_variables: bool,
    /// The flow terms whose flow each kept step of the orbit carries (`TransientAnalysisOptions::record_terms`); empty
    /// by default.
    pub record_terms: Vec<FlowTerm>,
}

impl PssAnalysisOptions {
    /// Configures a drive period with default shooting and transient limits.
    pub fn new(period: f64) -> Self {
        Self { period, tstab: 0.0, max_shoot_iter: 40, shoot_tolerance: 1.0e-6, time_step: None, max_time_step: None, max_steps: None, ttol: None, min_time_step: None, record_operating_point_variables: false, record_terms: Vec::new() }
    }

    /// Sets the pre-roll duration before shooting begins.
    pub fn with_tstab(mut self, tstab: f64) -> Self {
        self.tstab = tstab;
        self
    }

    /// The transient options of one integration of this run, from `start` to `stop`.
    fn transient(&self, start: f64, stop: f64, dt: f64) -> TransientAnalysisOptions {
        let mut options = TransientAnalysisOptions::new(stop, dt).with_start(start);
        if let Some(dt_max) = self.max_time_step {
            options = options.with_max_time_step(dt_max);
        }
        if let Some(budget) = self.max_steps {
            options = options.with_max_steps(budget);
        }
        if let Some(ttol) = self.ttol {
            options.ttol = ttol;
        }
        if let Some(floor) = self.min_time_step {
            options.min_time_step = floor;
        }
        options.record_operating_point_variables = self.record_operating_point_variables;
        options.record_terms = self.record_terms.clone();
        // the period is exact (§16.3): a shot ends at `T` and `2T` themselves
        options.exact_stop = Some(ExactStop::Nearest);
        options
    }
}

/// Shooting diagnostics: how many Newton iterations the orbit took, the
/// final periodicity residual `max_i |x_i(T) − x_i(0)|`, and the estimated
/// natural settling time.
#[derive(Debug, Clone, Copy)]
pub struct PssStats {
    /// Zero-based index of the converged shooting iteration.
    pub shoot_iterations: usize,
    /// Final maximum absolute periodicity residual.
    pub residual: f64,
    /// How long a plain transient would need for its free response to decay
    /// below `reltol` — `T·ln(reltol)/ln(ρ)` where `ρ` is the dominant
    /// monodromy eigenvalue magnitude (power iteration on the shooting
    /// Jacobian). `None` when no Jacobian was computed (the start state was
    /// already on the orbit) or when `ρ ≥ 1` (no decaying free response).
    pub estimated_settle_time: Option<f64>,
}

/// A converged periodic orbit (Debug elided: the trace is bulky): one period of transient samples
/// (`t ∈ [t0, t0+T]`) plus the shooting diagnostics.
pub struct PssResult {
    /// Transient samples over one period of the converged orbit.
    pub trace: TransientAnalysisResult,
    /// Shooting diagnostics for the orbit.
    pub stats: PssStats,
}

impl std::fmt::Debug for PssResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PssResult").field("stats", &self.stats).finish_non_exhaustive()
    }
}

// ── driver ───────────────────────────────────────────────────────────────

/// Finds a periodic steady state by shooting transient trajectories.
pub struct PssSolver<'a> {
    circuit: &'a mut CircuitInstance,
    options: PssAnalysisOptions,
    context: AnalysisContext,
    /// The host's sink: the operating point the shooting starts from and the period it finds are
    /// delivered, the warm-up and the shots of the iteration are not.
    host: HostHooks<'a>,
}

/// A state shooting ran a period from, and how far the period moved each unknown.
struct PeriodDrift {
    /// The unknowns at the start of the period.
    x: Vec<f64>,
    /// What the period added to each.
    drift: Vec<f64>,
}

impl<'a> PssSolver<'a> {
    /// Dominant eigenvalue magnitude of the monodromy `M = J + I` (the shooting
    /// Jacobian is `M − I`) by power iteration — the per-period decay factor of
    /// the slowest free-response mode.
    fn dominant_monodromy_magnitude(j: &[Vec<f64>]) -> Option<f64> {
        let n = j.len();
        if n == 0 {
            return None;
        }
        let mut v = vec![1.0_f64; n];
        let mut rho = 0.0;
        for _ in 0..60 {
            let mut w = vec![0.0_f64; n];
            for row in 0..n {
                let mut acc = if row < v.len() { v[row] } else { 0.0 }; // + I·v
                for col in 0..n {
                    acc += j[row][col] * v[col];
                }
                w[row] = acc;
            }
            let norm = w.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
            if norm == 0.0 {
                return Some(0.0);
            }
            for x in &mut w {
                *x /= norm;
            }
            rho = norm;
            v = w;
        }
        Some(rho)
    }

    /// Dense `A·x = b` by Gaussian elimination with partial pivoting; `None`
    /// on a (numerically) singular matrix. Shooting systems are circuit-sized,
    /// so dense is fine.
    fn solve_dense(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
        let n = b.len();
        let mut m: Vec<Vec<f64>> = a.to_vec();
        let mut x: Vec<f64> = b.to_vec();
        for col in 0..n {
            let pivot = (col..n).max_by(|&i, &j| {
                m[i][col].abs().total_cmp(&m[j][col].abs())
            })?;
            if m[pivot][col].abs() < 1.0e-300 {
                return None;
            }
            m.swap(col, pivot);
            x.swap(col, pivot);
            for row in (col + 1)..n {
                let f = m[row][col] / m[col][col];
                let (a, b) = m.split_at_mut(row);
                let src = &a[col][col..n];
                let dst = &mut b[0][col..n];
                for (t, s) in dst.iter_mut().zip(src.iter()) {
                    *t -= f * *s;
                }
                x[row] -= f * x[col];
            }
        }
        for col in (0..n).rev() {
            for row in 0..col {
                let f = m[row][col] / m[col][col];
                x[row] -= f * x[col];
            }
            x[col] /= m[col][col];
        }
        Some(x)
    }

    /// The part of the distance two values of a repeating orbit may lie apart that is proportional to them.
    const ORBIT_RELATIVE: f64 = 1.0e-3;

    /// The part of that distance that does not depend on them.
    const ORBIT_ABSOLUTE: f64 = 1.0e-9;

    /// Prepares shooting after validating the period and pre-roll duration.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: PssAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        if options.period <= 0.0 {
            return Err(AnalogError::simple(
                SolverDomain::Pss,
                format!("period must be positive (got {})", options.period),
            ));
        }
        if options.tstab < 0.0 {
            return Err(AnalogError::simple(
                SolverDomain::Pss,
                format!("tstab must be non-negative (got {})", options.tstab),
            ));
        }
        Ok(Self { circuit, options, context, host: Default::default() })
    }

    /// The analysis with its operating point and its period delivered to the host's sink of `host`.
    pub(crate) fn observed_by(mut self, host: HostHooks<'a>) -> Self {
        self.host = host;
        self
    }

    /// The index-ordered continuous unknowns (nodes + branch currents) of the circuit: the row of a node the host may
    /// hold is none of its signals, so naming one adds no shot.
    fn variables(&self) -> Vec<(usize, Arc<AnalogVariable>)> {
        let mut vars: Vec<(usize, Arc<AnalogVariable>)> = self
            .circuit
            .netlist()
            .all_references()
            .into_iter()
            .filter(|r| !self.circuit.abi.names.is_force(r))
            .filter_map(|r| {
                use piperine_analog_solver::math::linear::AsIndex;
                r.as_index().map(|i| (i, r.variable().clone()))
            })
            .collect();
        vars.sort_by_key(|(i, _)| *i);
        vars
    }

    /// Extracts continuous unknowns in the supplied order, using zero for absent values.
    fn step_to_vector(step: &TransientStep, vars: &[(usize, Arc<AnalogVariable>)]) -> Vec<f64> {
        vars.iter().map(|(_, v)| step.get(v.clone()).unwrap_or(0.0)).collect()
    }

    /// Builds a transient step from continuous unknowns and the supplied digital state.
    fn vector_to_step(
        x: &[f64],
        vars: &[(usize, Arc<AnalogVariable>)],
        time: f64,
        digital_from: &TransientStep,
    ) -> TransientStep {
        let mut values: HashMap<Arc<AnalogVariable>, f64> = HashMap::new();
        for ((_, var), &v) in vars.iter().zip(x) {
            values.insert(var.clone(), v);
        }
        let mut step = TransientStep::new(time, values);
        // A circuit of devices re-enters from the state the step carries.
        step.set_reentry(digital_from.reentry().cloned());
        step
    }

    /// Which tick the end of a period runs (§16.3): at least as many ticks after its start as the period has, rounded.
    /// The start can lie before its tick and the end past its own, and an edge a rounded period apart would then run at
    /// the one and not at the other.
    fn period_ticks(&self) -> crate::circuit::result::Result<ExactStop> {
        let resolution = self.circuit.abi.digital.plan().resolution;
        let ticks = resolution.tick_of(self.options.period).map_err(|_| {
            AnalogError::run(
                piperine_analog_solver::error::RunCode::E0502,
                SolverDomain::Pss,
                format!("the period {} is outside the range of the tick count", Seconds(self.options.period)),
            )
        })?;
        Ok(ExactStop::AtLeast(ticks.0))
    }

    /// One shot: integrate `[t0, t0+span]` from `state`, returning the arrival state alone. Shooting reads no other
    /// step, and a shot that runs away must not keep what it passes (its attempts stay bounded by the step budget).
    fn shoot(
        &mut self,
        state: &TransientStep,
        t0: f64,
        span: f64,
    ) -> crate::circuit::result::Result<crate::circuit::result::TransientAnalysisResult> {
        let ticks = self.period_ticks()?;
        self.arrive(state, t0, span, ticks)
    }

    /// A shot that ends at `exact_stop` and keeps its last step alone.
    fn arrive(
        &mut self,
        state: &TransientStep,
        t0: f64,
        span: f64,
        exact_stop: ExactStop,
    ) -> crate::circuit::result::Result<crate::circuit::result::TransientAnalysisResult> {
        self.shoot_to(state, t0, span, exact_stop, Keep::Last, Default::default())
    }

    /// `shoot`, with `exact_stop` the tick whose instant runs at its end, `keep` the steps of its result and `host`
    /// what the shot is observed by.
    fn shoot_to(
        &mut self,
        state: &TransientStep,
        t0: f64,
        span: f64,
        exact_stop: ExactStop,
        keep: Keep,
        host: HostHooks<'_>,
    ) -> crate::circuit::result::Result<crate::circuit::result::TransientAnalysisResult> {
        let dt = self.options.time_step.unwrap_or(self.options.period / 100.0);
        let mut opts = self.options.transient(t0, t0 + span, dt);
        opts.exact_stop = Some(exact_stop);
        if keep == Keep::Last {
            opts = opts.with_keep(keep).with_reentry(Reentry::LastStep);
        }
        let mut solver = TransientSolver::new(self.circuit, opts, self.context.clone())?;
        solver.host = host;
        solver.with_initial_state(state);
        solver.solve()
    }

    /// Finds a periodic orbit and returns its one-period trace and shooting diagnostics. Where none is found and a
    /// state only grows, the failure is told as that (`E0514`).
    pub fn solve(mut self) -> crate::circuit::result::Result<PssResult> {
        let vars = self.variables();
        // Starting state: DC operating point, optionally rolled to `tstab`.
        let start = self.starting_step()?;
        let mut last_shot = None;
        match (self.shoot_for_orbit(&start, &vars, &mut last_shot), last_shot) {
            (Err(error), Some(last_shot)) if !matches!(error, AnalogError::Cancelled { .. }) => {
                Err(self.growth(&start, &last_shot, &vars).ok().flatten().unwrap_or(error))
            }
            (Ok(found), Some(last_shot)) => match self.lost_in_rounding(&start, &last_shot, &vars)? {
                Some(refusal) => Err(refusal),
                None => Ok(found),
            },
            (found, _) => found,
        }
    }

    /// Shooting's Newton from `start`, leaving in `last_shot` the last state a period was run from.
    fn shoot_for_orbit(
        &mut self,
        start: &TransientStep,
        vars: &[(usize, Arc<AnalogVariable>)],
        last_shot: &mut Option<PeriodDrift>,
    ) -> crate::circuit::result::Result<PssResult> {
        let period = self.options.period;
        let t0 = self.options.tstab;
        let n = vars.len();

        let mut x0_step = start.clone();
        let mut x0 = Self::step_to_vector(&x0_step, vars);
        let mut jacobian: Option<Vec<Vec<f64>>> = None; // (M − I), row-major
        let mut last_dx: Vec<f64> = vec![0.0; n];
        let mut last_g: Vec<f64> = Vec::new();
        let mut residual = f64::INFINITY;

        for iter in 0..self.options.max_shoot_iter.max(1) {
            let arrival = self.shoot(&x0_step, t0, period)?;
            let x_t = Self::step_to_vector(arrival.final_step()?, vars);
            let g: Vec<f64> = x_t.iter().zip(&x0).map(|(a, b)| a - b).collect();
            *last_shot = Some(PeriodDrift { x: x0.clone(), drift: g.clone() });
            residual = g.iter().fold(0.0_f64, |m, v| m.max(v.abs()));

            if residual < self.options.shoot_tolerance && self.newton_step_is_settled(jacobian.as_ref(), &x0, &g, &last_g, &last_dx) {
                let arrival_step = arrival.final_step()?.clone();
                let (trace, estimated_settle_time) = self.verify_orbit(&x0_step, &arrival_step, &x_t, vars, jacobian.as_ref())?;
                return Ok(PssResult {
                    trace,
                    stats: PssStats { shoot_iterations: iter, residual, estimated_settle_time },
                });
            }

            // Jacobian: FD on the first iteration, Broyden updates after.
            let j = match jacobian.take() {
                None => self.finite_difference_jacobian(&x0, &x_t, &x0_step, vars)?,
                Some(m) => Self::update_jacobian(m, &g, &last_g, &last_dx),
            };

            let dx = Self::solve_update(&j, &g, iter, residual)?;
            Self::damp_update(&mut x0, &dx);
            x0_step = Self::vector_to_step(&x0, vars, t0, &x0_step);
            jacobian = Some(j);
            last_dx = dx;
            last_g = g;
        }

        Err(AnalogError::simple(
            SolverDomain::Pss,
            format!(
                "shooting did not converge in {} iterations (final residual {residual:.3e}, \
                 tol {:.1e}) — the circuit may not be periodic at T={}",
                self.options.max_shoot_iter, self.options.shoot_tolerance, Seconds(period)
            ),
        ))
    }

    /// Whether the Newton step still left at `x`, a state a period moves by `g` within the shooting tolerance, is within
    /// what an orbit may move. A small `g` alone does not say it: along a state with a slow leak a small `g` leaves a long
    /// step. The step is read from the Jacobian shooting has, and a state it never moved has none to read. Each unknown is
    /// held to its own size, or to the step the rounding of the values alone makes of it, which no more shooting takes
    /// away; that one is held to the size of the whole state.
    fn newton_step_is_settled(&self, jacobian: Option<&Vec<Vec<f64>>>, x: &[f64], g: &[f64], last_g: &[f64], last_dx: &[f64]) -> bool {
        let Some(jacobian) = jacobian else { return true };
        let jacobian = Self::update_jacobian(jacobian.clone(), g, last_g, last_dx);
        let rounding: Vec<f64> = x.iter().zip(g).map(|(x, g)| self.rounding(*x).copysign(*g)).collect();
        let (Some(left), Some(rounded)) = (Self::solve_dense(&jacobian, g), Self::solve_dense(&jacobian, &rounding)) else { return false };
        let allowed = |size: f64| self.options.shoot_tolerance + Self::ORBIT_RELATIVE * size;
        let largest = x.iter().fold(0.0_f64, |largest, x| largest.max(x.abs()));
        left.iter().zip(&rounded).zip(x).all(|((left, rounded), x)| left.abs() <= allowed(x.abs()).max(rounded.abs()) && rounded.abs() <= allowed(largest))
    }

    /// The refusal (`E0514`) of an orbit that is none: shooting carried a state so far that what a period adds to it, seen
    /// from `start`, is under the rounding of the way it was carried, so the period leaves it where it was. Each step of a
    /// period rounds it once. A state that starts large and stays there is not carried.
    fn lost_in_rounding(
        &mut self,
        start: &TransientStep,
        last_shot: &PeriodDrift,
        vars: &[(usize, Arc<AnalogVariable>)],
    ) -> crate::circuit::result::Result<Option<AnalogError>> {
        let (period, t0) = (self.options.period, self.options.tstab);
        let x0 = Self::step_to_vector(start, vars);
        let rounding: Vec<f64> = last_shot.x.iter().zip(&x0).map(|(value, from)| self.rounding(value - from)).collect();
        // a value whose rounding is within the tolerance is told by the residual
        if rounding.iter().all(|rounding| *rounding <= self.options.shoot_tolerance) {
            return Ok(None);
        }
        let first_end = self.shoot(start, t0, period)?;
        let drift: Vec<f64> = Self::step_to_vector(first_end.final_step()?, vars)
            .iter()
            .zip(&x0)
            .map(|(end, start)| end - start)
            .collect();
        let found = (0..vars.len()).find(|&at| drift[at].abs() > self.options.shoot_tolerance && rounding[at] >= drift[at].abs());
        let Some((at, (unknown, _))) = found.and_then(|at| Some((at, vars.get(at)?))) else { return Ok(None) };
        let name = self.circuit.abi.names.describe(*unknown).unwrap_or_else(|| format!("unknown {unknown}"));
        Ok(Some(AnalogError::run(
            piperine_analog_solver::error::RunCode::E0514,
            SolverDomain::Pss,
            format!(
                "`{name}` was carried from {:.3e} to {:.3e}, where the {:.3e} a period adds to it is lost in rounding: shooting has found no periodic steady state",
                x0[at], last_shot.x[at], drift[at]
            ),
        )))
    }

    /// The refusal (`E0514`) of a state that only grows, for a run that found no orbit. Such a state approaches no
    /// periodic value: the matrix `M − I` of shooting is singular along it and the residual is not in its range. It is
    /// one that the second period from `start` moves as the first, and that the last period shooting ran, from
    /// `last_shot`, still moved as much. It is judged only once shooting has failed, since a state with a leak however
    /// slow moves alike in two periods too, and is solved for.
    fn growth(
        &mut self,
        start: &TransientStep,
        last_shot: &PeriodDrift,
        vars: &[(usize, Arc<AnalogVariable>)],
    ) -> crate::circuit::result::Result<Option<AnalogError>> {
        let (period, t0) = (self.options.period, self.options.tstab);
        let first_end = self.shoot(start, t0, period)?;
        let arrival_step = first_end.final_step()?;
        let ticks = self.ticks_as_long_as(start, arrival_step);
        let second_end = self.arrive(arrival_step, t0 + period, period, ticks)?;
        let x0 = Self::step_to_vector(start, vars);
        let x_t = Self::step_to_vector(arrival_step, vars);
        let x_2t = Self::step_to_vector(second_end.final_step()?, vars);
        let found = (0..vars.len()).find(|&at| {
            let (first, second) = (x_t[at] - x0[at], x_2t[at] - x_t[at]);
            // carried so far that a period's change is under the rounding, the last period tells nothing against it
            first.abs() > self.options.shoot_tolerance
                && Self::moves_alike(first, second)
                && (Self::moves_alike(first, last_shot.drift[at]) || self.rounding(last_shot.x[at] - x0[at]) >= first.abs())
        });
        let Some((at, (unknown, _))) = found.and_then(|at| Some((at, vars.get(at)?))) else { return Ok(None) };
        let name = self.circuit.abi.names.describe(*unknown).unwrap_or_else(|| format!("unknown {unknown}"));
        let followed = last_shot.x[at];
        // the drift as it is judged, not to the digits a period's integration leaves in it
        let drift = x_t[at] - x0[at];
        let by: f64 = format!("{drift:.3e}").parse().unwrap_or(drift);
        Ok(Some(AnalogError::run(
            piperine_analog_solver::error::RunCode::E0514,
            SolverDomain::Pss,
            format!("`{name}` grows by {by} each period: it never repeats as far as shooting followed it, to {followed:.1e}, so no periodic steady state was found; a state such as a phase is wrapped with `idtmod`"),
        )))
    }

    /// What the steps of one period leave undecided in a value, each rounding it once.
    fn rounding(&self, value: f64) -> f64 {
        let period = self.options.period;
        let step = self.options.max_time_step.or(self.options.time_step).unwrap_or(period / 100.0);
        value.abs() * f64::EPSILON * (period / step).max(1.0)
    }

    /// Whether a period that moves a value by `next` moves it as the one that moved it by `drift` did.
    fn moves_alike(drift: f64, next: f64) -> bool {
        (next - drift).abs() <= Self::ORBIT_ABSOLUTE + Self::ORBIT_RELATIVE * drift.abs()
    }

    /// The end of a second period from `arrival_step`, which takes no more ticks than the first, from `x0_step`: `2T`
    /// can round to one tick more than twice the ticks of `T`, and an edge the first period ends on would then fall one
    /// tick before the end of the second (§16.3).
    fn ticks_as_long_as(&self, x0_step: &TransientStep, arrival_step: &TransientStep) -> ExactStop {
        let first = x0_step.reentry().zip(arrival_step.reentry()).map(|(start, end)| end.digital.now().0 - start.digital.now().0);
        first.map_or(ExactStop::Nearest, ExactStop::AtMost)
    }

    /// Refuses an orbit whose `delay` or `convolve` histories do not repeat: a shot solves for the unknowns, not for them,
    /// so the orbit of `trace` is the circuit's only if the history it starts with, moved by the period, is the one it ends
    /// with (`E0513`), and no change is left in it that the second period, ended at `second`, tells of. Judged on an orbit
    /// found, so that the error of a run that found none is the run's own.
    fn check_past_repeats(&self, trace: &crate::circuit::result::TransientAnalysisResult, second: &TransientStep) -> crate::circuit::result::Result<()> {
        let (start, end) = (trace.iter().next(), trace.final_step()?);
        let ends = end.reentry().zip(second.reentry());
        let Some(((first, start), (last, next))) = start.and_then(|first| Some((first, first.reentry()?))).zip(ends) else { return Ok(()) };
        let repeat = PeriodRepeat {
            start: first.time(),
            end: end.time(),
            second_end: second.time(),
            tick: self.circuit.abi.digital.plan().resolution.seconds_per_tick,
            unresolved: self.context.tolerances.reltol,
            slack: self.options.period * self.context.tolerances.reltol,
            relative: Self::ORBIT_RELATIVE,
            absolute: Self::ORBIT_ABSOLUTE,
        };
        match self.circuit.abi.analog.past_that_does_not_repeat([&start.assembly, &last.assembly, &next.assembly], &repeat) {
            Some(term) => Err(AnalogError::run(
                piperine_analog_solver::error::RunCode::E0513,
                SolverDomain::Pss,
                format!("{term} does not hold at the end of the period the past it holds at its start: a periodic steady state does not carry a history from one period to the next; a transient runs the circuit, and a longer `tstab` may reach a past that repeats"),
            )),
            None => Ok(()),
        }
    }

    /// Converged: a fixed point of the period map is only a steady state when the drive itself is T-periodic (a linear
    /// circuit under a non-periodic drive still has an affine fixed point), so the orbit must repeat and the digital state
    /// must close over the period. Returns the trace of the period and the settling time the monodromy of `jacobian`
    /// estimates.
    fn verify_orbit(
        &mut self,
        x0_step: &TransientStep,
        arrival_step: &TransientStep,
        x_t: &[f64],
        vars: &[(usize, Arc<AnalogVariable>)],
        jacobian: Option<&Vec<Vec<f64>>>,
    ) -> crate::circuit::result::Result<(crate::circuit::result::TransientAnalysisResult, Option<f64>)> {
        let (period, t0) = (self.options.period, self.options.tstab);
        let second = self.check_orbit_repeats(x0_step, arrival_step, x_t, vars)?;
        self.verify_digital_periodicity(x0_step, arrival_step, t0, period)?;
        // the period of the orbit found: the one shot the host observes
        let ticks = self.period_ticks()?;
        let mut trace = self.shoot_to(x0_step, t0, period, ticks, Keep::Every, self.host.clone())?;
        self.check_past_repeats(&trace, &second)?;
        trace.close_terms(&self.companion_currents());
        let estimated_settle_time = jacobian
            .and_then(|j| Self::dominant_monodromy_magnitude(j))
            .filter(|rho| *rho < 1.0 && *rho > 0.0)
            .map(|rho| period * (self.context.tolerances.reltol.ln() / rho.ln()).max(0.0));
        Ok((trace, estimated_settle_time))
    }

    /// The recorded terms whose flow is a companion current: a shot re-enters its start with no stage behind it, so it
    /// forms none there.
    fn companion_currents(&self) -> Vec<FlowTerm> {
        let analog = &self.circuit.abi.analog;
        self.options.record_terms.iter().filter(|asked| analog.is_companion_current(&asked.instance, &asked.term)).cloned().collect()
    }

    /// Solves `J·dx = −g` (dense Gaussian elimination, partial pivot); a singular Jacobian is the solver's error.
    fn solve_update(j: &[Vec<f64>], g: &[f64], iter: usize, residual: f64) -> crate::circuit::result::Result<Vec<f64>> {
        Self::solve_dense(j, &g.iter().map(|v| -v).collect::<Vec<_>>()).ok_or_else(|| {
            AnalogError::simple(
                SolverDomain::Pss,
                format!(
                    "shooting Jacobian is singular after {iter} iteration(s) \
                     (residual {residual:.3e})"
                ),
            )
        })
    }

    /// Damped update: an undamped Newton step through an exponential
    /// nonlinearity (diodes) can throw x₀ to hundreds of volts, and
    /// every subsequent shot becomes a stiff nightmare. Clamps each
    /// component to a physically-plausible move.
    fn damp_update(x0: &mut [f64], dx: &[f64]) {
        for i in 0..x0.len() {
            let cap = 10.0 * x0[i].abs().max(1.0);
            x0[i] += dx[i].clamp(-cap, cap);
        }
    }

    /// The state the shooting starts from: the DC operating point, rolled to `tstab` when that is positive.
    fn starting_step(&mut self) -> crate::circuit::result::Result<TransientStep> {
        let period = self.options.period;
        let t0 = self.options.tstab;
        let dt = self.options.time_step.unwrap_or(period / 100.0);
        // of this transient the host observes the operating point alone
        let at_start = self.host.sink.map(AtStartSink);
        let observed = HostHooks { sink: at_start.as_ref().map(|sink| sink as &dyn SinkCell), ..Default::default() };
        if t0 > 0.0 {
            let opts = self.options.transient(0.0, t0, dt).with_keep(Keep::Last).with_reentry(Reentry::LastStep);
            let mut solver =
                TransientSolver::new(self.circuit, opts, self.context.clone())?;
            solver.host = observed;
            Ok(solver.solve()?.final_step()?.clone())
        } else {
            // A zero-length "shot" is not defined; take the DC point via
            // a minimal transient record at t=0: integrate one dt and
            // keep the *initial* snapshot (index 0).
            let opts = self.options.transient(0.0, dt, dt);
            let mut solver =
                TransientSolver::new(self.circuit, opts, self.context.clone())?;
            solver.host = observed;
            let r = solver.solve()?;
            Ok(r.iter()
                .next()
                .ok_or_else(|| AnalogError::simple(SolverDomain::Pss, "the transient recorded no step at t=0"))?
                .clone())
        }
    }

    /// A fixed point of the period map is only a steady state when the drive itself is T-periodic: a linear circuit
    /// under a non-periodic drive still has an (affine) fixed point. Verifies the orbit *repeats*: one extra shot over
    /// the second period from `arrival_step` must land where the first did (`x_t`), within the integration-tolerance
    /// class (not shoot_tol — per-period LTE drift is larger than the Newton residual).
    ///
    fn check_orbit_repeats(
        &mut self,
        x0_step: &TransientStep,
        arrival_step: &TransientStep,
        x_t: &[f64],
        vars: &[(usize, Arc<AnalogVariable>)],
    ) -> crate::circuit::result::Result<TransientStep> {
        let (period, t0) = (self.options.period, self.options.tstab);
        let ticks = self.ticks_as_long_as(x0_step, arrival_step);
        let second = self.arrive(arrival_step, t0 + period, period, ticks)?;
        let x_2t = Self::step_to_vector(second.final_step()?, vars);
        for (i, (a, b)) in x_t.iter().zip(&x_2t).enumerate() {
            let tol = Self::ORBIT_ABSOLUTE + Self::ORBIT_RELATIVE * a.abs().max(b.abs());
            if (a - b).abs() > tol {
                return Err(AnalogError::simple(
                    SolverDomain::Pss,
                    format!(
                        "shooting found a fixed point, but the orbit does not repeat: \
                         |x(2T) − x(T)| = {:.3e} on {} — either the drive is not \
                         periodic at T={}, or a step of the integration misplaces \
                         one of its edges (a smaller maximum step may close the orbit)",
                        (a - b).abs(),
                        self.circuit.abi.names.described(vars[i].0, false).unwrap_or_else(|| format!("unknown #{}", vars[i].0)),
                        Seconds(period)
                    ),
                ));
            }
        }
        Ok(second.final_step()?.clone())
    }

    /// The shooting Jacobian `M − I` by finite differences: each unknown of `x0` perturbed in turn and shot over one
    /// period, against the arrival `x_t` of the unperturbed shot.
    fn finite_difference_jacobian(
        &mut self,
        x0: &[f64],
        x_t: &[f64],
        x0_step: &TransientStep,
        vars: &[(usize, Arc<AnalogVariable>)],
    ) -> crate::circuit::result::Result<Vec<Vec<f64>>> {
        let (period, t0, n) = (self.options.period, self.options.tstab, vars.len());
        let mut m = vec![vec![0.0_f64; n]; n];
        for col in 0..n {
            let eps = 1.0e-7 * x0[col].abs().max(1.0e-3);
            let mut xp = x0.to_vec();
            xp[col] += eps;
            let xp_step = Self::vector_to_step(&xp, vars, t0, x0_step);
            let arr = self.shoot(&xp_step, t0, period)?;
            let xtp = Self::step_to_vector(arr.final_step()?, vars);
            for row in 0..n {
                // d g_row / d x0_col = M − I (monodromy minus identity).
                m[row][col] = (xtp[row] - x_t[row]) / eps
                    - if row == col { 1.0 } else { 0.0 };
            }
        }
        Ok(m)
    }

    /// The Broyden update `J += ((Δg − J·Δx) Δxᵀ) / (Δxᵀ Δx)` of `m`, from the last step `last_dx` and the change of
    /// the residual `g` since `last_g`.
    fn update_jacobian(mut m: Vec<Vec<f64>>, g: &[f64], last_g: &[f64], last_dx: &[f64]) -> Vec<Vec<f64>> {
        let n = g.len();
        let dg: Vec<f64> = g.iter().zip(last_g).map(|(a, b)| a - b).collect();
        let dx = last_dx;
        let dxtdx: f64 = dx.iter().map(|v| v * v).sum();
        if dxtdx > 0.0 {
            let jdx: Vec<f64> = m
                .iter()
                .map(|row| row.iter().zip(dx).map(|(a, b)| a * b).sum::<f64>())
                .collect();
            for row in 0..n {
                let coef = (dg[row] - jdx[row]) / dxtdx;
                for col in 0..n {
                    m[row][col] += coef * dx[col];
                }
            }
        }
        m
    }

    /// After analog convergence: the digital state must also close over one
    /// period. When it closes only after `k ≤ 4` periods, say so (divider).
    fn verify_digital_periodicity(
        &mut self,
        start: &TransientStep,
        arrival: &TransientStep,
        t0: f64,
        period: f64,
    ) -> crate::circuit::result::Result<()> {
        let matches = |a: &TransientStep, b: &TransientStep| -> bool {
            // Every discrete net holds the same bytes.
            match (a.reentry(), b.reentry()) {
                (Some(x), Some(y)) => x.nets == y.nets,
                _ => true,
            }
        };
        if matches(start, arrival) {
            return self.check_events_close(start, arrival);
        }
        // Walk forward whole periods looking for the true digital period.
        let mut state = arrival.clone();
        for k in 2..=4_usize {
            let arr = self.shoot(&state, t0 + (k as f64 - 1.0) * period, period)?;
            let next = arr.final_step()?.clone();
            if matches(start, &next) {
                return Err(AnalogError::simple(
                    SolverDomain::Pss,
                    format!(
                        "digital state is not periodic at T — circuit period appears to be \
                         {k}·T (digital divider); re-run with period = {:.6e}",
                        k as f64 * period
                    ),
                ));
            }
            state = next;
        }
        Err(AnalogError::simple(
            SolverDomain::Pss,
            "digital state is not periodic at T (and does not close within 4·T)".to_string(),
        ))
    }
}



impl PssSolver<'_> {
    /// The commits pending at the start of a period must be those pending at its end, as far from each: a shot solves for
    /// no queue, so a commit of the warm-up that the period does not make again, or one the period leaves for the next that
    /// the warm-up had not made, is a past the shooting does not carry (§16.3 rule 4, `E0513`). The time left to each may
    /// differ by the relative tolerance of the period, as a crossing that made it is located.
    fn check_events_close(&self, start: &TransientStep, arrival: &TransientStep) -> crate::circuit::result::Result<()> {
        let Some((start, arrival)) = start.reentry().zip(arrival.reentry()) else { return Ok(()) };
        let period = arrival.digital.now().0 - start.digital.now().0;
        let slack = (period as f64 * self.context.tolerances.reltol).ceil() as i64;
        let (first, last) = (start.digital.pending(), arrival.digital.pending());
        let unmatched = |mine: &[(&Pending, i64)], other: &[(&Pending, i64)]| -> Option<(String, String)> {
            let mut free: Vec<bool> = vec![true; other.len()];
            mine.iter().find_map(|(commit, left)| {
                let found = other.iter().enumerate().position(|(at, (theirs, theirs_left))| free[at] && commit.repeats(theirs) && (left - theirs_left).abs() <= slack);
                match found {
                    Some(at) => {
                        free[at] = false;
                        None
                    }
                    None => Some(self.circuit.abi.digital.describe(commit)),
                }
            })
        };
        let named = unmatched(&first, &last).map(|found| (found, "start")).or_else(|| unmatched(&last, &first).map(|found| (found, "end")));
        match named {
            Some(((net, driver), side)) => Err(AnalogError::run(
                piperine_analog_solver::error::RunCode::E0513,
                SolverDomain::Pss,
                format!("a commit to `{net}` by {driver} is pending at the {side} of the period and not at the other: a periodic steady state does not carry the queue from one period to the next; a transient runs the circuit, and a longer `tstab` may reach the period's own events"),
            )),
            None => Ok(()),
        }
    }
}

impl std::fmt::Debug for PssSolver<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PssSolver").field("options", &self.options).finish_non_exhaustive()
    }
}
