//! Force and release (§23.1 rule 3): the host lays a value over a discrete carrier, or holds a node at a voltage, whatever
//! drives it, until it lets go.
//!
//! A force is an action like a drive: given before the run, now or at a later time, checked when it is given. The session keeps
//! what was forced and released, by tick and in the order given, so a release that has nothing to let go of is refused.

use piperine_solver::prelude::Seconds;
use piperine_ir::Ir;
use piperine_plan::FusionChoice;
use piperine_solver::prelude::{CircuitInstance, ParamValue, ParamWrite, WriteRefusal};

use super::Session;
use super::host_carrier::HostCarrier;
use super::carrier_write::CarrierWrite;
use crate::failure::Failure;
use crate::gradients::GradientParams;
use crate::host::{ActionTime, SessionAction};
use crate::host_value::HostValue;
use crate::params::Params;
use crate::pins::PinPins;
use crate::probe::Probe;
use crate::request::RequestAnalysis;
use crate::run_control::{At, SessionCall};

/// What a host forces.
#[derive(Debug, Clone, PartialEq)]
enum ForceTarget {
    /// A discrete carrier.
    Carrier(HostCarrier),
    /// The analog node of this path.
    Node(String),
}

impl ForceTarget {
    /// What `path` names, in full or relative to the top: `P0010` for the ground, `E0801` for what is neither a carrier nor a
    /// node.
    fn resolve(ir: &Ir, path: &str) -> Result<ForceTarget, Failure> {
        if let Some(node) = ForceTarget::node(ir, path)? {
            return Ok(ForceTarget::Node(node));
        }
        let carrier = HostCarrier::resolve(ir, path).map(ForceTarget::Carrier);
        carrier.ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{path}` names no carrier, no element of an array of carriers and no node of the design") })
    }

    /// The path of the node `path` names; `None` when it names no node, `P0010` when it is the ground or a node joined to it.
    fn node(ir: &Ir, path: &str) -> Result<Option<String>, Failure> {
        let paths = [path.to_string(), format!("{}.{path}", ir.top().path())];
        if Probe::resolve(ir, ir.top().path(), path).is_ok_and(|probe| probe.is_ground()) {
            return Err(Failure::Host { code: "P0010", message: format!("`{path}` is the ground, the reference of every potential: it cannot be forced") });
        }
        Ok(paths.iter().find_map(|path| ir.node_at(path)).map(|node| node.path().to_string()))
    }
}

/// One force or release the session accepted.
#[derive(Debug, Clone)]
pub(crate) struct ForceMark {
    /// What it is of.
    target: ForceTarget,
    /// The tick it takes effect at.
    tick: i64,
    /// Whether it forces; a release does not.
    holds: bool,
}

impl Session {
    /// Lets the host force the node `node` (in full or relative to the top) later: said before the run, because the circuit
    /// gets one unknown more. `P0010` for `gnd`, `E0801` for a path that names no node, `P0012` once the session has run; each
    /// leaves the session as it was.
    pub fn forceable(&mut self, node: &str) -> Result<(), Failure> {
        self.admit(SessionCall::Forceable)?;
        let path = ForceTarget::node(self.ir(), node)?.ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{node}` names no node of the design") })?;
        if self.forceable_nodes.contains(&path) {
            return Ok(());
        }
        let circuit = self.circuit.as_mut().ok_or_else(Session::ran)?;
        circuit.forceable(&path).map_err(|error| Failure::Backend(format!("`{node}` cannot be made forceable: {error}")))?;
        self.forceable_nodes.push(path);
        Ok(())
    }

    /// Forces the carrier, the element of a carrier array or the forceable node `path` to `value` from `at` until its release:
    /// a carrier has the value from microstep 0 of the time given, whatever its drives write, and a node, given a real, is held
    /// by a potential source to `gnd` from the first step after it. A second force replaces the first.
    ///
    /// `E0801` for a path that names no carrier and no node, `P0013` for a node `forceable` did not name, `E0802` for a value of
    /// another type (`E0702` for a pattern that is none), `E0806` for a time already past or after the stop, `P0010` for a run
    /// that is no transient or that has `gradients`, `P0014` for a carrier in a run that started fused; each leaves the session
    /// as it was.
    pub fn force(&mut self, path: &str, value: HostValue, at: At) -> Result<(), Failure> {
        self.admit(SessionCall::Force)?;
        let named = format!("the force of `{path}`");
        self.gradients.refuse(&named, GradientParams::CUT_OFF)?;
        Session::not_before(at, &named)?;
        let target = self.force_target(path)?;
        let action = match &target {
            ForceTarget::Node(node) => SessionAction::ForceNode { node: node.clone(), value: Session::potential(path, &value)? },
            ForceTarget::Carrier(carrier) => {
                let bytes = CarrierWrite { ir: self.ir(), name: path, role: "carrier", value_type: &carrier.value_type }.bytes(&value)?;
                SessionAction::Force { carrier: carrier.clone(), bytes }
            }
        };
        let time = self.action_time(at, &named)?;
        if let ForceTarget::Carrier(_) = &target {
            self.refuse_fused(&named)?;
        }
        self.act_on(target, action, time, named, true)
    }

