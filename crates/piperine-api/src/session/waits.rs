//! The waits of `Session::run_until` read against the design: each names a carrier, a stream, a time or a potential.
//!
//! A wait is read twice: against the design, before the circuit is bound again or anything runs (`check_waits`), and against the
//! plan of the circuit that runs, whose nets and unknowns the solver watches (`host_waits`).

use piperine_ir::{ReservedStream, ValueType};
use piperine_plan::BodyPlan;
use piperine_solver::prelude::{AnalogVariable, CircuitInstance, CrossDirection, CrossingSide, GroundName, HostWait, NetId, NodeIdentifier};
use piperine_digital_solver::plan::DigitalPlan;

use super::Session;
use super::host_carrier::HostCarrier;
use super::carrier_write::CarrierWrite;
use crate::failure::Failure;
use crate::probe::Probe;
use crate::run_control::Wait;

/// What a carrier is waited to do.
enum CarrierEvent {
    /// Change.
    Change,
    /// Go from false to true.
    Rise,
    /// Go from true to false.
    Fall,
    /// Take the value of these bytes.
    Equals(Vec<u8>),
}

/// A node whose potential is waited on.
#[derive(PartialEq)]
enum WaitedNode {
    /// One a solve finds.
    Solved(NodeIdentifier),
    /// A signal whose value follows from others, read from its instance's own term.
    Explicit {
        /// The path of the instance.
        instance: String,
        /// The name of the term that gives the signal.
        term: String,
    },
}

/// A wait whose names were found in the design.
enum FoundWait {
    /// An event of a carrier.
    Carrier(HostCarrier, CarrierEvent),
    /// A record on one of the streams of these pin paths.
    Record(Vec<String>),
    /// A record of the reserved stream `sim`: on the streams of these pin paths, or of a force or a release of the host's.
    Simulation(Vec<String>),
    /// A time, seconds.
    Time(f64),
    /// A crossing of the potential between two nodes, `None` for the ground.
    Cross {
        /// The positive side.
        plus: Option<WaitedNode>,
        /// The negative side.
        minus: Option<WaitedNode>,
        /// The level crossed.
        level: f64,
        /// The direction it is crossed in.
        direction: CrossDirection,
    },
}

impl FoundWait {
    /// Whether it watches the discrete side, which a fused unit does not show.
    fn is_discrete(&self) -> bool {
        matches!(self, FoundWait::Carrier(..) | FoundWait::Record(_) | FoundWait::Simulation(_))
    }

    /// The wait as the solver takes it on `circuit`, whose digital plan is `plan`.
    fn on(self, circuit: &CircuitInstance, plan: &DigitalPlan) -> Result<HostWait, Failure> {
        Ok(match self {
            FoundWait::Carrier(carrier, event) => {
                let place = carrier.place(plan)?;
                match event {
                    CarrierEvent::Change => HostWait::Change(place),
                    CarrierEvent::Rise => HostWait::Rise(place),
                    CarrierEvent::Fall => HostWait::Fall(place),
                    CarrierEvent::Equals(bytes) => HostWait::Equals(place, bytes),
                }
            }
            FoundWait::Record(paths) => HostWait::Record(FoundWait::record_nets(plan, &paths)?),
            // a design that writes no record on `sim` still has the host's own there
            FoundWait::Simulation(paths) if paths.is_empty() => HostWait::RecordOrForce(Vec::new()),
            FoundWait::Simulation(paths) => HostWait::RecordOrForce(FoundWait::record_nets(plan, &paths)?),
            FoundWait::Time(time) => HostWait::Time(time),
            FoundWait::Cross { plus, minus, level, direction } => HostWait::Cross { plus: FoundWait::side(circuit, plus)?, minus: FoundWait::side(circuit, minus)?, level, direction },
        })
    }

    /// The nets the streams at `paths` are written to: a net of the design may have a stream's name, so only a record's is one.
    fn record_nets(plan: &DigitalPlan, paths: &[String]) -> Result<Vec<NetId>, Failure> {
        let nets: Vec<NetId> = plan.nets.iter().enumerate().filter(|(_, net)| net.record && paths.contains(&net.name)).map(|(at, _)| NetId(at as u32)).collect();
        if nets.is_empty() {
            return Err(Failure::Backend(format!("no net of the digital plan is the stream {}", paths.join(", "))));
        }
        Ok(nets)
    }

