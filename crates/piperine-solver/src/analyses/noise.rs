//! Noise (`.noise`) — the noise vocabulary (the sources' contributions) and options,
//! plus the adjoint-method driver integrating per-source contributions over
//! the frequency sweep. A device declares each source as a `NOISE` input of its
//! shape; the assembly reports its columns and PSDs.
//!
//! There is no per-analysis `NoiseContext`: MD-03 is superseded
//! (p6-cleanup-architecture D2). The sweep, output/reference nodes and input
//! source travel on [`NoiseAnalysisOptions`], and the shared
//! [`AnalysisContext`](crate::analyses::AnalysisContext) carries what every analysis shares.
use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::math::integration::Integrator;
use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, NodeIdentifier};
use crate::analyses::AnalysisContext;
use crate::analyses::ac::AcSweepAnalysisOptions;
use crate::analyses::small_signal::LinearizedCircuit;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::{FlowPart, FlowOrigin};
use piperine_analog_solver::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};
use piperine_analog_solver::math::linear::Stamp;
use crate::prelude::DcAnalysisResult;
use crate::prelude::NoiseAnalysisResult;

use ndarray::Array1;
use num_complex::Complex;
use std::collections::HashMap;

// ── request/state ────────────────────────────────────────────────────────

/// Frequency sweep and output selection for noise analysis.
#[derive(Clone, Debug)]
pub struct NoiseAnalysisOptions {
    /// Frequency points at which noise is evaluated.
    pub sweep_options: AcSweepAnalysisOptions,
    /// Positive output node when measuring a voltage.
    pub output_node: NodeIdentifier,
    /// Reference node when measuring a voltage.
    pub reference_node: NodeIdentifier,
    /// The path of the instance whose `STIM` inputs are the analysis input: with it the result
    /// carries the input-referred noise (`inoise`). An instance with no `STIM` input is refused
    /// when the solver is built.
    pub input_source_name: Option<String>,
    /// A flow output, the signed sum of its parts: when present it replaces the `output_node`/`reference_node` pair, and
    /// `onoise` reads in A/√Hz. A branch unknown puts the adjoint's unit at that unknown; a term's linearization is the
    /// adjoint's right side, and its direct partials against the noise inputs add to each source's transfer.
    pub output_flow: Option<Vec<FlowPart>>,
}

/// The output of a noise run, resolved against the circuit.
enum OutputTarget {
    /// `v(out) − v(reference)`: a unit at `out`, its negative at `reference`.
    Potential { out: AnalogReference, reference: AnalogReference },
    /// The signed sum of the currents of branches.
    Flow(Vec<FlowTarget>),
}

/// One signed part of a flow output, resolved against the circuit.
struct FlowTarget {
    /// Whether it is taken off the sum.
    negated: bool,
    /// Where the current is.
    source: FlowReference,
}

/// Where the current of one part of a flow output is.
enum FlowReference {
    /// The current of a branch unknown.
    Branch(AnalogReference),
    /// The sum of the values of terms the instance has.
    Terms { instance: String, terms: Vec<String> },
}

/// The output as a linear functional of the small-signal solution at one frequency: it reads
/// `Σ_j u_j·x_j + Σ_k h_k·n_k` over the unknowns `x` and the noise inputs `n` of its instance.
struct OutputFunctional {
    /// The coefficient of each unknown: the adjoint system's right side.
    unknowns: Vec<(AnalogReference, Complex<f64>)>,
    /// The noise inputs the output reads directly, each by its instance and position, with its coefficient (empty unless a
    /// part of the output is a term).
    direct: Vec<(String, usize, Complex<f64>)>,
}


// ── driver ───────────────────────────────────────────────────────────────

/// Noise analysis solver for computing circuit noise floor.
///
/// This solver uses the adjoint method to efficiently compute the noise contribution
/// from all noise sources (thermal, shot, flicker) to the output. It performs:
/// 1. DC operating point calculation
/// 2. Circuit linearization at each frequency
/// 3. Adjoint system solution to find noise transfer
/// 4. Integration of noise power spectral density
///
/// The adjoint method solves the transposed system once per frequency, which is
/// more efficient than solving for each noise source individually.
pub struct NoiseSolver<'a> {
    pub circuit: &'a mut CircuitInstance,
    /// The configuration of the run.
    context: AnalysisContext,
    /// The circuit linearized at the point the noise is taken around.
    small_signal: LinearizedCircuit,
    pub symbolic_matrix: FaerSymbolicMatrix,
    pub options: NoiseAnalysisOptions,
    output: OutputTarget,
}

