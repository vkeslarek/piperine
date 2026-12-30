//! Host sources on a top's node ports (§8.1.14, §23.1 rule 1).
//!
//! A node port of the top has no driver inside the design, so the host gives it one: a
//! [`NodeSource`], a potential source between the port and `gnd` with a DC value and an optional AC
//! stimulus. The elaborator placed the source as the instance `<top>.<port>.source` of the IR body
//! `HostSource` (`piperine_language::elaboration::HostSourceParam`), so a source is the host setting that
//! instance's params before the run: no new mechanism, the `set` of §23.1 rule 4. A run that
//! starts with a node port the host never gave a source is refused (`E0810`).
//!
//! A piecewise-linear waveform is a schedule of timed sets of the segment params (`t0`, `v0`, `t1`,
//! `v1` of corner `k` and `k + 1`, design D9): each corner is a time point (§15.2) and the value
//! is exact on the segment, so a transient lands on every corner. A jump is a timed set with
//! `v0 = v1`.

use piperine_solver::prelude::Seconds;
use std::collections::BTreeMap;

use piperine_ir::{CarrierRole, Ir, NodeRole};
use piperine_language::elaboration::HostSourceParam;

use crate::failure::Failure;
use crate::gradients::GradientParams;
use crate::host_value::HostValue;
use crate::request::RequestAnalysis;
use crate::run_control::{At, SessionCall};
use crate::session::Session;

/// The potential the host holds on one node port of the top, against `gnd` (§23.1 rule 1).
#[derive(Debug, Clone, PartialEq)]
pub struct NodeSource {
    /// The value at the operating point and wherever no waveform says otherwise, in volts or the
    /// port's potential unit.
    pub dc: f64,
    /// The AC stimulus an `ac` analysis takes: magnitude and phase in radians (§14.3.1).
    pub ac: Option<(f64, f64)>,
    /// The corners `(time, value)` of a piecewise-linear waveform, strictly increasing in time;
    /// empty for a source that holds `dc`. Before the first corner the source holds `dc`, after
    /// the last it holds the last value.
    pub corners: Vec<(f64, f64)>,
}

/// One set of a param of a source instance, due at `at` (§23.1 rule 4).
#[derive(Debug, Clone, Copy, PartialEq)]
struct SegmentSet {
    /// The param of the source instance that is set.
    param: HostSourceParam,
    /// The value it takes.
    value: f64,
    /// The time the set is due, in seconds.
    at: f64,
}

impl NodeSource {
    /// A source of the DC value `dc` and no AC stimulus.
    pub fn dc(dc: f64) -> NodeSource {
        NodeSource { dc, ac: None, corners: Vec::new() }
    }

    /// The same source with the AC stimulus `magnitude` at `phase` radians.
    /// Kept for a Rust host that gives a source an `ac` magnitude (`tests/host_sources.rs`).
    pub fn with_ac(self, magnitude: f64, phase: f64) -> NodeSource {
        NodeSource { ac: Some((magnitude, phase)), ..self }
    }

    /// The same source with the piecewise-linear waveform through `corners`.
    /// Kept for a Rust host that gives a source corners (`tests/host_sources.rs`).
    pub fn with_corners(self, corners: Vec<(f64, f64)>) -> NodeSource {
        NodeSource { corners, ..self }
    }

    /// The params of the source instance this source sets, each with its value.
    fn params(&self) -> [(HostSourceParam, f64); 4] {
        let (magnitude, phase) = self.ac.unwrap_or((0.0, 0.0));
        [(HostSourceParam::Potential0, self.dc), (HostSourceParam::Potential1, self.dc), (HostSourceParam::Magnitude, magnitude), (HostSourceParam::Phase, phase)]
    }

