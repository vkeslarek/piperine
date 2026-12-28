//! Forward sensitivities of an operating point and of a transient (§23): what a host asks for ([`GradientRequest`]) and the run's
//! own copy of the derivatives ([`ForwardSensitivity`]).
//!
//! The derivatives follow the accepted steps as they were computed. They are solved after a step is accepted, on state of
//! their own, so no value, step size or iteration count of the run reads them.

use std::ops::Range;
use std::collections::{BTreeMap, BTreeSet};

use piperine_analog_solver::device::{SlotMark, 
    Assembly, CrossingMotion, CrossingPlace, CrossingSlope, DdtStage, HistoryTangents, JumpPosition, LeafTangent, ObservedValue, PointTangent, ReadTangents, SolveEnvironment, SolvedTangent, StageTangent,
    StepMotion,
};
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::faer::FactoredMatrix;
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::netlist::AnalogReference;

use crate::circuit::bind::{BoundNet, NameMap};
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::{FlowTerm, Result};
use crate::protocol::{
    DeliveredChange, EventMotion, EventNetId, InstantCauses, InstantMotion, MissingGradient, MissingReasons, Motion, NetId, ObservedNet, PointMotions, RunGradients, SlotMotion, TangentSolve,
    UncertainEvent,
};

mod casts;
mod corners;
mod linear;
mod missing;
mod passed;
mod risen;
mod solved;
mod whole_step;

use casts::{CastInstances, MovedReads};
use corners::PointSolve;
use linear::TangentLinear;
pub use linear::TangentCounts;
use missing::Losses;
pub(crate) use solved::{SolvedEquilibrium, SolvedStage, SolvedStep};
use passed::{EdgePlaces, EdgeShift, PassedEdge, StageRates};
use risen::{RiseLook, RiseMotions};
use whole_step::{CrossedPath, CrossedPoint, OriginValue, StageLook, StageValue, StepOrigin};

/// How one real of a param of an instance moves with a requested param.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamTangent {
    /// The path of the instance.
    pub label: String,
    /// The name of its param.
    pub param: String,
    /// Where the real is in the param's bytes.
    pub leaf: u32,
    /// Its derivative with respect to the requested param.
    pub value: f64,
}

/// One param a host asks the derivatives of.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientParam {
    /// Its name as the user wrote it: what an error names.
    pub name: String,
    /// Its value: what the step of a difference is relative to.
    pub value: f64,
    /// Every real that moves with it: itself, by 1, and each param derived from it, in any instance. The host has them, because
    /// only it knows how a design's params derive.
    pub moves: Vec<ParamTangent>,
}

/// A real a host prints that is no unknown.
#[derive(Clone, Debug, PartialEq)]
pub enum ObservedReal {
    /// The flow of a term.
    Flow(FlowTerm),
    /// A real of an operating-point variable.
    Variable {
        /// The path of the instance.
        instance: String,
        /// The name of the variable.
        name: String,
        /// Where the real is in the variable's bytes.
        leaf: u32,
    },
    /// A real of a discrete net.
    Net {
        /// The net.
        net: NetId,
        /// Where the real is in the net's bytes.
        leaf: u32,
    },
}

/// Where a value is read that reaches another through a cast to `f16`, `f32` or `f128`, on a way the run follows by a difference: it
/// would read the rounding in place of the slope. The derivative by a param is refused where the value read moves with it, and nowhere
/// else.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundedRead {
    /// The path of the instance.
    pub label: String,
    /// The place in it.
    pub place: RoundedPlace,
    /// What is read, in words: what the reason of a missing derivative names.
    pub read: String,
    /// What is written from it, in words.
    pub written: String,
}

impl RoundedRead {
    /// The reason of a derivative that is missing for it.
    pub(crate) fn reason(&self) -> MissingGradient {
        MissingGradient::Rounded { read: self.read.clone(), written: self.written.clone() }
    }
}

/// A commit of a reaction that lands in the instant it is made in, whatever the reaction reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImmediateSite {
    /// The path of the instance.
    pub label: String,
    /// The reaction's index in the instance's shape.
    pub reaction: u32,
    /// The position of the commit in the writes of the reaction.
    pub write: u32,
}

/// The place of a [`RoundedRead`] in its instance, by the tables of the instance's shape.
#[derive(Clone, Debug, PartialEq)]
pub enum RoundedPlace {
    /// A read of a reaction, by its position in the reaction's reads, that reaches a write, by its position in the writes.
    Reaction {
        /// The reaction's index.
        reaction: u32,
        /// The position of the read.
        read: u32,
        /// The position of the write.
        write: u32,
        /// Whether the read reaches the delay of the commit, and not what it writes.
        delay: bool,
    },
    /// The same of a function of the discrete side.
    Definition {
        /// The function's index.
        function: u32,
        /// The position of the read.
        read: u32,
        /// The position of the write.
        write: u32,
    },
    /// The value of the discrete pin at this row, in an analog function.
    Pin(u32),
    /// A potential, a flow or the output of a site that the instance reads, in an analog function. Whichever moves, the equations the
    /// instance writes and its crossings have no derivative.
    Probes,
    /// The time or the lag of a kernel, in an analog function.
    Time,
    /// An operating-point variable, whatever it reads.
    Variable(String),
}

/// The derivatives a host asks a run for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GradientRequest {
    /// The params, in the order every result gives them.
    pub params: Vec<GradientParam>,
    /// The reals read beside the unknowns, in the order [`GradientView::observed`](crate::protocol::GradientView::observed) takes them. The records of a run need no
    /// entry: each brings its own derivatives (`Sink::record_gradient`).
    pub observed: Vec<ObservedReal>,
    /// The reads of the design that a cast to another float rounds; the host finds them in the code.
    pub rounded: Vec<RoundedRead>,
    /// The paths of the instances whose code the host looked through for `rounded`. Of any other the discrete side takes what it writes to
    /// a net with an `f32` for rounded.
    pub described: Vec<String>,
    /// The commits of the reactions of those instances that no call delays. What a reaction may have written by one lands before any
    /// later commit; what it may have written by another is in doubt to the end of the run.
    pub immediate: Vec<ImmediateSite>,
}

/// How everything the next solve reads moves with one param, at the last accepted point.
#[derive(Clone, Debug, Default)]
struct ParamDirection {
    /// The derivative of each unknown along the motion of the point; 0 where it is missing.
    unknowns: Vec<f64>,
    /// The histories of the integrator.
    history: HistoryTangents,
    /// The reals of the discrete values the devices read, by slot.
    slots: Vec<Vec<LeafTangent>>,
    /// What has no derivative.
    losses: Losses,
    /// What of the slots moved with the param at some time of the run, in value or by the instant they changed at.
    moved: BTreeSet<SlotMark>,
    /// The reals of `slots` that had a derivative at some time of the run, by slot and byte: one that stands still now is listed with the
    /// value 0, since a device may read the value it had before.
    known: BTreeSet<(u32, u32)>,
    /// Whether an instant of the run moved with the param so far.
    timed: bool,
    /// The instances that rounded something that moved with the param, each with the number of the reason: what they write has no derivative
    /// from there on.
    cast_off: BTreeMap<usize, u32>,
    /// The terms that keep a value of a point where it stood on a corner, each by its instance and its position there, with the number of the
    /// reason: what they give has no derivative from there on.
    turned: BTreeMap<(usize, usize), u32>,
}

/// The derivatives at the last accepted point: what the tangent of the next step starts from, put back with the rest of a
/// mark. Its size does not grow with the run.
#[derive(Clone, Debug, Default)]
pub struct PointState {
    /// By param.
    directions: Vec<ParamDirection>,
    /// How the time of the point moves.
    instant: Vec<Motion>,
    /// The same as the ends of a step read it.
    motion: EventMotion,
    /// The histories of the end of a retaken step alone, which are the rates past the edge it was retaken on; `None` at any other point.
    past_the_edge: Option<HistoryTangents>,
    /// The solution of the point.
    solution: Vec<f64>,
    /// The expression of each crossing at the point.
    crossed: BTreeMap<(usize, usize), CrossedPoint>,
}

/// One direction through the stages of a step.
#[derive(Clone)]
struct WalkedStages {
    /// The derivative of the unknowns at the last stage, that of the solution.
    unknowns: Vec<f64>,
    /// The histories after it.
    history: HistoryTangents,
}

/// Every direction through the stages of a step: each param with the step moved as a whole, and the end of the step alone.
struct StepWalk {
    /// By param, with both ends of the step moved as its start does.
    params: Vec<WalkedStages>,
    /// The end alone, moved by 1; its unknowns are then `dx/dt` at the end. `None` in a step whose ends all stay.
    end: Option<WalkedStages>,
    /// The last stage and its matrix.
    last: Option<(DdtStage, FactoredMatrix)>,
    /// The histories of that direction with the rates of the unknowns, at the first stage of a step that reads a jump.
    first_rate: Option<HistoryTangents>,
    /// Its stages, in a step whose crossed expressions are looked at as a whole; empty in any other.
    looks: Vec<StageLook>,
}

/// The derivatives a run carries beside its values.
pub struct ForwardSensitivity {
    /// What was asked.
    request: GradientRequest,
    /// Why derivatives are missing, one table with the owner and the discrete side.
    reasons: MissingReasons,
    /// The linear solves.
    linear: TangentLinear,
    /// Which unknowns are node voltages.
    nodes: Vec<bool>,
    /// How many discrete slots the assembly has.
    slots: usize,
    /// The crossings of the circuit, each with the event net it fires.
    crossings: Vec<(CrossingPlace, EventNetId)>,
    /// What the solver adds to every stage of a transient.
    shunts: Vec<Stamp<AnalogReference, f64>>,
    /// The slots whose value a cast rounds, each with the position of its entry in the request.
    rounded_slots: Vec<(u32, Range<u32>, usize)>,
    /// The instances whose analog code rounds what it reads.
    casts: CastInstances,
    /// The time tolerance of a crossing that gives none, seconds.
    ttol: f64,
    /// The step solved last, until it is differentiated.
    step: Option<SolvedStep>,
    /// The equilibrium solved last, until it is differentiated.
    equilibrium: Option<SolvedEquilibrium>,
    /// The derivatives at the last accepted point.
    state: PointState,
    /// The crossings that rose in the solutions of the last instant so far.
    risen: Vec<EventNetId>,
    /// The rates of the states in the last step as it was first solved, which reads a jump: a step retaken on the changes made at its end reads them
    /// from its start on. `None` after any other step.
    passed: Option<StageRates>,
    /// Where in that step the edges lie that fire at its end; `None` before one does.
    places: Option<EdgePlaces>,
    /// How the last instant moves: a step retaken to it keeps it, and it is no part of a mark.
    instant: Vec<Motion>,
    /// What a host reads of the last accepted point.
    point: PointMotions,
}

