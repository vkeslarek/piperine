//! AC small-signal sweep (`.ac`) — the sweep options, plus the driver that linearizes the circuit around
//! the DC operating point and solves the complex system at each frequency.
//!
//! There is no per-analysis `AcContext`: MD-03 is superseded (p6-cleanup-
//! architecture D2). The sweep tunables travel as
//! [`AcSweepAnalysisOptions`] arguments, and the shared
//! [`AnalysisContext`](crate::analyses::AnalysisContext) carries what every analysis shares.
use piperine_analog_solver::device::SolveEnvironment;
use piperine_analog_solver::netlist::AnalogReference;
use crate::analyses::AnalysisContext;
use crate::analyses::dc::DcSolver;
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::math::newton_raphson::{NewtonRaphsonSolver, NonLinearSystem};
use crate::prelude::DcAnalysisResult;
use crate::circuit::result::FlowTerm;
use crate::prelude::{AcAnalysisResult, AcAnalysisStep};

use num_complex::Complex;
use std::collections::HashMap;

// ── request/state ────────────────────────────────────────────────────────

/// Frequency range and spacing for an AC sweep.
#[derive(Clone, Debug)]
pub struct AcSweepAnalysisOptions {
    /// First frequency in hertz.
    pub start_frequency: f64,
    /// Last frequency in hertz when the sweep has more than one point.
    pub stop_frequency: f64,
    /// Number of requested frequency points.
    pub steps: usize,
    /// Whether points use logarithmic rather than linear spacing.
    pub logarithmic: bool,
}

impl AcSweepAnalysisOptions {
    /// Generates frequency points for the sweep.
    ///
    /// # Returns
    ///
    /// A vector of frequencies distributed between `start_frequency` and `stop_frequency`.
    /// If `logarithmic` is true, uses logarithmic spacing; otherwise uses linear spacing.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let options = AcSweepAnalysisOptions {
    ///     start_frequency: 1.0,
    ///     stop_frequency: 1000.0,
    ///     steps: 3,
    ///     logarithmic: true,
    /// };
    /// let freqs = options.generate_frequencies();
    /// // freqs ≈ [1.0, 31.62, 1000.0] (logarithmic spacing)
    /// ```
    pub fn generate_frequencies(&self) -> Vec<f64> {
        if self.steps <= 1 {
            return vec![self.start_frequency];
        }

        (0..self.steps)
            .map(|i| {
                let ratio = i as f64 / (self.steps - 1) as f64;
                if self.logarithmic {
                    // Logarithmic spacing: f = f_start * (f_stop / f_start)^ratio
                    self.start_frequency * (self.stop_frequency / self.start_frequency).powf(ratio)
                } else {
                    // Linear spacing: f = f_start + (f_stop - f_start) * ratio
                    self.start_frequency + (self.stop_frequency - self.start_frequency) * ratio
                }
            })
            .collect()
    }
}


// ── driver ───────────────────────────────────────────────────────────────

/// Linear system representation for AC small-signal analysis.
///
/// AC analysis computes the small-signal frequency response of a circuit around
/// its DC operating point. The system is linearized, so Newton-Raphson iteration
/// typically converges in a single step.
pub struct AcSystem<'a> {
    pub circuit: &'a mut CircuitInstance,
    pub context: AnalysisContext,
    pub dc_point: DcAnalysisResult,
    pub frequency: f64,
    /// The `TIME` the devices read: 0 around an operating point, the instant around a transient's last one (§16.2 rule 3).
    pub(crate) time: f64,
}

impl<'a> NonLinearSystem<AnalogReference, Complex<f64>> for AcSystem<'a> {
    /// Assembles the linearized AC system matrix for the current frequency from
    /// the device assembly: AC analysis is inherently linear (small-signal
    /// approximation around the DC bias), so no iterative update is needed.
    fn assemble(
        &mut self,
        _state: &CircularArrayBuffer2<Complex<f64>>,
    ) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, Complex<f64>>>> {
        self.assemble_device()
    }

