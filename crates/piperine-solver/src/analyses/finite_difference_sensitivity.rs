//! DC sensitivity analysis (`.sens`) — options, result types, and the
//! driver: DC sensitivities by central finite difference over the restamp
//! path, one-sided for a param whose `where` refuses one of the two neighbours.
//! For each `(label, param)`, perturb the parameter `±dp`, re-solve
//! the operating point (same compiled circuit, symbolic LU reused for the
//! run), and difference the requested outputs.
//!
//! Implementation note: the design sketched a single-linear-solve direct method
//! (`A·dx = −∂R/∂p` on the converged Jacobian).
//! Reason: the assembled system is not exposed outside the Newton loop
//! today; central-difference re-solves are the robust baseline behind the
//! same API, and the exact/direct method remains the documented upgrade.

use std::collections::HashMap;

use crate::circuit::instance::CircuitInstance;
use crate::circuit::net::CircuitNet;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use crate::analyses::dc::DcSolver;
use piperine_analog_solver::tolerances::Policy;
use crate::AnalysisContext;

// ── request/state ────────────────────────────────────────────────────────

/// What to differentiate and with respect to what. `outputs` are solved
/// analog nets (node voltages / branch currents); `params` are
/// `(instance path, parameter name)` pairs addressed exactly like
/// [`CircuitInstance::set`](crate::circuit::instance::CircuitInstance::set).
#[derive(Debug, Clone)]
pub struct SensitivityAnalysisOptions {
    /// Solved analog nets to differentiate.
    pub outputs: Vec<CircuitNet>,
    /// Instance paths and parameter names to perturb.
    pub params: Vec<(String, String)>,
    /// Relative finite-difference step (absolute fallback when the
    /// parameter value is 0). Default `1e-6`.
    pub parameter_step_relative: f64,
}

impl SensitivityAnalysisOptions {
    /// Selects outputs and parameters with the default relative perturbation.
    pub fn new(outputs: Vec<CircuitNet>, params: Vec<(String, String)>) -> Self {
        Self { outputs, params, parameter_step_relative: 1e-6 }
    }
}

/// `∂(output)/∂(param)` at the DC operating point, keyed by
/// `(output label, "element.param")`.
#[derive(Debug, Clone)]
pub struct SensitivityResult {
    /// Derivatives keyed by output label and instance-qualified parameter name.
    pub derivatives: HashMap<(String, String), f64>,
}

impl SensitivityResult {
    /// The sensitivity of `output` w.r.t. `label.param`, if computed.
    pub fn get(&self, output: &str, label: &str, param: &str) -> Option<f64> {
        self.derivatives.get(&(output.to_string(), format!("{label}.{param}"))).copied()
    }
}

// ── driver ───────────────────────────────────────────────────────────────

/// Computes operating-point sensitivities by perturbing device parameters.
pub struct SensitivitySolver<'a> {
    circuit: &'a mut CircuitInstance,
    options: SensitivityAnalysisOptions,
    context: AnalysisContext,
    /// Convergence tunables applied to every inner operating point (MD-04).
    pub policy: Policy,
}