impl ForwardSensitivity {
    /// The change of a param, relative to its size, at which an event that is about to appear or to vanish has no derivative
    /// (§23.3 rule 5).
    const REACH: f64 = 1e-6;

    /// The width of the shorter of the two solves just after the start of a step, as a part of the step. What goes on through the start moves
    /// in them in proportion to the width, so the two together give it at the start itself, where only what jumped is another value.
    const ORIGIN_WIDTH: f64 = 1e-9;

    /// How well the place of a crossing inside a step is found, as a part of the step.
    const RISE_WIDTH: f64 = 1e-9;

    /// The bound on the iterations of that solve.
    const ORIGIN_ITERATIONS: usize = 50;

    /// What is nothing beside the largest unknown of its kind.
    const NOTHING: f64 = 1e-12;

    /// The part of the time a difference in time is relative to at least: less would drown in the last places of the time.
    const TIME_SCALE: f64 = 1e-3;

    /// Why a flow and a variable have no derivative where the analog functions are not evaluated.
    const NOTHING_CONTINUOUS: &'static str = "the circuit has no continuous unknown, so no flow and no variable of it has a derivative";

    /// The derivatives `request` asks of an analysis of `circuit`, before its first point. `gshunt` and `ttol` are the analysis's.
    pub(crate) fn new(request: GradientRequest, circuit: &CircuitInstance, gshunt: f64, ttol: f64) -> Result<ForwardSensitivity> {
        if let Some(param) = request.params.iter().find(|param| !param.value.is_finite()) {
            return Err(Self::refused(format!("the derivatives with respect to `{}` are asked at the value {}, which is no number", param.name, param.value)));
        }
        let references = circuit.netlist().all_references();
        let size = circuit.netlist().max_index().map_or(0, |index| index + 1);
        let mut nodes = vec![false; size];
        let mut shunts = Vec::new();
        for reference in references.into_iter().filter(|reference| reference.is_node() && !reference.variable().is_ground()) {
            if let Some(index) = reference.index() {
                nodes[index] = true;
            }
            if gshunt > 0.0 {
                shunts.push(Stamp::Matrix(reference.clone(), reference.clone(), gshunt));
            }
        }
        let bound = &circuit.abi;
        let placed = bound.analog.crossings().into_iter().map(|place| Ok((bound.names.event_net(place.watch.0, place.event)?, place)));
        let crossings = placed.map(|placed| placed.map(|(net, place)| (place, net))).collect::<Result<Vec<_>>>()?;
        let rounded_slots = Self::rounded_slots(&request, &bound.names)?;
        let casts = CastInstances::of(&request.rounded, &bound.analog)?;
        let mut sensitivity = ForwardSensitivity {
            rounded_slots,
            reasons: MissingReasons::default(),
            linear: TangentLinear::new(size, casts.rounding_equations(&bound.analog)),
            casts,
            nodes,
            slots: bound.names.slot_nets.len(),
            crossings,
            shunts,
            ttol,
            step: None,
            equilibrium: None,
            state: PointState::default(),
            risen: Vec::new(),
            passed: None,
            places: None,
            instant: Vec::new(),
            point: PointMotions::default(),
            request,
        };
        sensitivity.start();
        Ok(sensitivity)
    }

    /// Continues the reasons of the point of a sweep before this one, which the discrete side's derivatives name.
    pub(crate) fn with_reasons(mut self, reasons: MissingReasons) -> ForwardSensitivity {
        self.reasons = reasons;
        self
    }

    /// What was asked.
    pub fn request(&self) -> &GradientRequest {
        &self.request
    }

    /// The reasons of the run.
    pub(crate) fn reasons(&self) -> &MissingReasons {
        &self.reasons
    }

    /// The linear solves so far.
    pub fn counts(&self) -> TangentCounts {
        self.linear.counts()
    }

    /// The slots that hold the net of the discrete pin each [`RoundedPlace::Pin`] of `request` names, with the entry's position. A pin the circuit
    /// does not have is an error; one bound to nothing never moves.
    fn rounded_slots(request: &GradientRequest, names: &NameMap) -> Result<Vec<(u32, Range<u32>, usize)>> {
        let mut slots = Vec::new();
        for (position, rounded) in request.rounded.iter().enumerate() {
            let RoundedPlace::Pin(pin) = rounded.place else { continue };
            let instance = names.instances.iter().position(|path| *path == rounded.label);
            let Some(site) = instance.and_then(|instance| names.pins[instance].discrete.iter().nth(pin as usize)) else {
                return Err(Self::internal(format!("`{}` has no discrete pin {pin}, whose read a cast rounds", rounded.label)));
            };
            // the bytes of the slot that are the pin's: of a param net, the one param's
            let (net, held) = match site {
                BoundNet::Net(net) | BoundNet::ArrayElement { net, .. } | BoundNet::ArrayWindow { net, .. } => (net, 0..u32::MAX),
                BoundNet::Field { net, offset, .. } => {
                    let field = names.blocks.of_net(*net).and_then(|block| block.shape.fields().iter().find(|field| field.offset == *offset));
                    (net, *offset..*offset + field.map_or(0, |field| field.size))
                }
                BoundNet::Unknown(_) | BoundNet::Ground | BoundNet::Absent => continue,
            };
            slots.extend((0u32..).zip(&names.slot_nets).filter(|(_, slot_net)| *slot_net == net).map(|(slot, _)| (slot, held.clone(), position)));
        }
        Ok(slots)
    }

    /// The derivatives at the last accepted point.
    pub fn state(&self) -> &PointState {
        &self.state
    }

    /// Puts back the derivatives of a mark.
    pub(crate) fn restore(&mut self, state: &PointState) {
        self.state.clone_from(state);
    }

    /// What the owner of the run keeps of its derivatives.
    pub(crate) fn run_gradients(&self) -> RunGradients {
        let net = |(position, observed): (usize, &ObservedReal)| match observed {
            ObservedReal::Net { net, leaf } => Some(ObservedNet { position, net: *net, leaf: *leaf }),
            ObservedReal::Flow(_) | ObservedReal::Variable { .. } => None,
        };
        RunGradients::new(self.params(), self.request.observed.iter().enumerate().filter_map(net).collect(), self.reasons.clone())
    }

    /// The derivatives of the last accepted point; those of the nets are the discrete side's.
    pub(crate) fn point(&self) -> &PointMotions {
        &self.point
    }

    /// Takes the step the driver just solved, to be differentiated once it is accepted.
    pub(crate) fn solved_step(&mut self, step: SolvedStep) {
        self.step = Some(step);
    }

    /// Takes the equilibrium the driver just solved.
    pub(crate) fn solved_equilibrium(&mut self, solved: SolvedEquilibrium) {
        self.equilibrium = Some(solved);
    }

    /// How many params were asked.
    fn params(&self) -> usize {
        self.request.params.len()
    }

    /// The refusal, by its code, of derivatives nothing gives: `what` says which and why.
    pub(crate) fn refused(what: impl std::fmt::Display) -> AnalogError {
        AnalogError::simple(SolverDomain::Sensitivity, format!("P0010: {what}"))
    }

    /// The error of a state the solver never makes.
    fn internal(what: impl std::fmt::Display) -> AnalogError {
        AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: {what}"))
    }

    /// Before the first solve: nothing of the analog side moves.
    fn start(&mut self) {
        let (params, size) = (self.params(), self.linear.size());
        let direction = ParamDirection { unknowns: vec![0.0; size], slots: vec![Vec::new(); self.slots], losses: Losses::new(size), ..ParamDirection::default() };
        self.instant = vec![Ok(0.0); params];
        self.state = PointState { directions: vec![direction; params], instant: self.instant.clone(), past_the_edge: None, motion: EventMotion::still(params), solution: vec![0.0; size], crossed: BTreeMap::new() };
        self.point = self.still_point();
    }

    /// The point of a circuit whose analog side has solved nothing: no node moves, and a net has its own derivative put in its place by the
    /// owner. A flow and a variable of a circuit with no unknown have none, and say so.
    fn still_point(&self) -> PointMotions {
        let (params, size) = (self.params(), self.linear.size());
        let observed = |real: &ObservedReal| match real {
            ObservedReal::Flow(_) | ObservedReal::Variable { .. } if size == 0 => Err(self.reasons.number(MissingGradient::NoDerivative { why: Self::NOTHING_CONTINUOUS.into() })),
            _ => Ok(0.0),
        };
        PointMotions { unknowns: vec![vec![Ok(0.0); size]; params], observed: vec![self.request.observed.iter().map(observed).collect(); params] }
    }

    /// Whether the circuit has no unknown and its analog functions were not evaluated for `solve`: there is nothing of them to follow.
    fn is_discrete(&self, solve: TangentSolve) -> bool {
        let evaluated = if solve == TangentSolve::Equilibrium { self.equilibrium.is_some() } else { self.step.is_some() };
        self.linear.size() == 0 && !evaluated
    }

    /// The change of param `param` a difference is relative to: its size, and for one that is 0 the change that would move the
    /// largest node voltage by its own size; 1 where none moves.
    fn scale(&self, param: usize) -> f64 {
        let value = self.request.params[param].value.abs();
        if value > 0.0 {
            return value;
        }
        let largest = |values: &[f64]| values.iter().zip(&self.nodes).filter(|(_, node)| **node).fold(0.0, |largest: f64, (value, _)| largest.max(value.abs()));
        let scale = largest(&self.state.solution) / largest(&self.state.directions[param].unknowns);
        if scale.is_finite() && scale > 0.0 { scale } else { 1.0 }
    }

    /// Every [`scale`](Self::scale), by param.
    fn scales(&self) -> Vec<f64> {
        (0..self.params()).map(|param| self.scale(param)).collect()
    }

