//! DC sensitivity analysis (`.sens`): options, result types, and the driver, which solves one operating point with the derivatives a run with
//! `gradients` carries (`ForwardSensitivity`) and reads those of the requested outputs: solved analog nets, the flows of terms, and real
//! operating-point variables.

use std::collections::{HashMap, HashSet};

use piperine_analog_solver::netlist::{AnalogVariable, BranchIdentifier};

use crate::circuit::instance::CircuitInstance;
use crate::circuit::net::CircuitNet;
use crate::circuit::result::{FlowPart, FlowOrigin, FlowTerm};
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use crate::analyses::adapters::HostHooks;
use crate::analyses::dc::DcSolver;
use crate::analyses::gradient::{GradientParam, GradientRequest, ObservedReal, ParamTangent};
use crate::protocol::{GradientView, MissingGradient};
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
    /// Currents to differentiate, each the signed sum of its parts under its own label. Empty by default.
    pub currents: Vec<CurrentOutput>,
    /// Instance paths and parameter names to differentiate by.
    pub params: Vec<(String, String)>,
    /// What the host knows of its design: how each of `params`, in order, moves the params derived from it, and where the code rounds.
    /// `None` for a circuit whose params move alone.
    pub design: Option<GradientRequest>,
}

impl SensitivityAnalysisOptions {
    /// Selects outputs and parameters, each of which moves alone.
    pub fn new(outputs: Vec<CircuitNet>, params: Vec<(String, String)>) -> Self {
        Self { outputs, terms: Vec::new(), variables: Vec::new(), currents: Vec::new(), params, design: None }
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

    /// The currents to differentiate beside the outputs, in place of those asked before. A term or a branch unknown the circuit
    /// does not have fails the analysis naming it.
    pub fn with_currents(mut self, currents: Vec<CurrentOutput>) -> Self {
        self.currents = currents;
        self
    }

    /// The analysis of a design whose params move as `design` says, one entry of it for each of the params.
    pub fn with_design(mut self, design: GradientRequest) -> Self {
        self.design = Some(design);
        self
    }
}

/// A current that is the sum of branch currents, as an output of the analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentOutput {
    /// The label its derivatives are kept under.
    pub label: String,
    /// The signed parts that add up to it.
    pub parts: Vec<FlowPart>,
}

impl CurrentOutput {
    /// The terms its parts name, in order, each with whether it is taken off.
    fn terms(&self) -> impl Iterator<Item = (bool, FlowTerm)> + '_ {
        self.parts.iter().flat_map(|part| {
            let (instance, terms) = match &part.source {
                FlowOrigin::Terms { instance, terms } => (Some(instance), terms.as_slice()),
                FlowOrigin::Unknown(_) => (None, [].as_slice()),
            };
            terms.iter().filter_map(move |term| Some((part.negated, FlowTerm { instance: instance?.clone(), term: term.clone() })))
        })
    }

    /// The branch unknowns its parts name, each with whether it is taken off.
    fn unknowns(&self) -> impl Iterator<Item = (bool, &BranchIdentifier)> {
        self.parts.iter().filter_map(|part| match &part.source {
            FlowOrigin::Unknown(branch) => Some((part.negated, branch)),
            FlowOrigin::Terms { .. } => None,
        })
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
    /// Why an output has no derivative with respect to a parameter, under the same key: a corner, a jump, a cast.
    pub missing: HashMap<(String, String), MissingGradient>,
}

impl SensitivityResult {
    /// The sensitivity of `output` w.r.t. `label.param`, if computed.
    pub fn get(&self, output: &str, label: &str, param: &str) -> Option<f64> {
        self.derivatives.get(&(output.to_string(), format!("{label}.{param}"))).copied()
    }

    /// Why `output` has no sensitivity w.r.t. `label.param`; `None` when it has one or was not asked.
    pub fn missing(&self, output: &str, label: &str, param: &str) -> Option<&MissingGradient> {
        self.missing.get(&(output.to_string(), format!("{label}.{param}")))
    }

