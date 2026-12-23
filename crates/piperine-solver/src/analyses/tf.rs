//! Transfer function (`.tf`) — the analysis options and the DC small-signal
//! driver: gain, input resistance, and output resistance from unit
//! excitations on the system linearized at the operating point.
//!
//! There is no per-analysis `TfContext`: MD-03 is superseded
//! (p6-cleanup-architecture D2). The input source and output measurement
//! travel on [`TransferFunctionAnalysisOptions`], and the shared
//! [`AnalysisContext`](crate::analyses::AnalysisContext) carries what every analysis shares.
use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, NodeIdentifier};
use crate::analyses::transfer_input::{ResolvedTransferInput, TransferInput};
use crate::analyses::AnalysisContext;
use crate::analyses::adapters::HostHooks;
use crate::analyses::dc::DcSolver;
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::math::faer::FaerSymbolicMatrix;
use crate::prelude::DcAnalysisResult;
use crate::prelude::{TransferFunctionAnalysisResult, TransferType};

use ndarray::Array1;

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
/// Computes DC small-signal transfer characteristics:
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
    context: AnalysisContext,
    dc_point: DcAnalysisResult,
    options: TransferFunctionAnalysisOptions,
    symbolic_matrix: FaerSymbolicMatrix,

    // Cached references for efficiency
    input: ResolvedTransferInput,
    output_ref: AnalogReference,
    output_ref_node: Option<AnalogReference>,
}

impl<'a> TransferFunctionSolver<'a> {
    /// Creates a new Transfer Function solver.
    ///
    /// # Process
    /// 1. Initializes solver configuration
    /// 2. Solves DC operating point (required for linearization)
    /// 3. Builds symbolic matrix structure (sparsity pattern)
    /// 4. Validates and resolves input source reference
    /// 5. Validates and resolves output reference(s)
    ///
    /// # Arguments
    /// * `circuit` - Circuit instance to analyze
    /// * `options` - Transfer function analysis parameters (input source, output variable)
    /// * `context` - Solver context with tolerances and settings
    ///
    /// # Returns
    /// Initialized transfer function solver ready for analysis
    ///
    /// # Errors
    /// - If input source branch is not found in circuit
    /// - If output node/branch is not found in circuit
    /// - If DC operating point fails to converge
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
        AnalysisContext::initialize_global();
        circuit.setup_all(&context)?;

        // Solve the operating point; the models see `Ac` (§16.3)
        let mut operating_point = DcSolver::under(circuit, context.clone(), LinkageKind::AnalysisAc)?;
        operating_point.host = host;
        let dc_point = operating_point.solve()?;

        // Resolve the input: a voltage source's branch row, or a current source's two node rows
        let input = options.input.resolve(circuit.netlist(), piperine_analog_solver::error::SolverDomain::Tf)?;

        // Resolve output reference
        let output_ref = circuit
            .netlist()
            .reference_for(&options.output)
            .ok_or_else(|| {
                piperine_analog_solver::error::AnalogError::simple(
                    piperine_analog_solver::error::SolverDomain::Tf,
                    "Output variable not found in circuit",
                )
            })?
            .clone();

        // Resolve output reference node (for differential voltage)
        let output_ref_node = if let Some(ref_node) = &options.output_ref {
            let ref_var = AnalogVariable::Node(ref_node.clone());
            Some(
                circuit
                    .netlist()
                    .reference_for(&ref_var)
                    .ok_or_else(|| {
                        piperine_analog_solver::error::AnalogError::simple(
                            piperine_analog_solver::error::SolverDomain::Tf,
                            "Output reference node not found in circuit",
                        )
                    })?
                    .clone(),
            )
        } else {
            None
        };

        // Build symbolic matrix structure
        let size = circuit.netlist().max_index().map(|i| i + 1).unwrap_or(0);
        let symbolic_stamps = Self::assemble_dc_stamps(circuit, &dc_point, &context)?;
        let symbolic_matrix = FaerSymbolicMatrix::new(size, symbolic_stamps)?;

