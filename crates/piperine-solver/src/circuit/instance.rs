//! `CircuitInstance` — the built, simulatable circuit: owns the bound device
//! instances behind four contracted responsibilities (circuit state, analysis
//! entry, live mutation; construction stays in `CircuitBuilder`).
use crate::analyses::noise::NoiseAnalysisOptions;
use crate::analyses::tf::TransferFunctionAnalysisOptions;
use crate::analyses::transient::TransientAnalysisOptions;
use piperine_analog_solver::device::SolveEnvironment;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::netlist::AnalogNetlist;
use piperine_digital_solver::net::DigitalNetId;
use crate::analyses::AnalysisContext;
use crate::analyses::ac::AcSolver;
use crate::analyses::dc::DcSolver;
use crate::analyses::noise::NoiseSolver;
use crate::analyses::tf::TransferFunctionSolver;
use crate::analyses::transient::TransientSolver;
use crate::circuit::forceable::ForceableNode;
use crate::circuit::ground::GroundName;
use crate::protocol::CrossingSide;


/// The sizes of the linear system one Newton iteration of a circuit stamps and solves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinearSystemCounts {
    /// The unknowns of the solution.
    pub unknowns: usize,
    /// Those the solver defines by their own equation (§17.1 rule 1).
    pub defined: usize,
    /// The order of the matrix a Newton solve factors: the unknowns but the outputs of terms (ABI §6.1.3).
    pub solved: usize,
    /// The matrix positions the declared terms and partials reach.
    pub positions: usize,
    /// The stamps of one assembly, those of the right side among them.
    pub stamps: usize,
}

/// One param of a write: the instance's path, the param and its value.
#[derive(Debug, Clone)]
pub struct ParamWrite {
    /// The path of the instance.
    pub path: String,
    /// The param.
    pub param: String,
    /// The value it takes.
    pub value: crate::circuit::bind::ParamValue,
}

/// Why a write of several params was refused; none of them was written.
#[derive(Debug)]
pub enum WriteRefusal {
    /// The value at `index` of the writes is none the param takes, or no pin holds the param.
    Value {
        /// The place of the write among those given.
        index: usize,
        /// What refused it.
        error: AnalogError,
    },
    /// A `where` is false over the final values: the path of its check pin.
    Where {
        /// The check pin that read false.
        check: String,
    },
    /// A check before the run only: the writes would give an instance another shape.
    Reshape {
        /// The path of that instance.
        instance: String,
    },
    /// The circuit could not take the write.
    Failed(AnalogError),
}

impl WriteRefusal {
    /// This refusal of the single write `write`, as the error a `set` of one param gives.
    pub(crate) fn of(self, write: &ParamWrite) -> AnalogError {
        match self {
            WriteRefusal::Value { error, .. } | WriteRefusal::Failed(error) => error,
            WriteRefusal::Where { check } => AnalogError::simple(SolverDomain::Device, format!("`{}.{}`: the write is refused, where condition {check} is false", write.path, write.param)),
            WriteRefusal::Reshape { instance } => AnalogError::simple(SolverDomain::Device, format!("`{}.{}`: the write would need instance {instance} in another shape", write.path, write.param)),
        }
    }

    /// This refusal of `writes`, made as one, as an error that names the params.
    pub(crate) fn of_all(self, writes: &[ParamWrite]) -> AnalogError {
        if let [write] = writes {
            return self.of(write);
        }
        let named = writes.iter().map(|write| format!("`{}.{}`", write.path, write.param)).collect::<Vec<_>>().join(", ");
        match self {
            WriteRefusal::Value { error, .. } | WriteRefusal::Failed(error) => error,
            WriteRefusal::Where { check } => AnalogError::simple(SolverDomain::Device, format!("{named}: the write is refused, where condition {check} is false")),
            WriteRefusal::Reshape { instance } => AnalogError::simple(SolverDomain::Device, format!("{named}: the write would need instance {instance} in another shape")),
        }
    }
}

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
    /// The temperature the host set for the analyses whose context gives none, kelvin.
    host_temperature: Option<f64>,
}

/// How many copies of bytes the param nets of a circuit's instances have between them: instances whose params hold
/// the same values share one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamBlockCopies {
    /// Those the digital engine holds.
    pub digital: usize,
    /// Those the analog assembly holds.
    pub analog: usize,
}

impl CircuitInstance {
    /// How many copies of bytes the param nets have now.
    pub fn param_block_copies(&self) -> ParamBlockCopies {
        ParamBlockCopies { digital: self.abi.digital.distinct_param_blocks(), analog: self.abi.analog.distinct_param_blocks() }
    }

    /// Sets the threads the analog devices are evaluated on.
    pub fn set_workers(&mut self, workers: piperine_analog_solver::device::Workers) {
        self.abi.analog.set_workers(workers);
    }

    // ── Circuit state ────────────────────────────────────────────────────────
    //
    // Read-only views of the built circuit's structure: the analog netlist,
    // the unified net naming layer and the bound device instances.