    /// `E0802` when a value of the source is not a finite number or the corners do not increase
    /// strictly in time; nothing is set then.
    fn refuse_malformed(&self, port: &str) -> Result<(), Failure> {
        let refused = |message: String| Failure::Host { code: "E0802", message };
        if let Some((param, value)) = self.params().iter().find(|(_, value)| !value.is_finite()) {
            return Err(refused(format!("the source of `{port}` gives `{}` the value {value}, which is not a finite number", param.name())));
        }
        if let Some((time, value)) = self.corners.iter().find(|(time, value)| !time.is_finite() || !value.is_finite()) {
            return Err(refused(format!("the corner ({time}, {value}) of the source of `{port}` is not a finite point")));
        }
        match self.corners.windows(2).find(|pair| pair[1].0 <= pair[0].0) {
            Some(pair) => {
                let [first, next] = Seconds::apart(pair[0].0, pair[1].0);
                Err(refused(format!("the corners of the source of `{port}` are not strictly increasing in time: {first} is followed by {next}")))
            }
            None => Ok(()),
        }
    }

    /// The sets that turn the waveform into segments, in time order: at corner `k` the segment
    /// from corner `k` to `k + 1`, and at the last corner a hold of its value (`t1` one second
    /// on). A corner past `stop` is never reached and gives no set (§23.1 rule 4).
    fn segments(&self, stop: f64) -> Vec<SegmentSet> {
        let mut sets = Vec::new();
        for (k, (time, value)) in self.corners.iter().enumerate() {
            if *time > stop {
                break;
            }
            let (next_time, next_value) = self.corners.get(k + 1).copied().unwrap_or((time + 1.0, *value));
            for (param, value) in [(HostSourceParam::Time0, *time), (HostSourceParam::Potential0, *value), (HostSourceParam::Time1, next_time), (HostSourceParam::Potential1, next_value)] {
                sets.push(SegmentSet { param, value, at: *time });
            }
        }
        sets
    }
}

/// The node ports of the top the host has given a source so far.
#[derive(Debug, Default)]
pub(crate) struct NodeSources {
    /// Each such port, by its name in the top, with its source: the corners after the stop are scheduled when the stop moves.
    driven: BTreeMap<String, NodeSource>,
}

impl NodeSources {
    /// Records that the host gave the node port `port` (its name in the top) `source`.
    fn mark(&mut self, port: &str, source: NodeSource) {
        self.driven.insert(port.to_string(), source);
    }

    /// `E0810` naming the first node port of `ir`'s top without a source: a run needs every one
    /// (§23.1 rule 1).
    pub(crate) fn require_all(&self, ir: &Ir) -> Result<(), Failure> {
        let top = ir.top();
        let undriven = top.body().nodes().iter().filter(|node| node.role == NodeRole::Port).find(|node| !self.driven.contains_key(&node.name));
        match undriven {
            Some(node) => Err(Failure::Host { code: "E0810", message: format!("the node port `{}` of the top `{}` has no host source: give it one with `Session::source` before the run", node.name, top.path()) }),
            None => Ok(()),
        }
    }

    /// The sets of `source`'s corners on a run of `analysis`: `P0010` when the run has no time to
    /// land on, `E0806` for a corner before the start.
    fn schedule(source: &NodeSource, port: &str, analysis: &RequestAnalysis) -> Result<Vec<SegmentSet>, Failure> {
        if source.corners.is_empty() {
            return Ok(Vec::new());
        }
        let RequestAnalysis::Transient { stop, .. } = analysis else {
            return Err(Failure::Host { code: "P0010", message: format!("the source of `{port}` has corners: only a `transient` run has a time to land on, this run is `{}`", analysis.name()) });
        };
        if let Some((time, _)) = source.corners.iter().find(|(time, _)| *time < 0.0) {
            return Err(Failure::Host { code: "E0806", message: format!("the corner of the source of `{port}` at {time} is a time already past", time = Seconds(*time)) });
        }
        Ok(source.segments(*stop))
    }

    /// Whether `port` (as written or `<top>.<port>`) names a node port of the top.
    pub(crate) fn is_node_port(ir: &Ir, port: &str) -> bool {
        NodeSources::node_port(ir, port).is_ok()
    }

