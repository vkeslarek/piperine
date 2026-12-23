//! `CircuitInstance` — the built, simulatable circuit: owns the bound device
//! instances behind four contracted responsibilities (circuit state, analysis
//! entry, live mutation; construction stays in `CircuitBuilder`).
use crate::analyses::noise::NoiseAnalysisOptions;
use crate::analyses::tf::TransferFunctionAnalysisOptions;
use crate::analyses::transient::TransientAnalysisOptions;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::netlist::AnalogNetlist;
use crate::analyses::AnalysisContext;
use crate::analyses::ac::AcSolver;
use crate::analyses::dc::DcSolver;
use crate::analyses::noise::NoiseSolver;
use crate::analyses::tf::TransferFunctionSolver;
use crate::analyses::transient::TransientSolver;
use crate::circuit::forceable::ForceableNode;
use crate::circuit::ground::GroundName;


// ---------------------------------------------------------------------------
// CircuitInstance — the instantiated, ready-to-simulate circuit
// ---------------------------------------------------------------------------

/// The instantiated, ready-to-simulate circuit.
///
/// `CircuitInstance` has exactly four jobs (design §6b), and every method
/// below sits under one of them — the impl is grouped into four contracted
/// sections:
///
/// 1. **Circuit state** — read-only views of the built circuit's structure.
/// 2. **Analysis entry** — hand a driver a borrow of the circuit + a
///    [`AnalysisContext`]; uniform shape, one line each.
/// 3. **Live mutation** — host writes to the bound device instances.
/// 4. **Construction** — stays in [`CircuitBuilder`](crate::circuit::builder::CircuitBuilder);
///    this type grows no ad-hoc constructor beyond
///    [`from_netlist`](Self::from_netlist) (the
///    builder's output) and documented re-entry.
pub struct CircuitInstance {
    /// Host-supplied circuit title.
    pub title: String,
    /// Analog unknowns and their netlist references.
    pub netlist: AnalogNetlist,
    /// The bound device instances (the device contract), bound by `build`.
    pub(crate) abi: crate::circuit::bind::BindBound,
    /// What the device instances were bound from.
    pub(crate) recipe: crate::circuit::bind::Recipe,
    /// The name each node was given to `CircuitBuilder::node` (ground excluded).
    pub(crate) node_names: Vec<(String, piperine_analog_solver::netlist::AnalogReference)>,
    is_set_up: bool,
}

impl CircuitInstance {
    // ── Circuit state ────────────────────────────────────────────────────────
    //
    // Read-only views of the built circuit's structure: the analog netlist,
    // the unified net naming layer and the bound device instances.

    /// The analog netlist underlying this circuit.
    pub fn netlist(&self) -> &AnalogNetlist { &self.netlist }

    /// The bound device instances, which `build` binds.
    pub fn bound(&self) -> &crate::circuit::bind::BindBound { &self.abi }
    /// A run error with its unknowns named by the pins and branches of this
    /// circuit; any other error passes through.
    pub(crate) fn name_error(&self, error: piperine_analog_solver::error::AnalogError) -> piperine_analog_solver::error::AnalogError {
        self.abi.name(error)
    }

    /// The bound device instances, mutably.
    /// Kept for a host that mutates the bound device instances between analyses.
    pub fn bound_mut(&mut self) -> &mut crate::circuit::bind::BindBound { &mut self.abi }

    /// The values the device instance at `path` is created with, by param
    /// name: what `CircuitBuilder::device` was given (or a later structural
    /// `set` wrote), which bind hands to the module's `create`. A param absent
    /// here keeps its prototype's default. `None` when no instance has `path`.
    pub fn given(&self, path: &str) -> Option<&[(String, crate::circuit::bind::ParamValue)]> {
        self.recipe.specs.iter().find(|s| s.path == path).map(|s| s.values.as_slice())
    }

