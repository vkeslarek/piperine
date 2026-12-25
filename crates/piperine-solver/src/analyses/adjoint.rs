//! DC adjoint sensitivity: one transpose
//! solve of `Jᵀλ = ∂f/∂x` at the converged operating point, combined with
//! the per-parameter `∂F/∂p` from [`ParamStampCollector`], yields
//! `∂f/∂p = −λᵀ·∂F/∂p` for **every** requested parameter from that one
//! solve. This is the economic heart of the adjoint: `.sens`'s two
//! re-solves per parameter collapse to one extra linear solve for all of
//! them, regardless of count.
//!
//! Sibling of [`analyses/noise.rs:240`](crate::analyses::noise)'s complex
//! per-frequency adjoint — same idea, real-valued, a different code path.
//! The spec (D6) names this distinction deliberately so the optimistic
//! "reuse the noise adjoint" reading cannot survive.
//!
//! The driver is a DC analysis variant: it solves the operating point
//! through [`DcSolver`], re-stamps the converged Jacobian once, and asks
//! each instance for `∂F/∂p` through the device ABI
//! (the assembly's `param_stamps`).
//! The solver never depends on codegen — `∂F/∂p` arrives through the ABI.

use std::collections::{HashMap, HashSet};

use crate::analyses::context::AnalysisContext;
use crate::analyses::dc::DcSolver;
use crate::analyses::gradient::ParamTangent;
use crate::analyses::sensitivity::{ParamRequest, ParamStampCollector};
use piperine_analog_solver::tolerances::Policy;
use piperine_analog_solver::netlist::AnalogReference;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::net::CircuitNet;
use crate::circuit::result::Result;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::faer::{FaerSparseLinearSystem, FaerSymbolicMatrix};
use piperine_analog_solver::math::linear::Stamp;
use crate::prelude::DcAnalysisResult;
use ndarray::Array1;


/// One param an adjoint differentiates against. A param another one derives from in the source is a param of its own in the circuit, with a
/// net of its own, so the circuit cannot tell that it moves: whoever asks says it, or says that the param moves
/// [alone](AdjointParam::alone).
#[derive(Clone, Debug, PartialEq)]
pub struct AdjointParam {
    /// The param itself: the path of its instance and its name.
    request: ParamRequest,
    /// Every real that moves with it, itself among them or not.
    moves: Vec<ParamTangent>,
}

impl AdjointParam {
    /// The param `param` of the instance `label`, with every param that derives from it, in any instance, each by its derivative.
    pub fn moving(label: &str, param: &str, moves: Vec<ParamTangent>) -> AdjointParam {
        AdjointParam { request: ParamRequest { label: label.to_string(), param: param.to_string() }, moves }
    }

    /// The param `param` of the instance `label`, from which no other param derives.
    pub fn alone(label: &str, param: &str) -> AdjointParam {
        AdjointParam::moving(label, param, Vec::new())
    }
}

/// One DC adjoint request: a scalar output (solved node voltage or branch
/// current, optionally differential) and the parameters to differentiate
/// w.r.t. Mirrors
/// [`SensitivityAnalysisOptions`](crate::analyses::finite_difference_sensitivity::SensitivityAnalysisOptions)'s
/// shape so a host can swap `.sens` for `.adjoint` without re-articulating
/// the request.
#[derive(Debug, Clone)]
pub struct AdjointOptions {
    /// Solved analog output to differentiate.
    pub output: CircuitNet,
    /// Optional reference for a differential read `output − output_ref`
    /// (ground-referenced when `None`). The transpose solve places `+1`
    /// at `output`'s row and `−1` at `output_ref`'s row in `∂f/∂x` —
    /// still one solve, regardless.
    pub output_ref: Option<CircuitNet>,
    /// The parameters to differentiate against, each with what moves with it.
    pub params: Vec<AdjointParam>,
    /// For a circuit of devices: difference `∂F/∂p` by re-evaluation instead of
    /// the declared partials (the oracle of the declared route).
    pub finite_difference_only: bool,
}

impl AdjointOptions {
    /// Selects a ground-referenced output and parameters using declared partials.
    pub fn new(output: CircuitNet, params: Vec<AdjointParam>) -> Self {
        Self { output, output_ref: None, params, finite_difference_only: false }
    }
}

/// The DC adjoint result: `∂(output)/∂(label.param)` per request, with the
/// solve-count proof and engine attribution.
#[derive(Debug, Clone)]
pub struct AdjointResult {
    /// `∂(output)/∂(label.param)` keyed by `(output label, "label.param")`,
    /// the same key shape [`SensitivityResult`](crate::analyses::finite_difference_sensitivity::SensitivityResult)
    /// uses so a host can drop-in replace.
    pub derivatives: HashMap<(String, String), f64>,
    /// How many transpose solves the driver ran. Exactly **one**
    /// regardless of parameter count — the whole point of the adjoint.
    pub transpose_solves: usize,
    /// Labels of elements that used the stamp-perturbation fallback — propagated from [`ParamStampCollector::fallback_users`].
    pub fallback_users: HashSet<String>,
    /// Newton iterations the underlying DC solve cost — the floor the
    /// `transpose_solves = 1` count is added to. Reported so a host can
    /// quote the honest total `newton_iterations + transpose_solves`.
    pub newton_iterations: usize,
}