    /// `node` as `circuit` holds it: an unknown, or the term of a signal that has none; `None` for the ground.
    fn side(circuit: &CircuitInstance, node: Option<WaitedNode>) -> Result<Option<CrossingSide>, Failure> {
        let side = match node {
            None => return Ok(None),
            Some(WaitedNode::Solved(node)) => circuit.netlist().reference_for(&AnalogVariable::Node(node)).and_then(|reference| reference.index()).map(CrossingSide::Unknown),
            Some(WaitedNode::Explicit { instance, term }) => circuit.term_side(&instance, &term),
        };
        side.map(Some).ok_or_else(|| Failure::Backend("a node waited on is no unknown of the circuit and no term of it".into()))
    }
}

/// One wait being read, with its place among the ones given.
struct WaitReading<'a> {
    /// The session.
    session: &'a Session,
    /// Its index.
    index: usize,
}

impl WaitReading<'_> {
    /// `wait`, its names found and its value read.
    fn found(&self, wait: &Wait) -> Result<FoundWait, Failure> {
        match wait {
            Wait::Change(path) => Ok(FoundWait::Carrier(self.carrier(path)?, CarrierEvent::Change)),
            Wait::Rise(path) => Ok(FoundWait::Carrier(self.bit(path, "rises")?, CarrierEvent::Rise)),
            Wait::Fall(path) => Ok(FoundWait::Carrier(self.bit(path, "falls")?, CarrierEvent::Fall)),
            Wait::Equals(path, value) => {
                let carrier = self.carrier(path)?;
                let write = CarrierWrite { ir: self.session.ir(), name: path, role: "carrier", value_type: &carrier.value_type };
                let bytes = write.bytes(value).map_err(|refused| self.placed(refused))?;
                Ok(FoundWait::Carrier(carrier, CarrierEvent::Equals(bytes)))
            }
            Wait::Record(stream) => self.record(stream),
            Wait::Time(time) => self.time(*time),
            Wait::Cross { probe, level, direction } => self.cross(probe, *level, *direction),
        }
    }

    /// A refusal with `code`, naming the wait.
    fn refused(&self, code: &'static str, why: String) -> Failure {
        Failure::Host { code, message: format!("wait {}: {why}", self.index) }
    }

    /// `failure`, naming the wait.
    fn placed(&self, failure: Failure) -> Failure {
        match failure {
            Failure::Host { code, message } => self.refused(code, message),
            other => other,
        }
    }

    /// The carrier `path` names: `E0801` when it names none.
    fn carrier(&self, path: &str) -> Result<HostCarrier, Failure> {
        HostCarrier::resolve(self.session.ir(), path).ok_or_else(|| self.refused("E0801", format!("`{path}` names no carrier of the design")))
    }

    /// The `Bit<bool>` `path` names: `E0802` for a carrier of another type, which has no edge.
    fn bit(&self, path: &str, edge: &str) -> Result<HostCarrier, Failure> {
        let carrier = self.carrier(path)?;
        if carrier.value_type != ValueType::Bool {
            return Err(self.refused("E0802", format!("`{path}` holds a {}: only a `Bit<bool>` {edge}", carrier.value_type)));
        }
        Ok(carrier)
    }

    /// The streams named `stream`, of every instance: `E0801` when no instance has one, `E0802` when only `analog` writes it.
    fn record(&self, stream: &str) -> Result<FoundWait, Failure> {
        let paths = self.session.streams.pins_named(stream).map_err(|refused| self.placed(refused))?;
        if ReservedStream::Simulation.is(stream) {
            return Ok(FoundWait::Simulation(paths));
        }
        let written: Vec<String> = paths.into_iter().filter(|path| self.session.streams.has_instant(path)).collect();
        if written.is_empty() {
            return Err(self.refused("E0802", format!("the stream `{stream}` is written by `analog` alone, once per iteration of the solver: its records have no instant to wait for")));
        }
        Ok(FoundWait::Record(written))
    }

    /// A time to come: `E0806` for one that is past.
    fn time(&self, time: f64) -> Result<FoundWait, Failure> {
        let past = self.session.transient().is_some_and(|transient| match transient.digital_plan().resolution.tick_of(time) {
            Ok(tick) => tick.0 <= transient.at().tick,
            Err(_) => false,
        });
        if past || time < 0.0 || !time.is_finite() {
            return Err(self.refused("E0806", format!("{time:e} s is no time to come in the run")));
        }
        Ok(FoundWait::Time(time))
    }

    /// The crossing of `probe`, `v(<node>)` or `v(<node>, <node>)`, through `level`.
    fn cross(&self, probe: &str, level: f64, direction: CrossDirection) -> Result<FoundWait, Failure> {
        let inner = probe.trim().strip_prefix("v(").and_then(|rest| rest.strip_suffix(')'));
        let sides: Vec<&str> = inner.map(|inner| inner.split(',').map(str::trim).collect()).unwrap_or_default();
        let (plus, minus) = match sides.as_slice() {
            [plus] => (self.node(probe, plus)?, None),
            [plus, minus] => (self.node(probe, plus)?, self.node(probe, minus)?),
            _ => return Err(self.refused("E0801", format!("`{probe}` is no potential: write `v(<node>)` or `v(<node>, <node>)`"))),
        };
        if plus == minus {
            return Err(self.refused("E0802", format!("`{probe}` is always 0: it crosses nothing")));
        }
        if !level.is_finite() {
            return Err(self.refused("E0802", format!("`{probe}` cannot cross the level {level}, which is not a finite number")));
        }
        Ok(FoundWait::Cross { plus, minus, level, direction })
    }

    /// The node `path` of `probe`; `None` for `gnd` and for a node that is ground, `E0801` for a path that names no node.
    fn node(&self, probe: &str, path: &str) -> Result<Option<WaitedNode>, Failure> {
        if GroundName::names(path) {
            return Ok(None);
        }
        let ir = self.session.ir();
        match Probe::resolve(ir, ir.top().path(), path).map_err(|refused| self.placed(refused))? {
            Probe::Node { id, .. } => Ok((!id.is_ground()).then_some(WaitedNode::Solved(id))),
            // the run evaluates the signals its `print` names: they are the ones it can watch
            Probe::OperatingPointVariable { instance, name, is_signal: true, .. } if self.session.prints_a_signal() => Ok(Some(WaitedNode::Explicit { instance, term: BodyPlan::signal_term(&name) })),
            found if found.is_explicit_node() => Err(self.refused("E0801", format!("`{path}` in `{probe}` has no unknown in the solver, its value follows from others: a run that waits on it prints it"))),
            _ => Err(self.refused("E0801", format!("`{path}` in `{probe}` names no node of the design"))),
        }
    }
}