    /// Takes how the discrete values move from now on. One of `changed` was changed at the last instant: where the time of that instant has no
    /// derivative, neither has what the change does, whatever its type.
    pub(crate) fn take_slots(&mut self, changed: &[DeliveredChange], motions: &[Vec<SlotMotion>]) -> Result<()> {
        if motions.len() != self.params() {
            return Err(Self::internal(format!("the discrete side carries {} params of {}", motions.len(), self.params())));
        }
        for (param, moving) in motions.iter().enumerate() {
            let direction = &mut self.state.directions[param];
            direction.slots.iter_mut().for_each(Vec::clear);
            direction.losses.changed(changed, self.instant[param]);
            if self.instant[param] != Ok(0.0) {
                direction.moved.extend(changed.iter().map(|change| SlotMark::whole(change.slot.0)));
            }
            for motion in moving {
                let slot = motion.slot.position();
                let Some(leaves) = direction.slots.get_mut(slot) else {
                    return Err(Self::internal(format!("discrete slot {slot} is not one of the circuit's {}", self.slots)));
                };
                match motion.value {
                    Ok(value) => {
                        direction.known.insert((motion.slot.0, motion.leaf));
                        let rounded = self.rounded_slots.iter().find(|(slot, held, _)| *slot == motion.slot.0 && held.contains(&motion.leaf) && value != 0.0);
                        if let Some((slot, _, position)) = rounded {
                            direction.losses.lose_slot(SlotMark::real(*slot, motion.leaf), self.reasons.number(self.request.rounded[*position].reason()));
                        }
                        leaves.push(LeafTangent { byte: motion.leaf, value });
                        direction.moved.insert(SlotMark::real(motion.slot.0, motion.leaf));
                    }
                    Err(reason) => direction.losses.lose_slot(SlotMark::real(motion.slot.0, motion.leaf), reason),
                }
            }
            for (slot, byte) in &direction.known {
                let leaves = &mut direction.slots[*slot as usize];
                if leaves.iter().all(|leaf| leaf.byte != *byte) {
                    leaves.push(LeafTangent { byte: *byte, value: 0.0 });
                }
            }
            for mark in direction.losses.slots() {
                direction.slots[mark.slot as usize].retain(|leaf| mark.byte.is_some_and(|byte| byte != leaf.byte));
            }
        }
        Ok(())
    }

    /// Differentiates the solve `solve` over `analog`, which stands at the solution accepted and is left as it was. `due` is how the
    /// commits due at the end of a step move.
    pub(crate) fn differentiate(&mut self, solve: TangentSolve, due: Option<&[Motion]>, analog: &mut Assembly) -> Result<InstantMotion> {
        if solve == TangentSolve::Start {
            self.start();
            return Ok(InstantMotion { scales: self.scales(), time: self.instant.clone(), samples: vec![Vec::new(); self.params()], tolerances: Vec::new(), uncertain: Vec::new() });
        }
        if self.is_discrete(solve) {
            return self.instant_alone(due);
        }
        let aside = analog.set_aside();
        let moved = match solve {
            TangentSolve::Equilibrium => self.follow_equilibrium(analog),
            _ => self.follow_step(solve, due, analog),
        };
        analog.put_back(aside);
        moved
    }

    /// The end of a step of a circuit with nothing to follow on the analog side: the instant alone moves.
    fn instant_alone(&mut self, due: Option<&[Motion]>) -> Result<InstantMotion> {
        let mut causes = InstantCauses::new(self.params());
        causes.add_due(due);
        self.arrive(causes.into_times());
        if self.request.observed.iter().any(|observed| !matches!(observed, ObservedReal::Net { .. })) {
            return Err(Self::refused(Self::NOTHING_CONTINUOUS));
        }
        self.point = self.still_point();
        Ok(InstantMotion { scales: self.scales(), time: self.instant.clone(), samples: vec![Vec::new(); self.params()], tolerances: Vec::new(), uncertain: Vec::new() })
    }

    /// The last point is now at an instant that moves by `times`.
    fn arrive(&mut self, times: Vec<Motion>) {
        self.state.motion = EventMotion::of(&times);
        self.state.instant.clone_from(&times);
        for (direction, time) in self.state.directions.iter_mut().zip(&times) {
            direction.timed |= *time != Ok(0.0);
        }
        self.instant = times;
    }

    /// Spreads what is missing in the slots over the blocks of the matrix that read them.
    fn spread(&mut self, analog: &Assembly) -> Result<()> {
        self.cast_off(analog)?;
        for direction in &mut self.state.directions {
            for (instance, reason) in &direction.cast_off {
                analog.instance_equations(*instance).into_iter().for_each(|equation| direction.losses.lose_unknown(equation, *reason));
            }
            for (term, reason) in &direction.turned {
                analog.equations_of_kept(*term).into_iter().for_each(|equation| direction.losses.lose_unknown(equation, *reason));
            }
            direction.losses.spread(self.linear.blocks(), |unknowns, slots| self.casts.equations_reached(analog, unknowns, slots))?;
        }
        Ok(())
    }

    /// Finds the instances that round something that moves with a param by now.
    fn cast_off(&mut self, analog: &Assembly) -> Result<()> {
        if !self.casts.round_the_solution() {
            return Ok(());
        }
        for param in 0..self.params() {
            let (unknowns, slots) = self.reach(param, analog)?;
            let moved = MovedReads { unknowns: &unknowns, slots: &slots, instant: self.state.directions[param].timed };
            for (instance, entry) in self.casts.rounding(&moved, analog)? {
                let reason = self.reasons.number(self.request.rounded[entry].reason());
                self.state.directions[param].cast_off.entry(instance).or_insert(reason);
            }
        }
        Ok(())
    }

    /// The derivatives of the equilibrium solved last: one right side by param, over one factorization.
    fn follow_equilibrium(&mut self, analog: &mut Assembly) -> Result<InstantMotion> {
        let solved = self.equilibrium.take().ok_or_else(|| Self::internal("no equilibrium was solved to be differentiated"))?;
        let stamps = solved.assembled(analog)?;
        let factored = self.linear.factor(&stamps)?;
        for direction in &mut self.state.directions {
            direction.losses.forget_unknowns();
            direction.turned.clear();
        }
        self.spread(analog)?;
        let mut right_sides = Vec::with_capacity(self.params());
        for param in 0..self.params() {
            let direction = &self.state.directions[param];
            let at = PointTangent { solution: &solved.solution, ambient: solved.ambient, time: 0.0, reads: ReadTangents { slots: &direction.slots, scale: self.scale(param) } };
            let mut right_side = vec![0.0; self.linear.size()];
            analog.equilibrium_tangent(&at, &mut right_side)?;
            for row in &solved.held {
                right_side[*row] = 0.0;
            }
            direction.losses.clear_rows(&mut right_side);
            right_sides.push(right_side);
        }
        let unknowns = self.linear.solve_all(&factored, &right_sides)?;
        for (direction, unknowns) in self.state.directions.iter_mut().zip(unknowns) {
            direction.unknowns = unknowns;
            direction.history = HistoryTangents::still(analog);
        }
        self.state.solution.clone_from(&solved.solution);
        let solve = PointSolve { stage: None, matrix: &factored, held: &solved.held };
        for param in 0..self.params() {
            self.turn(param, (&solved.solution, solved.ambient), &solve, analog)?;
        }
        let point = PointMotions { unknowns: self.unknowns_at_fixed_time(None), observed: self.observed_at_fixed_time((&solved.solution, solved.ambient), None, analog)? };
        self.point = point;
        Ok(self.motion_of_instant(None, Vec::new(), analog))
    }

    /// The run starts from `solution`, whose unknowns `given` are values of the host's, no function of a param: the histories hold it.
    pub(crate) fn begin(&mut self, solution: &[f64], ambient: SolveEnvironment, given: &[usize], analog: &mut Assembly) -> Result<()> {
        let aside = analog.set_aside();
        let begun = self.start_histories(solution, ambient, given, analog);
        analog.put_back(aside);
        begun
    }

    /// The histories of a run that starts from `solution`, by param.
    fn start_histories(&mut self, solution: &[f64], ambient: SolveEnvironment, given: &[usize], analog: &mut Assembly) -> Result<()> {
        self.state.solution = solution.to_vec();
        for param in 0..self.params() {
            for unknown in given {
                self.state.directions[param].unknowns[*unknown] = 0.0;
                self.state.directions[param].losses.regain_unknown(*unknown);
            }
            let direction = &self.state.directions[param];
            let at = PointTangent { solution, ambient, time: 0.0, reads: ReadTangents { slots: &direction.slots, scale: self.scale(param) } };
            let history = analog.start_tangent(&at, &direction.unknowns)?;
            self.state.directions[param].history = history;
            self.turn_histories(param, (solution, ambient), analog)?;
        }
        self.point.unknowns = self.unknowns_at_fixed_time(None);
        self.point.observed = self.observed_at_fixed_time((solution, ambient), None, analog)?;
        Ok(())
    }

    /// The derivatives of the step solved last, by the stages it was solved in.
    fn follow_step(&mut self, solve: TangentSolve, due: Option<&[Motion]>, analog: &mut Assembly) -> Result<InstantMotion> {
        let step = self.step.take().ok_or_else(|| Self::internal("no step was solved to be differentiated"))?;
        analog.restore(&step.before);
        if step.jump != JumpPosition::Reads {
            self.stand_still();
        }
        let starts = self.state.motion.clone();
        if solve == TangentSolve::Retake {
            self.pass_to_the_end()?;
        }
        self.state.directions.iter_mut().for_each(|direction| direction.losses.clear_turned());
        let mut walk = self.walk(&step, self.moves(solve, due), analog)?;
        let (times, uncertain) = match solve {
            TangentSolve::Step => {
                self.risen.clear();
                self.places = None;
                self.end_of_step(&step, &walk, due, analog)?
            }
            TangentSolve::Retake => {
                // the instant is the one the step was retaken to: a crossing that rose there has its event, and one that only the retaken
                // solution makes fires there too, so a param that moves the two apart moves no single instant
                let (risen, instant) = (self.risen.clone(), self.instant.clone());
                let (times, mut uncertain) = self.end_of_step(&step, &walk, Some(&instant), analog)?;
                uncertain.retain(|uncertain| !risen.contains(&uncertain.event));
                (times, uncertain)
            }
            _ => {
                self.replace_crossed(&step, analog)?;
                (self.instant.clone(), Vec::new())
            }
        };
        let (solution, ambient) = step.end()?;
        let first_rate = walk.first_rate.take();
        let edge = if solve == TangentSolve::Retake { self.place_in_the_step((&step, &starts), &mut walk, first_rate.as_ref(), analog)? } else { None };
        let end = self.keep(walk, times, (solution, ambient), analog)?;
        if solve == TangentSolve::Step {
            let rates = first_rate.zip(end.as_ref()).map(|(first, end)| Ok(StageRates::new(step.first_stage()?, first, end.history.clone())));
            self.passed = rates.transpose()?;
        }
        self.state.past_the_edge = end.as_ref().filter(|_| solve == TangentSolve::Retake).map(|end| end.history.clone());
        if let (Some(edge), Some(end)) = (&edge, &end) {
            self.lose_unresolved(edge, &starts, end, analog)?;
        }
        self.state.solution = solution.to_vec();
        let end = end.as_ref();
        if self.request.observed.iter().any(|observed| !matches!(observed, ObservedReal::Net { .. })) {
            analog.accept(solution, ambient)?;
        }
        let point = PointMotions { unknowns: self.unknowns_at_fixed_time(end), observed: self.observed_at_fixed_time((solution, ambient), end, analog)? };
        self.show(point, solve);
        Ok(self.motion_of_instant(end, uncertain, analog))
    }