    /// The name in the top of the node port `port` (as written or `<top>.<port>`): `E0804` for a
    /// discrete port, which is driven with `drive`, `E0801` for a path that names no port.
    pub(crate) fn node_port(ir: &Ir, port: &str) -> Result<String, Failure> {
        let top = ir.top();
        let short = port.strip_prefix(&format!("{}.", top.path())).unwrap_or(port);
        let body = top.body();
        if body.nodes().iter().any(|node| node.role == NodeRole::Port && node.name == short) {
            return Ok(short.to_string());
        }
        if body.carriers().iter().any(|carrier| carrier.name == short && !matches!(carrier.role, CarrierRole::Reached | CarrierRole::Internal)) {
            return Err(Failure::Host { code: "E0804", message: format!("`{port}` is a discrete carrier of the top: a host source drives a node port, use `drive` for a discrete `in` port") });
        }
        Err(Failure::Host { code: "E0801", message: format!("`{port}` names no node port of the top `{}`", top.path()) })
    }
}

impl Session {
    /// Gives the node port `port` of the top (as written or relative to the top) the source
    /// `source` before the run: the DC value at the operating point and the AC stimulus an `ac`
    /// analysis uses (§23.1 rule 1); with corners, the piecewise-linear waveform a transient lands
    /// on at every corner. A later call replaces the earlier one. `E0801` for a path that names no
    /// node port, `E0804` for a discrete port, `E0802` for a value that is not finite or corners
    /// that do not increase strictly in time, `E0806` for a corner before the start, `P0010` for
    /// corners on a run that is not a transient or that has `gradients`; a session that has run is refused; each refusal
    /// leaves the session as it was.
    pub fn source(&mut self, port: &str, source: NodeSource) -> Result<(), Failure> {
        self.admit(SessionCall::Source)?;
        let name = NodeSources::node_port(self.ir(), port)?;
        source.refuse_malformed(port)?;
        let schedule = NodeSources::schedule(&source, port, &self.spec().analysis)?;
        if schedule.iter().any(|set| set.at > 0.0) {
            self.gradients.refuse(&format!("the source of `{port}` with corners after the start"), GradientParams::TWO_VALUES)?;
        }
        let instance = self.source_instance(&name);
        for (param, value) in source.params() {
            self.set(&format!("{instance}.{}", param.name()), HostValue::Real(value), At::Start)?;
        }
        for set in schedule {
            self.set(&format!("{instance}.{}", set.param.name()), HostValue::Real(set.value), At::Time(set.at))?;
        }
        self.sources.mark(&name, source);
        Ok(())
    }

    /// Schedules the corners of the host's sources that lie after `before`, the stop as it was, and not after `stop`, the one
    /// it moved to: a run that goes on follows the waveform it was given.
    pub(crate) fn schedule_corners(&mut self, before: f64, stop: f64) -> Result<(), Failure> {
        let mut sets = Vec::new();
        for (port, source) in &self.sources.driven {
            let instance = self.source_instance(port);
            sets.extend(source.segments(stop).into_iter().filter(|set| set.at > before).map(|set| (format!("{instance}.{}", set.param.name()), set)));
        }
        for (path, set) in sets {
            self.set(&path, HostValue::Real(set.value), At::Time(set.at))?;
        }
        Ok(())
    }

    /// Changes the node port `port` to `value` at `at`: a jump (§15.2), the
    /// source's segment becoming the constant `value` from `at` on. The port has a source already
    /// (`E0810` at the run otherwise). `E0802` for a value that is no finite real; the times are those of `Session::set`.
    pub(crate) fn jump(&mut self, port: &str, value: &HostValue, at: At) -> Result<(), Failure> {
        let name = NodeSources::node_port(self.ir(), port)?;
        let HostValue::Real(potential) = value else {
            return Err(Failure::Host { code: "E0802", message: format!("`{port}` is a node port: the value {value:?} is not a potential, a real number") });
        };
        if !potential.is_finite() {
            return Err(Failure::Host { code: "E0802", message: format!("the jump of `{port}` to {potential} is not a finite number") });
        }
        self.action_time(at, &format!("the drive of `{port}`"))?;
        let instance = self.source_instance(&name);
        for param in [HostSourceParam::Potential0, HostSourceParam::Potential1] {
            self.set(&format!("{instance}.{}", param.name()), HostValue::Real(*potential), at)?;
        }
        Ok(())
    }

    /// The path of the source instance on the node port `name` of the top.
    fn source_instance(&self, name: &str) -> String {
        format!("{}.{name}.source", self.ir().top().path())
    }
}