    /// Every solved signal in the circuit — analog nodes and analog branch
    /// currents — as one unified `Net` list. A node given a name to
    /// `CircuitBuilder::node` is labelled `v(<name>)`. A design's discrete nets
    /// are the bound plan's (`bound().names.nets`). The row of a node named
    /// [`forceable`](Self::forceable) is the host's, no signal of the circuit: it is not listed.
    pub fn nets(&self) -> Vec<crate::circuit::net::CircuitNet> {
        let mut nets = crate::circuit::net::CircuitNet::analog_nets(&self.netlist);
        let forces = &self.abi.names.forces;
        nets.retain(|net| !forces.iter().any(|force| net.analog_variable() == Some(force.current.variable())));
        for net in &mut nets {
            let named = self.node_names.iter().find(|(_, r)| net.analog_variable() == Some(r.variable()));
            if let Some((name, _)) = named {
                net.relabel(format!("v({name})"));
            }
        }
        nets
    }

    /// The node given `name` to `CircuitBuilder::node`; `None` for a name the
    /// builder was not given (ground's names included).
    pub fn node(&self, name: &str) -> Option<&piperine_analog_solver::netlist::AnalogReference> {
        self.node_names.iter().find(|(n, _)| n == name).map(|(_, r)| r)
    }

    // ── Analysis entry ───────────────────────────────────────────────────────
    //
    // Hand a driver a borrow of the circuit plus a [`Context`]. Uniform shape,
    // one line each — the analysis itself lives in its driver under
    // `crate::analyses`.