        Ok(Self {
            circuit,
            context,
            dc_point,
            options,
            symbolic_matrix,
            input,
            output_ref,
            output_ref_node,
        })
    }

    /// Performs Transfer Function analysis.
    ///
    /// Calculates gain, input resistance, and output resistance by solving
    /// the linearized system with appropriate excitations.
    ///
    /// # Returns
    /// Complete transfer function analysis result with gain, R_in, R_out, and transfer type
    pub fn solve(&mut self) -> crate::circuit::result::Result<TransferFunctionAnalysisResult> {
        // Determine TF type from input/output variables
        let tf_type = self.determine_tf_type();

        // Calculate gain and get solution vector (for R_in calculation)
        let (gain, solution) = self.calculate_gain()?;

        // Calculate input resistance using same solution
        let input_resistance = self.calculate_input_resistance(&solution)?;

        // Calculate output resistance (requires new solve)
        let output_resistance = self.calculate_output_resistance()?;

        Ok(TransferFunctionAnalysisResult {
            gain,
            input_resistance,
            output_resistance,
            tf_type,
        })
    }

    /// Assembles DC stamps at the operating point for linearized system.
    ///
    /// This creates the Jacobian matrix (linearized system) at the DC operating
    /// point from the device assembly.
    fn assemble_dc_stamps(
        circuit: &mut CircuitInstance,
        dc_point: &DcAnalysisResult,
        context: &AnalysisContext,
    ) -> crate::circuit::result::Result<Vec<piperine_analog_solver::math::linear::Stamp<AnalogReference, f64>>> {
        // Create state buffer with DC operating point values
        let netlist = circuit.netlist();
        let size = netlist.max_index().map(|i| i + 1).unwrap_or(0);

        // Get DC values and populate state array
        let dc_values_iv = netlist.initial_values(dc_point.values());
        let mut dc_state_array = ndarray::Array1::zeros(size);
        for iv in dc_values_iv {
            if let Some(idx) = iv.reference.index() {
                dc_state_array[idx] = iv.value;
            }
        }

        let bound = &mut circuit.abi;
        let amb = piperine_analog_solver::device::SolveEnvironment {
            time: 0.0,
            frequency: 0.0,
            is_static: true,
            equilibrium: true,
            gmin: context.tolerances.gmin,
            source_scale: 1.0,
        };
        bound.analog.assemble_dc(&dc_state_array.to_vec(), amb)
    }

    /// Determines the type of transfer function based on input/output variables.
    fn determine_tf_type(&self) -> TransferType {
        let output_is_voltage = self.options.output.is_node();
        let input_is_voltage = self.input_is_voltage_source();
        match (input_is_voltage, output_is_voltage) {
            (true, true) => TransferType::VoltageGain,
            (true, false) => TransferType::Transconductance,
            (false, true) => TransferType::Transresistance,
            (false, false) => TransferType::CurrentGain,
        }
    }

    /// Whether the resolved input is a voltage source (a current source is excited at its two nodes).
    fn input_is_voltage_source(&self) -> bool {
        self.input.is_voltage()
    }

    /// Calculates transfer function gain.
    ///
    /// Returns (gain, solution_vector) tuple.
    /// Solution vector is reused for input resistance calculation.
    ///
    /// Algorithm (from ngspice):
    /// 1. Build Jacobian matrix at DC operating point (no RHS terms)
    /// 2. Apply ONLY unit excitation at input (all other RHS = 0)
    /// 3. Solve linearized system
    /// 4. Read output response
    fn calculate_gain(&mut self) -> crate::circuit::result::Result<(f64, Array1<f64>)> {
        use piperine_analog_solver::math::faer::FaerSparseLinearSystem;
        use piperine_analog_solver::math::linear::Stamp;

        // Build linear system with ONLY matrix stamps (no RHS)
        // Filter out RHS stamps - we only want the Jacobian matrix
        let all_stamps = Self::assemble_dc_stamps(self.circuit, &self.dc_point, &self.context)?;
        let matrix_only_stamps: Vec<_> = all_stamps
            .into_iter()
            .filter(|stamp| !matches!(stamp, Stamp::RightHandSide(_, _)))
            .collect();

        let mut system = FaerSparseLinearSystem::new(self.symbolic_matrix.size());
        system.apply_stamps(matrix_only_stamps);

        // Now apply ONLY the unit excitation at input: 1 V on a voltage source's branch row, 1 A injected at a current source's nodes
        system.apply_stamps(self.input.unit_drive());

        // Solve: Y × V = RHS
        let solution = system.solve_with_backend(&self.symbolic_matrix)?;

        // Extract output from solution
        let output_value = if self.options.output.is_node() {
            // Output is voltage V(node) or V(n1, n2)
            let v_pos = if let Some(idx) = self.output_ref.index() {
                solution[idx]
            } else {
                0.0
            };

            let v_neg = if let Some(ref_node) = &self.output_ref_node {
                if let Some(idx) = ref_node.index() {
                    solution[idx]
                } else {
                    0.0
                }
            } else {
                0.0 // GND reference
            };

            v_pos - v_neg
        } else {
            // Output is current I(branch)
            if let Some(idx) = self.output_ref.index() {
                solution[idx]
            } else {
                0.0
            }
        };

        // Gain = output_value / 1.0 (unit input)
        let gain = output_value;

        Ok((gain, solution))
    }

    /// Calculates the input resistance from the gain solution: a voltage source's `V / I_branch` for the unit volt applied, the
    /// voltage a unit current develops across a current source.
    fn calculate_input_resistance(&self, solution: &Array1<f64>) -> crate::circuit::result::Result<f64> {
        Ok(self.input.input_resistance(solution))
    }

    /// Calculates output resistance with new solve.
    ///
    /// Applies unit perturbation at output and measures response.
    /// For voltage output: Apply 1A test current, measure voltage change
    /// For current output: Apply 1V test voltage, measure current change
    fn calculate_output_resistance(&mut self) -> crate::circuit::result::Result<f64> {
        use piperine_analog_solver::math::faer::FaerSparseLinearSystem;
        use piperine_analog_solver::math::linear::Stamp;

        // Build the linear system the way the gain does: the Jacobian only. The right-hand side
        // of the operating point (a source's own value) is not part of the small-signal problem,
        // and would add the DC solution to the test response.
        let stamps = Self::assemble_dc_stamps(self.circuit, &self.dc_point, &self.context)?;
        let mut system = FaerSparseLinearSystem::new(self.symbolic_matrix.size());
        system.apply_stamps(stamps.into_iter().filter(|stamp| !matches!(stamp, Stamp::RightHandSide(_, _))).collect());

        // Apply unit excitation at OUTPUT
        if self.options.output.is_node() {
            // Voltage output: apply 1A test current between output nodes
            let out_stamps = if let Some(ref_node) = &self.output_ref_node {
                // Differential: I flows from output to ref
                vec![
                    Stamp::RightHandSide(self.output_ref.clone(), -1.0),
                    Stamp::RightHandSide(ref_node.clone(), 1.0),
                ]
            } else {
                // Single-ended: I flows from output to GND
                vec![Stamp::RightHandSide(self.output_ref.clone(), -1.0)]
            };

            system.apply_stamps(out_stamps);

            // Solve
            let solution = system.solve_with_backend(&self.symbolic_matrix)?;

            // Measure voltage response
            let v_pos = if let Some(idx) = self.output_ref.index() {
                solution[idx]
            } else {
                0.0
            };

            let v_neg = if let Some(ref_node) = &self.output_ref_node {
                if let Some(idx) = ref_node.index() {
                    solution[idx]
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let v_response = v_pos - v_neg;

            // R_out = V_response / I_test
            // Note: Thévenin resistance has opposite sign from what we get
            Ok(-v_response / 1.0)
        } else {
            // Current output: apply 1V test voltage at branch
            system.apply_stamps(vec![Stamp::RightHandSide(self.output_ref.clone(), 1.0)]);

            // Solve
            let solution = system.solve_with_backend(&self.symbolic_matrix)?;

            // Measure current response
            let i_response = if let Some(idx) = self.output_ref.index() {
                solution[idx]
            } else {
                0.0
            };

            if i_response.abs() < 1e-20 {
                Ok(1e20) // Open circuit
            } else {
                // R_out = V_test / I_response
                Ok(1.0 / i_response)
            }
        }
    }
}