impl<'a> SensitivitySolver<'a> {
    /// Prepares finite-difference sensitivity analysis with the default convergence policy.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: SensitivityAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Ok(Self { circuit, options, context, policy: Policy::default() })
    }

    /// Validate one `(label, param)` pair and return its current value: the
    /// instance by path, the `PARAM` pin by name, its value the host's last
    /// write or the net's `init`. Loud on an unknown instance, an unknown or
    /// non-real parameter, and a `STRUCTURAL` param (the rebuild class: writing
    /// it re-creates the instances, so a difference across it is not a
    /// sensitivity).
    fn param_value(&self, label: &str, param: &str) -> crate::circuit::result::Result<f64> {
        use piperine_abi::raw::leaf;
        use piperine_abi::shape::specification::DiscretePinFlag;
        use crate::circuit::bind_pins::BindShapePins;
        let sens = |detail: String| AnalogError::simple(SolverDomain::Sensitivity, detail);
        let bound = &self.circuit.abi;
        let Some(inst) = bound.names.instances.iter().position(|p| p == label) else {
            return Err(sens(format!("no instance labeled `{label}`")));
        };
        let facts = BindShapePins::of(bound.analog.plan().shape(inst)).map_err(|e| sens(format!("`{label}`: {e}")))?;
        let Some((_, pin)) = facts.parameter(param) else {
            let names = facts.parameter_names();
            return Err(sens(format!(
                "`{label}` declares no parameter `{param}`; available: {}",
                if names.is_empty() { "(none)".to_string() } else { names.join(", ") }
            )));
        };
        if pin.has(DiscretePinFlag::Structural) {
            return Err(sens(format!(
                "`{label}.{param}` is STRUCTURAL: writing it re-creates the instances (Rebuild) — \
                 sensitivities are only defined for params a host may write during a run"
            )));
        }
        if !pin.layout.fields.iter().next().is_some_and(|f| f.leaf == leaf::F64) {
            return Err(sens(format!("`{label}.{param}` is not a real parameter")));
        }
        let net = bound.names.params[&(label.to_string(), param.to_string())];
        let bytes = bound
            .host_writes
            .iter()
            .rev()
            .find(|(n, _)| *n == net)
            .map(|(_, b)| b.clone())
            .unwrap_or_else(|| bound.digital.plan().nets[net.0 as usize].initial_value.clone());
        let value = bytes.get(..8).and_then(|b| b.try_into().ok()).map(f64::from_le_bytes);
        value.ok_or_else(|| sens(format!("`{label}.{param}` holds no value")))
    }

    /// Writes `value` to `label.param`: a host write between analyses.
    fn write_param(&mut self, label: &str, param: &str, value: f64) -> crate::circuit::result::Result<()> {
        self.circuit.set(label, param, crate::circuit::bind::ParamValue::Real(value))
    }

    /// The two values the difference for `label.param` at `value` is taken between, `step` to each side, and their distance.
    /// A side its `where` refuses is left at `value`; with both refused there is no difference to take.
    fn neighbours(&self, label: &str, param: &str, value: f64, step: f64) -> crate::circuit::result::Result<(f64, f64, f64)> {
        let admits = |at: f64| self.circuit.where_admits(label, param, &crate::circuit::bind::ParamValue::Real(at));
        let (above, below) = (admits(value + step)?, admits(value - step)?);
        match (above, below) {
            (true, true) => Ok((value + step, value - step, 2.0 * step)),
            (true, false) => Ok((value + step, value, step)),
            (false, true) => Ok((value, value - step, step)),
            (false, false) => Err(AnalogError::simple(
                SolverDomain::Sensitivity,
                format!("`{label}.{param}` = {value}: its `where` refuses {} and {}, so no difference can be taken", value - step, value + step),
            )),
        }
    }

    /// Solves an operating point using the sensitivity analysis policy.
    fn solve_op(&mut self) -> crate::circuit::result::Result<crate::circuit::result::DcAnalysisResult> {
        let mut dc = DcSolver::new(self.circuit, self.context.clone())?;
        dc.policy = self.policy.clone();
        dc.solve()
    }

    /// Perturbs each selected parameter and returns the difference quotients: central, or of one side at a bound.
    pub fn solve(mut self) -> crate::circuit::result::Result<SensitivityResult> {
        // Validate everything up front — no partial writes on a bad request.
        let mut currents = Vec::with_capacity(self.options.params.len());
        for (label, param) in &self.options.params {
            currents.push(self.param_value(label, param)?);
        }
        for out in &self.options.outputs {
            if out.analog_variable().is_none() {
                return Err(AnalogError::simple(
                    SolverDomain::Sensitivity,
                    format!("output `{}` is not a solved analog net", out.label()),
                ));
            }
        }

        let mut result = SensitivityResult { derivatives: std::collections::HashMap::new() };
        let params = self.options.params.clone();
        let outputs = self.options.outputs.clone();
        for ((label, param), p0) in params.iter().zip(currents) {
            let dp = if p0 == 0.0 { self.options.parameter_step_relative } else { self.options.parameter_step_relative * p0.abs() };

            let (high, low, span) = self.neighbours(label, param, p0, dp)?;
            self.write_param(label, param, high)?;
            let plus = self.solve_op()?;
            self.write_param(label, param, low)?;
            let minus = self.solve_op()?;
            self.write_param(label, param, p0)?;

            for out in &outputs {
                let a = plus.get_net(out).ok_or_else(|| {
                    AnalogError::simple(
                        SolverDomain::Sensitivity,
                        format!("output `{}` is not in the solved result", out.label()),
                    )
                })?;
                let b = minus.get_net(out).unwrap_or(a);
                result
                    .derivatives
                    .insert((out.label().to_string(), format!("{label}.{param}")), (a - b) / span);
            }
        }
        Ok(result)
    }
}