    /// Takes the charges to the fixed time of the point where a retaken step ended and the step after it reads no jump: the rates on both sides of the edge are known,
    /// so the start of the next step need not move. One that moves changes the truncation error of the step in proportion to the whole rate, which beside a small
    /// edge is no small error.
    fn stand_still(&mut self) {
        let Some(rates) = self.state.past_the_edge.take() else { return };
        for (direction, time) in self.state.directions.iter_mut().zip(self.state.motion.times()) {
            direction.history.add_scaled_charges(&rates, -time);
        }
        self.state.motion = EventMotion::of(&vec![Ok(0.0); self.params()]);
    }

    /// Has the start of a step retaken on the changes made at its end move as that end does, with what the states go through between the two. The retaken
    /// step holds the new values from its start on, and they are there from their edge on alone: without this the jump of the edge would have
    /// the derivative of the jump at the start.
    fn pass_to_the_end(&mut self) -> Result<()> {
        let ends = EventMotion::of(&self.instant);
        if let Some(before) = self.passed.as_ref().map(StageRates::at_the_start).transpose()? {
            for (param, direction) in self.state.directions.iter_mut().enumerate() {
                direction.history.add_scaled(&before, ends.times()[param] - self.state.motion.times()[param])?;
            }
        }
        self.state.motion = ends;
        self.state.instant.clone_from(&self.instant);
        Ok(())
    }

    /// Adds to the directions of the retaken `step`, walked with its edge at the start, what the edge's own place gives them, and takes the rates of the step at its end from
    /// one walk with the rest. `starts` is how the start moved before. Gives what is known of the edge; `None` where nothing moves. The assembly stands after
    /// the last stage, as it did.
    fn place_in_the_step(
        &mut self,
        (step, starts): (&SolvedStep, &EventMotion),
        walk: &mut StepWalk,
        first_rate: Option<&HistoryTangents>,
        analog: &mut Assembly,
    ) -> Result<Option<EdgeShift>> {
        let still = |motion: &EventMotion| motion.times().iter().all(|time| *time == 0.0);
        if still(&self.state.motion) && still(starts) {
            return Ok(None);
        }
        let missing = || Self::internal("a step was retaken to an instant that moves, and its first solve kept no rates of its states");
        let (before, places) = self.passed.clone().zip(self.places.clone()).ok_or_else(missing)?;
        let (first_rate, end) = first_rate.zip(walk.end.as_ref()).ok_or_else(missing)?;
        let after = StageRates::new(step.first_stage()?, first_rate.clone(), end.history.clone());
        let edge = PassedEdge::new(&before, &after)?;
        let still = StepMotion { start: 0.0, end: 0.0 };
        let (given, _) = self.walk_alone(step, (edge.at_the_start.clone(), still), analog)?;
        let shift = edge.shift(given, &before, &places)?;
        let (_, mut placed) = self.walk_alone(step, (shift.place.clone(), still), analog)?;
        // the rates at the end stand for the motion of the whole step along its own solution, whose walk they are not to the last order
        let (_, along) = self.walk_alone(step, (after.at_the_start()?, StepMotion { start: 1.0, end: 1.0 }), analog)?;
        for (added, factor) in [(end, 1.0), (&along, -1.0)] {
            placed.unknowns.iter_mut().zip(&added.unknowns).for_each(|(placed, added)| *placed += factor * added);
            placed.history.add_scaled(&added.history, factor)?;
        }
        for (walked, time) in walk.params.iter_mut().zip(self.state.motion.times()) {
            walked.unknowns.iter_mut().zip(&placed.unknowns).for_each(|(unknown, placed)| *unknown += time * placed);
            walked.history.add_scaled(&placed.history, *time)?;
        }
        Ok(Some(shift))
    }

    /// One direction through the stages of `step` with nothing discrete in it, from the histories and with the ends `from` gives: the histories after each stage, and the
    /// direction at the end. The assembly stands after the last stage.
    fn walk_alone(&mut self, step: &SolvedStep, from: (HistoryTangents, StepMotion), analog: &mut Assembly) -> Result<([HistoryTangents; 2], WalkedStages)> {
        let (mut history, motion) = from;
        let mut unknowns = Vec::new();
        let mut histories = Vec::with_capacity(2);
        analog.restore(&step.before);
        for solved in &step.stages {
            let mut stamps = step.assembled(solved, analog)?;
            stamps.extend(self.shunts.iter().cloned());
            let factored = self.linear.factor(&stamps)?;
            let at = step.stage_tangent(solved, motion, ReadTangents { slots: &[], scale: Self::time_scale(step, solved) });
            unknowns = self.along(&at, &history, &factored, analog)?;
            analog.keep_stage_tangent(&at, &SolvedTangent { computed: &unknowns, kept: &unknowns }, &mut history)?;
            histories.push(history.clone());
            analog.push_stage(&solved.solution, step.ambient_of(solved))?;
        }
        let histories = <[HistoryTangents; 2]>::try_from(histories).map_err(|_| Self::internal("a step that reads a jump has two stages"))?;
        Ok((histories, WalkedStages { unknowns, history }))
    }

    /// The derivative of the unknowns at the stage `at` along a direction with the histories `history`.
    fn along(&mut self, at: &StageTangent<'_>, history: &HistoryTangents, factored: &FactoredMatrix, analog: &mut Assembly) -> Result<Vec<f64>> {
        let mut right_side = vec![0.0; self.linear.size()];
        analog.stage_tangent(at, history, &mut right_side)?;
        self.linear.solve(factored, &right_side)
    }

    /// The histories `history` of the end alone after the stage `at`, with the rates of the unknowns.
    fn rate_history(at: &StageTangent<'_>, (computed, rate): (&[f64], &[f64]), history: &HistoryTangents, analog: &mut Assembly) -> Result<HistoryTangents> {
        let mut moving = history.clone();
        analog.keep_stage_tangent(at, &SolvedTangent { computed, kept: rate }, &mut moving)?;
        Ok(moving)
    }

    /// Takes the derivative from what a retaken step does not resolve of the motion its edge gives: the states moved by `starts` at its start, and by `end` for each
    /// second at its end.
    fn lose_unresolved(&mut self, edge: &EdgeShift, starts: &EventMotion, end: &WalkedStages, analog: &mut Assembly) -> Result<()> {
        let event = self.places.as_ref().map(|places| places.event.clone()).unwrap_or_default();
        let mut lost = false;
        for (param, direction) in self.state.directions.iter_mut().enumerate() {
            let (start, time) = (starts.times()[param], self.state.motion.times()[param]);
            let mut moved = direction.history.clone();
            moved.add_scaled(&end.history, -time)?;
            for instance in edge.unknown_instances(&moved, (start, time), RiseMotions::RESOLVED) {
                let reason = self.reasons.number(MissingGradient::EventUndecided { event: event.clone() });
                analog.instance_equations(instance).into_iter().for_each(|equation| direction.losses.lose_unknown(equation, reason));
                lost = true;
            }
        }
        if lost { self.spread(analog) } else { Ok(()) }
    }

    /// Whether an end of the step moves with some param, or may: `dx/dt` at its end is then needed.
    fn moves(&self, solve: TangentSolve, due: Option<&[Motion]>) -> bool {
        let moving = |motions: &[Motion]| motions.iter().any(|motion| *motion != Ok(0.0));
        match solve {
            TangentSolve::ZeroWidth => false,
            TangentSolve::Retake => !self.crossings.is_empty() || moving(&self.state.instant) || moving(&self.instant),
            _ => !self.crossings.is_empty() || moving(&self.state.instant) || due.is_some_and(moving),
        }
    }

