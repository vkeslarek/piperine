//! Transfer function (`.tf`) — the analysis options and the small-signal
//! driver at zero frequency: gain, input resistance, and output resistance
//! from unit excitations on the sweep's own system (§16.3) as its frequency
//! falls to 0.
//!
//! An integrator has an infinite gain there, and a loop around it a finite
//! one. Each number is the limit where there is one, and a run whose number
//! grows without bound is refused by name.
//!
//! There is no per-analysis `TfContext`: MD-03 is superseded
//! (p6-cleanup-architecture D2). The input source and output measurement
//! travel on [`TransferFunctionAnalysisOptions`], and the shared
//! [`AnalysisContext`](crate::analyses::AnalysisContext) carries what every analysis shares.
use ndarray::Array1;
use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::error::{AnalogError, RunCode, SolverDomain};
use piperine_analog_solver::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};
use piperine_analog_solver::netlist::{AnalogVariable, NodeIdentifier};

use crate::analyses::adapters::HostHooks;
use crate::analyses::small_signal::{LinearizedCircuit, TransferPath, ZeroFrequencySystem};
use crate::analyses::transfer_input::{ResolvedTransferInput, ResolvedTransferOutput, TransferInput};
use crate::analyses::AnalysisContext;
use crate::circuit::instance::CircuitInstance;
use crate::prelude::{TransferFunctionAnalysisResult, TransferType};

// ── request/state ────────────────────────────────────────────────────────

/// Transfer Function analysis options.
///
/// Specifies the input source and output variable for transfer function analysis.
/// Transfer function analysis calculates DC small-signal transfer characteristics:
/// - **Gain:** dOutput/dInput
/// - **Input Resistance:** Resistance seen by the input source
/// - **Output Resistance:** Thévenin/Norton equivalent resistance at output
#[derive(Clone, Debug)]
pub struct TransferFunctionAnalysisOptions {
    /// Output variable to measure.
    ///
    /// Can be:
    /// - `AnalogVariable::Node(n)` for voltage at node n (referenced to GND)
    /// - `AnalogVariable::Branch(b)` for current through branch b
    pub output: AnalogVariable,

    /// Reference node for differential voltage measurement.
    ///
    /// - `None`: Single-ended measurement V(output) with implicit GND reference
    /// - `Some(n)`: Differential measurement V(output, n) = V(output) - V(n)
    ///
    /// Only used when output is a Node. Ignored for Branch outputs.
    pub output_ref: Option<NodeIdentifier>,

    /// The input source: a voltage source by its branch, or a current source by its two nodes (SPICE `.tf` takes both).
    pub input: TransferInput,
}


// ── driver ───────────────────────────────────────────────────────────────

/// Transfer Function solver.
///
/// Computes the small-signal transfer characteristics at zero frequency:
/// - **Gain:** Small-signal transfer ratio dOutput/dInput
/// - **Input Resistance:** Resistance seen by the input source
/// - **Output Resistance:** Thévenin/Norton equivalent at output
///
/// The solver works by:
/// 1. Computing DC operating point
/// 2. Linearizing the circuit around the operating point
/// 3. Solving the linearized system with unit excitations
pub struct TransferFunctionSolver<'a> {
    circuit: &'a mut CircuitInstance,
    /// The circuit linearized at the operating point.
    small_signal: LinearizedCircuit,
    options: TransferFunctionAnalysisOptions,
    input: ResolvedTransferInput,
    output: ResolvedTransferOutput,
}

/// What an excitation gives at zero frequency: the terms of the solution in `s⁰, s⁻¹, …`, the first alone in a circuit that does
/// not integrate.
struct ZeroFrequencyResponse {
    terms: Vec<Array1<f64>>,
}

/// A quantity read from a response.
enum ZeroFrequencyValue {
    /// Its limit.
    Limit(f64),
    /// It grows without bound as the frequency falls to 0.
    Unbounded,
}