impl Session {
    /// Whether the run evaluates the signals that have no unknown: a probe of it reads a value of an instance.
    fn prints_a_signal(&self) -> bool {
        self.context.reads_variables
    }

    /// Every wait found, or the refusal of the first that is not.
    fn found_waits(&self, waits: &[Wait]) -> Result<Vec<FoundWait>, Failure> {
        waits.iter().enumerate().map(|(index, wait)| WaitReading { session: self, index }.found(wait)).collect()
    }

    /// Refuses a wait that names nothing of the design (`E0801`), does not fit what it names (`E0802`), names a time that is
    /// past (`E0806`) or watches the discrete side of a run that started fused (`P0014`), naming its index. It reads the design
    /// alone, so a call is refused before the circuit is bound again or anything runs.
    pub(crate) fn check_waits(&self, waits: &[Wait]) -> Result<(), Failure> {
        let found = self.found_waits(waits)?;
        match found.iter().position(FoundWait::is_discrete) {
            Some(index) => self.refuse_fused(&format!("wait {index}, {:?},", waits[index])),
            None => Ok(()),
        }
    }

    /// `waits`, checked, as the solver takes them: their nets and unknowns are those of the circuit the session holds now.
    pub(crate) fn host_waits(&self, waits: &[Wait]) -> Result<Vec<HostWait>, Failure> {
        let (Some(circuit), Some(plan)) = (self.bound_circuit(), self.digital_plan()) else { return Err(Session::ran()) };
        self.found_waits(waits)?.into_iter().map(|found| found.on(circuit, plan)).collect()
    }
}