    /// Walks the stages of `step` again, each param with the step moved as its start moves and, when `ends_move`, the end alone.
    /// Each stage is factored once.
    fn walk(&mut self, step: &SolvedStep, ends_move: bool, analog: &mut Assembly) -> Result<StepWalk> {
        let size = self.linear.size();
        let mut walk = StepWalk {
            params: self.state.directions.iter().map(|direction| WalkedStages { unknowns: vec![0.0; size], history: direction.history.clone() }).collect(),
            end: ends_move.then(|| WalkedStages { unknowns: vec![0.0; size], history: HistoryTangents::still(analog) }),
            last: None,
            first_rate: None,
            looks: Vec::new(),
        };
        let looked_at = step.holds_backward_euler() && !self.crossings.is_empty();
        let last = step.stages.len().saturating_sub(1);
        for (position, solved) in step.stages.iter().enumerate() {
            let mut stamps = step.assembled(solved, analog)?;
            stamps.extend(self.shunts.iter().cloned());
            let factored = self.linear.factor(&stamps)?;
            if position == 0 {
                self.spread(analog)?;
            }
            for param in 0..self.params() {
                let scale = self.scale(param);
                let direction = &self.state.directions[param];
                let start = self.state.motion.times()[param];
                let at = step.stage_tangent(solved, StepMotion { start, end: start }, ReadTangents { slots: &direction.slots, scale });
                let walked = &mut walk.params[param];
                let mut right_side = vec![0.0; size];
                analog.stage_tangent(&at, &walked.history, &mut right_side)?;
                direction.losses.clear_rows(&mut right_side);
                walked.unknowns = self.linear.solve(&factored, &right_side)?;
                analog.keep_stage_tangent(&at, &SolvedTangent { computed: &walked.unknowns, kept: &walked.unknowns }, &mut walked.history)?;
            }
            if let Some(walked) = &mut walk.end {
                let at = step.stage_tangent(solved, StepMotion { start: 0.0, end: 1.0 }, ReadTangents { slots: &[], scale: Self::time_scale(step, solved) });
                let computed = self.along(&at, &walked.history, &factored, analog)?;
                let rate = if step.holds_backward_euler() && (position == last || looked_at) { Some(self.rate(&at, &factored, analog)?) } else { None };
                if let Some(rate) = rate.as_ref().filter(|_| looked_at) {
                    walk.looks.push(StageLook {
                        rate: rate.clone(),
                        left_out: Self::left_out(rate, &computed, (solved.time - step.start()?, step.time_step)),
                        moved: walk.params.iter().map(|walked| walked.unknowns.clone()).collect(),
                    });
                }
                if let Some(rate) = rate.as_ref().filter(|_| looked_at && position == 0 && step.jump == JumpPosition::Reads) {
                    walk.first_rate = Some(Self::rate_history(&at, (&computed, rate), &walked.history, analog)?);
                }
                let kept = rate.filter(|_| position == last).unwrap_or_else(|| computed.clone());
                analog.keep_stage_tangent(&at, &SolvedTangent { computed: &computed, kept: &kept }, &mut walked.history)?;
                walked.unknowns = kept;
            }
            analog.push_stage(&solved.solution, step.ambient_of(solved))?;
            walk.last = Some((step.stage_of(solved), factored));
        }
        Ok(walk)
    }

    /// The change of the time a difference in time is relative to at the stage `solved` of `step`.
    fn time_scale(step: &SolvedStep, solved: &SolvedStage) -> f64 {
        step.time_step.max(Self::TIME_SCALE * solved.time.abs())
    }

    /// What a first-order stage `width` seconds wide left out of its solution, by unknown: the solve moves with its width by `computed`, for a
    /// move of 1 of the end of a step of `length` seconds, where the solution moves by `rate`, and the difference grows as the width does.
    fn left_out(rate: &[f64], computed: &[f64], (width, length): (f64, f64)) -> Vec<f64> {
        rate.iter().zip(computed).map(|(rate, computed)| 0.5 * (width * rate - length * computed)).collect()
    }

    /// `dx/dt` at the last stage `at` of a step that holds a backward-Euler stage. The derivative of such a stage in its own length is
    /// the rate one width further on, to first order; so are two more rounds over the same matrix, and the three extrapolate to the
    /// width 0.
    fn rate(&mut self, at: &StageTangent<'_>, factored: &FactoredMatrix, analog: &mut Assembly) -> Result<Vec<f64>> {
        let mut rounds: Vec<Vec<f64>> = Vec::with_capacity(3);
        for _ in 0..3 {
            let mut right_side = vec![0.0; self.linear.size()];
            analog.rate_right_side(at, rounds.last().map(Vec::as_slice), &mut right_side)?;
            rounds.push(self.linear.solve(factored, &right_side)?);
        }
        Ok((0..self.linear.size()).map(|unknown| 3.0 * rounds[0][unknown] - 3.0 * rounds[1][unknown] + rounds[2][unknown]).collect())
    }

    /// How the end of `step` moves: with the commits due there and with each crossing that rose in it. Also the crossings that did not
    /// rise and may at any move of a param. A crossing that rose in an earlier solve of the instant has its event already, and is no cause again.
    /// The assembly stands after the last stage, nothing accepted.
    fn end_of_step(&mut self, step: &SolvedStep, walk: &StepWalk, due: Option<&[Motion]>, analog: &mut Assembly) -> Result<(Vec<Motion>, Vec<UncertainEvent>)> {
        let mut causes = InstantCauses::new(self.params());
        causes.add_due(due);
        let mut uncertain = Vec::new();
        let Some(end) = walk.end.as_ref().filter(|_| !self.crossings.is_empty()) else { return Ok((causes.into_times(), uncertain)) };
        let (solution, ambient) = step.end()?;
        let (rising, start) = (analog.rising(solution, ambient)?, step.start()?);
        let crossed = std::mem::take(&mut self.state.crossed);
        let (mut origin, fired) = (None, self.risen.clone());
        for index in 0..self.crossings.len() {
            let (place, event) = self.crossings[index].clone();
            let rose = rising.iter().find(|rising| (rising.instance, rising.watch) == place.watch && !fired.contains(&event));
            self.risen.extend(rose.map(|_| event));
            let known = crossed.get(&place.watch);
            let path = self.crossed_path((&place, known), (step, walk), &mut origin, analog)?;
            // across a jump the slope before says nothing of the curvature: the step itself does
            let before = path.as_ref().map(|path| path.middle(start)).or(known.map(|known| known.slope));
            // where a cast hides the slope, only the values say how near the expression comes
            let hiding = self.casts.hiding_the_slope(&place, self.linear.blocks(), self.linear.size(), analog)?;
            let unsloped = hiding.map(|entry| self.reasons.number(self.request.rounded[entry].reason()));
            let read = path.as_ref().filter(|_| rose.is_some() && step.jump == JumpPosition::Reads);
            let motions = read.map(|path| self.solve_rise(&place, (path, step), analog)).transpose()?.flatten();
            if rose.is_some() {
                self.place_edge(&place, (read, motions.as_ref()), !fired.is_empty());
            }
            for param in 0..self.params() {
                let motion = self.crossing_at((&place, param), (solution, ambient), (&walk.params[param].unknowns, &end.unknowns), before, analog)?;
                let heads_for_it = self.keep_crossed(param, ambient.time, &motion);
                if let Some(reason) = unsloped {
                    let is_near = rose.is_some() || Self::may_have_risen(known.map(|known| known.value), path.as_ref(), motion.value);
                    let unknown = is_near && self.moves_crossing((&place, param), analog)?;
                    match rose {
                        Some(_) => causes.add(param, if unknown { Err(reason) } else { Ok(0.0) }, || reason),
                        None => uncertain.extend(unknown.then_some(UncertainEvent { event, param, reason })),
                    }
                    continue;
                }
                let hidden = path.as_ref().map(|path| self.hidden_event((&place, param), (path, known, rose.is_some()), (step, walk), analog));
                let hidden = hidden.transpose()?.flatten();
                if let Some(rose) = rose {
                    let time = self.risen_time((&place, param), &motion, (path.as_ref(), motions.as_ref()), (step, rose.ttol.unwrap_or(self.ttol)), analog)?;
                    let time = time.and_then(|time| hidden.map_or(Ok(time), Err));
                    causes.add(param, time, || self.reasons.number(MissingGradient::EventAppears { event: place.path.clone() }));
                    continue;
                }
                // an extremum lies between two points whose slopes point apart: only there is one looked for
                let turns = path.is_none() && before.is_some_and(|before| before.slope * motion.slope <= 0.0);
                let hidden = if turns { self.near_miss((&place, param), &motion, analog)? } else { hidden };
                uncertain.extend(hidden.map(|reason| UncertainEvent { event, param, reason }));
                if path.is_none() && !turns && !heads_for_it {
                    break;
                }
            }
        }
        // a change due at the end is an edge there
        if let Some(places) = self.places.as_mut().filter(|_| fired.is_empty() && due.is_some()) {
            places.add(1.0);
        }
        Ok((causes.into_times(), uncertain))
    }

    /// Notes where in the step the crossing `place` lies that fires at its end, by its path in a step that reads a jump and its motions there: at the end
    /// where it was located.
    /// `retaken` is whether only the retaken solution makes it.
    fn place_edge(&mut self, place: &CrossingPlace, (path, motions): (Option<&CrossedPath>, Option<&RiseMotions>), retaken: bool) {
        let at = match path {
            Some(path) if path.starts_past() => 0.0,
            Some(path) => motions.map(|motions| motions.at).or_else(|| path.rise().map(|rise| rise.at)).unwrap_or(1.0),
            None => 1.0,
        };
        match &mut self.places {
            Some(places) if retaken => places.follow(at),
            Some(places) => places.add(at),
            None => self.places = Some(EdgePlaces::new(&place.path, at)),
        }
    }

    /// Whether an expression whose slope is not known, that ends a step at `value` under its level, may have been over it in the step or be so for
    /// a small move of a param: it is no further from its level than it moved, by its values at the ends and at the stage between.
    fn may_have_risen(before: Option<f64>, path: Option<&CrossedPath>, value: f64) -> bool {
        let values = || before.into_iter().chain(path.map(CrossedPath::first_value)).chain([value]);
        let (least, most) = (values().fold(f64::INFINITY, f64::min), values().fold(f64::NEG_INFINITY, f64::max));
        value <= 0.0 && most > least && most + (most - least) >= 0.0
    }

    /// Keeps the crossed expression that moves by `motion` with the param `param` at the time `time`, the end of a step, for the step after it.
    /// Whether it heads for its level there.
    fn keep_crossed(&mut self, param: usize, time: f64, motion: &CrossingMotion) -> bool {
        let params = self.params();
        let slope = CrossingSlope { time, slope: motion.slope };
        let point = self.state.crossed.entry(motion.watch).or_insert_with(|| CrossedPoint { slope, value: motion.value, fixed: vec![0.0; params] });
        point.fixed[param] = motion.fixed;
        point.heads_for_its_level()
    }

    /// Why a crossing that did not rise in a step may do so for a small move of a param, from an extremum between the point `motion` is of and
    /// the one before it; `None` when it may not.
    fn near_miss(&self, of: (&CrossingPlace, usize), motion: &CrossingMotion, analog: &Assembly) -> Result<Option<u32>> {
        let near = motion.extremum_within(Self::REACH * self.scale(of.1)) && self.lost_crossing(of, analog)?.is_none() && self.moves_crossing(of, analog)?;
        Ok(near.then(|| self.reasons.number(MissingGradient::EventAppears { event: of.0.path.clone() })))
    }