impl ZeroFrequencyResponse {
    /// How many roundings of its larger part the difference of two unknowns that grow alike may be and still be 0.
    const ROUNDINGS: f64 = 16.0;

    /// The quantity whose value in a solution is the sum of the unknowns of `rows`, `(unknown, factor)`.
    fn quantity(&self, rows: &[(usize, f64)]) -> ZeroFrequencyValue {
        let sum = |term: &Array1<f64>| rows.iter().map(|(unknown, factor)| factor * term[*unknown]).fold(0.0, |sum, part| sum + part);
        let largest = |term: &Array1<f64>| rows.iter().map(|(unknown, factor)| (factor * term[*unknown]).abs()).fold(0.0, f64::max);
        if self.terms[1..].iter().any(|term| sum(term).abs() > Self::ROUNDINGS * f64::EPSILON * largest(term)) {
            return ZeroFrequencyValue::Unbounded;
        }
        ZeroFrequencyValue::Limit(sum(&self.terms[0]))
    }

    /// The unknowns that grow without bound.
    fn unbounded_unknowns(&self) -> Vec<usize> {
        (0..self.terms[0].len()).filter(|&unknown| self.terms[1..].iter().any(|term| term[unknown] != 0.0)).collect()
    }
}

impl ZeroFrequencyValue {
    /// The resistance of 1 V across the quantity, a current: 0 for one that grows without bound. No current is an open circuit, 1e20
    /// as ngspice's `.tf` prints it (`tfanal.c`).
    fn resistance(&self) -> f64 {
        match *self {
            ZeroFrequencyValue::Unbounded => 0.0,
            ZeroFrequencyValue::Limit(current) if current.abs() < 1e-20 => 1e20,
            ZeroFrequencyValue::Limit(current) => 1.0 / current,
        }
    }
}