/// One point of a noise sweep, as it is solved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoisePoint {
    /// Its frequency, hertz.
    pub frequency: f64,
    /// The output noise power density there.
    pub output_squared: f64,
    /// With an input: the output density referred to it.
    pub input_squared: Option<f64>,
}

impl<'a> NoiseSolver<'a> {
    /// Creates a new noise solver and computes DC operating point.
    ///
    /// # Process
    /// 1. Initialize solver configuration
    /// 2. Solve for DC operating point (required for small-signal parameters)
    /// 3. Resolve output and reference node references
    /// 4. Build symbolic matrix structure (sparsity pattern) for efficiency
    ///
    /// # Arguments
    /// * `circuit` - Circuit instance to analyze
    /// * `options` - Noise analysis parameters (frequency sweep, output nodes)
    /// * `context` - Solver context with tolerances and temperature
    ///
    /// # Returns
    /// Initialized noise solver ready for analysis
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: NoiseAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Self::observed_by(circuit, options, context, Default::default())
    }

    /// As [`new`](Self::new), the operating point the noise is taken about delivered to the host's
    /// sink `host` (every equilibrium solve writes its trace records).
    pub(crate) fn observed_by(
        circuit: &'a mut CircuitInstance,
        options: NoiseAnalysisOptions,
        context: AnalysisContext,
        host: crate::analyses::adapters::HostHooks<'a>,
    ) -> crate::circuit::result::Result<Self> {
        let small_signal = LinearizedCircuit::around_operating_point(circuit, &context, LinkageKind::AnalysisNoise, Vec::new(), host)?;
        Self::linearized(circuit, options, context, small_signal)
    }

    /// The noise around `solution`, a point already solved at `time`, with no operating point of its own: that of the
    /// run's own solve, or the last instant of a transient (§16.4 rule 2). `circuit` is set up already.
    pub(crate) fn at_point(
        circuit: &'a mut CircuitInstance,
        options: NoiseAnalysisOptions,
        context: AnalysisContext,
        solution: DcAnalysisResult,
        time: f64,
    ) -> crate::circuit::result::Result<Self> {
        let small_signal = LinearizedCircuit::at(circuit, &context, &solution, time);
        Self::linearized(circuit, options, context, small_signal)
    }

    /// The noise of `small_signal`, `circuit` linearized at a solved point.
    fn linearized(
        circuit: &'a mut CircuitInstance,
        options: NoiseAnalysisOptions,
        context: AnalysisContext,
        small_signal: LinearizedCircuit,
    ) -> crate::circuit::result::Result<Self> {
        let output = Self::resolve_output(circuit, &options)?;
        if let Some(path) = &options.input_source_name {
            Self::require_stimulus(circuit, &small_signal, path, &options)?;
        }
        circuit.abi.analog.want_noise_partials(true);
        let symbolic = small_signal.system(circuit, 1.0);
        circuit.abi.analog.want_noise_partials(false);
        let (symbolic_stamps, _) = symbolic?;
        let symbolic_matrix = FaerSymbolicMatrix::new(small_signal.size(), symbolic_stamps)?;

        Ok(Self {
            circuit,
            context,
            small_signal,
            symbolic_matrix,
            options,
            output,
        })
    }

    /// Performs noise analysis across the frequency sweep.
    ///
    /// # Algorithm
    /// For each frequency:
    /// 1. Linearize circuit at current frequency
    /// 2. Solve adjoint system (transposed matrix) to find noise transfer
    /// 3. For each noise source:
    ///    - Get noise power spectral density (PSD)
    ///    - Calculate transfer from source to output: |H(f)|²
    ///    - Accumulate: total_PSD += |H(f)|² × source_PSD
    /// 4. Integrate total PSD over frequency to get RMS noise voltage
    ///
    /// # Returns
    /// Noise analysis result containing:
    /// - Frequency points
    /// - Output noise PSD at each frequency (V²/Hz)
    /// - Integrated RMS noise voltage (V)
    pub fn solve(&mut self) -> crate::circuit::result::Result<NoiseAnalysisResult> {
        self.solve_observed(&mut |_, _| {})
    }

    /// [`solve`](Self::solve), `observer` told each point of the sweep as soon as it is solved, with the circuit. A sweep
    /// that ends at a point (cancelled or failed) has told every point before it.
    pub fn solve_observed(&mut self, observer: &mut dyn FnMut(NoisePoint, &CircuitInstance)) -> crate::circuit::result::Result<NoiseAnalysisResult> {
        // the partials against noise responses carry what the sources inject: the sweep asks them, and it alone
        self.circuit.abi.analog.want_noise_partials(true);
        let result = self.sweep(observer);
        self.circuit.abi.analog.want_noise_partials(false);
        result
    }

    /// [`solve`](Self::solve) with the devices giving the partials against noise responses.
    fn sweep(&mut self, observer: &mut dyn FnMut(NoisePoint, &CircuitInstance)) -> crate::circuit::result::Result<NoiseAnalysisResult> {
        // a `finish` at the operating point ends the analysis there: no sweep is performed (§19 rule 5)
        let frequencies = if self.small_signal.is_finished() { Vec::new() } else { self.options.sweep_options.generate_frequencies() };
        let referred = self.options.input_source_name.is_some();
        let mut out_noise_sq = Vec::with_capacity(frequencies.len());
        let mut psd_map: HashMap<(String, String), Vec<f64>> = HashMap::new();
        // |H_in|² at each frequency, with an input: the power gain from it to the output.
        let mut input_gain_squared = Vec::with_capacity(frequencies.len());

        for (i, &f) in frequencies.iter().enumerate() {
            self.context.refuse_cancelled(self.small_signal.time())?;
            let (stamps, _) = self.small_signal.system(self.circuit, f)?;
            let functional = self.output_functional(f)?;
            let adjoint_sol = self.solve_adjoint_system(stamps, &functional)?;

            // Output density `Σ |H·b|²·PSD` over the assembly's noise columns.
            let mut step_density = 0.0;
            let columns = self.device_columns(f, &adjoint_sol, &functional)?;
            for (element, source, val) in columns {
                step_density += val;
                Self::record(&mut psd_map, (element, source), val, i, frequencies.len());
            }
            out_noise_sq.push(step_density);
            let mut input_squared = None;
            if referred {
                let gain = self.input_gain_squared(f, &adjoint_sol)?;
                input_gain_squared.push(gain);
                input_squared = Some(step_density / gain);
            }
            observer(NoisePoint { frequency: f, output_squared: step_density, input_squared }, self.circuit);
            for series in psd_map.values_mut() {
                if series.len() == i {
                    series.push(0.0);
                }
            }
        }

        let integrated_noise = self.integrate_noise(&frequencies, &out_noise_sq);

        let (contributions, output_power, input_power) = Self::contributions(&frequencies, psd_map, &input_gain_squared);

        Ok(NoiseAnalysisResult {
            frequencies,
            integrated_noise,
            output_total: output_power.sqrt(),
            input_noise_squared: referred
                .then(|| out_noise_sq.iter().zip(&input_gain_squared).map(|(n, gain)| n / gain).collect()),
            input_total: referred.then(|| input_power.sqrt()),
            out_noise_squared: out_noise_sq,
            contributions,
        })
    }

    /// The contribution of each noise source (its band-integrated power and its density), and the band powers of the
    /// output and, with an input (`input_gain_squared` not empty), of the input-referred noise.
    fn contributions(
        frequencies: &[f64],
        psd_map: HashMap<(String, String), Vec<f64>>,
        input_gain_squared: &[f64],
    ) -> (Vec<crate::circuit::result::NoiseContribution>, f64, f64) {
        let mut contributions = Vec::new();
        let (mut output_power, mut input_power) = (0.0, 0.0);
        for ((element, source), psd) in psd_map {
            output_power += Integrator::power_law(frequencies, &psd);
            if !input_gain_squared.is_empty() {
                let referred: Vec<f64> = psd.iter().zip(input_gain_squared).map(|(n, gain)| n / gain).collect();
                input_power += Integrator::power_law(frequencies, &referred);
            }
            let mut integrated_sq = 0.0;
            if frequencies.len() > 1 {
                for i in 0..frequencies.len() - 1 {
                    let df = frequencies[i + 1] - frequencies[i];
                    integrated_sq += 0.5 * df * (psd[i] + psd[i + 1]);
                }
            }
            contributions.push(crate::circuit::result::NoiseContribution {
                element,
                source,
                integrated_squared: integrated_sq,
                psd,
            });
        }
        (contributions, output_power, input_power)
    }

    /// Adds `val` to the PSD series of `key` at frequency index `i`: a second input of the same
    /// key at one frequency (two inputs sharing a name) sums into that value, so a series holds
    /// one value per frequency and stays aligned with the sweep (design D7, H2).
    fn record(
        psd_map: &mut HashMap<(String, String), Vec<f64>>,
        key: (String, String),
        val: f64,
        i: usize,
        count: usize,
    ) {
        let series = psd_map.entry(key).or_insert_with(|| Vec::with_capacity(count));
        while series.len() < i {
            series.push(0.0);
        }
        match series.get_mut(i) {
            Some(already) => *already += val,
            None => series.push(val),
        }
    }

    /// The noise columns of a circuit of devices at `f_hz`, each with its
    /// contribution `|T|²·PSD` to the output: `(instance, input, value)`, where the
    /// transfer is `T = h − z·b` for the adjoint solution `z` and the injection `b` of the
    /// column (a noise injection enters the system as `A·x = −b·n`, design D10), and `h` is the
    /// output's direct coefficient on that input (nonzero only for a term output).
    fn device_columns(
        &mut self,
        f_hz: f64,
        adjoint: &Array1<Complex<f64>>,
        functional: &OutputFunctional,
    ) -> crate::circuit::result::Result<Vec<(String, String, f64)>> {
        let (op, amb) = self.small_signal.evaluated_at(f_hz);
        let bound = &mut self.circuit.abi;
        let mut out = Vec::new();
        for column in bound.analog.noise_sources(op, amb)? {
            let through_circuit = column.rows.iter().fold(Complex::new(0.0, 0.0), |sum, (r, b)| {
                sum + r.index().map_or(Complex::new(0.0, 0.0), |i| adjoint[i]) * *b
            });
            let read = functional.direct.iter().filter(|(instance, input, _)| *instance == column.instance && *input == column.input);
            let direct = read.fold(Complex::new(0.0, 0.0), |sum, (_, _, h)| sum + *h);
            let transfer = direct - through_circuit;
            let (element, source) = column.name.rsplit_once('.').unwrap_or(("", column.name.as_str()));
            out.push((element.to_string(), source.to_string(), transfer.norm_sqr() * column.psd));
        }
        Ok(out)
    }

    /// Refuses an input instance that has no `STIM` input, naming it (a noise run's input must
    /// stimulate something: its transfer to the output is what `inoise` divides by).
    fn require_stimulus(
        circuit: &mut CircuitInstance,
        small_signal: &LinearizedCircuit,
        path: &str,
        options: &NoiseAnalysisOptions,
    ) -> crate::circuit::result::Result<()> {
        let (operating_point, ambient) = small_signal.evaluated_at(options.sweep_options.start_frequency);
        let bound = &mut circuit.abi;
        if bound.analog.stimulus_columns(operating_point, ambient, path)?.is_empty() {
            return Err(piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Noise,
                format!("input `{path}` has no small-signal stimulus (`ac_stim`): there is no transfer to refer the noise to"),
            ));
        }
        Ok(())
    }

    /// `|H_in|²` at `frequency`: the power gain from the input instance to the output, with the
    /// adjoint solution `z` of the output. Each `STIM` input `s` of the instance excites at unit
    /// magnitude and its own phase `φ_s` (design D11), so `H_in = Σ_s (z·g_s)·e^{jφ_s}`. An
    /// input with no transfer to the output has no input-referred noise: it fails naming the
    /// input and the frequency.
    fn input_gain_squared(&mut self, frequency: f64, adjoint: &Array1<Complex<f64>>) -> crate::circuit::result::Result<f64> {
        let path = self.options.input_source_name.clone().expect("an input instance");
        let (operating_point, ambient) = self.small_signal.evaluated_at(frequency);
        let bound = &mut self.circuit.abi;
        let mut transfer = Complex::new(0.0, 0.0);
        for column in bound.analog.stimulus_columns(operating_point, ambient, &path)? {
            let from_column = column.rows.iter().fold(Complex::new(0.0, 0.0), |sum, (r, g)| {
                sum + r.index().map_or(Complex::new(0.0, 0.0), |i| adjoint[i]) * *g
            });
            transfer += from_column * Complex::from_polar(1.0, column.phase);
        }
        let gain_sq = transfer.norm_sqr();
        if gain_sq == 0.0 {
            return Err(piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Noise,
                format!("input `{path}` has no transfer to the output at {frequency:e} Hz"),
            ));
        }
        Ok(gain_sq)
    }

    /// Solves the adjoint system to find noise transfer functions.
    ///
    /// The adjoint method transposes the system matrix and solves with a unit
    /// excitation at the output nodes. This gives the transfer function from
    /// every node to the output in a single solve, which is much more efficient
    /// than solving for each noise source individually.
    ///
    /// # Algorithm
    /// 1. Build transposed system: swap row/col indices of all stamps
    /// 2. Apply the output functional as the right side: I_out = +1, I_ref = -1 for a node
    ///    pair, a unit at a branch's flow unknown, the term's partials for a term output
    /// 3. Solve: [Y^T] × Z = I_unit
    /// 4. Result Z contains transfer impedances to output
    ///
    /// # Arguments
    /// * `stamps` - Linearized AC stamps at current frequency
    ///
    /// # Returns
    /// Adjoint solution vector (transfer impedances)
    fn solve_adjoint_system(
        &self,
        stamps: Vec<Stamp<AnalogReference, Complex<f64>>>,
        functional: &OutputFunctional,
    ) -> crate::circuit::result::Result<Array1<Complex<f64>>> {
        let mut system = FaerSparseLinearSystem::new(self.symbolic_matrix.size());

        for stamp in stamps {
            if let Stamp::Matrix(r, c, val) = stamp {
                system.apply_stamps(vec![Stamp::Matrix(c, r, val)]);
            }
        }

        system.apply_stamps(functional.unknowns.iter().map(|(r, u)| Stamp::RightHandSide(r.clone(), *u)).collect());

        system.solve_with_backend(&self.symbolic_matrix)
    }

    /// Resolves the options' output against the circuit: a flow output when `output_flow` is
    /// given (a branch must be in the netlist, a term must be in its instance: both are refused
    /// by name), else the `output_node`/`reference_node` pair.
    fn resolve_output(
        circuit: &mut CircuitInstance,
        options: &NoiseAnalysisOptions,
    ) -> crate::circuit::result::Result<OutputTarget> {
        let refuse = |detail: String| {
            piperine_analog_solver::error::AnalogError::simple(piperine_analog_solver::error::SolverDomain::Noise, detail)
        };
        match &options.output_flow {
            None => {
                let (out, reference) = Self::resolve_nodes(circuit, options)?;
                Ok(OutputTarget::Potential { out, reference })
            }
            Some(parts) => {
                let found = parts.iter().map(|part| Self::resolve_part(circuit, part)).collect::<crate::circuit::result::Result<Vec<_>>>()?;
                let held: Vec<FlowTarget> = found.into_iter().flatten().collect();
                if held.is_empty() {
                    return Err(refuse(format!("the output flow has no term and no branch unknown: {parts:?}")));
                }
                Ok(OutputTarget::Flow(held))
            }
        }
    }

    /// One part of a flow output against the circuit; `None` for terms the instance has none of.
    fn resolve_part(circuit: &CircuitInstance, part: &FlowPart) -> crate::circuit::result::Result<Option<FlowTarget>> {
        let source = match &part.source {
            FlowOrigin::Unknown(branch) => {
                let found = circuit.netlist().reference_for(&AnalogVariable::Branch(branch.clone()));
                let refuse = || piperine_analog_solver::error::AnalogError::simple(piperine_analog_solver::error::SolverDomain::Noise, format!("output branch `{}` not found", branch.component));
                FlowReference::Branch(found.ok_or_else(refuse)?.clone())
            }
            FlowOrigin::Terms { instance, terms } => {
                let held: Vec<String> = terms.iter().filter(|term| circuit.abi.analog.term_index(instance, term).is_ok()).cloned().collect();
                if held.is_empty() {
                    return Ok(None);
                }
                FlowReference::Terms { instance: instance.clone(), terms: held }
            }
        };
        Ok(Some(FlowTarget { negated: part.negated, source }))
    }

    /// The output as a functional of the solution at `frequency`.
    fn output_functional(&mut self, frequency: f64) -> crate::circuit::result::Result<OutputFunctional> {
        let parts = match &self.output {
            OutputTarget::Potential { out, reference } => {
                let unknowns = vec![(out.clone(), Complex::new(1.0, 0.0)), (reference.clone(), Complex::new(-1.0, 0.0))];
                return Ok(OutputFunctional { unknowns, direct: Vec::new() });
            }
            OutputTarget::Flow(parts) => parts,
        };
        let (operating_point, ambient) = self.small_signal.evaluated_at(frequency);
        let bound = &mut self.circuit.abi;
        let mut functional = OutputFunctional { unknowns: Vec::new(), direct: Vec::new() };
        for part in parts {
            let sign = |coefficient: Complex<f64>| if part.negated { -coefficient } else { coefficient };
            match &part.source {
                FlowReference::Branch(branch) => functional.unknowns.push((branch.clone(), sign(Complex::new(1.0, 0.0)))),
                FlowReference::Terms { instance, terms } => {
                    for term in terms {
                        let linearization = bound.analog.term_linearization(operating_point, ambient, instance, term)?;
                        functional.unknowns.extend(linearization.unknowns.into_iter().map(|(unknown, c)| (unknown, sign(c))));
                        functional.direct.extend(linearization.noise.into_iter().map(|(input, c)| (instance.clone(), input, sign(c))));
                    }
                }
            }
        }
        Ok(functional)
    }

    /// Resolves output and reference node identifiers to circuit references.
    ///
    /// # Arguments
    /// * `circuit` - Circuit instance
    /// * `opt` - Noise analysis options containing node identifiers
    ///
    /// # Returns
    /// Tuple of (output_reference, reference_reference)
    ///
    /// # Errors
    /// Returns error if either node is not found in the netlist
    fn resolve_nodes(
        circuit: &CircuitInstance,
        opt: &NoiseAnalysisOptions,
    ) -> crate::circuit::result::Result<(AnalogReference, AnalogReference)> {
        let net = circuit.netlist();
        let out = net
            .reference_for(&AnalogVariable::Node(opt.output_node.clone()))
            .ok_or_else(|| {
                piperine_analog_solver::error::AnalogError::simple(piperine_analog_solver::error::SolverDomain::Noise, "Output node not found")
            })?;
        let ref_ = net
            .reference_for(&AnalogVariable::Node(opt.reference_node.clone()))
            .ok_or_else(|| {
                piperine_analog_solver::error::AnalogError::simple(piperine_analog_solver::error::SolverDomain::Noise, "Reference node not found")
            })?;
        Ok((out.clone(), ref_.clone()))
    }

    /// Integrates noise power spectral density to get RMS noise voltage.
    ///
    /// This is the trapezoid over the grid; the band total ngspice reports is
    /// [`NoiseAnalysisResult::output_total`], by the power-law rule.
    ///
    /// Trapezoidal integration through the shared [`Integrator`]:
    ///   P_total = ∫ PSD(f) df
    ///   V_rms = √P_total
    ///
    /// # Arguments
    /// * `freqs` - Frequency points (Hz)
    /// * `psd` - Noise power spectral density at each frequency (V²/Hz)
    ///
    /// # Returns
    /// Integrated RMS noise voltage (V)
    fn integrate_noise(&self, freqs: &[f64], psd: &[f64]) -> f64 {
        Integrator::trapezoid(freqs, psd).sqrt()
    }
}