    /// The expression of a crossing over the whole of a step no accepted slope leads to, `known` what it was at the point before it; `None` in
    /// any other step. Where the first look leaves a doubt, the step is solved just after its start, once for all crossings: `origin`.
    fn crossed_path(
        &mut self,
        (place, known): (&CrossingPlace, Option<&CrossedPoint>),
        (step, walk): (&SolvedStep, &StepWalk),
        origin: &mut Option<Option<Vec<f64>>>,
        analog: &mut Assembly,
    ) -> Result<Option<CrossedPath>> {
        let ([first, last], [first_look, last_look]) = (step.stages.as_slice(), walk.looks.as_slice()) else { return Ok(None) };
        let start = step.start()?;
        let mut value = |solved: &SolvedStage, look: &StageLook| {
            let at = PointTangent { solution: &solved.solution, ambient: step.ambient_of(solved), time: 0.0, reads: ReadTangents { slots: &[], scale: 1.0 } };
            let motion = analog.crossing_motion(place.watch, &at, &look.left_out, &look.rate, None)?;
            Ok(StageValue { elapsed: solved.time - start, value: motion.value, left_out: motion.fixed, slope: motion.slope })
        };
        let stages: [StageValue; 2] = [value(first, first_look)?, value(last, last_look)?];
        let before = known.map(|known| (known.value, known.slope.slope));
        let path = CrossedPath::new(stages, StepOrigin { before, after_jump: step.jump == JumpPosition::Reads });
        if path.stays_apart() {
            return Ok(Some(path));
        }
        if origin.is_none() {
            *origin = Some(self.solve_origin(step, analog));
        }
        let Some(solution) = origin.as_ref().and_then(Option::as_ref) else { return Ok(Some(path)) };
        let value = Self::crossed_value(place, (solution, SolveEnvironment { time: start, ..step.ambient }), analog)?;
        let jumped = match known {
            Some(known) => self.jumped((place, known), (solution, step), analog)?,
            None => true,
        };
        Ok(Some(path.from_start(OriginValue { value, jumped })))
    }

    /// The solution of `step` as its start is left, a jump there taken; `None` where the iterations do not settle, which leaves the first look
    /// as it is.
    fn solve_origin(&mut self, step: &SolvedStep, analog: &mut Assembly) -> Option<Vec<f64>> {
        let aside = analog.set_aside();
        analog.restore(&step.before);
        let widths = [1.0, 2.0].map(|times| times * Self::ORIGIN_WIDTH * step.time_step);
        let solved = widths.map(|width| self.solve_part(step.part(0.0, width, analog).ok()?, analog).ok().flatten()?.stages.pop()).map(|stage| stage.map(|stage| stage.solution));
        analog.put_back(aside);
        let [Some(near), Some(far)] = solved else { return None };
        Some(near.iter().zip(&far).map(|(near, far)| near + (near - far)).collect())
    }

    /// `part` at its solution, by Newton iterations from the one it holds; `None` where they do not settle.
    fn solve_part(&mut self, mut part: SolvedStep, analog: &mut Assembly) -> Result<Option<SolvedStep>> {
        for _ in 0..Self::ORIGIN_ITERATIONS {
            let [stage] = part.stages.as_mut_slice() else { return Ok(None) };
            let from = std::mem::take(&mut stage.solution);
            let solved = SolvedStage { solution: from, ..*stage };
            let mut stamps = part.assembled(&solved, analog)?;
            stamps.extend(self.shunts.iter().cloned());
            let next = self.linear.iterate(&stamps)?;
            let is_settled = !self.apart(&solved.solution, &next).contains(&true);
            part.stages = vec![SolvedStage { solution: next, ..solved }];
            if is_settled {
                return Ok(Some(part));
            }
        }
        Ok(None)
    }

    /// By unknown: whether `one` and `another` differ by more than a small part of the unknown, or of the largest of its kind where it is
    /// near 0 itself.
    fn apart(&self, one: &[f64], another: &[f64]) -> Vec<bool> {
        let largest = |node: bool| one.iter().chain(another).zip(self.nodes.iter().cycle()).filter(|(_, is_node)| **is_node == node).fold(0.0, |largest: f64, (value, _)| largest.max(value.abs()));
        let floor = [largest(false), largest(true)].map(|largest| Self::NOTHING * largest);
        let differs = |((one, another), node): ((&f64, &f64), &bool)| (one - another).abs() > (Self::REACH * one.abs().max(another.abs())).max(floor[usize::from(*node)]);
        one.iter().zip(another).zip(&self.nodes).map(differs).collect()
    }

    /// Whether the expression of a crossing has another value as the start of `step` is left, whose solution there is `origin`, than at the
    /// point before it: it reads an unknown that jumped, or gives another value at the old solution, for a discrete value it reads.
    fn jumped(&self, (place, known): (&CrossingPlace, &CrossedPoint), (origin, step): (&[f64], &SolvedStep), analog: &mut Assembly) -> Result<bool> {
        let before = (self.state.solution.as_slice(), SolveEnvironment { time: known.slope.time, ..step.ambient });
        let jumped = self.apart(before.0, origin);
        Ok(Self::crossed_value(place, before, analog)? != known.value || analog.crossing_reads(place.watch, &jumped, &[])?)
    }

    /// The value of the expression of a crossing at a solution.
    fn crossed_value(place: &CrossingPlace, (solution, ambient): (&[f64], SolveEnvironment), analog: &mut Assembly) -> Result<f64> {
        let still = vec![0.0; solution.len()];
        let at = PointTangent { solution, ambient, time: 0.0, reads: ReadTangents { slots: &[], scale: 1.0 } };
        Ok(analog.crossing_motion(place.watch, &at, &still, &still, None)?.value)
    }

    /// Takes the values of the crossed expressions at the zero-width solve `step`, which the run compares the next ones with.
    fn replace_crossed(&mut self, step: &SolvedStep, analog: &mut Assembly) -> Result<()> {
        let end = step.end()?;
        for (place, _) in &self.crossings {
            if let Some(crossed) = self.state.crossed.get_mut(&place.watch) {
                crossed.value = Self::crossed_value(place, end, analog)?;
                crossed.slope.time = end.1.time;
            }
        }
        Ok(())
    }

    /// Why an event of a crossing that the run did not see, or saw once, may appear or vanish with a param inside a step looked at as a whole:
    /// `path` turns at the level for a small move of the param, or so near it that the interpolant cannot tell, or passes it unseen.
    /// `rose` is whether the crossing rose in the step, and `known` what its expression was at the point before it. `None` when none does.
    fn hidden_event(
        &self,
        of: (&CrossingPlace, usize),
        (path, known, rose): (&CrossedPath, Option<&CrossedPoint>, bool),
        (step, walk): (&SolvedStep, &StepWalk),
        analog: &mut Assembly,
    ) -> Result<Option<u32>> {
        if path.stays_apart() {
            return Ok(None);
        }
        let (small, start) = (Self::REACH * self.scale(of.1), self.state.motion.times()[of.1]);
        // what a derivative of 0 leaves of its rounding is no reach
        let reached = |moves_by: f64| Some((moves_by * small).abs()).filter(|reach| *reach > path.nothing()).unwrap_or(0.0);
        let before = known.map(|known| reached(known.moves_by(of.1, start)));
        let cornered = path.falls() && known.zip(before).is_some_and(|(known, reach)| known.is_near(reach));
        let (turns, hides) = (path.turns(rose), path.hides_a_crossing(rose));
        if (turns.is_empty() && !hides && !cornered) || !self.moves_crossing(of, analog)? {
            return Ok(None);
        }
        let event = of.0.path.clone();
        let fixed = self.fixed_at_stages(of, (step, walk), analog)?;
        let reach = |at: f64| match before {
            // an extremum stands still in the time, and a value the jump left as it was moves as it did before it
            _ if at > 0.0 => reached(path.fixed_at(at, fixed)),
            Some(before) if path.starts_as_it_was() => before,
            // one that jumped moves with the jump, and no stage is there to tell its derivative: the largest stands for it
            _ => reached(fixed[0].abs().max(fixed[1].abs()) + (path.slope(at) * start).abs()),
        };
        if cornered || turns.iter().any(|turn| turn.value.abs() <= reach(turn.at) && turn.may_cross(reach(turn.at))) {
            return Ok(Some(self.reasons.number(MissingGradient::EventAppears { event })));
        }
        let undecided = hides || turns.iter().any(|turn| turn.may_cross(reach(turn.at)));
        Ok(undecided.then(|| self.reasons.number(MissingGradient::EventUndecided { event })))
    }

    /// The derivative of the expression of a crossing by a param at each stage of a step looked at as a whole, at the fixed time of the stage.
    fn fixed_at_stages(&self, of: (&CrossingPlace, usize), (step, walk): (&SolvedStep, &StepWalk), analog: &mut Assembly) -> Result<[f64; 2]> {
        let mut fixed = [0.0; 2];
        for ((solved, look), fixed) in step.stages.iter().zip(&walk.looks).zip(&mut fixed) {
            let at = (solved.solution.as_slice(), step.ambient_of(solved));
            *fixed = self.crossing_at(of, at, (&look.moved[of.1], &look.rate), None, analog)?.fixed;
        }
        Ok(fixed)
    }

    /// The motion of a crossing with a param at the point `at`, over the derivative of its unknowns with the step moved as a whole and
    /// their `dx/dt`.
    fn crossing_at(
        &self,
        of: (&CrossingPlace, usize),
        at: (&[f64], SolveEnvironment),
        motion: (&[f64], &[f64]),
        before: Option<CrossingSlope>,
        analog: &mut Assembly,
    ) -> Result<CrossingMotion> {
        let ((place, param), (solution, ambient), (moved, rate)) = (of, at, motion);
        let start = self.state.motion.times()[param];
        let fixed: Vec<f64> = moved.iter().zip(rate).map(|(moved, rate)| moved - rate * start).collect();
        let at = PointTangent { solution, ambient, time: 0.0, reads: ReadTangents { slots: &self.state.directions[param].slots, scale: self.scale(param) } };
        analog.crossing_motion(place.watch, &at, &fixed, rate, before)
    }

    /// Why the expression of a crossing has no derivative with respect to a param; `None` when it has one.
    fn lost_crossing(&self, of: (&CrossingPlace, usize), analog: &Assembly) -> Result<Option<u32>> {
        let (place, param) = of;
        let direction = &self.state.directions[param];
        if let Some(reason) = direction.cast_off.get(&place.watch.0) {
            return Ok(Some(*reason));
        }
        direction.losses.reached(|unknowns, slots| self.casts.crossing_reads(analog, place.watch, unknowns, slots))
    }