    /// Releases what `force` holds at `path`: a carrier takes the value its drives give, a node is let go. `P0010` when nothing
    /// is forced there and no force is scheduled before `at`; the other refusals are those of `force`.
    pub fn release(&mut self, path: &str, at: At) -> Result<(), Failure> {
        self.admit(SessionCall::Release)?;
        let named = format!("the release of `{path}`");
        self.gradients.refuse(&named, GradientParams::CUT_OFF)?;
        Session::not_before(at, &named)?;
        let target = self.force_target(path)?;
        let time = self.action_time(at, &named)?;
        if !self.is_forced(&target, self.tick_of(time)?) {
            return Err(Failure::Host { code: "P0010", message: format!("{named} has nothing to release: `{path}` is not forced then, and no force of it is scheduled before") });
        }
        let action = match &target {
            ForceTarget::Node(node) => SessionAction::ReleaseNode { node: node.clone() },
            ForceTarget::Carrier(carrier) => SessionAction::Release { carrier: carrier.clone() },
        };
        self.act_on(target, action, time, named, false)
    }

    /// Whether a carrier is forced, or will be: a run that starts so is not fused (`FusionOff::Interactive`).
    pub(crate) fn forces_a_carrier(&self) -> bool {
        self.force_marks.iter().any(|mark| matches!(mark.target, ForceTarget::Carrier(_)))
    }

    /// The nets the host wrote on `circuit`, by name, each with its bytes, the ones that hold a param left out: those are the
    /// session's table's.
    pub(crate) fn written_nets(circuit: &CircuitInstance) -> Vec<(String, Vec<u8>)> {
        let bound = circuit.bound();
        let written = bound.host_writes.iter().filter(|(net, _)| !net.is_param_field() && !bound.names.params.values().any(|held| held == net));
        written.map(|(net, bytes)| (bound.digital.plan().net_name(*net), bytes.clone())).collect()
    }

    /// The session's design bound again as `fusion` says, with everything the host said before the run: the forceable nodes, the
    /// params, the values `written` of its nets and the nodeset. The params are given from the session's table: a circuit that
    /// gained a forceable node keeps the ones set before in its recipe, and no more among its writes.
    pub(crate) fn bound_again(&mut self, written: Vec<(String, Vec<u8>)>, fusion: FusionChoice) -> Result<CircuitInstance, Failure> {
        let mut circuit = Session::circuit_of(&self.design, &self.spec().options, fusion)?;
        self.given_again(written, &mut circuit)?;
        self.seed_again(&circuit)?;
        Ok(circuit)
    }

    /// Gives `to` the forceable nodes, the params of the session's table and the values `written` of its nets.
    fn given_again(&self, written: Vec<(String, Vec<u8>)>, to: &mut CircuitInstance) -> Result<(), Failure> {
        let refused = |what: &str, error: String| Failure::Backend(format!("{what} cannot be given again to the circuit of an interactive run: {error}"));
        for node in &self.forceable_nodes {
            to.forceable(node).map_err(|error| refused(&format!("the forceable node `{node}`"), error.to_string()))?;
        }
        self.params_again(to)?;
        for (name, bytes) in written {
            to.write_net(&name, ParamValue::Bytes(bytes)).map_err(|error| refused(&format!("the value of `{name}`"), error.to_string()))?;
        }
        Ok(())
    }

    /// Writes to `to`, all together, every param of the session's table a pin of it holds and whose value is not the one the
    /// design elaborated to: each `where` is judged on the values the session holds, as when it opened.
    fn params_again(&self, to: &mut CircuitInstance) -> Result<(), Failure> {
        let fresh = Params::with_plan(self.ir(), self.params.plan().clone());
        let mut writes = Vec::new();
        for instance in self.ir().instances() {
            for param in instance.body().params() {
                let (path, name) = (instance.path(), param.name.as_str());
                let Some(standing) = self.params.standing(path, name).filter(|_| to.holds(path, name)) else { continue };
                if fresh.standing(path, name).is_none_or(|elaborated| elaborated.param_value() != standing.param_value()) {
                    writes.push(ParamWrite { path: path.to_string(), param: name.to_string(), value: standing.param_value() });
                }
            }
        }
        let refused = |why: String| Failure::Backend(format!("the params cannot be set again on the circuit of an interactive run: {why}"));
        to.set_together(&writes).map_err(|refusal| match refusal {
            WriteRefusal::Where { check } => refused(format!("where condition {check} is false")),
            WriteRefusal::Reshape { instance } => refused(format!("instance {instance} would need another shape")),
            WriteRefusal::Value { error, .. } | WriteRefusal::Failed(error) => refused(error.to_string()),
        })
    }