    fn netlist(&self) -> &piperine_analog_solver::netlist::AnalogNetlist {
        self.circuit.netlist()
    }
}


impl AcSystem<'_> {
    /// The operating point as a vector by unknown index.
    pub(crate) fn operating_vector(circuit: &CircuitInstance, dc_point: &DcAnalysisResult) -> Vec<f64> {
        let mut op = vec![0.0; circuit.netlist().max_index().map_or(0, |i| i + 1)];
        for reference in circuit.netlist().all_references() {
            if let (Some(i), Some(v)) = (reference.index(), dc_point.values().get(reference.variable())) {
                op[i] = *v;
            }
        }
        op
    }


    /// The small-signal system of a circuit of devices at the operating point
    /// (ABI Annex D): the matrix and the stimulus right side of the
    /// assembly. No reaction runs and no pin changes during a sweep.
    fn assemble_device(&mut self) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, Complex<f64>>>> {
        let op = Self::operating_vector(self.circuit, &self.dc_point);
        let amb = self.ambient();
        let bound = &mut self.circuit.abi;
        let (mut matrix, rhs) = bound.analog.assemble_ac(&op, amb)?;
        matrix.extend(rhs);
        Ok(matrix)
    }

    /// The coordinates of a solve at the system's frequency (ABI §7.1).
    fn ambient(&self) -> SolveEnvironment {
        SolveEnvironment {
            time: self.time,
            frequency: self.frequency,
            is_static: false,
            equilibrium: false,
            gmin: self.context.tolerances.gmin,
            source_scale: 1.0,
        }
    }

    /// The phasor of each of `terms` at the system's frequency, where the unknowns have the phasors `solution`. A
    /// circuit asked for no term evaluates nothing.
    fn term_phasors(&mut self, terms: &[FlowTerm], solution: &[Complex<f64>]) -> crate::circuit::result::Result<HashMap<FlowTerm, Complex<f64>>> {
        if terms.is_empty() {
            return Ok(HashMap::new());
        }
        let operating_point = Self::operating_vector(self.circuit, &self.dc_point);
        let ambient = self.ambient();
        let analog = &mut self.circuit.abi.analog;
        terms
            .iter()
            .map(|asked| Ok((asked.clone(), analog.term_phasor(&operating_point, ambient, &asked.instance, &asked.term, solution)?)))
            .collect()
    }
}

/// AC analysis solver for computing small-signal frequency response.
///
/// This solver performs AC sweep analysis, computing the circuit's response at
/// multiple frequency points. It first calculates the DC operating point, then
/// linearizes the circuit and solves the complex-valued linear system at each frequency.
pub struct AcSolver<'a> {
    pub system: AcSystem<'a>,
    pub solver:
        NewtonRaphsonSolver<AnalogReference, Complex<f64>>,
    /// Convergence tunables (MD-04); AC is linear, so only `max_iter` matters.
    pub policy: piperine_analog_solver::tolerances::Policy,
    /// The flow terms each step of the sweep gives the phasor of.
    terms: Vec<FlowTerm>,
}

impl<'a> AcSolver<'a> {
    /// Creates a new AC solver and computes the DC operating point.
    ///
    /// # Process
    /// 1. Initialize solver configuration
    /// 2. Solve for DC operating point (required for linearization)
    /// 3. Set up complex-valued linear system
    /// 4. Initialize Newton-Raphson solver (converges in 1 iteration for linear systems)
    ///
    /// # Arguments
    /// * `circuit` - Circuit instance to analyze
    /// * `context` - Solver context with tolerances and limits
    ///
    /// # Returns
    /// Initialized AC solver ready for frequency sweep
    pub fn new(circuit: &'a mut CircuitInstance, context: AnalysisContext) -> crate::circuit::result::Result<Self> {
        Self::observed_by(circuit, context, Default::default())
    }