    /// Whether the expression of a crossing may move with a param: it reads a slot that moved with it, or an unknown some such slot
    /// reaches. Told from the reads, since a derivative can be 0 at one point.
    fn moves_crossing(&self, of: (&CrossingPlace, usize), analog: &Assembly) -> Result<bool> {
        let (unknowns, slots) = self.reach(of.1, analog)?;
        self.casts.crossing_reads(analog, of.0.watch, &unknowns, &slots)
    }

    /// What may move with a param: the unknowns, marked, and the slots.
    fn reach(&self, param: usize, analog: &Assembly) -> Result<(Vec<bool>, Vec<SlotMark>)> {
        let slots: Vec<SlotMark> = self.state.directions[param].moved.iter().copied().collect();
        let reading = |unknowns: &[bool], slots: &[SlotMark]| self.casts.equations_reached(analog, unknowns, slots);
        let unknowns = match self.linear.matrix_reach() {
            Some(matrix_reach) => matrix_reach.reached(&slots, reading)?,
            None => self.linear.blocks().reached(vec![false; self.linear.size()], &slots, reading)?,
        };
        Ok((unknowns, slots))
    }

    /// Why the observed `real` has no derivative with respect to a param for a cast it reads through; `None` when it has one.
    fn rounded_variable(&self, real: &ObservedReal, param: usize, analog: &Assembly) -> Result<Option<u32>> {
        let ObservedReal::Variable { instance, name, .. } = real else { return Ok(None) };
        let is_it = |rounded: &&RoundedRead| rounded.label == *instance && matches!(&rounded.place, RoundedPlace::Variable(variable) if variable == name);
        let (Some(rounded), Some(value)) = (self.request.rounded.iter().find(is_it), real.analog()) else { return Ok(None) };
        let (unknowns, slots) = self.reach(param, analog)?;
        Ok(analog.observed_reads(value, &unknowns, &slots)?.then(|| self.reasons.number(rounded.reason())))
    }

    /// `dt/dp` of a crossing that rose in the step of `within`, which moves as `motion` at its end: `path` is its expression over the step, where the step was
    /// looked at as a whole, and `motions` how it moves inside a step that reads a jump.
    fn risen_time(
        &self,
        of: (&CrossingPlace, usize),
        motion: &CrossingMotion,
        (path, motions): (Option<&CrossedPath>, Option<&RiseMotions>),
        within: (&SolvedStep, f64),
        analog: &Assembly,
    ) -> Result<Motion> {
        let starts_past = path.is_some_and(CrossedPath::starts_past);
        match path.filter(|_| within.0.jump == JumpPosition::Reads && !starts_past) {
            Some(path) => self.time_within_the_step(of, (path, motions), within, analog),
            None => self.crossing_time(of, motion, (within.0, within.1, starts_past), analog),
        }
    }

    /// `dt/dp` of a crossing that rose in a step that reads a jump, whose crossings are not located: its event is at the end of the step, and the
    /// crossing where the solution of the step meets the level. `path` tells an extremum near it, and `motions` how it moves; `within` is the step and the
    /// time tolerance.
    fn time_within_the_step(&self, of: (&CrossingPlace, usize), (path, motions): (&CrossedPath, Option<&RiseMotions>), within: (&SolvedStep, f64), analog: &Assembly) -> Result<Motion> {
        let (place, (step, ttol)) = (of.0, within);
        if let Some(reason) = self.lost_crossing(of, analog)? {
            return Ok(Err(reason));
        }
        // a param that does not move the expression leaves the crossing where it is
        if !self.moves_crossing(of, analog)? {
            return Ok(Ok(0.0));
        }
        if let Some(rise) = path.rise().filter(|rise| rise.grazes(ttol)) {
            let time = step.start()? + rise.at * step.time_step;
            return Ok(Err(self.reasons.number(MissingGradient::Grazing { cross: place.path.clone(), time })));
        }
        let time = motions.and_then(|motions| motions.time(of.1));
        Ok(time.ok_or_else(|| self.reasons.number(MissingGradient::EventUndecided { event: place.path.clone() })))
    }

    /// How the crossing `place` that rises along `path` in `step`, which reads a jump, moves with each param; `None` where the solves up to it do not settle on it.
    fn solve_rise(&mut self, place: &CrossingPlace, (path, step): (&CrossedPath, &SolvedStep), analog: &mut Assembly) -> Result<Option<RiseMotions>> {
        let Some(rise) = path.rise().filter(|_| !path.starts_past()) else { return Ok(None) };
        let aside = analog.set_aside();
        let looks = self.look_at_the_rise(place, (step, rise.at * step.time_step), analog);
        analog.put_back(aside);
        Ok(looks?.map(|looks| RiseMotions::new(step.time_step, looks)))
    }

    /// The crossing `place` in one to four parts from the start of `step`, near `width` seconds after it, each with its derivatives by param.
    fn look_at_the_rise(&mut self, place: &CrossingPlace, (step, mut width): (&SolvedStep, f64), analog: &mut Assembly) -> Result<Option<[(RiseLook, Vec<f64>); 4]>> {
        let mut looks = Vec::with_capacity(4);
        for parts in 1..=4 {
            let Some(look) = self.find_rise(place, (step, parts), width, analog)? else { return Ok(None) };
            width = look.width;
            let times = self.times_of_the_rise(place, &look, analog)?;
            looks.push((look, times));
        }
        Ok(<[(RiseLook, Vec<f64>); 4]>::try_from(looks).ok())
    }

    /// Where the crossing `place` rises when `step` is solved in `count` parts up to it, from `width` seconds after the start; `None` where the iterations do not
    /// settle, or come to a place where the expression does not rise.
    fn find_rise(&mut self, place: &CrossingPlace, (step, count): (&SolvedStep, usize), mut width: f64, analog: &mut Assembly) -> Result<Option<RiseLook>> {
        let (least, most) = (Self::ORIGIN_WIDTH * step.time_step, 2.0 * step.time_step);
        width = width.clamp(least, most);
        for _ in 0..Self::ORIGIN_ITERATIONS {
            let Some(parts) = self.solve_parts((step, count), width, analog)? else { return Ok(None) };
            let rate = self.walk_parts(&parts, None, analog)?;
            let motion = Self::expression_at(place, &parts, (&rate, &rate), &[], analog)?;
            if motion.slope.is_nan() || motion.slope <= 0.0 {
                return Ok(None);
            }
            let next = (width - motion.value / motion.slope).clamp(least, most);
            if (next - width).abs() <= Self::RISE_WIDTH * step.time_step {
                return Ok(Some(RiseLook { parts, width, slope: motion.slope }));
            }
            width = next;
        }
        Ok(None)
    }

    /// The solutions of `count` equal first-order parts that end `width` seconds after the start of `step`; `None` where one does not settle.
    fn solve_parts(&mut self, (step, count): (&SolvedStep, usize), width: f64, analog: &mut Assembly) -> Result<Option<Vec<SolvedStep>>> {
        analog.restore(&step.before);
        let length = width / count as f64;
        let mut parts = Vec::with_capacity(count);
        for position in 0..count {
            let Some(part) = self.solve_part(step.part(position as f64 * length, length, analog)?, analog)? else { return Ok(None) };
            let (solution, ambient) = part.end()?;
            analog.push_stage(solution, ambient)?;
            analog.accept(solution, ambient)?;
            parts.push(part);
        }
        Ok(Some(parts))
    }

    /// `dt/dp` of the crossing of `look`, by param: the start of the step moves as it does and the crossing is at a fixed time.
    fn times_of_the_rise(&mut self, place: &CrossingPlace, look: &RiseLook, analog: &mut Assembly) -> Result<Vec<f64>> {
        let rate = self.walk_parts(&look.parts, None, analog)?;
        let mut times = Vec::with_capacity(self.params());
        for param in 0..self.params() {
            let moved = self.walk_parts(&look.parts, Some(param), analog)?;
            let motion = Self::expression_at(place, &look.parts, (&moved, &rate), &self.state.directions[param].slots, analog)?;
            times.push(motion.time_tangent());
        }
        Ok(times)
    }

    /// The expression of `place` at the end of `parts`, whose unknowns move by `moved` with a param that moves the slots `slots`, and by `rate` with the time.
    fn expression_at(place: &CrossingPlace, parts: &[SolvedStep], (moved, rate): (&[f64], &[f64]), slots: &[Vec<LeafTangent>], analog: &mut Assembly) -> Result<CrossingMotion> {
        let last = parts.last().ok_or_else(|| Self::internal("a crossing was looked at in no part"))?;
        let (solution, ambient) = last.end()?;
        let at = PointTangent { solution, ambient, time: 0.0, reads: ReadTangents { slots, scale: ambient.time.abs().max(last.time_step) } };
        Ok(analog.crossing_motion(place.watch, &at, moved, rate, None)?)
    }

    /// The derivative of the unknowns at the end of `parts`: with their end moved by 1 and their start still where `param` is `None`, and by that param with
    /// their start moved as the step's is and their end still.
    fn walk_parts(&mut self, parts: &[SolvedStep], param: Option<usize>, analog: &mut Assembly) -> Result<Vec<f64>> {
        let Some(first) = parts.first() else { return Err(Self::internal("a crossing was looked at in no part")) };
        analog.restore(&first.before);
        let (count, start) = (parts.len() as f64, param.map(|param| self.state.motion.times()[param]));
        let mut history = param.map_or_else(|| HistoryTangents::still(analog), |param| self.state.directions[param].history.clone());
        let mut unknowns = Vec::new();
        for (position, part) in parts.iter().enumerate() {
            let [from, to] = [position, position + 1].map(|knot| knot as f64 / count).map(|knot| start.map_or(knot, |start| start * (1.0 - knot)));
            for solved in &part.stages {
                let scale = param.map_or_else(|| Self::time_scale(part, solved), |param| self.scale(param));
                let slots: &[Vec<LeafTangent>] = param.map_or(&[], |param| &self.state.directions[param].slots);
                let mut stamps = part.assembled(solved, analog)?;
                stamps.extend(self.shunts.iter().cloned());
                let factored = self.linear.factor(&stamps)?;
                let at = part.stage_tangent(solved, SolvedStep::part_motion(from, to), ReadTangents { slots, scale });
                let mut right_side = vec![0.0; self.linear.size()];
                analog.stage_tangent(&at, &history, &mut right_side)?;
                param.iter().for_each(|param| self.state.directions[*param].losses.clear_rows(&mut right_side));
                unknowns = self.linear.solve(&factored, &right_side)?;
                analog.keep_stage_tangent(&at, &SolvedTangent { computed: &unknowns, kept: &unknowns }, &mut history)?;
                let ambient = part.ambient_of(solved);
                analog.push_stage(&solved.solution, ambient)?;
                let point = PointTangent { solution: &solved.solution, ambient, time: to, reads: ReadTangents { slots, scale } };
                analog.keep_accepted_tangent(&point, &unknowns, &mut history)?;
                analog.accept(&solved.solution, ambient)?;
            }
        }
        Ok(unknowns)
    }