    /// The analog netlist underlying this circuit.
    pub fn netlist(&self) -> &AnalogNetlist { &self.netlist }

    /// The value of term `term` of instance `instance` as a side of a crossing the host waits for; `None` for a term the circuit
    /// does not have.
    pub fn term_side(&self, instance: &str, term: &str) -> Option<CrossingSide> {
        self.abi.analog.term_index(instance, term).ok().map(|(instance, term)| CrossingSide::Term(instance, term))
    }

    /// Whether a run evaluates the analog functions: there is an unknown to solve for or, in a circuit whose every node is explicit
    /// (Part II §6 rule 19), something the run is told of them: a trace, a crossing, a step bound, the fault of one that writes
    /// nothing, or an operating-point variable where the host reads one (`reads_variables`).
    pub(crate) fn evaluates_analog(&self, reads_variables: bool) -> bool {
        reads_variables || self.netlist.max_index().is_some() || self.abi.analog.reports()
    }

    /// The bound device instances, which `build` binds.
    pub fn bound(&self) -> &crate::circuit::bind::BindBound { &self.abi }
    /// A run error with its unknowns named by the pins and branches of this
    /// circuit; any other error passes through.
    pub(crate) fn name_error(&self, error: piperine_analog_solver::error::AnalogError) -> piperine_analog_solver::error::AnalogError {
        self.abi.name(error)
    }