impl AdjointResult {
    /// `∂(output)/∂(label.param)`, if computed.
    pub fn get(&self, output: &str, label: &str, param: &str) -> Option<f64> {
        self.derivatives
            .get(&(output.to_string(), format!("{label}.{param}")))
            .copied()
    }
}

/// The DC adjoint driver.
pub struct AdjointSolver<'a> {
    circuit: &'a mut CircuitInstance,
    options: AdjointOptions,
    context: AnalysisContext,
    /// Convergence tunables applied to the inner DC solve (MD-04).
    pub policy: Policy,
}

impl<'a> AdjointSolver<'a> {
    /// Re-stamp the Jacobian at the converged operating point: the assembly's DC
    /// stamps at `op`. This is the same shape the noise driver's
    /// `assemble_linearized` uses for AC, applied to the DC residual — the matrix
    /// half is `∂F/∂x`, the adjoint's `J`.
    fn restamp_jacobian(
        circuit: &mut CircuitInstance,
        op: &[f64],
        ctx: &AnalysisContext,
    ) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        let bound = &mut circuit.abi;
        let amb = piperine_analog_solver::device::SolveEnvironment {
            time: 0.0,
            frequency: 0.0,
            is_static: true,
            equilibrium: true,
            gmin: ctx.tolerances.gmin,
            source_scale: 1.0,
        };
        bound.analog.linearize_dc(op, amb)
    }

    /// Materialize the converged DC solution into the index-addressed vector
    /// the transpose solve and `param_stamps` read. Mirrors the helper in
    /// `tests/sensitivity_fallback.rs` — pulled in-crate so the driver and its
    /// tests share one shape.
    fn op_vector(circuit: &CircuitInstance, dc: &DcAnalysisResult) -> Vec<f64> {
        let pairs: Vec<(usize, f64)> = circuit
            .netlist()
            .all_references()
            .iter()
            .filter_map(|r| Some((r.index()?, dc.get(r.variable().clone())?)))
            .collect();
        let n = pairs.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
        let mut op = vec![0.0; n];
        for (i, v) in pairs {
            op[i] = v;
        }
        op
    }

    /// Resolve the output net to its row index in the Jacobian. A node output
    /// is read directly from the op vector; a branch output reads the branch
    /// unknown's index from the netlist. Loud when the net is not a solved
    /// analog unknown at this size.
    fn output_index(
        circuit: &CircuitInstance,
        output: &CircuitNet,
        dc: &DcAnalysisResult,
        op: &[f64],
        size: usize,
    ) -> Result<usize> {
        let Some(var) = output.analog_variable() else {
            return Err(AnalogError::simple(
                SolverDomain::Sensitivity,
                format!(
                    "adjoint output `{}` is not a solved analog net",
                    output.label()
                ),
            ));
        };
        // Prefer the netlist's index for the variable (covers nodes and
        // branches uniformly); fall back to scanning `op` for the value if the
        // variable is not in the netlist (defensive — the DC result covers
        // every solved unknown).
        let idx = circuit
            .netlist()
            .all_references()
            .iter()
            .find(|r| r.variable().as_ref() == var.as_ref())
            .and_then(|r| r.index());
        if let Some(i) = idx
            && i < size
        {
            return Ok(i);
        }
        // The DC result must have produced a value for this variable — if it
        // did not, the requested output was not solved.
        dc.get(var.as_ref().clone())
            .ok_or_else(|| {
                AnalogError::simple(
                    SolverDomain::Sensitivity,
                    format!(
                        "adjoint output `{}` is not in the solved DC result",
                        output.label()
                    ),
                )
            })?;
        // The variable has a value but no netlist index (e.g. a future
        // pseudo-unknown) — the transpose solve needs an index, so fail loud.
        let _ = op;
        Err(AnalogError::simple(
            SolverDomain::Sensitivity,
            format!(
                "adjoint output `{}` has no Jacobian row index — not a solved MNA unknown",
                output.label()
            ),
        ))
    }

    /// Prepares adjoint sensitivity analysis with the context's convergence policy.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: AdjointOptions,
        context: AnalysisContext,
    ) -> Result<Self> {
        Ok(Self { circuit, options, policy: context.policy.clone(), context })
    }

    /// Solve `Jᵀλ = ∂f/∂x` once at the converged operating point and combine
    /// with each parameter's `∂F/∂p`. The transpose-solve count is
    /// exactly one for the whole parameter list — never one per parameter.
    pub fn solve(mut self) -> Result<AdjointResult> {
        // Validate the output is a solved analog net — the same gate
        // `.sens` applies. A digital net or pseudo net fails loud.
        if self.options.output.analog_variable().is_none() {
            return Err(AnalogError::simple(
                SolverDomain::Sensitivity,
                format!(
                    "adjoint output `{}` is not a solved analog net",
                    self.options.output.label()
                ),
            ));
        }

        // 1. Solve the operating point. The DC driver owns convergence,
        //    homotopy, and the mixed-signal settle — the adjoint reads the
        //    converged point and never re-solves it.
        let mut dc = DcSolver::new(self.circuit, self.context.clone())?;
        dc.policy = self.policy.clone();
        let dc_result = dc.solve()?;
        drop(dc);
        let newton_iterations = dc_result.stats.newton_iterations;

        // 2. Build the op vector indexed by `AnalogReference::index`, the shape
        //    `load_dc` and `param_stamps` read. Ground rows stay 0.
        let op = Self::op_vector(self.circuit, &dc_result);
        let size = self.circuit.netlist().max_index().map(|i| i + 1).unwrap_or(0);

        let lambda = self.transpose_solve(&dc_result, &op, size)?;
        let transpose_solves = 1;
        let (d, fallback_users) = self.parameter_derivatives(&lambda, &op)?;

        Ok(AdjointResult {
            derivatives: d,
            transpose_solves,
            fallback_users,
            newton_iterations,
        })
    }

    /// Steps 3, 5 and 6: re-stamps the Jacobian at `op` and runs the one transpose solve `Jᵀλ = ∂f/∂x`, where `∂f/∂x`
    /// is `e_out` for a ground-referenced output or `e_out − e_ref` for a differential one.
    fn transpose_solve(&mut self, dc_result: &DcAnalysisResult, op: &[f64], size: usize) -> Result<Array1<f64>> {
        // 3. Re-stamp the Jacobian once at the converged op. Only Matrix
        //    entries feed the transpose solve's LHS; the residual Rhs the
        //    devices also produced here is the DC source vector, not the
        //    adjoint's ∂f/∂x RHS (which is set explicitly below).
        let stamps = Self::restamp_jacobian(self.circuit, op, &self.context)?;
        let matrix_stamps: Vec<Stamp<AnalogReference, f64>> = stamps
            .into_iter()
            .filter(|s| matches!(s, Stamp::Matrix(..)))
            .collect();

        let symbolic = FaerSymbolicMatrix::new(size, matrix_stamps.clone())?;

        // 5. The output unknown's row index — where ∂f/∂x places its `+1`
        //    (and `−1` at the optional differential reference). Loud when
        //    the primary output is not a solved analog unknown; the
        //    optional reference is allowed to be ground (no MNA row),
        //    treated as "no `−1` contribution" — mathematically correct,
        //    since V(gnd) = 0 differentiates to zero.
        let out_idx =
            Self::output_index(self.circuit, &self.options.output, dc_result, op, size)?;
        let out_ref_idx = match &self.options.output_ref {
            Some(r) => Self::output_index(self.circuit, r, dc_result, op, size).ok(),
            None => None,
        };

        // 6. ONE transpose solve: Jᵀλ = ∂f/∂x, where ∂f/∂x = e_out for a
        //    ground-referenced output or e_out − e_ref for a differential.
        let mut system: FaerSparseLinearSystem<f64> = FaerSparseLinearSystem::new(size);
        system.apply_stamps(matrix_stamps);
        // The RHS is ∂f/∂x — overwrite anything apply_stamps wrote into
        // b_vec, since the device residual Rhs is not part of this system.
        for v in &mut system.right_hand_side_vector {
            *v = 0.0;
        }
        system.right_hand_side_vector[out_idx] = 1.0;
        if let Some(r) = out_ref_idx {
            system.right_hand_side_vector[r] = -1.0;
        }
        Ok(system.solve_transpose_with_backend(&symbolic)?)
    }

    /// Step 7: `∂f/∂p = −λᵀ·∂F/∂p` for each requested parameter, keyed `(output label, "label.param")`, and the
    /// labels of the elements that used the stamp-perturbation fallback.
    fn parameter_derivatives(&mut self, lambda: &Array1<f64>, op: &[f64]) -> Result<(HashMap<(String, String), f64>, HashSet<String>)> {
        // 7. For each requested parameter, collect ∂F/∂p and combine:
        //    ∂f/∂p = −λᵀ·∂F/∂p. The collector records the engine
        //    (analytic vs stamp-perturbation, DVG-07) and which elements
        //    used the fallback — propagated onto the result.
        let mut collector = ParamStampCollector::new(self.circuit, self.context.clone());
        if self.options.finite_difference_only {
            collector = collector.finite_difference_only();
        }
        let out_label = self.options.output.label().to_string();
        let mut d = HashMap::new();
        for AdjointParam { request, moves } in &self.options.params {
            let deriv = collector.collect(request, moves, op)?;
            let mut grad = 0.0;
            for s in &deriv.stamps {
                if let Stamp::RightHandSide(r, v) = s
                    && let Some(i) = r.index()
                {
                    grad -= lambda[i] * v;
                }
            }
            d.insert((out_label.clone(), format!("{}.{}", request.label, request.param)), grad);
        }
        Ok((d, collector.fallback_users.clone()))

    }
}


