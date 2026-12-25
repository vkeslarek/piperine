//! DC sensitivity analysis (`.sens`) — options, result types, and the
//! driver: DC sensitivities by central finite difference over the restamp
//! path, one-sided for a param whose `where` refuses one of the two neighbours.
//! For each `(label, param)`, perturb the parameter `±dp`, re-solve
//! the operating point (same compiled circuit, symbolic LU reused for the
//! run), and difference the requested outputs: solved analog nets, the
//! flows of terms, and real operating-point variables.
//!
//! Implementation note: the design sketched a single-linear-solve direct method
//! (`A·dx = −∂R/∂p` on the converged Jacobian).
//! Reason: the assembled system is not exposed outside the Newton loop
//! today; central-difference re-solves are the robust baseline behind the
//! same API, and the exact/direct method remains the documented upgrade.

use std::collections::HashMap;

use crate::circuit::instance::{CircuitInstance, ParamWrite, WriteRefusal};
use crate::circuit::net::CircuitNet;
use crate::circuit::result::{DcAnalysisResult, FlowTerm};
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use crate::analyses::adapters::HostHooks;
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
    /// Flow terms to differentiate, each under its [`label`](FlowTerm::label); terms of one instance have one label,
    /// and their derivatives add up under it. Empty by default.
    pub terms: Vec<FlowTerm>,
    /// Real operating-point variables to differentiate, each under its own label. Empty by default.
    pub variables: Vec<VariableOutput>,
    /// Instance paths and parameter names to perturb.
    pub params: Vec<(String, String)>,
    /// Relative finite-difference step (absolute fallback when the
    /// parameter value is 0). Default `1e-6`.
    pub parameter_step_relative: f64,
}

impl SensitivityAnalysisOptions {
    /// Selects outputs and parameters with the default relative perturbation.
    pub fn new(outputs: Vec<CircuitNet>, params: Vec<(String, String)>) -> Self {
        Self { outputs, terms: Vec::new(), variables: Vec::new(), params, parameter_step_relative: 1e-6 }
    }

    /// The flow terms to differentiate beside the outputs, in place of those asked before; one asked twice is read
    /// once. A term the circuit does not have fails the analysis naming it.
    pub fn with_terms(mut self, terms: Vec<FlowTerm>) -> Self {
        self.terms.clear();
        for term in terms {
            if !self.terms.contains(&term) {
                self.terms.push(term);
            }
        }
        self
    }

    /// The operating-point variables to differentiate beside the outputs, in place of those asked before. One the circuit does not
    /// have, or whose value is no real number, fails the analysis naming it.
    pub fn with_variables(mut self, variables: Vec<VariableOutput>) -> Self {
        self.variables = variables;
        self
    }
}

/// A real operating-point variable of an instance as an output of the analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct VariableOutput {
    /// The path of the instance.
    pub instance: String,
    /// The name of the variable in the instance's shape.
    pub name: String,
    /// The label its derivatives are kept under.
    pub label: String,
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

/// One perturbed operating point: its solved values, and the flow of each asked term and the value of each asked variable in
/// the order asked.
struct PerturbedPoint {
    /// The solved analog values.
    values: DcAnalysisResult,
    /// The flow of each asked term.
    flows: Vec<f64>,
    /// The value of each asked variable.
    variables: Vec<f64>,
}

// ── driver ───────────────────────────────────────────────────────────────

/// Computes operating-point sensitivities by perturbing device parameters.
pub struct SensitivitySolver<'a> {
    circuit: &'a mut CircuitInstance,
    options: SensitivityAnalysisOptions,
    context: AnalysisContext,
    /// Convergence tunables applied to every inner operating point (MD-04).
    pub policy: Policy,
    /// The host's sink, which the operating point the derivatives are about is delivered to.
    host: HostHooks<'a>,
}