    /// The sizes of the linear system, from one assembly of the circuit at the zero iterate.
    pub fn linear_system_counts(&mut self) -> crate::circuit::result::Result<LinearSystemCounts> {
        let unknowns = self.netlist.max_index().map_or(0, |index| index + 1);
        let analog = &mut self.abi.analog;
        let at = SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: 1e-12, source_scale: 1.0 };
        let stamps = analog.assemble_dc(&vec![0.0; unknowns], at)?.len();
        let (defined, positions) = (analog.plan().defined_unknowns().len(), analog.plan().pattern().len());
        Ok(LinearSystemCounts { unknowns, defined, solved: unknowns - analog.plan().outputs().len(), positions, stamps })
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
    /// operating point, carried through its solve — see
    /// `SensitivitySolver`.
    pub fn sensitivity(
        &mut self,
        options: crate::analyses::dc_sensitivity::SensitivityAnalysisOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<crate::analyses::dc_sensitivity::SensitivitySolver<'_>> {
        crate::analyses::dc_sensitivity::SensitivitySolver::new(self, options, context)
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

    /// Sets the bound devices' temperature before each analysis: the one `ctx` gives, else the one the host set, else the
    /// default of `ctx`. An analysis at the temperature of the one before writes nothing.
    pub(crate) fn setup_all(&mut self, ctx: &AnalysisContext) -> crate::circuit::result::Result<()> {
        let of_context = (ctx.tolerances.temperature, ctx.tolerances.temperature_given);
        let wanted = match self.host_temperature {
            Some(kelvin) if !ctx.tolerances.temperature_given => (kelvin, true),
            _ => of_context,
        };
        if self.recipe.run_temperature != Some(wanted) {
            self.say_temperature(wanted.0, wanted.1);
        }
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
        self.rebind().inspect_err(|_| {
            self.recipe.forceable.pop();
        })
    }

    /// Sets the run temperature: the `TEMPERATURE` global holds `t`
    /// from the next analysis on, `TEMPERATURE_GIVEN` says the run set it, and a
    /// device that reads them recomputes.
    pub fn set_temperature(&mut self, t: f64) {
        self.host_temperature = Some(t);
        self.say_temperature(t, true);
    }

    /// Writes the run's temperature `t`, which the run gave or not (`given`), and keeps it in the recipe, so a circuit
    /// bound again runs at it.
    fn say_temperature(&mut self, t: f64, given: bool) {
        self.recipe.run_temperature = Some((t, given));
        self.abi.set_temperature(t, given);
    }

    /// Sets `param` of the device instance at `path` to `value` between
    /// analyses (ABI Annex D, §5.2, §9.3, §9.4): the parameter cone runs on
    /// a shadow first. A false `check` refuses the write and nothing changes; a
    /// `RESHAPE`, or a `STRUCTURAL` param, re-creates and re-binds the instances
    /// with the new value: every param, the run's temperature and every net the
    /// host wrote keep their values, and when a written net is not in the new
    /// structure the `set` is refused, naming it, and nothing changes. Otherwise the write is
    /// one of the host's initial writes of every later analysis, and the
    /// analog copy reads it at once.
    pub fn set(
        &mut self,
        path: &str,
        param: &str,
        value: crate::circuit::bind::ParamValue,
    ) -> crate::circuit::result::Result<()> {
        let write = ParamWrite { path: path.to_string(), param: param.to_string(), value };
        self.set_together(std::slice::from_ref(&write)).map_err(|refusal| refusal.of(&write))
    }

    /// [`CircuitInstance::set`] of several params that are one write (§23.1 rule 6): every value is put in place on one
    /// shadow, each `where` they reach is judged once over the final values, in whatever order they are listed, and only
    /// then are they written. A refusal writes none of them. The instances are re-created once, however many writes need it.
    pub fn set_together(&mut self, writes: &[ParamWrite]) -> std::result::Result<(), WriteRefusal> {
        use piperine_digital_solver::engine::EngineShadow;
        let (targets, shadow) = self.shadowed(writes)?;
        let bound = &mut self.abi;
        let reshaped = match shadow {
            EngineShadow::Refused { check } => return Err(WriteRefusal::Where { check }),
            EngineShadow::Reshape { .. } => true,
            EngineShadow::Accept => targets.iter().any(|(net, _)| bound.digital.plan().is_structural(*net)),
        };
        if !reshaped {
            for (net, bytes) in &targets {
                bound.take_write(*net, bytes.clone());
            }
        }
        let recipe = reshaped.then(|| self.recipe.clone());
        for (write, (_, seed)) in writes.iter().zip(targets) {
            self.keep_value(&write.path, &write.param, write.value.clone(), seed).map_err(WriteRefusal::Failed)?;
        }
        if let Some(recipe) = recipe
            && let Err(refused) = self.rebind()
        {
            self.recipe = recipe;
            return Err(WriteRefusal::Failed(refused));
        }
        Ok(())
    }

    /// Whether `param` of the instance at `path` is a param a host writes and `value` fits its layout; its `where` is not judged.
    pub fn check_fits(&self, path: &str, param: &str, value: &crate::circuit::bind::ParamValue) -> crate::circuit::result::Result<()> {
        self.abi.param_bytes(path, param, value).map(|_| ())
    }

    /// The net and the bytes of each of `writes`, and the answer of one shadow of them all.
    fn shadowed(&self, writes: &[ParamWrite]) -> std::result::Result<(Vec<(DigitalNetId, Vec<u8>)>, piperine_digital_solver::engine::EngineShadow), WriteRefusal> {
        let bound = &self.abi;
        let targets = writes
            .iter()
            .enumerate()
            .map(|(index, write)| bound.param_bytes(&write.path, &write.param, &write.value).map_err(|error| WriteRefusal::Value { index, error }))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let judged: Vec<(DigitalNetId, u32, &[u8])> = targets.iter().map(|(net, bytes)| (*net, 0, bytes.as_slice())).collect();
        let shadow = bound.digital.shadow_together(&judged).map_err(|error| WriteRefusal::Failed(AnalogError::simple(SolverDomain::Digital, error.to_string())))?;
        Ok((targets, shadow))
    }

    /// Keeps `value` of `param` of the instance at `path` in the recipe, so a re-bind places it with it: in the
    /// instance's own values, or for a member of a fused unit as
    /// the seed (`seed`, the value's bytes) of the unit's port.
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

    /// Whether `writes`, one write of several params, would be accepted during a transient, changing nothing: each value
    /// must fit its param's layout, each `where` is judged over the final values, and no instance may need another shape.
    pub fn check_together(&self, writes: &[ParamWrite]) -> std::result::Result<(), WriteRefusal> {
        use piperine_digital_solver::engine::EngineShadow;
        match self.shadowed(writes)?.1 {
            EngineShadow::Accept => Ok(()),
            EngineShadow::Refused { check } => Err(WriteRefusal::Where { check }),
            EngineShadow::Reshape { instance } => Err(WriteRefusal::Reshape { instance }),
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
        let (id, bytes) = self.abi.net_bytes(net, &value)?;
        self.abi.write_checked(net, id, bytes.clone())?;
        // a param's value lives in the recipe, whichever call wrote it
        if self.abi.digital.plan().is_param(id) {
            let holder = self.abi.names.param_holder(id);
            if let Some((path, param)) = holder {
                return self.keep_value(&path, &param, value, bytes);
            }
        }
        Ok(())
    }

    /// Destroys every device instance and creates and binds them again from
    /// the recipe, over the circuit's own nodes. What the host said before stays: the run's temperature, and every net it
    /// wrote. An error leaves the binding as it was.
    fn rebind(&mut self) -> crate::circuit::result::Result<()> {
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
        let run_temperature = recipe.run_temperature;
        let mut bound = crate::circuit::bind::Bind::run(crate::circuit::bind::BindInput { recipe, netlist: &mut netlist })?;
        if let Some((t, given)) = run_temperature {
            bound.set_temperature(t, given);
        }
        bound.keep_writes(&self.abi)?;
        bound.names.nodes = std::mem::take(&mut self.abi.names.nodes);
        bound.names.node_unknowns = std::mem::take(&mut self.abi.names.node_unknowns);
        self.netlist = netlist;
        self.abi = bound;
        Ok(())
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
        Self { title: title.into(), netlist, abi, recipe, node_names: Vec::new(), host_temperature: None }
    }
}