    /// `P0014` for `action`, which waits on or forces a carrier or a stream, in a run that holds a fused unit: the unit runs
    /// several microsteps in one call, and the host sees none between.
    pub(crate) fn refuse_fused(&self, action: &str) -> Result<(), Failure> {
        if !self.transient().is_some_and(|transient| transient.digital_plan().holds_units()) {
            return Ok(());
        }
        let way_out = "run it with the option `fusion` off (`RequestOptions::fusion`), or give the wait or the force before the run";
        Err(Failure::Host { code: "P0014", message: format!("{action} is refused: the run started fused, and a fused unit shows no microstep to a host; {way_out}") })
    }

    /// What `path` names to be forced: `P0010` for a run that is no transient, `P0013` for a node `forceable` did not name.
    fn force_target(&self, path: &str) -> Result<ForceTarget, Failure> {
        let target = ForceTarget::resolve(self.ir(), path)?;
        if !matches!(self.spec().analysis, RequestAnalysis::Transient { .. }) {
            return Err(Failure::Host { code: "P0010", message: format!("`{path}` is forced and released in a `transient` run: this run is `{}`", self.spec().analysis.name()) });
        }
        if matches!(&target, ForceTarget::Node(node) if !self.forceable_nodes.contains(node)) {
            return Err(Failure::Host { code: "P0013", message: format!("the node `{path}` was not named before the run: call `forceable(\"{path}\")` first") });
        }
        Ok(target)
    }

    /// The voltage `value` holds the node `path` at: `E0802` for anything but a finite real.
    fn potential(path: &str, value: &HostValue) -> Result<f64, Failure> {
        match value {
            HostValue::Real(potential) if potential.is_finite() => Ok(*potential),
            _ => Err(Failure::Host { code: "E0802", message: format!("`{path}` is a node: the value {value:?} is not a potential, a finite real") }),
        }
    }

    /// Does the checked `action` on `target` and keeps that it was done.
    fn act_on(&mut self, target: ForceTarget, action: SessionAction, time: ActionTime, named: String, holds: bool) -> Result<(), Failure> {
        let tick = self.tick_of(time)?;
        self.act(action, time, named)?;
        self.drop_past_marks(&target);
        self.force_marks.push(ForceMark { target, tick, holds });
        Ok(())
    }

    /// Forgets what was done to `target` before the last mark in effect now: no question is asked of a time already past, so a
    /// host that forces and releases at every stop keeps no more than what is still to come.
    fn drop_past_marks(&mut self, target: &ForceTarget) {
        let now = self.transient().map_or(i64::MIN, |transient| transient.at().tick);
        let is_past = |mark: &ForceMark| &mark.target == target && mark.tick <= now;
        let last = self.force_marks.iter().enumerate().filter(|(_, mark)| is_past(mark)).max_by_key(|(_, mark)| mark.tick).map(|(place, _)| place);
        let mut place = 0;
        self.force_marks.retain(|mark| {
            let is_kept = !is_past(mark) || Some(place) == last;
            place += 1;
            is_kept
        });
    }

    /// Whether the host has the node `path` forced when the run starts.
    pub(super) fn is_forced_at_start(&self, path: &str) -> bool {
        self.is_forced(&ForceTarget::Node(path.to_string()), 0)
    }

    /// Whether `target` is forced at `tick`, every force and release given for then or before done.
    fn is_forced(&self, target: &ForceTarget, tick: i64) -> bool {
        // of two at one tick the last given stands
        let last = self.force_marks.iter().filter(|mark| &mark.target == target && mark.tick <= tick).max_by_key(|mark| mark.tick);
        last.is_some_and(|mark| mark.holds)
    }

    /// The tick `time` falls at; the first of all for an action before the run.
    fn tick_of(&self, time: ActionTime) -> Result<i64, Failure> {
        let now = self.transient().map_or(i64::MIN, |transient| transient.at().tick);
        let ActionTime::Later(seconds) = time else { return Ok(now) };
        let plan = self.digital_plan().ok_or_else(Session::ran)?;
        plan.resolution.tick_of(seconds).map(|tick| tick.0).map_err(|error| Failure::Host { code: "E0806", message: format!("{seconds} is no time of the run: {error}", seconds = Seconds(seconds)) })
    }
}