    /// Adds `found` to what `key` holds: the terms of one instance add up, and one that has no derivative leaves the sum with none.
    fn add(&mut self, key: (String, String), found: Result<f64, &MissingGradient>) {
        match found {
            Ok(_) if self.missing.contains_key(&key) => {}
            Ok(value) => *self.derivatives.entry(key).or_insert(0.0) += value,
            Err(missing) => {
                self.derivatives.remove(&key);
                self.missing.entry(key).or_insert_with(|| missing.clone());
            }
        }
    }
}

// ── driver ───────────────────────────────────────────────────────────────

/// Computes the sensitivities of an operating point.
pub struct SensitivitySolver<'a> {
    circuit: &'a mut CircuitInstance,
    options: SensitivityAnalysisOptions,
    context: AnalysisContext,
    /// The host's sink, which the operating point the derivatives are about is delivered to.
    host: HostHooks<'a>,
}

impl<'a> SensitivitySolver<'a> {
    /// Prepares the analysis with the context's convergence policy.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: SensitivityAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Ok(Self { circuit, options, context, host: Default::default() })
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
    /// it re-creates the instances, so there is no derivative by it).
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
        let net = bound.names.param(label, param).ok_or_else(|| sens(format!("`{label}.{param}` has no net")))?;
        let bytes = bound
            .host_writes
            .iter()
            .rev()
            .find(|(n, _)| *n == net)
            .map(|(_, b)| b.clone())
            .unwrap_or_else(|| bound.digital.plan().initial_value(net));
        let value = bytes.get(..8).and_then(|b| b.try_into().ok()).map(f64::from_le_bytes);
        value.ok_or_else(|| sens(format!("`{label}.{param}` holds no value")))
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
        let parts = self.options.currents.iter().flat_map(CurrentOutput::terms).map(|(_, term)| term);
        for term in self.options.terms.iter().cloned().chain(parts) {
            self.circuit.abi.analog.term_index(&term.instance, &term.term)?;
        }
        for (_, branch) in self.options.currents.iter().flat_map(CurrentOutput::unknowns) {
            if self.current_place(branch).is_none() {
                return Err(AnalogError::simple(SolverDomain::Sensitivity, format!("output branch `{}` not found", branch.component)));
            }
        }
        Ok(())
    }

    /// The request of the derivatives: the host's, or each parameter alone at the value it holds, with the terms and the variables observed.
    fn request(&self) -> crate::circuit::result::Result<GradientRequest> {
        let mut request = match &self.options.design {
            Some(design) if design.params.len() == self.options.params.len() => design.clone(),
            Some(design) => {
                let detail = format!("the design says how {} params move, and {} are asked", design.params.len(), self.options.params.len());
                return Err(AnalogError::simple(SolverDomain::Sensitivity, detail));
            }
            None => GradientRequest { params: self.options.params.iter().map(|(label, param)| self.alone(label, param)).collect::<crate::circuit::result::Result<_>>()?, ..GradientRequest::default() },
        };
        let terms = self.options.terms.iter().cloned().map(ObservedReal::Flow);
        let variables = self.options.variables.iter().map(|variable| ObservedReal::Variable { instance: variable.instance.clone(), name: variable.name.clone(), leaf: 0 });
        let parts = self.options.currents.iter().flat_map(CurrentOutput::terms).map(|(_, term)| ObservedReal::Flow(term));
        request.observed = terms.chain(variables).chain(parts).collect();
        Ok(request)
    }

    /// `label.param`, which moves alone.
    fn alone(&self, label: &str, param: &str) -> crate::circuit::result::Result<GradientParam> {
        let value = self.param_value(label, param)?;
        let moves = vec![ParamTangent { label: label.to_string(), param: param.to_string(), leaf: 0, value: 1.0 }];
        Ok(GradientParam { name: format!("{label}.{param}"), value, moves })
    }

    /// The place in the solution of each output, or none for one that is ground.
    fn places(&self) -> Vec<Option<usize>> {
        let netlist = self.circuit.netlist();
        self.options.outputs.iter().map(|net| netlist.reference_for(net.analog_variable()?)?.index()).collect()
    }

    /// The place in the solution of the branch unknown `branch`.
    fn current_place(&self, branch: &BranchIdentifier) -> Option<usize> {
        self.circuit.netlist().reference_for(&AnalogVariable::Branch(branch.clone()))?.index()
    }

    /// The places in the solution of the branch unknowns of each current, each with whether it is taken off.
    fn current_places(&self) -> Vec<Vec<(bool, usize)>> {
        let place = |(negated, branch): (bool, &BranchIdentifier)| Some((negated, self.current_place(branch)?));
        self.options.currents.iter().map(|current| current.unknowns().filter_map(place).collect()).collect()
    }

    /// Solves the operating point with its derivatives and reads them.
    pub fn solve(self) -> crate::circuit::result::Result<SensitivityResult> {
        // everything is validated before the solve
        let request = self.request()?;
        self.check_outputs()?;
        let places = self.places();
        let current_places = self.current_places();
        let SensitivitySolver { circuit, options, context, host } = self;
        let mut operating_point = DcSolver::new(circuit, context)?.with_gradients(request)?;
        operating_point.host = host;
        operating_point.solve()?;
        let view = operating_point.gradients().ok_or_else(|| AnalogError::simple(SolverDomain::Sensitivity, "the operating point was solved without its derivatives".to_string()))?;
        options.read(&places, &current_places, view)
    }
}