    /// Prepares a DC analysis borrowing this circuit.
    pub fn dc(&mut self, context: AnalysisContext) -> crate::circuit::result::Result<DcSolver<'_>> {
        DcSolver::new(self, context)
    }

    /// Prepares an AC analysis borrowing this circuit.
    pub fn ac(&mut self, context: AnalysisContext) -> crate::circuit::result::Result<AcSolver<'_>> {
        AcSolver::new(self, context)
    }

    /// Prepares a transient analysis with the requested time options.
    pub fn transient(
        &mut self,
        transient_options: TransientAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<TransientSolver<'_>> {
        TransientSolver::new(self, transient_options, context)
    }

    /// Prepares a noise analysis with the requested output and sweep.
    pub fn noise(
        &mut self,
        options: NoiseAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<NoiseSolver<'_>> {
        NoiseSolver::new(self, options, context)
    }

    /// Prepares a transfer function analysis with the requested input and output.
    pub fn transfer_function(
        &mut self,
        options: TransferFunctionAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<TransferFunctionSolver<'_>> {
        TransferFunctionSolver::new(self, options, context)
    }

    /// DC sensitivity analysis (`.sens`): `∂(output)/∂(param)` at the
    /// operating point over the restamp path — see
    /// `SensitivitySolver`.
    pub fn sensitivity(
        &mut self,
        options: crate::analyses::finite_difference_sensitivity::SensitivityAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<crate::analyses::finite_difference_sensitivity::SensitivitySolver<'_>> {
        crate::analyses::finite_difference_sensitivity::SensitivitySolver::new(self, options, context)
    }

    /// DC adjoint sensitivity: `∂(output)/∂(param)`
    /// at the operating point from **one** transpose solve of `Jᵀλ = ∂f/∂x`,
    /// combined with each parameter's `∂F/∂p` — see [`AdjointSolver`](crate::analyses::adjoint::AdjointSolver).
    pub fn adjoint(
        &mut self,
        options: crate::analyses::adjoint::AdjointOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<crate::analyses::adjoint::AdjointSolver<'_>> {
        crate::analyses::adjoint::AdjointSolver::new(self, options, context)
    }

    /// Periodic steady state via single shooting — see
    /// `PssSolver`.
    pub fn pss(
        &mut self,
        options: crate::analyses::pss::PssAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<crate::analyses::pss::PssSolver<'_>> {
        crate::analyses::pss::PssSolver::new(self, options, context)
    }

    /// Pole-zero analysis (`.pz`): poles/zeros of the linearized
    /// input→output transfer function — see
    /// [`PoleZeroSolver`](crate::analyses::pz::PoleZeroSolver).
    pub fn pz(
        &mut self,
        options: crate::analyses::pz::PoleZeroOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<crate::analyses::pz::PoleZeroSolver<'_>> {
        crate::analyses::pz::PoleZeroSolver::new(self, options, context)
    }

    /// N-port S-parameter analysis (`.sp`): power-wave scattering matrix
    /// over a frequency sweep — see [`SpSolver`](crate::analyses::sp::SpSolver).
    pub fn sp(
        &mut self,
        options: crate::analyses::sp::SpOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<crate::analyses::sp::SpSolver<'_>> {
        crate::analyses::sp::SpSolver::new(self, options, context)
    }

    // ── Live mutation ────────────────────────────────────────────────────────
    //
    // Host writes to the bound device instances, and the per-run temperature.

    /// Sets the bound devices' temperature once before analysis.
    pub(crate) fn setup_all(&mut self, ctx: &AnalysisContext) -> crate::circuit::result::Result<()> {
        if self.is_set_up { return Ok(()); }
        self.abi.set_temperature(ctx.tolerances.temperature, ctx.tolerances.temperature_given);
        self.is_set_up = true;
        Ok(())
    }

    /// Gives the node named `node` (`CircuitBuilder::node`) a row of its own, through which a host holds it at a voltage
    /// during a transient (`LiveAction::ForceNode`): the circuit is bound again with one unknown more, the last, and
    /// what the host set and wrote before stays. Until the host forces the node the row is `i = 0`, apart from the rest
    /// of the system. Called before a run; a node named twice has one row. `gnd` and a name that is no node are refused,
    /// and nothing changes.
    pub fn forceable(&mut self, node: &str) -> crate::circuit::result::Result<()> {
        if GroundName::names(node) {
            return Err(AnalogError::simple(SolverDomain::Device, format!("`{node}` is the reference node: it cannot be forced")));
        }
        let Some(reference) = self.node(node).cloned() else {
            return Err(AnalogError::simple(SolverDomain::Device, format!("`{node}` cannot be made forceable: no node has that name")));
        };
        if self.recipe.forceable.iter().any(|named| named.node == reference) {
            return Ok(());
        }
        self.recipe.forceable.push(ForceableNode { name: node.to_string(), node: reference });
        match self.rebind() {
            Ok(earlier) => {
                self.abi.take_writes(earlier);
                Ok(())
            }
            Err(error) => {
                self.recipe.forceable.pop();
                Err(error)
            }
        }
    }

    /// Sets the run temperature: the `TEMPERATURE` global holds `t`
    /// from the next analysis on, `TEMPERATURE_GIVEN` says the run set it, and a
    /// device that reads them recomputes.
    pub fn set_temperature(&mut self, t: f64) {
        self.abi.set_temperature(t, true);
    }

    /// Sets `param` of the device instance at `path` to `value` between
    /// analyses (ABI Annex D, §5.2, §9.3, §9.4): the parameter cone runs on
    /// a shadow first. A false `check` refuses the write and nothing changes; a
    /// `RESHAPE`, or a `STRUCTURAL` param, re-creates and re-binds the instances
    /// with the new value (every param keeps its value); otherwise the write is
    /// one of the host's initial writes of every later analysis, and the
    /// analog copy reads it at once.
    pub fn set(
        &mut self,
        path: &str,
        param: &str,
        value: crate::circuit::bind::ParamValue,
    ) -> crate::circuit::result::Result<()> {
        use piperine_digital_solver::engine::EngineShadow;
        let bound = &mut self.abi;
        let (net, bytes) = bound.param_bytes(path, param, &value)?;
        let seed = bytes.clone();
        let shadow = bound
            .digital
            .shadow(net, 0, &bytes)
            .map_err(|e| AnalogError::simple(SolverDomain::Digital, e.to_string()))?;
        let structural = bound.digital.plan().nets[net.0 as usize].structural;
        match shadow {
            EngineShadow::Refused { check } => {
                return Err(AnalogError::simple(
                    SolverDomain::Device,
                    format!("`{path}.{param}`: the write is refused, where condition {check} is false"),
                ));
            }
            EngineShadow::Accept if !structural => {
                bound.host_writes.retain(|(n, _)| *n != net);
                if let Some(slot) = bound.names.slots.get(&net) {
                    bound.analog.set_discrete(*slot, &bytes);
                }
                if !bound.host_changes.iter().any(|(n, _)| *n == net) {
                    let before = bound.digital.read(net).to_vec();
                    bound.host_changes.push((net, before));
                }
                // The idle engine holds the value too, so the next write's `where` reads it.
                if bound.digital.plan().nets[net.0 as usize].param {
                    bound.digital.seed_param(net, &bytes);
                }
                bound.host_writes.push((net, bytes));
            }
            EngineShadow::Accept | EngineShadow::Reshape { .. } => {}
        }
        self.keep_value(path, param, value, seed)?;
        if structural || !matches!(shadow, EngineShadow::Accept) {
            self.rebind()?;
        }
        Ok(())
    }

    /// Keeps `value` of `param` of the instance at `path` in the recipe, so a re-bind places it with it: in the
    /// instance's own values, or for a member of a fused unit as the seed (`seed`, the value's bytes) of the unit's port.
    fn keep_value(&mut self, path: &str, param: &str, value: crate::circuit::bind::ParamValue, seed: Vec<u8>) -> crate::circuit::result::Result<()> {
        if let Some(spec) = self.recipe.specs.iter_mut().find(|s| s.path == path) {
            spec.values.retain(|(n, _)| n != param);
            spec.values.push((param.to_string(), value));
            return Ok(());
        }
        let ports = self.recipe.specs.iter_mut().filter_map(|s| s.fused.as_mut()).flat_map(|fused| fused.params.iter_mut());
        let port = ports.into_iter().find(|p| p.member == path && p.param == param);
        let port = port.ok_or_else(|| AnalogError::simple(SolverDomain::Device, format!("no device instance at `{path}`")))?;
        port.seed = seed;
        Ok(())
    }

    /// Whether a `set` of `param` of the instance at `path` to `value` would be accepted during a
    /// transient, changing nothing: the value must fit the param's layout and pass its
    /// `where`, and the write must not need another shape. The refusal is the error.
    pub fn check_set(&self, path: &str, param: &str, value: &crate::circuit::bind::ParamValue) -> crate::circuit::result::Result<()> {
        use piperine_digital_solver::engine::EngineShadow;
        let bound = &self.abi;
        let (net, bytes) = bound.param_bytes(path, param, value)?;
        match bound.digital.shadow(net, 0, &bytes).map_err(|e| AnalogError::simple(SolverDomain::Digital, e.to_string()))? {
            EngineShadow::Accept => Ok(()),
            EngineShadow::Refused { check } => {
                Err(AnalogError::simple(SolverDomain::Device, format!("`{path}.{param}`: the write is refused, where condition {check} is false")))
            }
            EngineShadow::Reshape { instance } => Err(AnalogError::simple(
                SolverDomain::Device,
                format!("`{path}.{param}`: the write would need instance {instance} in another shape"),
            )),
        }
    }

    /// Whether the host has written the discrete net `net` (its name in the digital plan) before
    /// the run, so that the write is the net's initial value; `false` for a name that is no net.
    pub fn net_written(&self, net: &str) -> bool {
        let bound = &self.abi;
        let Some(at) = bound.digital.plan().net_by_name(net) else { return false };
        bound.host_writes.iter().any(|(id, _)| *id == at)
    }

    /// Writes `value` to the discrete net `net` (its name in the digital plan) between analyses
    /// (ABI Annex D): the net's shadow checks it first, a refusal or a `RESHAPE`
    /// changes nothing, and an accepted write is one of the host's initial writes of every later
    /// analysis, which the analog copy reads at once. The value is encoded in the net's layout,
    /// its value bytes only.
    pub fn write_net(&mut self, net: &str, value: crate::circuit::bind::ParamValue) -> crate::circuit::result::Result<()> {
        use piperine_digital_solver::engine::EngineShadow;
        let bound = &mut self.abi;
        let (id, bytes) = bound.net_bytes(net, &value)?;
        let shadow = bound
            .digital
            .shadow(id, 0, &bytes)
            .map_err(|e| AnalogError::simple(SolverDomain::Digital, e.to_string()))?;
        match shadow {
            EngineShadow::Accept => {
                if !bound.host_changes.iter().any(|(n, _)| *n == id) {
                    let before = bound.digital.read(id).to_vec();
                    bound.host_changes.push((id, before));
                }
                bound.host_writes.retain(|(n, _)| *n != id);
                if let Some(slot) = bound.names.slots.get(&id) {
                    bound.analog.set_discrete(*slot, &bytes);
                }
                bound.host_writes.push((id, bytes));
                Ok(())
            }
            EngineShadow::Refused { check } => {
                Err(AnalogError::simple(SolverDomain::Device, format!("`{net}`: the write is refused, where condition {check} is false")))
            }
            EngineShadow::Reshape { instance } => Err(AnalogError::simple(
                SolverDomain::Device,
                format!("`{net}`: the write would need instance {instance} in another shape"),
            )),
        }
    }

    /// Destroys every device instance and creates and binds them again from
    /// the recipe, over the circuit's own nodes. Returns the binding it replaces.
    fn rebind(&mut self) -> crate::circuit::result::Result<crate::circuit::bind::BindBound> {
        use piperine_analog_solver::netlist::AnalogVariable;
        let recipe = self.recipe.clone();
        // The nodes keep their indices: the builder allocated them before bind.
        let mut nodes: Vec<_> = self
            .netlist
            .all_references()
            .into_iter()
            .filter(|r| r.variable().is_node())
            .cloned()
            .collect();
        nodes.sort_by_key(|r| r.index());
        let mut netlist = AnalogNetlist::new();
        for node in &nodes {
            let AnalogVariable::Node(id) = node.variable().as_ref() else { unreachable!("filtered to nodes") };
            if netlist.connect_node(id.clone()).index() != node.index() {
                return Err(AnalogError::simple(SolverDomain::Device, "a node was allocated after bind; cannot bind again"));
            }
        }
        let bound = crate::circuit::bind::Bind::run(crate::circuit::bind::BindInput {
            specs: recipe.specs,
            arrays: recipe.arrays,
            shared: recipe.shared,
            session: recipe.session,
            netlist: &mut netlist,
            resolution: recipe.resolution,
            microsteps: recipe.microsteps,
            time_point_rule: recipe.time_point_rule,
            temperature: recipe.temperature,
            forceable: recipe.forceable,
        })?;
        self.netlist = netlist;
        Ok(std::mem::replace(&mut self.abi, bound))
    }

    // ── Construction ─────────────────────────────────────────────────────────
    //
    // Construction stays in [`CircuitBuilder`](crate::circuit::builder::CircuitBuilder):
    // devices are built and wired there, and this type grows no ad-hoc
    // constructor beyond the builder's output below and documented re-entry
    // (analyses re-enter solve state via e.g.
    // [`TransientSolver::with_initial_state`](crate::analyses::transient::TransientSolver::with_initial_state);
    // the MD-18 restamp path re-enters via [`set`](Self::set)
    // + a re-run of the analysis — never via a new constructor).

    /// Build a `CircuitInstance` over a netlist and the device instances the
    /// builder bound into it, with the recipe they were bound from.
    pub(crate) fn from_netlist(
        title: impl Into<String>,
        netlist: AnalogNetlist,
        abi: crate::circuit::bind::BindBound,
        recipe: crate::circuit::bind::Recipe,
    ) -> Self {
        Self { title: title.into(), netlist, abi, recipe, node_names: Vec::new(), is_set_up: false }
    }
}