impl<'a> SensitivitySolver<'a> {
    /// Prepares finite-difference sensitivity analysis with the context's convergence policy.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: SensitivityAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Ok(Self { circuit, options, policy: context.policy.clone(), context, host: Default::default() })
    }

    /// The analysis with its operating point delivered to the host's sink of `host`, as an `ac` run delivers its own.
    pub(crate) fn observed_by(mut self, host: HostHooks<'a>) -> Self {
        self.host = host;
        self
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

    /// Whether the `where`s of the circuit take `value` for `label.param`, writing nothing.
    fn admits(&self, label: &str, param: &str, value: f64) -> crate::circuit::result::Result<bool> {
        let write = ParamWrite { path: label.to_string(), param: param.to_string(), value: crate::circuit::bind::ParamValue::Real(value) };
        match self.circuit.check_together(std::slice::from_ref(&write)) {
            Ok(()) | Err(WriteRefusal::Reshape { .. }) => Ok(true),
            Err(WriteRefusal::Where { .. }) => Ok(false),
            Err(refusal) => Err(refusal.of(&write)),
        }
    }

    /// The two values the difference for `label.param` at `value` is taken between, `step` to each side, and their distance.
    /// A side its `where` refuses is left at `value`; with both refused there is no difference to take.
    fn neighbours(&self, label: &str, param: &str, value: f64, step: f64) -> crate::circuit::result::Result<(f64, f64, f64)> {
        let (above, below) = (self.admits(label, param, value + step)?, self.admits(label, param, value - step)?);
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
    fn solve_op(&mut self) -> crate::circuit::result::Result<PerturbedPoint> {
        let values = {
            let mut dc = DcSolver::new(self.circuit, self.context.clone())?;
            dc.policy = self.policy.clone();
            dc.solve()?
        };
        let flows = self.options.terms.iter().map(|term| self.flow_at_equilibrium(term)).collect::<crate::circuit::result::Result<_>>()?;
        let variables = self.options.variables.iter().map(|variable| self.variable_at_equilibrium(variable)).collect::<crate::circuit::result::Result<_>>()?;
        Ok(PerturbedPoint { values, flows, variables })
    }

    /// The value of `variable` at the operating point just solved, whose acceptance evaluated every one there.
    fn variable_at_equilibrium(&self, variable: &VariableOutput) -> crate::circuit::result::Result<f64> {
        let bytes = self.circuit.abi.analog.var(&variable.instance, &variable.name).and_then(|bytes| <[u8; 8]>::try_from(bytes).ok());
        bytes.map(f64::from_le_bytes).ok_or_else(|| {
            AnalogError::simple(
                SolverDomain::Sensitivity,
                format!("`{}` of `{}` has no real value at the operating point", variable.name, variable.instance),
            )
        })
    }

    /// Solves the operating point the derivatives are about, delivered to the host; the points around it are the
    /// differences' own and deliver nothing.
    fn solve_nominal(&mut self) -> crate::circuit::result::Result<()> {
        let mut operating_point = DcSolver::new(self.circuit, self.context.clone())?;
        operating_point.policy = self.policy.clone();
        operating_point.host = self.host.clone();
        operating_point.solve()?;
        Ok(())
    }

    /// The flow of `term` at the operating point just solved, whose acceptance evaluated every term there.
    fn flow_at_equilibrium(&self, term: &FlowTerm) -> crate::circuit::result::Result<f64> {
        self.circuit.abi.analog.accepted_flow(&term.instance, &term.term, true).ok_or_else(|| {
            AnalogError::simple(
                SolverDomain::Sensitivity,
                format!("term `{}` of `{}` has no flow at the operating point", term.term, term.instance),
            )
        })
    }

    /// Refuses, by name, an output that is not a solved analog net and a term the circuit does not have.
    fn check_outputs(&self) -> crate::circuit::result::Result<()> {
        for out in &self.options.outputs {
            if out.analog_variable().is_none() {
                return Err(AnalogError::simple(
                    SolverDomain::Sensitivity,
                    format!("output `{}` is not a solved analog net", out.label()),
                ));
            }
        }
        for term in &self.options.terms {
            self.circuit.abi.analog.term_index(&term.instance, &term.term)?;
        }
        Ok(())
    }

    /// Perturbs each selected parameter and returns the difference quotients: central, or of one side at a bound.
    pub fn solve(mut self) -> crate::circuit::result::Result<SensitivityResult> {
        // Validate everything up front — no partial writes on a bad request.
        let mut currents = Vec::with_capacity(self.options.params.len());
        for (label, param) in &self.options.params {
            currents.push(self.param_value(label, param)?);
        }
        self.check_outputs()?;
        self.solve_nominal()?;
        // a variable with no real value is refused before any param is written
        for variable in &self.options.variables {
            self.variable_at_equilibrium(variable)?;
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
                let a = plus.values.get_net(out).ok_or_else(|| {
                    AnalogError::simple(
                        SolverDomain::Sensitivity,
                        format!("output `{}` is not in the solved result", out.label()),
                    )
                })?;
                let b = minus.values.get_net(out).unwrap_or(a);
                result
                    .derivatives
                    .insert((out.label().to_string(), format!("{label}.{param}")), (a - b) / span);
            }
            for (term, (a, b)) in self.options.terms.iter().zip(plus.flows.iter().zip(&minus.flows)) {
                *result.derivatives.entry((term.label(), format!("{label}.{param}"))).or_insert(0.0) += (a - b) / span;
            }
            for (variable, (a, b)) in self.options.variables.iter().zip(plus.variables.iter().zip(&minus.variables)) {
                result.derivatives.insert((variable.label.clone(), format!("{label}.{param}")), (a - b) / span);
            }
        }
        Ok(result)
    }
}