impl SensitivityAnalysisOptions {
    /// The derivatives `view` holds of what these options ask, the outputs being at `places` of the solution.
    fn read(&self, places: &[Option<usize>], current_places: &[Vec<(bool, usize)>], view: &GradientView) -> crate::circuit::result::Result<SensitivityResult> {
        let mut result = SensitivityResult { derivatives: HashMap::new(), missing: HashMap::new() };
        let labels = self.terms.iter().map(FlowTerm::label).chain(self.variables.iter().map(|variable| variable.label.clone()));
        let observed: Vec<String> = labels.collect();
        for (position, (label, param)) in self.params.iter().enumerate() {
            let named = format!("{label}.{param}");
            let absent = |output: &str| AnalogError::simple(SolverDomain::Sensitivity, format!("the operating point holds no derivative of `{output}` by `{named}`"));
            for (net, place) in self.outputs.iter().zip(places) {
                let found = place.map_or(Some(Ok(0.0)), |index| view.unknown(position, index)).ok_or_else(|| absent(net.label()))?;
                // an output asked twice is one output
                let key = (net.label().to_string(), named.clone());
                if !result.derivatives.contains_key(&key) {
                    result.add(key, found);
                }
            }
            for (at, output) in observed.iter().enumerate() {
                let found = view.observed(position, at).ok_or_else(|| absent(output))?;
                result.add((output.clone(), named.clone()), found);
            }
            let mut at = observed.len();
            let mut read = HashSet::new();
            for (current, unknowns) in self.currents.iter().zip(current_places) {
                let terms: Vec<bool> = current.terms().map(|(negated, _)| negated).collect();
                let first = at;
                at += terms.len();
                // a current asked twice is one output
                if !read.insert(current.label.as_str()) {
                    continue;
                }
                let key = (current.label.clone(), named.clone());
                let absent = || absent(&current.label);
                let solved = unknowns.iter().map(|(negated, index)| Ok((*negated, view.unknown(position, *index).ok_or_else(absent)?)));
                let seen = terms.iter().zip(first..).map(|(negated, at)| Ok((*negated, view.observed(position, at).ok_or_else(absent)?)));
                for found in solved.chain(seen) {
                    let (negated, found) = found?;
                    result.add(key.clone(), found.map(|value| if negated { -value } else { value }));
                }
            }
        }
        Ok(result)
    }
}