    /// As [`new`](Self::new), the operating point the sweep linearizes about delivered to the host's
    /// sink `host` (every equilibrium solve writes its trace records).
    /// The sweep itself evaluates nothing the host observes.
    pub(crate) fn observed_by(
        circuit: &'a mut CircuitInstance,
        context: AnalysisContext,
        host: crate::analyses::adapters::HostHooks<'a>,
    ) -> crate::circuit::result::Result<Self> {
        AnalysisContext::initialize_global();
        circuit.setup_all(&context)?;

        let mut dc_solver = DcSolver::under(circuit, context.clone(), piperine_abi::shape::specification::LinkageKind::AnalysisAc)?;
        dc_solver.host = host;
        let dc_point = dc_solver.solve()?;
        Self::at_point(circuit, context, dc_point, 0.0)
    }

    /// A sweep around `dc_point`, a point already solved at `time`, with no operating point of its own: that of the
    /// sweep's own solve, or the last instant of a transient (§16.4 rule 2). The devices read what the discrete side
    /// holds in the assembly. `circuit` is set up already.
    pub(crate) fn at_point(
        circuit: &'a mut CircuitInstance,
        context: AnalysisContext,
        dc_point: DcAnalysisResult,
        time: f64,
    ) -> crate::circuit::result::Result<Self> {
        let netlist = circuit.netlist();
        let size = netlist.max_index().map(|i| i + 1).unwrap_or(0);

        let mut system = AcSystem {
            circuit,
            context,
            dc_point,
            frequency: 0.0,
            time,
        };

        let solver = match NewtonRaphsonSolver::new(&mut system, size, 1) {
            Ok(solver) => solver,
            Err(error) => return Err(system.circuit.name_error(error)),
        };

        Ok(Self { system, solver, policy: piperine_analog_solver::tolerances::Policy::default(), terms: Vec::new() })
    }

    /// The flow terms whose phasor each step of the sweep gives (`AcAnalysisStep::term_phasor`), in place of those
    /// asked before. A term the circuit does not have fails the sweep naming it.
    pub fn with_terms(mut self, terms: Vec<FlowTerm>) -> Self {
        self.terms = terms;
        self
    }

    /// Performs AC frequency sweep analysis.
    ///
    /// Solves the linearized circuit at each frequency point specified in the options.
    /// The frequency points can be linearly or logarithmically spaced.
    ///
    /// # Process
    /// 1. Generate frequency points from options (linear or log spacing)
    /// 2. For each frequency:
    ///    - Update system frequency
    ///    - Solve linear system (single iteration, no Newton needed)
    ///    - Store complex voltages/currents
    /// 3. Return complete frequency response
    ///
    /// # Arguments
    /// * `options` - Sweep parameters (start/stop frequency, steps, spacing type)
    ///
    /// # Returns
    /// AC analysis result containing complex values at each frequency point: none when a `finish` ended the analysis at
    /// its operating point (§19 rule 5)
    pub fn solve_sweep(
        &mut self,
        options: AcSweepAnalysisOptions,
    ) -> crate::circuit::result::Result<AcAnalysisResult> {
        let frequencies = if self.system.dc_point.is_finished() { Vec::new() } else { options.generate_frequencies() };

        let mut data = Vec::new();

        for &f_hz in frequencies.iter() {
            self.system.context.refuse_cancelled(self.system.time)?;
            self.system.frequency = f_hz;

            let max_iter = self.policy.max_iter;
            let solution = self
                .solver
                .solve(&mut self.system, max_iter)
                .map_err(|error| self.system.circuit.name_error(error))?;

            let mut values = HashMap::new();
            for reference in self.system.circuit.netlist().all_references() {
                if let Some(idx) = reference.index() {
                    values.insert(reference.variable().clone(), solution[idx]);
                }
            }
            let phasors = self.system.term_phasors(&self.terms, &solution.to_vec())?;
            data.push(AcAnalysisStep::new(f_hz, values).with_term_phasors(phasors));
        }

        let result = AcAnalysisResult::new(data);
        Ok(result)
    }
}