impl<'a> TransferFunctionSolver<'a> {
    /// Creates a new Transfer Function solver: solves the operating point and resolves the input and the output, each an error
    /// when the circuit does not have it.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: TransferFunctionAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Self::observed_by(circuit, options, context, Default::default())
    }

    /// As [`new`](Self::new), the operating point delivered to the host's sink of `host`, as an `ac` run delivers its own.
    pub(crate) fn observed_by(
        circuit: &'a mut CircuitInstance,
        options: TransferFunctionAnalysisOptions,
        context: AnalysisContext,
        host: HostHooks<'_>,
    ) -> crate::circuit::result::Result<Self> {
        // the models see `Ac` (§16.3)
        let small_signal = LinearizedCircuit::around_operating_point(circuit, &context, LinkageKind::AnalysisAc, Vec::new(), host)?;
        let input = options.input.resolve(circuit.netlist(), SolverDomain::Tf)?;
        let output = ResolvedTransferOutput::resolve(circuit.netlist(), &options.output, options.output_ref.as_ref(), SolverDomain::Tf)?;
        Ok(Self { circuit, small_signal, options, input, output })
    }

    /// Performs Transfer Function analysis.
    ///
    /// Calculates gain, input resistance, and output resistance by solving
    /// the linearized system with appropriate excitations. A gain or a
    /// resistance with no limit at zero frequency is refused (`E0503`),
    /// naming it and the unknowns that grow without bound.
    ///
    /// # Returns
    /// Complete transfer function analysis result with gain, R_in, R_out, and transfer type
    pub fn solve(&mut self) -> crate::circuit::result::Result<TransferFunctionAnalysisResult> {
        // each end is driven and measured, for the resistances
        let ends: Vec<(usize, f64)> = self.input.rows().into_iter().chain(self.output.rows()).collect();
        let system = self.small_signal.zero_frequency(self.circuit, SolverDomain::Tf, &TransferPath::new(&ends, &ends))?;
        let driven = self.response(&system, &self.input.rows())?;
        let gain = self.limit("gain", &driven, driven.quantity(&self.output.rows()))?;
        Ok(TransferFunctionAnalysisResult {
            gain,
            input_resistance: self.input_resistance(&driven)?,
            output_resistance: self.output_resistance(&system)?,
            tf_type: self.transfer_type(),
        })
    }

    /// Determines the type of transfer function based on input/output variables.
    fn transfer_type(&self) -> TransferType {
        match (self.input.is_voltage(), self.options.output.is_node()) {
            (true, true) => TransferType::VoltageGain,
            (true, false) => TransferType::Transconductance,
            (false, true) => TransferType::Transresistance,
            (false, false) => TransferType::CurrentGain,
        }
    }

    /// The resistance the input sees: 1 V over the current a voltage source gives, which leaves it by its negative end, or the
    /// voltage 1 A develops across a current source.
    fn input_resistance(&self, driven: &ZeroFrequencyResponse) -> crate::circuit::result::Result<f64> {
        if self.input.is_voltage() {
            return Ok(driven.quantity(&Self::negated(&self.input.rows())).resistance());
        }
        self.limit("input resistance", driven, driven.quantity(&self.input.rows()))
    }

    /// The resistance the output sees: the voltage 1 A drawn from an output node develops, its sign turned, or 1 V over the
    /// current it drives through an output branch.
    fn output_resistance(&self, system: &ZeroFrequencySystem) -> crate::circuit::result::Result<f64> {
        if !self.output.is_voltage() {
            return Ok(self.response(system, &self.output.rows())?.quantity(&self.output.rows()).resistance());
        }
        let drawn = Self::negated(&self.output.rows());
        let tested = self.response(system, &drawn)?;
        self.limit("output resistance", &tested, tested.quantity(&drawn))
    }

    /// `rows` with each factor's sign turned.
    fn negated(rows: &[(usize, f64)]) -> Vec<(usize, f64)> {
        rows.iter().map(|(row, factor)| (*row, -factor)).collect()
    }

    /// The response of `system` to the right side `drive`, its entries `(row, value)`. The right side of the operating point (a
    /// source's own value) is no part of it.
    fn response(&self, system: &ZeroFrequencySystem, drive: &[(usize, f64)]) -> crate::circuit::result::Result<ZeroFrequencyResponse> {
        let mut right_side = vec![0.0; self.small_signal.size()];
        for (row, value) in drive {
            right_side[*row] += value;
        }
        let terms = match system {
            ZeroFrequencySystem::Regular(stamps) => {
                let symbolic = FaerSymbolicMatrix::new(right_side.len(), stamps.clone())?;
                let mut linear = FaerSparseLinearSystem::new(right_side.len());
                linear.apply_stamps(stamps.clone());
                linear.right_hand_side_vector = right_side;
                vec![linear.solve_with_backend(&symbolic)?]
            }
            ZeroFrequencySystem::Limit(pencil) => {
                let terms = pencil.terms(&right_side).ok_or_else(|| {
                    AnalogError::run(RunCode::E0503, SolverDomain::Tf, "the small-signal system is singular at every frequency, so it has no transfer function")
                })?;
                terms.into_iter().map(Array1::from_vec).collect()
            }
        };
        Ok(ZeroFrequencyResponse { terms })
    }

    /// The limit `value` of the quantity `name` of `response`, or the refusal of one that has none.
    fn limit(&self, name: &str, response: &ZeroFrequencyResponse, value: ZeroFrequencyValue) -> crate::circuit::result::Result<f64> {
        match value {
            ZeroFrequencyValue::Limit(limit) => Ok(limit),
            ZeroFrequencyValue::Unbounded => {
                let message = format!(
                    "the {name} has no limit at zero frequency: it grows without bound as the frequency falls to 0, as an \
                     integrator's does (an `ac` run gives it at a frequency)"
                );
                let error = AnalogError::run(RunCode::E0503, SolverDomain::Tf, message).with_unknowns(response.unbounded_unknowns());
                Err(self.circuit.name_error(error))
            }
        }
    }
}