    /// `dt/dp` of a crossing that rose in the step of `within`, whose time tolerance follows it, and whether the jump the step read made it.
    fn crossing_time(&self, of: (&CrossingPlace, usize), motion: &CrossingMotion, within: (&SolvedStep, f64, bool), analog: &Assembly) -> Result<Motion> {
        let ((place, param), (step, ttol, starts_past)) = (of, within);
        if let Some(reason) = self.lost_crossing(of, analog)? {
            return Ok(Err(reason));
        }
        // already past its level where the step starts: the jump the step read made it, at the time of that jump
        if starts_past {
            return Ok(self.state.instant[param]);
        }
        let (grazes, reach) = (motion.grazes(ttol), motion.extremum_within(Self::REACH * self.scale(param)));
        // a param that does not move the expression does not move its extremum either: the crossing stays where it is
        if (grazes || reach) && !self.moves_crossing(of, analog)? {
            return Ok(Ok(0.0));
        }
        if grazes {
            return Ok(Err(self.reasons.number(MissingGradient::Grazing { cross: place.path.clone(), time: step.end()?.1.time })));
        }
        if reach {
            return Ok(Err(self.reasons.number(MissingGradient::EventAppears { event: place.path.clone() })));
        }
        Ok(Ok(motion.time_tangent()))
    }

    /// Keeps the derivatives of `walk`, whose step ends at an instant that moves by `times`. Everything in a step is linear in its
    /// length, so what its end moves by adds the end's own direction. Gives that direction back.
    fn keep(&mut self, walk: StepWalk, times: Vec<Motion>, at: (&[f64], SolveEnvironment), analog: &mut Assembly) -> Result<Option<WalkedStages>> {
        let StepWalk { params, end, last, .. } = walk;
        let starts = self.state.motion.clone();
        self.arrive(times);
        if self.casts.round_the_solution() {
            self.spread(analog)?;
        }
        for (param, mut walked) in params.into_iter().enumerate() {
            let time = self.state.motion.times()[param];
            let longer = time - starts.times()[param];
            if let Some(end) = end.as_ref().filter(|_| longer != 0.0) {
                walked.unknowns.iter_mut().zip(&end.unknowns).for_each(|(unknown, rate)| *unknown += rate * longer);
                walked.history.add_scaled(&end.history, longer)?;
            }
            let scale = self.scale(param);
            let direction = &mut self.state.directions[param];
            direction.losses.clear_rows(&mut walked.unknowns);
            let at = PointTangent { solution: at.0, ambient: at.1, time, reads: ReadTangents { slots: &direction.slots, scale } };
            analog.keep_accepted_tangent(&at, &walked.unknowns, &mut walked.history)?;
            direction.unknowns = walked.unknowns;
            direction.history = walked.history;
        }
        if let Some((stage, matrix)) = &last {
            let solve = PointSolve { stage: Some(*stage), matrix, held: &[] };
            (0..self.params()).try_for_each(|param| self.turn(param, at, &solve, analog))?;
        }
        Ok(end)
    }

    /// The derivative of each unknown at the fixed time of the point, by param; `end` holds `dx/dt` there.
    fn unknowns_at_fixed_time(&self, end: Option<&WalkedStages>) -> Vec<Vec<Motion>> {
        let of_param = |(param, direction): (usize, &ParamDirection)| {
            let value = |(unknown, moving): (usize, &f64)| match direction.losses.unknown(unknown) {
                Some(reason) => Err(reason),
                None => Ok(end.map_or(*moving, |end| self.state.motion.at_fixed_time(param, *moving, end.unknowns[unknown]))),
            };
            direction.unknowns.iter().enumerate().map(value).collect()
        };
        self.state.directions.iter().enumerate().map(of_param).collect()
    }

    /// The same of each observed flow and variable; a net's place holds 0 until the owner puts the discrete side's there.
    fn observed_at_fixed_time(&self, at: (&[f64], SolveEnvironment), end: Option<&WalkedStages>, analog: &mut Assembly) -> Result<Vec<Vec<Motion>>> {
        let rates = self.observed_rates(at, end, analog)?;
        let (solution, ambient) = at;
        let mut observed = Vec::with_capacity(self.params());
        for (param, direction) in self.state.directions.iter().enumerate() {
            let time = self.state.motion.times()[param];
            let at = PointTangent { solution, ambient, time, reads: ReadTangents { slots: &direction.slots, scale: self.scale(param) } };
            let mut reals = Vec::with_capacity(self.request.observed.len());
            for (position, real) in self.request.observed.iter().enumerate() {
                let Some(value) = real.analog() else {
                    reals.push(Ok(0.0));
                    continue;
                };
                let flows_from = |instance: &str| analog.instance_position(instance).and_then(|index| direction.cast_off.get(&index)).copied();
                let cast_off = if let ObservedValue::Flow { instance, .. } = value { flows_from(instance) } else { None };
                if let Some(reason) = cast_off.map_or_else(|| self.turned_term(param, value, analog), |reason| Ok(Some(reason)))? {
                    reals.push(Err(reason));
                    continue;
                }
                if let Some(reason) = direction.losses.reached(|unknowns, slots| self.casts.observed_reads(analog, value, unknowns, slots))? {
                    reals.push(Err(reason));
                    continue;
                }
                if let Some(reason) = self.rounded_variable(real, param, analog)? {
                    reals.push(Err(reason));
                    continue;
                }
                let moving = analog.observed_tangent(value, &at, &direction.unknowns, &direction.history)?;
                let corner = analog.observed_corner(value, &at, &direction.unknowns, &direction.history)?;
                if let Some((_, why)) = corner.filter(|(apart, _)| *apart > Self::AGREES * moving.abs()) {
                    reals.push(Err(self.corner_reason(&why)));
                    continue;
                }
                reals.push(Ok(self.state.motion.at_fixed_time(param, moving, rates.get(position).copied().unwrap_or(0.0))));
            }
            observed.push(reals);
        }
        Ok(observed)
    }

    /// `d/dt` of each observed flow and variable at the end of a step, by position; empty where no time moves, so that nothing reads it.
    fn observed_rates(&self, at: (&[f64], SolveEnvironment), end: Option<&WalkedStages>, analog: &mut Assembly) -> Result<Vec<f64>> {
        let Some(end) = end.filter(|_| self.state.motion.times().iter().any(|time| *time != 0.0)) else { return Ok(Vec::new()) };
        let (solution, ambient) = at;
        let scale = (Self::TIME_SCALE * ambient.time.abs()).max(f64::MIN_POSITIVE);
        let at = PointTangent { solution, ambient, time: 1.0, reads: ReadTangents { slots: &[], scale } };
        let mut history = end.history.clone();
        analog.keep_accepted_tangent(&at, &end.unknowns, &mut history)?;
        let rate = |real: &ObservedReal| real.analog().map_or(Ok(0.0), |value| analog.observed_tangent(value, &at, &end.unknowns, &history));
        self.request.observed.iter().map(rate).collect()
    }

    /// Makes `point` what a host reads. After a zero-width solve the values at an instant that moves are those after its jump, whose rate
    /// no step has shown yet: such a row keeps the derivatives of the values before the jump.
    fn show(&mut self, point: PointMotions, solve: TangentSolve) {
        if solve != TangentSolve::ZeroWidth {
            self.point = point;
            return;
        }
        let PointMotions { unknowns, observed } = point;
        for (param, (unknowns, observed)) in unknowns.into_iter().zip(observed).enumerate() {
            if self.instant[param] == Ok(0.0) {
                self.point.unknowns[param] = unknowns;
                self.point.observed[param] = observed;
            }
        }
    }

    /// How the instant at the last point, and the samples its reactions read there, move; `end` holds `dx/dt`.
    fn motion_of_instant(&self, end: Option<&WalkedStages>, uncertain: Vec<UncertainEvent>, analog: &Assembly) -> InstantMotion {
        let size = self.linear.size();
        // which unknown each sample is, counted from 1: ground, which never moves, is 0
        let numbered: Vec<f64> = (1..=size).map(|unknown| unknown as f64).collect();
        let sampled: Vec<Option<usize>> = analog.samples(&numbered).into_iter().map(|unknown| (unknown as usize).checked_sub(1)).collect();
        let of_param = |param: usize| {
            let direction = &self.state.directions[param];
            let value = |unknown: &Option<usize>| {
                let Some(unknown) = *unknown else { return Ok(0.0) };
                if let Some(reason) = direction.losses.unknown(unknown) {
                    return Err(reason);
                }
                // at an instant whose time has no derivative, only what stands still there has one
                match self.instant[param] {
                    Err(reason) if end.is_none_or(|end| end.unknowns[unknown] != 0.0) => Err(reason),
                    _ => Ok(direction.unknowns[unknown]),
                }
            };
            sampled.iter().map(value).collect()
        };
        InstantMotion { scales: self.scales(), time: self.instant.clone(), samples: (0..self.params()).map(of_param).collect(), tolerances: analog.sample_tolerances(), uncertain }
    }
}

impl ObservedReal {
    /// The value of the assembly it is; `None` for a net, which the discrete side holds.
    fn analog(&self) -> Option<ObservedValue<'_>> {
        match self {
            ObservedReal::Flow(flow) => Some(ObservedValue::Flow { instance: &flow.instance, term: &flow.term }),
            ObservedReal::Variable { instance, name, leaf } => Some(ObservedValue::Variable { instance, name, byte: *leaf }),
            ObservedReal::Net { .. } => None,
        }
    }
}
